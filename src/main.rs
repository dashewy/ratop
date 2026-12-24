use clap::{Parser, Subcommand};
use color_eyre::Result;
use crossterm::event::{self, KeyCode};
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Color, Style, Stylize};
use ratatui::text::{Line, ToLine};
use ratatui::widgets::{Block, Borders, Clear, Paragraph};
use ratop::config::Config;
use ratop::install;
use ratop::sys::SysData;
use ratop::todo::{Focus, MainTabs, Todo, render_tab_content, render_tabs};
use std::fs;
use std::time::Duration;
use tui_input::Input;
use tui_input::backend::crossterm::EventHandler;

#[derive(Parser)]
struct Args {
    #[command(subcommand)]
    command: Option<Command>,
}

#[derive(Subcommand)]
enum Command {
    // Only used to install config and json initially
    Install,
}

#[tokio::main]
async fn main() -> Result<()> {
    // only done once
    let args = Args::parse();
    if matches!(args.command, Some(Command::Install)) {
        install()?;
        return Ok(());
    }

    color_eyre::install()?;
    // runs at 60 fps
    let frame_timeout = Duration::from_secs_f64(1.0 / 60.0);
    // grabs config
    let config_path = shellexpand::tilde("~/.ratop/config.yaml");
    let config_file = match fs::read_to_string(config_path.as_ref()) {
        Ok(c) => c,
        Err(_) => {
            eprintln!("[ERROR] ~/.ratop not found -- run `ratop install` first");
            std::process::exit(1);
        }
    };
    let config: Config = serde_saphyr::from_str(&config_file)?;
    // grabs the todo json
    let todo_path = shellexpand::tilde("~/.ratop/todo.json");
    let json_file = match fs::read_to_string(todo_path.as_ref()) {
        Ok(f) => f,
        Err(_) => {
            eprintln!("[ERROR] ~/.ratop not found -- run `ratop install` first");
            std::process::exit(1);
        }
    };
    let todos: Todo = serde_json::from_str(&json_file)?;

    let mut sys_data = SysData::new(50); // arbitrary value atm
    let mut todo = Todo::new(
        todos.task,
        todos.inpro,
        todos.done,
        todos.history,
        config.todo_settings.history_len,
    );
    let mut focus = Focus::Todo;
    let mut tab = MainTabs::Todo;
    let mut input = Input::default();
    // stops key codes from running while adding a task
    let mut editing = false;
    ratatui::run(|terminal| {
        loop {
            terminal.draw(|frame| {
                // splits main screen into two sections
                let [sys_area, tabs_area, main_area, footer] =
                    frame.area().layout(&Layout::vertical([
                        Constraint::Percentage(30),
                        Constraint::Length(1),
                        Constraint::Fill(1),
                        Constraint::Length(1),
                    ]));

                let sys_block = Block::default()
                    .title(format!(" {} ", sys_data.cpu_temp))
                    .borders(Borders::ALL)
                    .border_style(Style::default().fg(Color::DarkGray));

                frame.render_widget(&sys_block, sys_area);

                // layout for data in sys_data block
                let [ram_area, cpu_area] = sys_block.inner(sys_area).layout(
                    &Layout::horizontal([Constraint::Fill(1), Constraint::Fill(1)]).spacing(1),
                );

                sys_data.fill_data(ram_area.width as usize);
                sys_data.render_ram(frame, ram_area);
                sys_data.render_cpu(frame, cpu_area);

                render_tabs(frame, tabs_area, tab.to_num());
                render_tab_content(frame, main_area, &tab, &mut todo, &focus);

                if editing {
                    // custom popup box to add item to task
                    let width = std::cmp::max(10u16, 30u16.min(tabs_area.width / 2));
                    // n -3 for borders
                    let scroll = input.visual_scroll(width.saturating_sub(3) as usize);

                    let pop_up = Rect::new(
                        tabs_area.x + (tabs_area.width / 2).saturating_sub(width / 2), // centered
                        tabs_area.y,
                        width,
                        3,
                    );
                    // keeps background on add
                    frame.render_widget(Clear, pop_up);

                    frame.render_widget(
                        Paragraph::new(input.to_line().white())
                            .scroll((0, scroll as u16))
                            .block(
                                Block::default()
                                    .title(" add ")
                                    .borders(Borders::ALL)
                                    .style(Style::new().bg(Color::Black))
                                    .border_style(Style::default().fg(Color::LightYellow)),
                            ),
                        pop_up,
                    );

                    frame.set_cursor_position((
                        pop_up.x + 1 + input.visual_cursor().saturating_sub(scroll) as u16,
                        pop_up.y + 1,
                    ));
                }

                let footer_text = match tab {
                    MainTabs::Todo => Line::from(vec![
                        " q-uit ".white().on_black(),
                        " ↑/↓ ".white().on_black(),
                        " ←/→ ".white().on_black(),
                        " a-dd ".white().on_black(),
                        " i-npro ".white().on_black(),
                        " d-one ".white().on_black(),
                        " r-eopen ".white().on_black(),
                        " s-ave ".white().on_black(),
                        " c-ut ".white().on_black(),
                        " tab ".white().on_black(),
                        " esc ".white().on_black(),
                    ])
                    .centered(),
                    MainTabs::History => Line::from(vec![
                        " q-uit ".white().on_black(),
                        " ↑/↓ ".white().on_black(),
                        " tab ".white().on_black(),
                        " esc ".white().on_black(),
                    ])
                    .centered(),
                };

                frame.render_widget(footer_text, footer);
            })?;

            // close ratop & run todo functions
            if event::poll(frame_timeout)? {
                let evt = event::read()?;
                if editing {
                    input.handle_event(&evt);
                    if let event::Event::Key(key) = &evt {
                        match key.code {
                            KeyCode::Enter => {
                                let task = input.value().to_string();
                                if !task.trim().is_empty() {
                                    todo.add_task(task);
                                    let _ = todo.persist();
                                }
                                // clears input
                                input.reset();
                                editing = false
                            }
                            KeyCode::Esc => {
                                input.reset();
                                editing = false;
                            }
                            _ => {}
                        }
                    }
                } else if let Some(key) = evt.as_key_press_event() {
                    match tab {
                        MainTabs::Todo => {
                            todo.handle_key(&mut focus, key);
                            match key.code {
                                KeyCode::Char('a') => editing = true,
                                KeyCode::Left => {
                                    focus = match focus {
                                        Focus::Todo => Focus::Done,
                                        Focus::Inpro => Focus::Todo,
                                        Focus::Done => Focus::Inpro,
                                    }
                                }
                                KeyCode::Right => {
                                    focus = match focus {
                                        Focus::Todo => Focus::Inpro,
                                        Focus::Inpro => Focus::Done,
                                        Focus::Done => Focus::Todo,
                                    }
                                }
                                _ => {}
                            }
                        }
                        MainTabs::History => match key.code {
                            KeyCode::Down => {
                                todo.hist_scroll = todo.hist_scroll.saturating_add(1);
                            }
                            KeyCode::Up => {
                                todo.hist_scroll = todo.hist_scroll.saturating_sub(1);
                            }
                            _ => {}
                        },
                    }
                    match key.code {
                        KeyCode::Char('q') | KeyCode::Esc => break Ok(()),
                        KeyCode::Tab => {
                            tab = match tab {
                                MainTabs::Todo => MainTabs::History,
                                MainTabs::History => MainTabs::Todo,
                            }
                        }
                        _ => {}
                    }
                }
            }
        }
    })
}
