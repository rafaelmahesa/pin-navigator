//! Drawing only. State changes belong in `app`.

use std::path::Path;

use ratatui::{
    Frame,
    layout::{Constraint, Layout, Position, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Clear, List, ListItem, ListState, Paragraph, Wrap},
};

use crate::app::{App, Column, Mode};

const COLUMN_WIDTH: u16 = 28;
const MIN_TERMINAL_WIDTH: u16 = 40;
const MIN_TERMINAL_HEIGHT: u16 = 6;

pub fn draw(frame: &mut Frame, app: &App) {
    let area = frame.area();

    if area.width < MIN_TERMINAL_WIDTH || area.height < MIN_TERMINAL_HEIGHT {
        frame.render_widget(Paragraph::new("Terminal too small"), area);
        return;
    }

    let [main_area, footer_area] =
        Layout::vertical([Constraint::Min(0), Constraint::Length(1)]).areas(area);

    let pin_width = pin_column_width(app, main_area.width);
    let pin_area = Rect::new(main_area.x, main_area.y, pin_width, main_area.height);

    draw_pin_column(frame, app, pin_area, app.trail.is_empty());
    draw_other_columns(frame, app, main_area, pin_width);
    draw_footer(frame, app, footer_area);
    draw_popup(frame, app, area);
}

fn pin_column_width(app: &App, available: u16) -> u16 {
    let longest = app
        .pins
        .iter()
        .map(|pin| pin.name.chars().count())
        .max()
        .unwrap_or(0);

    ((longest.saturating_add(4)).clamp(16, 32) as u16).min(available)
}

fn draw_pin_column(frame: &mut Frame, app: &App, area: Rect, active: bool) {
    let block = Block::bordered().title("Pinned");

    if app.pins.is_empty() {
        let paragraph = Paragraph::new("No pins yet. Press P to add one.")
            .block(block)
            .wrap(Wrap { trim: true });
        frame.render_widget(paragraph, area);
        return;
    }

    let inner_width = area.width.saturating_sub(2) as usize;
    let arrow = active && preview_has_entries(app);
    let selected = app.pin_index.min(app.pins.len() - 1);

    let items: Vec<ListItem> = app
        .pins
        .iter()
        .enumerate()
        .map(|(index, pin)| {
            let missing = !pin.path.is_dir();
            let mut text = pin.name.clone();
            if missing {
                text.push_str(" (missing)");
            }

            let show_arrow = arrow && index == selected;
            let max = if show_arrow {
                inner_width.saturating_sub(2)
            } else {
                inner_width
            };
            let mut text = truncate(&text, max);
            if show_arrow {
                text.push_str(" →");
            }

            let style = if missing {
                Style::new().fg(Color::DarkGray)
            } else {
                Style::new()
            };
            ListItem::new(text).style(style)
        })
        .collect();

    let highlight = if active {
        Style::new().add_modifier(Modifier::REVERSED)
    } else {
        Style::new().add_modifier(Modifier::BOLD)
    };

    let list = List::new(items).block(block).highlight_style(highlight);
    let mut state = ListState::default().with_selected(Some(selected));
    frame.render_stateful_widget(list, area, &mut state);
}

fn draw_other_columns(frame: &mut Frame, app: &App, area: Rect, pin_width: u16) {
    let mut columns: Vec<(&Column, bool)> =
        app.trail.iter().map(|column| (column, false)).collect();
    columns.extend(app.preview.iter().map(|column| (column, true)));

    let fit = (area.width.saturating_sub(pin_width) / COLUMN_WIDTH).max(1) as usize;
    let start = columns.len().saturating_sub(fit);
    let arrow = preview_has_entries(app);
    let active_trail = app.trail.len().checked_sub(1);

    let mut x = area.x.saturating_add(pin_width);
    for (index, (column, is_preview)) in columns.iter().enumerate().skip(start) {
        let width = COLUMN_WIDTH.min(area.right().saturating_sub(x));
        if width < 4 {
            break;
        }

        let rect = Rect::new(x, area.y, width, area.height);
        let active = !is_preview && active_trail == Some(index);
        draw_column(frame, column, rect, active, *is_preview, arrow && active);
        x = x.saturating_add(width);
    }
}

fn draw_column(
    frame: &mut Frame,
    column: &Column,
    area: Rect,
    active: bool,
    is_preview: bool,
    arrow: bool,
) {
    let block = Block::bordered().title(column_title(&column.dir));

    let (block, base_style, highlight) = if is_preview {
        (
            block.border_style(Style::new().fg(Color::DarkGray)),
            Style::new().fg(Color::DarkGray),
            Style::new(),
        )
    } else if active {
        (
            block,
            Style::new(),
            Style::new().add_modifier(Modifier::REVERSED),
        )
    } else {
        (
            block,
            Style::new(),
            Style::new().add_modifier(Modifier::BOLD),
        )
    };

    if let Some(error) = &column.error {
        let paragraph = Paragraph::new(error.as_str())
            .style(Style::new().fg(Color::Red))
            .block(block);
        frame.render_widget(paragraph, area);
        return;
    }

    let inner_width = area.width.saturating_sub(2) as usize;
    let selected = (!is_preview && !column.entries.is_empty()).then_some(column.selected);

    let items: Vec<ListItem> = column
        .entries
        .iter()
        .enumerate()
        .map(|(index, entry)| {
            let text = if arrow && Some(index) == selected {
                let mut text = truncate(&entry.name, inner_width.saturating_sub(2));
                text.push_str(" →");
                text
            } else {
                truncate(&entry.name, inner_width)
            };
            ListItem::new(text)
        })
        .collect();

    let list = List::new(items)
        .block(block)
        .style(base_style)
        .highlight_style(highlight);
    let mut state = ListState::default().with_selected(selected);
    frame.render_stateful_widget(list, area, &mut state);
}

