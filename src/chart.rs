use std::io::{self, Write};

use crossterm::cursor::MoveTo;
use crossterm::queue;
use crossterm::style::{Attribute, Color, Print, ResetColor, SetAttribute, SetForegroundColor};
use crossterm::terminal::{self, Clear, ClearType};

use crate::traffic::Row;

const BAR_EIGHTHS: [char; 8] = [' ', '▏', '▎', '▍', '▌', '▋', '▊', '▉'];
const RATE_WIDTH: usize = 9;
/// Fits `alerts.waytrends.waynext.com.error`, so the column does not shift as rows appear.
const MIN_NAME_WIDTH: usize = 34;
const DETAIL_INDENT: &str = "  ";

#[derive(Clone, Copy, PartialEq)]
pub enum Panel {
    Sites,
    Ips,
}

impl Panel {
    const ALL: [Panel; 2] = [Panel::Sites, Panel::Ips];

    pub fn next(self) -> Panel {
        match self {
            Panel::Sites => Panel::Ips,
            Panel::Ips => Panel::Sites,
        }
    }

    fn title(self) -> &'static str {
        match self {
            Panel::Sites => "Sites",
            Panel::Ips => "IPs",
        }
    }
}

/// Bars are full at `max_rate` requests per second; higher rates are capped.
pub fn draw(out: &mut impl Write, panel: Panel, rows: &[Row], max_rate: f64, error: Option<&str>) -> io::Result<()> {
    let (width, height) = terminal::size()?;
    let width = width as usize;
    let height = height as usize;

    let name_width = rows
        .iter()
        .map(|row| row.name.chars().count())
        .fold(MIN_NAME_WIDTH, usize::max)
        .min(width * 2 / 5);
    let bar_width = width.saturating_sub(name_width + RATE_WIDTH + 3);
    let total_rate: f64 = rows.iter().map(|row| row.rate).sum();

    queue!(out, MoveTo(0, 0))?;
    let mut tabs_width = 0;
    for tab in Panel::ALL {
        let label = format!(" {} ", tab.title());
        tabs_width += label.len() + 1;
        let style = if tab == panel { Attribute::Reverse } else { Attribute::Dim };
        queue!(out, SetAttribute(style), Print(label), SetAttribute(Attribute::Reset), Print(" "))?;
    }
    let header = format!(
        " {} {}  {:.1} req/s  (average of the last 5s, full bar = {} req/s, Tab to switch, q to quit)",
        rows.len(),
        panel.title(),
        total_rate,
        max_rate
    );
    queue!(
        out,
        SetAttribute(Attribute::Bold),
        Print(fit(&header, width.saturating_sub(tabs_width))),
        SetAttribute(Attribute::Reset),
        Clear(ClearType::UntilNewLine),
        MoveTo(0, 1),
        Clear(ClearType::UntilNewLine)
    )?;

    let last_line = height.saturating_sub(if error.is_some() { 2 } else { 1 });
    let mut y = 2;
    for (i, row) in rows.iter().enumerate() {
        let lines = if row.details.is_empty() { 1 } else { 2 };
        if y + lines - 1 > last_line {
            break;
        }
        let color = if i == 0 && row.rate > 0.0 { Color::Red } else { Color::Cyan };
        queue!(
            out,
            MoveTo(0, y as u16),
            Print(fit(row.name, name_width))
        )?;
        let mut used = row.name.chars().count().min(name_width);
        if let Some(label) = row.label {
            let room = name_width.saturating_sub(used + 1);
            if room > 0 {
                let label = fit_ellipsis(label, room);
                used += 1 + label.chars().count();
                queue!(out, SetForegroundColor(Color::Grey), Print(format!(" {}", label)), ResetColor)?;
            }
        }
        queue!(
            out,
            Print(format!("{:pad$} {:>7.1}/s ", "", row.rate, pad = name_width - used)),
            SetForegroundColor(color),
            Print(bar(row.rate, max_rate, bar_width)),
            ResetColor,
            Clear(ClearType::UntilNewLine)
        )?;
        if !row.details.is_empty() {
            let details = format!("{}{}", DETAIL_INDENT, row.details.join(", "));
            queue!(
                out,
                MoveTo(0, (y + 1) as u16),
                SetForegroundColor(Color::DarkGrey),
                Print(fit(&details, width)),
                ResetColor,
                Clear(ClearType::UntilNewLine)
            )?;
        }
        y += lines;
    }
    queue!(out, MoveTo(0, y as u16), Clear(ClearType::FromCursorDown))?;

    if let Some(error) = error {
        queue!(
            out,
            MoveTo(0, height.saturating_sub(1) as u16),
            SetForegroundColor(Color::Red),
            Print(fit(error, width)),
            ResetColor
        )?;
    }
    out.flush()
}

fn bar(value: f64, max: f64, width: usize) -> String {
    if max <= 0.0 {
        return String::new();
    }
    let eighths = (value.min(max) / max * (width * 8) as f64).round() as usize;
    let mut bar = "█".repeat(eighths / 8);
    if eighths % 8 > 0 {
        bar.push(BAR_EIGHTHS[eighths % 8]);
    }
    bar
}

fn fit(text: &str, width: usize) -> String {
    text.chars().take(width).collect()
}

fn fit_ellipsis(text: &str, width: usize) -> String {
    if text.chars().count() <= width {
        return text.to_string();
    }
    let mut cut = fit(text, width.saturating_sub(1));
    cut.push('…');
    cut
}
