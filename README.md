# rustmon

A lightweight terminal-based system monitor written in Rust.

## Features

- CPU usage monitoring
- RAM usage monitoring
- System uptime
- System load averages
- Running process list
- Process sorting by memory usage
- Keyboard navigation
- Clean terminal-based interface

## Built With

- [Rust](https://www.rust-lang.org/)
- [Ratatui](https://ratatui.rs/)
- [Crossterm](https://github.com/crossterm-rs/crossterm)

## Installation

Clone the repository:

```bash
git clone https://github.com/normalperson-12/rustmon.git
cd rustmon
```

Build and run:

```bash
cargo run --release
```

## Controls

| Key | Action |
|---|---|
| ↑ / ↓ | Navigate process list |
| q | Quit |
