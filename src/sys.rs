use crate::to_gb;
use ratatui::layout::Rect;
use ratatui::style::{Color, Style};
use ratatui::widgets::{Block, Borders, Gauge, RenderDirection, Sparkline};
use ratatui::{Frame, symbols};
use std::collections::VecDeque;
use sysinfo::{Components, System};
use tokio::sync::watch::{self, Receiver};
use tokio::time::sleep;

pub fn render_sparkline(frame: &mut Frame, area: Rect) {
    let data = [1, 2, 3, 4, 5, 6, 7, 8, 9, 10].repeat(area.width.into());
    let sparkline = Sparkline::default()
        .data(&data)
        .max(10)
        .direction(RenderDirection::LeftToRight)
        .style(Color::Cyan);

    frame.render_widget(sparkline, area);
}

pub fn render_sin_wave(frame: &mut Frame, area: Rect) {
    let phase_shift = frame.count() as f64 * 0.2;
    let data: Vec<u64> = (0..area.width)
        .map(|v| {
            let angle = f64::from(v) * 0.5 + phase_shift;
            ((angle.sin() * 3.0 + 3.0) * 10.0).round() as u64
        })
        .collect();

    let sparkline = Sparkline::default()
        .data(&data)
        .max(100)
        .direction(RenderDirection::RightToLeft)
        .style(Style::default().magenta().on_black())
        .absent_value_style(Color::Red)
        .absent_value_symbol(symbols::shade::FULL);

    frame.render_widget(sparkline, area);
}

#[derive(Debug, Clone)]
pub struct Sample {
    pub ram: u64,
    pub cpu: f32,
    pub temp: String,
}

pub struct SysData {
    pub rx: Receiver<Sample>,
    pub total_ram: u64,
    pub used_ram: VecDeque<u64>,
    pub cpu_usage: f32,
    pub cpu_temp: String,
    pub width: usize,
}

impl SysData {
    pub fn new(width: usize) -> Self {
        let sys = System::new_all().unwrap();
        let comp = Components::new_with_refreshed_list().unwrap();
        let total_ram = sys.total_memory();
        // channel needs to live for the whole time
        let (tx, rx) = watch::channel(Sample {
            ram: 0,
            cpu: 0.0,
            temp: String::from("Component temp: n/a"),
        });

        tokio::spawn(async move {
            let mut sys = sys;
            let comp = comp;
            loop {
                sys.refresh_memory();
                sys.refresh_cpu_usage();
                let sample: Sample = Sample {
                    ram: sys.used_memory(),
                    cpu: sys.global_cpu_usage(),
                    temp: get_temp(&comp),
                };

                if tx.send(sample).is_err() {
                    break;
                }
                sleep(sysinfo::MINIMUM_CPU_UPDATE_INTERVAL).await;
            }
        });

        Self {
            rx,
            total_ram: total_ram,
            used_ram: VecDeque::from([0]),
            cpu_usage: 0.0,
            cpu_temp: String::from("Component temp: n/a"),
            width: width,
        }
    }

    pub fn fill_data(&mut self, width: usize) {
        // if terminal resize
        while self.used_ram.len() > width {
            self.used_ram.pop_front();
        }

        if self.rx.has_changed().unwrap() {
            let sample = self.rx.borrow_and_update().clone();
            if self.used_ram.len() >= width {
                self.used_ram.pop_front();
            }
            self.used_ram.push_back(sample.ram);
            self.cpu_usage = sample.cpu;
            self.cpu_temp = sample.temp;
        }
    }

    pub fn render_ram(&self, frame: &mut Frame, area: Rect) {
        let sparkline = Sparkline::default()
            .block(
                Block::default()
                    .title(format!(
                        " Total RAM: {} -- Used: {} ",
                        to_gb(self.total_ram),
                        to_gb(*self.used_ram.back().unwrap_or(&0))
                    ))
                    .borders(Borders::ALL)
                    .border_style(Style::default().fg(Color::DarkGray)),
            )
            .data(self.used_ram.iter().copied())
            .max(self.total_ram)
            .direction(RenderDirection::LeftToRight)
            .style(Style::default().green().on_black());

        frame.render_widget(sparkline, area);
    }

    pub fn render_cpu(&self, frame: &mut Frame, area: Rect) {
        let gauge = Gauge::default()
            .block(
                Block::default()
                    .title(format!(" CPU usage: {:.1} % ", self.cpu_usage))
                    .borders(Borders::ALL)
                    .border_style(Style::default().fg(Color::DarkGray)),
            )
            .gauge_style(Style::new().magenta().on_black())
            .percent(self.cpu_usage as u16);

        frame.render_widget(gauge, area);
    }
}

fn get_temp(comp: &Components) -> String {
    for c in comp {
        if let Some(temp) = c.temperature() {
            return format!(" temp: {:.1}°C ", temp);
        }
    }
    String::from(" temp: n/a ")
}
