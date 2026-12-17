mod chart;
mod follower;
mod resolver;
mod screen;
mod traffic;

use std::env;
use std::fs::File;
use std::io;
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::mpsc::{self, Receiver};
use std::time::{Duration, Instant};

use crossterm::event::{self, Event, KeyCode, KeyEvent, KeyModifiers};

use chart::Panel;
use follower::Message;
use resolver::Resolver;
use screen::Screen;
use traffic::Traffic;

const REFRESH_INTERVAL: Duration = Duration::from_millis(250);
const DEFAULT_MAX_RATE: f64 = 100.0;
const USAGE: &str = "usage: traffic-viewer [--max <req/s>] <file.log>...";

fn main() -> ExitCode {
    let mut max_rate = DEFAULT_MAX_RATE;
    let mut paths = Vec::new();
    let mut args = env::args_os().skip(1);
    while let Some(arg) = args.next() {
        if arg == "--max" {
            let value = args.next().and_then(|value| value.to_str()?.parse::<f64>().ok());
            match value.filter(|value| value.is_finite() && *value > 0.0) {
                Some(value) => max_rate = value,
                None => {
                    eprintln!("--max needs a number of requests per second above 0\n{}", USAGE);
                    return ExitCode::from(2);
                }
            }
        } else {
            paths.push(PathBuf::from(arg));
        }
    }
    if paths.is_empty() {
        eprintln!("{}", USAGE);
        return ExitCode::from(2);
    }

    let (tx, rx) = mpsc::channel();
    for path in paths {
        match File::open(&path) {
            Ok(file) => follower::spawn(path, file, tx.clone()),
            Err(e) => {
                eprintln!("{}: {}", path.display(), e);
                return ExitCode::FAILURE;
            }
        }
    }
    drop(tx);

    match run(&rx, max_rate) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{}", e);
            ExitCode::FAILURE
        }
    }
}

fn run(rx: &Receiver<Message>, max_rate: f64) -> io::Result<()> {
    let _screen = Screen::enter()?;
    let mut out = io::stdout();
    let start = Instant::now();
    let mut by_site = Traffic::new();
    let mut by_ip = Traffic::new();
    let mut resolver = Resolver::new();
    let mut panel = Panel::Sites;
    let mut error: Option<String> = None;
    loop {
        let elapsed = start.elapsed();
        by_site.advance_to(elapsed.as_secs());
        by_ip.advance_to(elapsed.as_secs());
        for message in rx.try_iter() {
            match message {
                Message::Hit { site, ip } => {
                    if let Some(ip) = ip {
                        resolver.request(&ip);
                        by_ip.hit(ip, Some(&site));
                    }
                    by_site.hit(site, None);
                }
                Message::Error(e) => error = Some(e),
            }
        }
        resolver.collect();
        resolver.retain(|ip| by_ip.contains(ip));

        let fraction = elapsed.subsec_millis() as f64 / 1000.0;
        let rows = match panel {
            Panel::Sites => by_site.snapshot(fraction),
            Panel::Ips => {
                let mut rows = by_ip.snapshot(fraction);
                for row in &mut rows {
                    row.label = resolver.hostname(row.name);
                }
                rows
            }
        };
        chart::draw(&mut out, panel, &rows, max_rate, error.as_deref())?;

        if event::poll(REFRESH_INTERVAL)? {
            if let Event::Key(key) = event::read()? {
                if is_quit(key) {
                    return Ok(());
                }
                if matches!(key.code, KeyCode::Tab | KeyCode::BackTab) {
                    panel = panel.next();
                }
            }
        }
    }
}

fn is_quit(key: KeyEvent) -> bool {
    match key.code {
        KeyCode::Char('q') | KeyCode::Esc => true,
        KeyCode::Char('c') => key.modifiers.contains(KeyModifiers::CONTROL),
        _ => false,
    }
}