fn draw_footer(frame: &mut Frame, app: &App, area: Rect) {
    let line = match &app.status {
        Some(status) => Line::from(Span::styled(status.as_str(), Style::new().fg(Color::Red))),
        None => Line::from(hints(&app.mode)),
    };

    frame.render_widget(Paragraph::new(line), area);
}

fn draw_popup(frame: &mut Frame, app: &App, area: Rect) {
    match &app.mode {
        Mode::Browsing => {}
        Mode::AddPopup(buffer) => draw_add_popup(frame, buffer, area),
        Mode::ConfirmUnpin => draw_confirm_popup(frame, app, area),
    }
}

fn draw_add_popup(frame: &mut Frame, buffer: &str, area: Rect) {
    let width = 60.min(area.width.saturating_sub(4)).max(24);
    let popup = centered_rect(area, width, 3);

    frame.render_widget(Clear, popup);
    let block = Block::bordered().title("Pin a directory");
    let inner = block.inner(popup);
    frame.render_widget(block, popup);
    frame.render_widget(Paragraph::new(buffer), inner);

    let typed = u16::try_from(buffer.chars().count()).unwrap_or(u16::MAX);
    let cursor_x = inner
        .x
        .saturating_add(typed)
        .min(inner.right().saturating_sub(1));
    frame.set_cursor_position(Position::new(cursor_x, inner.y));
}

fn draw_confirm_popup(frame: &mut Frame, app: &App, area: Rect) {
    let path = app
        .pins
        .get(app.pin_index)
        .map(|pin| pin.path.display().to_string())
        .unwrap_or_default();
    let message = format!("Unpin {path}? (y/N)");

    let width = 70.min(area.width.saturating_sub(4)).max(24);
    let popup = centered_rect(area, width, 3);

    frame.render_widget(Clear, popup);
    let block = Block::bordered();
    let inner = block.inner(popup);
    frame.render_widget(block, popup);
    frame.render_widget(
        Paragraph::new(truncate(&message, inner.width as usize)),
        inner,
    );
}

fn centered_rect(area: Rect, width: u16, height: u16) -> Rect {
    let width = width.min(area.width);
    let height = height.min(area.height);

    Rect::new(
        area.x + (area.width - width) / 2,
        area.y + (area.height - height) / 2,
        width,
        height,
    )
}

fn preview_has_entries(app: &App) -> bool {
    app.preview
        .as_ref()
        .is_some_and(|column| !column.entries.is_empty())
}

fn column_title(dir: &Path) -> String {
    dir.file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| dir.display().to_string())
}

fn truncate(text: &str, max: usize) -> String {
    let count = text.chars().count();
    if count <= max {
        return text.to_string();
    }
    if max == 0 {
        return String::new();
    }
    if max == 1 {
        return "…".to_string();
    }

    let mut truncated: String = text.chars().take(max - 1).collect();
    truncated.push('…');
    truncated
}

fn hints(mode: &Mode) -> &'static str {
    match mode {
        Mode::Browsing => {
            "Up/Down move  Left/Right navigate  Enter cd  P pin  D unpin  H pins  . hidden  Esc quit"
        }
        Mode::AddPopup(_) => "Enter add  Esc cancel",
        Mode::ConfirmUnpin => "Y unpin  N / Enter / Esc cancel",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pins::Pin;
    use ratatui::Terminal;
    use ratatui::backend::TestBackend;
    use std::path::PathBuf;

    fn render(app: &App, width: u16, height: u16) -> String {
        let backend = TestBackend::new(width, height);
        let mut terminal = Terminal::new(backend).unwrap();
        terminal.draw(|frame| draw(frame, app)).unwrap();

        let buffer = terminal.backend().buffer();
        let mut screen = String::new();
        for y in 0..height {
            for x in 0..width {
                screen.push_str(buffer[(x, y)].symbol());
            }
            screen.push('\n');
        }
        screen
    }

    #[test]
    fn empty_state_message_is_shown() {
        let app = App::new(PathBuf::from("pins.json"), Vec::new());

        let screen = render(&app, 80, 24);

        assert!(screen.contains("No pins yet."));
    }

    #[test]
    fn missing_pins_are_marked() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("projects");
        std::fs::create_dir(&path).unwrap();
        let app = App::new(
            PathBuf::from("pins.json"),
            vec![Pin {
                name: "p".to_string(),
                path: path.clone(),
            }],
        );
        std::fs::remove_dir_all(&path).unwrap();

        let screen = render(&app, 80, 24);

        assert!(screen.contains("p (missing)"));
    }

    #[test]
    fn tiny_terminal_shows_a_message() {
        let app = App::new(PathBuf::from("pins.json"), Vec::new());

        let screen = render(&app, 30, 5);

        assert!(screen.contains("Terminal too small"));
    }

    #[test]
    fn popups_render_at_the_minimum_size() {
        let dir = tempfile::tempdir().unwrap();
        let mut app = App::new(
            PathBuf::from("pins.json"),
            vec![Pin {
                name: "root".to_string(),
                path: dir.path().to_path_buf(),
            }],
        );

        app.mode = Mode::AddPopup(r"C:\work".to_string());
        assert!(render(&app, 40, 6).contains("Pin a directory"));

        app.mode = Mode::ConfirmUnpin;
        assert!(render(&app, 40, 6).contains("Unpin"));
    }
}
