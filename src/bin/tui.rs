//! Neurosity Crown/Notion real-time terminal UI.
//!
//! Polls the Neurosity Cloud API at 2 Hz and renders focus, calm and EEG band
//! powers in the terminal.
//!
//! Required environment variables:
//! ```text
//! NEUROSITY_DEVICE_ID   NEUROSITY_EMAIL   NEUROSITY_PASSWORD
//! ```
//!
//! Layout:
//! ```text
//! ┌─ Crown (Crown) │ online │ Battery 85% │ neurosity-device ──────────────────┐
//! ├────────────────────────────────────┬───────────────────────────────────────┤
//! │                                    │                                       │
//! │  Focus                             │  δ Delta  │██████████░░░░│  62%       │
//! │  ████████████████████████░░░  75%  │  θ Theta  │████░░░░░░░░░│  28%       │
//! │                                    │  α Alpha  │██████░░░░░░░│  38%       │
//! │  Calm                              │  β Beta   │███░░░░░░░░░░│  18%       │
//! │  ████████████████░░░░░░░░░░  58%  │  γ Gamma  │█░░░░░░░░░░░░│   8%       │
//! │                                    │                                       │
//! ├────────────────────────────────────┴───────────────────────────────────────┤
//! │  Last update: 14:22:07 UTC  │  q = quit                                   │
//! └────────────────────────────────────────────────────────────────────────────┘
//! ```

use std::io;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use neurosity::prelude::*;
use neurosity::dsp::BandPowers;

use crossterm::{
    event::{self, Event, KeyCode, KeyEventKind},
    execute,
    terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen},
};
use ratatui::{prelude::*, widgets::*};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    env_logger::init();

    let device_id = std::env::var("NEUROSITY_DEVICE_ID")
        .expect("Set NEUROSITY_DEVICE_ID");
    let email = std::env::var("NEUROSITY_EMAIL")
        .expect("Set NEUROSITY_EMAIL");
    let password = std::env::var("NEUROSITY_PASSWORD")
        .expect("Set NEUROSITY_PASSWORD");

    let mut client = NeurosityClient::new(&device_id);
    client.login(&Credentials { email, password })?;

    let info = client.get_info().unwrap_or_default();

    // ── TUI state ─────────────────────────────────────────────────────────────
    let mut focus    = FocusScore  { probability: 0.0 };
    let mut calm     = CalmScore   { probability: 0.0 };
    let mut status   = DeviceStatus::default();
    let mut bands    = BandPowers::default();
    let mut last_upd = String::from("—");

    enable_raw_mode()?;
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen)?;
    let mut terminal = Terminal::new(CrosstermBackend::new(stdout))?;

    let poll_every = Duration::from_millis(500);
    let draw_every = Duration::from_millis(100);
    let mut last_poll = Instant::now() - poll_every;
    let mut last_draw = Instant::now();

    loop {
        // ── Poll API ──────────────────────────────────────────────────────────
        if last_poll.elapsed() >= poll_every {
            if let Ok(f) = client.focus()                     { focus  = f; }
            if let Ok(c) = client.calm()                      { calm   = c; }
            if let Ok(s) = client.get_status()                { status = s; }
            if let Ok(b) = client.brainwaves_power_by_band()  {
                bands = BandPowers::from_power_by_band(&b);
            }
            last_upd  = utc_time_str();
            last_poll = Instant::now();
        }

        // ── Draw ──────────────────────────────────────────────────────────────
        if last_draw.elapsed() >= draw_every {
            terminal.draw(|f| {
                render(f, &info, focus.probability, calm.probability, &bands, &status, &last_upd);
            })?;
            last_draw = Instant::now();
        }

        // ── Events ────────────────────────────────────────────────────────────
        let timeout = draw_every.checked_sub(last_draw.elapsed()).unwrap_or_default();
        if event::poll(timeout)? {
            if let Event::Key(k) = event::read()? {
                if k.kind == KeyEventKind::Press && k.code == KeyCode::Char('q') {
                    break;
                }
            }
        }
    }

    disable_raw_mode()?;
    execute!(terminal.backend_mut(), LeaveAlternateScreen)?;
    terminal.show_cursor()?;
    Ok(())
}

fn utc_time_str() -> String {
    let s = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs();
    format!("{:02}:{:02}:{:02} UTC", (s % 86400) / 3600, (s % 3600) / 60, s % 60)
}

fn render(
    f: &mut Frame,
    info: &DeviceInfo,
    focus: f64,
    calm:  f64,
    bands: &BandPowers,
    status: &DeviceStatus,
    last_upd: &str,
) {
    let area = f.area();

    // ── Outer layout: header + main + footer ──────────────────────────────────
    let rows = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(3), Constraint::Min(6), Constraint::Length(1)])
        .split(area);

    // Header
    f.render_widget(
        Block::default()
            .borders(Borders::ALL)
            .title(format!(
                " {} ({}) │ {} │ Battery {:.0}% │ {} ",
                info.model_name, info.model, status.state, status.battery,
                info.device_nickname,
            ))
            .style(Style::default().fg(Color::Cyan)),
        rows[0],
    );

    // ── Main: left (gauges 40%) + right (band powers 60%) ────────────────────
    let cols = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(40), Constraint::Percentage(60)])
        .split(rows[1]);

    // Left: Focus + Calm gauges stacked
    let gauge_rows = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Ratio(1, 2), Constraint::Ratio(1, 2)])
        .split(cols[0]);

    f.render_widget(
        Gauge::default()
            .block(Block::default().borders(Borders::ALL).title(" Focus "))
            .gauge_style(Style::default().fg(Color::Yellow).bg(Color::DarkGray))
            .ratio(focus.clamp(0.0, 1.0))
            .label(format!("{:.1}%", focus * 100.0)),
        gauge_rows[0],
    );
    f.render_widget(
        Gauge::default()
            .block(Block::default().borders(Borders::ALL).title(" Calm "))
            .gauge_style(Style::default().fg(Color::Blue).bg(Color::DarkGray))
            .ratio(calm.clamp(0.0, 1.0))
            .label(format!("{:.1}%", calm * 100.0)),
        gauge_rows[1],
    );

    // Right: band powers as text bars
    let bar_w = (cols[1].width as usize).saturating_sub(22).max(4);
    let bp_n  = bands.normalised();
    let band_rows = [
        ("δ Delta", bp_n.delta),
        ("θ Theta", bp_n.theta),
        ("α Alpha", bp_n.alpha),
        ("β Beta ", bp_n.beta),
        ("γ Gamma", bp_n.gamma),
    ];
    let lines: Vec<Line> = band_rows.iter().map(|(label, val)| {
        let filled = (*val * bar_w as f64) as usize;
        let bar    = "█".repeat(filled) + &"░".repeat(bar_w - filled);
        Line::from(format!("  {} │{}│ {:>4.1}%", label, bar, val * 100.0))
    }).collect();

    f.render_widget(
        Paragraph::new(lines)
            .block(Block::default().borders(Borders::ALL).title(" EEG Band Powers "))
            .style(Style::default().fg(Color::Green)),
        cols[1],
    );

    // Footer
    f.render_widget(
        Paragraph::new(format!("  Last update: {last_upd}  │  q = quit"))
            .style(Style::default().fg(Color::DarkGray)),
        rows[2],
    );
}
