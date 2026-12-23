
use std::{
    fs,
    io,
    time::{Duration, Instant},
};

use crossterm::event::{self, Event, KeyCode};
use ratatui::{
    layout::{Constraint, Direction, Layout},
    style::{Color, Modifier, Style},
    widgets::{
        Block, Borders, Cell, Gauge, Paragraph, Row,
        Table, TableState,
    },
    Frame,
};

struct Process {
    pid: u32,
    name: String,
    memory: u64,
}

struct App {
    cpu: f64,
    memory: f64,
    used_ram: f64,
    total_ram: f64,
    uptime: String,
    load: String,
    processes: Vec<Process>,
    selected: usize,
    previous_cpu: (u64, u64),
    last_update: Instant,
    table_state: TableState,
}

impl App {
    fn new() -> Self {
        let mut table_state = TableState::default();
        table_state.select(Some(0));

        Self {
            cpu: 0.0,
            memory: 0.0,
            used_ram: 0.0,
            total_ram: 0.0,
            uptime: String::new(),
            load: String::new(),
            processes: Vec::new(),
            selected: 0,
            previous_cpu: read_cpu(),
            last_update: Instant::now(),
            table_state,
        }
    }

    fn refresh(&mut self) {
        let current = read_cpu();

        let total = current.0.saturating_sub(self.previous_cpu.0);
        let idle = current.1.saturating_sub(self.previous_cpu.1);

        if total > 0 {
            self.cpu =
                100.0 * total.saturating_sub(idle) as f64
                / total as f64;
        }

        self.previous_cpu = current;

        let (total, available) = read_memory();

        self.total_ram = total as f64 / 1_048_576.0;
        self.used_ram =
            total.saturating_sub(available) as f64 / 1_048_576.0;

        self.memory = if total > 0 {
            100.0 * total.saturating_sub(available) as f64
                / total as f64
        } else {
            0.0
        };

        self.uptime = read_uptime();
        self.load = read_load();
        self.processes = read_processes();

        if self.processes.is_empty() {
            self.selected = 0;
            self.table_state.select(None);
        } else {
            self.selected = self.selected.min(self.processes.len() - 1);
            self.table_state.select(Some(self.selected));
        }

        self.last_update = Instant::now();
    }

    fn move_selection(&mut self, down: bool) {
        if self.processes.is_empty() {
            return;
        }

        if down {
            self.selected =
                (self.selected + 1).min(self.processes.len() - 1);
        } else {
            self.selected = self.selected.saturating_sub(1);
        }

        self.table_state.select(Some(self.selected));
    }
}

fn read_cpu() -> (u64, u64) {
    let data = fs::read_to_string("/proc/stat").unwrap_or_default();

    let line = data.lines().next().unwrap_or("");

    let values: Vec<u64> = line
        .split_whitespace()
        .skip(1)
        .filter_map(|v| v.parse().ok())
        .collect();

    let total: u64 = values.iter().sum();
    let idle = values.get(3).unwrap_or(&0)
        + values.get(4).unwrap_or(&0);

    (total, idle)
}

fn read_memory() -> (u64, u64) {
    let data = fs::read_to_string("/proc/meminfo").unwrap_or_default();

    let mut total = 0;
    let mut available = 0;

    for line in data.lines() {
        let parts: Vec<&str> = line.split_whitespace().collect();

        if parts.len() < 2 {
            continue;
        }

        match parts[0] {
            "MemTotal:" => total = parts[1].parse().unwrap_or(0),
            "MemAvailable:" => available = parts[1].parse().unwrap_or(0),
            _ => {}
        }
    }

    (total, available)
}

fn read_uptime() -> String {
    let data = fs::read_to_string("/proc/uptime").unwrap_or_default();

    let seconds: u64 = data
        .split_whitespace()
        .next()
        .unwrap_or("0")
        .parse::<f64>()
        .unwrap_or(0.0) as u64;

    format!(
        "{}d {}h {}m",
        seconds / 86400,
        (seconds % 86400) / 3600,
        (seconds % 3600) / 60
    )
}

fn read_load() -> String {
    fs::read_to_string("/proc/loadavg")
        .unwrap_or_default()
        .split_whitespace()
        .take(3)
        .collect::<Vec<&str>>()
        .join(" / ")
}

