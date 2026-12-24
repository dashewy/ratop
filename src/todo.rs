use crate::chat::{Message, TagResp};
use crossterm::event::{KeyCode, KeyEvent};
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Color, Style};
use ratatui::text::Line;
use ratatui::widgets::{Block, Borders, List, ListItem, ListState, Paragraph, Tabs};
use ratatui::{Frame, symbols};
use serde::{Deserialize, Serialize};
use serde_json;
use std::{fs, io};

#[derive(Debug, Deserialize, Serialize)]
pub struct Todo {
    pub task: Vec<String>,
    pub inpro: Vec<String>,
    pub done: Vec<String>,
    pub history: Vec<String>,
    #[serde(skip)]
    pub history_len: usize,
    #[serde(skip)] // dne in json or have the proper train bound
    pub task_state: ListState,
    #[serde(skip)]
    pub inpro_state: ListState,
    #[serde(skip)]
    pub done_state: ListState,
    #[serde(skip)]
    pub hist_scroll: u16,
}

impl Todo {
    pub fn new(
        t: Vec<String>,
        i: Vec<String>,
        d: Vec<String>,
        h: Vec<String>,
        hist_len: usize,
    ) -> Self {
        Todo {
            task: t,
            inpro: i,
            done: d,
            history: h,
            history_len: hist_len,
            task_state: ListState::default(),
            inpro_state: ListState::default(),
            done_state: ListState::default(),
            hist_scroll: 0,
        }
    }

    pub fn persist(&self) -> io::Result<()> {
        let tmp = shellexpand::tilde("~/.ratop/todo.json.tmp");
        let todo_path = shellexpand::tilde("~/.ratop/todo.json");
        let json = serde_json::to_string_pretty(self)?;
        fs::write(tmp.as_ref(), json)?;
        fs::rename(tmp.as_ref(), todo_path.as_ref())
    }

    pub fn add_task(&mut self, new_task: String) {
        self.task.push(new_task);
    }

    pub fn to_inpro(&mut self, t: String) {
        self.task
            .iter()
            .position(|x| x == &t)
            .map(|i| self.task.remove(i));

        self.inpro.push(t);
    }

    pub fn to_done(&mut self, t: String) {
        self.inpro
            .iter()
            .position(|x| x == &t)
            .map(|i| self.inpro.remove(i));

        self.done.push(t);
    }
    pub fn reopen(&mut self, t: String) {
        self.done
            .iter()
            .position(|x| x == &t)
            .map(|i| self.done.remove(i));

        self.task.push(t);
    }

    pub fn save(&mut self) {
        self.history.append(&mut self.done);
        // configurable length via config
        let excess = self.history.len().saturating_sub(self.history_len);
        self.history.drain(0..excess);
    }

    pub fn render_todo(&mut self, frame: &mut Frame, area: Rect, focus: &Focus) {
        let border_color = match focus {
            Focus::Todo => Color::White,
            _ => Color::DarkGray,
        };

        let task_list = List::new(self.task.iter().map(|t| ListItem::new(t.as_str())))
            .highlight_symbol("> ")
            .highlight_style(Style::new().reversed())
            .block(
                Block::default()
                    .title(" Todo ")
                    .borders(Borders::ALL)
                    .border_style(Style::default().fg(border_color)),
            );

        frame.render_stateful_widget(task_list, area, &mut self.task_state);
    }

    pub fn render_inpro(&mut self, frame: &mut Frame, area: Rect, focus: &Focus) {
        let border_color = match focus {
            Focus::Inpro => Color::White,
            _ => Color::DarkGray,
        };

        let inpro_list = List::new(self.inpro.iter().map(|i| ListItem::new(i.as_str())))
            .highlight_symbol("> ")
            .highlight_style(Style::new().reversed())
            .block(
                Block::default()
                    .title(" In progress ")
                    .borders(Borders::ALL)
                    .border_style(Style::default().fg(border_color)),
            );

        frame.render_stateful_widget(inpro_list, area, &mut self.inpro_state);
    }

    pub fn render_done(&mut self, frame: &mut Frame, area: Rect, focus: &Focus) {
        let border_color = match focus {
            Focus::Done => Color::White,
            _ => Color::DarkGray,
        };

        let done_list = List::new(self.done.iter().map(|d| ListItem::new(d.as_str())))
            .highlight_symbol("> ")
            .highlight_style(Style::new().reversed())
            .block(
                Block::default()
                    .title(" Done ")
                    .borders(Borders::ALL)
                    .border_style(Style::default().fg(border_color)),
            );

        frame.render_stateful_widget(done_list, area, &mut self.done_state);
    }

    pub fn render_history(&mut self, frame: &mut Frame, area: Rect) {
        let height = area.height.saturating_sub(2) as usize;
        let hist_items: Vec<Line> = self
            .history
            .iter()
            .map(|h| Line::from(h.as_str()))
            .collect();

        self.hist_scroll = (self.hist_scroll).min(hist_items.len().saturating_sub(height) as u16);

        let history_list = Paragraph::new(hist_items).scroll((self.hist_scroll, 0));

        frame.render_widget(history_list, area);
    }