fn read_processes() -> Vec<Process> {
    let mut processes = Vec::new();

    let entries = match fs::read_dir("/proc") {
        Ok(entries) => entries,
        Err(_) => return processes,
    };

    for entry in entries.flatten() {
        let pid = match entry.file_name().to_string_lossy().parse::<u32>() {
            Ok(pid) => pid,
            Err(_) => continue,
        };

        let status = match fs::read_to_string(
            entry.path().join("status")
        ) {
            Ok(status) => status,
            Err(_) => continue,
        };

        let mut name = String::from("Unknown");
        let mut memory = 0;

        for line in status.lines() {
            if let Some(value) = line.strip_prefix("Name:") {
                name = value.trim().to_string();
            }

            if let Some(value) = line.strip_prefix("VmRSS:") {
                memory = value
                    .split_whitespace()
                    .next()
                    .unwrap_or("0")
                    .parse()
                    .unwrap_or(0);
            }
        }

        processes.push(Process { pid, name, memory });
    }

    processes.sort_by(|a, b| b.memory.cmp(&a.memory));
    processes
}

fn ui(frame: &mut Frame, app: &mut App) {
    let layout = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(3),
            Constraint::Length(5),
            Constraint::Length(5),
            Constraint::Min(8),
            Constraint::Length(3),
        ])
        .split(frame.area());

    let title = Paragraph::new(
        " R U S T M O N  |  ADVANCED LINUX MONITOR"
    )
    .style(
        Style::default()
            .fg(Color::Cyan)
            .add_modifier(Modifier::BOLD),
    )
    .block(Block::default().borders(Borders::ALL));

    frame.render_widget(title, layout[0]);

    let cpu = Gauge::default()
        .block(Block::default().title(" CPU ").borders(Borders::ALL))
        .gauge_style(Style::default().fg(Color::Cyan))
        .percent(app.cpu.clamp(0.0, 100.0) as u16)
        .label(format!("{:.1}%", app.cpu));

    frame.render_widget(cpu, layout[1]);

    let ram = Gauge::default()
        .block(Block::default().title(" MEMORY ").borders(Borders::ALL))
        .gauge_style(Style::default().fg(Color::Green))
        .percent(app.memory.clamp(0.0, 100.0) as u16)
        .label(format!(
            "{:.1}%  {:.2}/{:.2} GB",
            app.memory, app.used_ram, app.total_ram
        ));

    frame.render_widget(ram, layout[2]);

    let middle = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Percentage(30),
            Constraint::Percentage(70),
        ])
        .split(layout[3]);

    let info = Paragraph::new(format!(
        "\n Uptime:\n {}\n\n Processes:\n {}\n\n Load average:\n {}\n\n CPU: {:.1}%\n RAM: {:.1}%",
        app.uptime,
        app.processes.len(),
        app.load,
        app.cpu,
        app.memory
    ))
    .block(
        Block::default()
            .title(" SYSTEM ")
            .borders(Borders::ALL)
    );

    frame.render_widget(info, middle[0]);

    let header = Row::new(vec![
        Cell::from("PID"),
        Cell::from("PROCESS"),
        Cell::from("RAM (MB)"),
    ])
    .style(
        Style::default()
            .fg(Color::Cyan)
            .add_modifier(Modifier::BOLD)
    );

    let rows = app.processes.iter().map(|process| {
        Row::new(vec![
            Cell::from(process.pid.to_string()),
            Cell::from(process.name.clone()),
            Cell::from(format!("{:.1}", process.memory as f64 / 1024.0)),
        ])
    });

    let table = Table::new(
        rows,
        [
            Constraint::Length(10),
            Constraint::Min(15),
            Constraint::Length(14),
        ],
    )
    .header(header)
    .row_highlight_style(
        Style::default()
            .bg(Color::DarkGray)
            .fg(Color::White)
            .add_modifier(Modifier::BOLD)
    )
    .block(
        Block::default()
            .title(" PROCESSES — SORTED BY RAM ")
            .borders(Borders::ALL)
    );

    frame.render_stateful_widget(
        table,
        middle[1],
        &mut app.table_state,
    );

    let footer = Paragraph::new(
        " [UP/DOWN] Select process   [Q] Quit   |   RUSTMON v4"
    )
    .style(Style::default().fg(Color::Yellow))
    .block(Block::default().borders(Borders::ALL));

    frame.render_widget(footer, layout[4]);
}

fn main() -> io::Result<()> {
    ratatui::run(|mut terminal| {
        let mut app = App::new();

        loop {
            if app.last_update.elapsed() >= Duration::from_secs(1) {
                app.refresh();
            }

            terminal.draw(|frame| ui(frame, &mut app))?;

            if event::poll(Duration::from_millis(100))? {
                if let Event::Key(key) = event::read()? {
                    match key.code {
                        KeyCode::Char('q') | KeyCode::Esc => break Ok(()),
                        KeyCode::Down => app.move_selection(true),
                        KeyCode::Up => app.move_selection(false),
                        _ => {}
                    }
                }
            }
        }
    })
}