    pub fn state_for(&mut self, focus: &Focus) -> &mut ListState {
        match focus {
            Focus::Todo => &mut self.task_state,
            Focus::Inpro => &mut self.inpro_state,
            Focus::Done => &mut self.done_state,
        }
    }

    pub fn len_for(&self, focus: &Focus) -> usize {
        match focus {
            Focus::Todo => self.task.len(),
            Focus::Inpro => self.inpro.len(),
            Focus::Done => self.done.len(),
        }
    }

    pub fn handle_key(&mut self, focus: &mut Focus, key: KeyEvent) {
        match (key.code, *focus) {
            (KeyCode::Down, _) => {
                let len = self.len_for(focus);
                nudge(self.state_for(focus), len, 1)
            }
            (KeyCode::Up, _) => {
                let len = self.len_for(focus);
                nudge(self.state_for(focus), len, -1)
            }
            (KeyCode::Char('s'), _) => {
                self.save();
                let _ = self.persist();
            }
            (KeyCode::Char('i'), Focus::Todo) => {
                if let Some(i) = self.task_state.selected().filter(|&i| i < self.task.len()) {
                    self.to_inpro(self.task[i].clone());
                    // keep selection on the new last item
                    let len = self.task.len();
                    self.task_state.select(len.checked_sub(1));
                    // save per task
                    let _ = self.persist();
                }
            }
            (KeyCode::Char('c'), Focus::Todo) => {
                if let Some(i) = self.task_state.selected().filter(|&i| i < self.task.len()) {
                    self.task.remove(i);
                    // keep selection on the new last item
                    let len = self.task.len();
                    self.task_state.select(len.checked_sub(1));
                    // save per task
                    let _ = self.persist();
                }
            }
            (KeyCode::Char('d'), Focus::Inpro) => {
                if let Some(d) = self
                    .inpro_state
                    .selected()
                    .filter(|&d| d < self.inpro.len())
                {
                    self.to_done(self.inpro[d].clone());
                    // keep selection on the new last item
                    let len = self.inpro.len();
                    self.inpro_state.select(len.checked_sub(1));
                    // save per task
                    let _ = self.persist();
                }
            }
            (KeyCode::Char('r'), Focus::Done) => {
                if let Some(d) = self.done_state.selected().filter(|&d| d < self.done.len()) {
                    self.reopen(self.done[d].clone());
                    let len = self.done.len();
                    self.done_state.select(len.checked_sub(1));
                    // save per task
                    let _ = self.persist();
                }
            }
            _ => {}
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
pub enum Focus {
    Todo,
    Inpro,
    Done,
}

pub fn nudge(state: &mut ListState, len: usize, delta: i32) {
    if len == 0 {
        return;
    }
    let next = state.selected().map_or(0, |s| {
        (s as i32 + delta).clamp(0, (len - 1) as i32) as usize
    });
    state.select(Some(next));
}

pub fn render_tabs(frame: &mut Frame, area: Rect, selected_tab: usize) {
    let tabs = Tabs::new(vec!["todo", "history", "chat"])
        .style(Color::White)
        .highlight_style(Style::default().magenta().on_black().bold())
        .select(selected_tab)
        .divider(symbols::DOT)
        .padding(" ", " ");
    frame.render_widget(tabs, area);
}

pub fn render_tab_content(
    frame: &mut Frame,
    area: Rect,
    selected_tab: &MainTabs,
    todo: &mut Todo,
    tagresp: &mut TagResp,
    msg: &mut Message,
    focus: &Focus,
) {
    let main_block = Block::default()
        .borders(Borders::ALL)
        .border_style(Style::default().fg(Color::DarkGray));
    frame.render_widget(&main_block, area);

    match selected_tab {
        MainTabs::Todo => {
            // layout for todo in main block
            let [todo_a, inpro_a, done_a] = main_block.inner(area).layout(
                &Layout::horizontal([
                    Constraint::Fill(1),
                    Constraint::Fill(1),
                    Constraint::Fill(1),
                ])
                .spacing(1),
            );

            todo.render_todo(frame, todo_a, &focus);
            todo.render_inpro(frame, inpro_a, &focus);
            todo.render_done(frame, done_a, &focus);
        }
        MainTabs::History => {
            let [hist] = main_block
                .inner(area)
                .layout(&Layout::horizontal([Constraint::Fill(1)]).spacing(1));

            todo.render_history(frame, hist);
        }
        MainTabs::Chat => {
            let [models, response] = main_block.inner(area).layout(
                &Layout::horizontal([Constraint::Percentage(25), Constraint::Fill(75)]).spacing(1),
            );

            tagresp.render_models(frame, models);
            msg.render_message(frame, response);
        }
    };

    frame.render_widget(main_block, area);
}

#[derive(Debug, PartialEq, Eq)]
pub enum MainTabs {
    Todo,
    History,
    Chat,
}

impl MainTabs {
    pub fn to_num(&self) -> usize {
        match self {
            MainTabs::Todo => 0,
            MainTabs::History => 1,
            MainTabs::Chat => 2,
        }
    }
}
