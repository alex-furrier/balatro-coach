use std::io;

use crossterm::{
    cursor::{Hide, Show},
    event::{self, Event, KeyCode, KeyEventKind},
    execute,
    terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen},
};
use ratatui::{
    backend::CrosstermBackend,
    widgets::{Block, Paragraph},
    Frame, Terminal,
};

use balatro_coach::{Action, Counter};

// Construct the guard immediately after raw mode succeeds so later setup errors
// also restore the terminal. Drop covers normal returns and unwinding.
struct TerminalGuard;

impl TerminalGuard {
    fn enter() -> io::Result<Self> {
        enable_raw_mode()?;
        let guard = Self;
        execute!(io::stdout(), EnterAlternateScreen, Hide)?;
        Ok(guard)
    }
}

impl Drop for TerminalGuard {
    fn drop(&mut self) {
        let _ = disable_raw_mode();
        let _ = execute!(io::stdout(), Show, LeaveAlternateScreen);
    }
}

fn draw(frame: &mut Frame, counter: &Counter) {
    let content = format!(
        "Count: {}\n\n+ increment   - decrement   r reset   q quit",
        counter.value
    );
    frame.render_widget(
        Paragraph::new(content).block(Block::bordered().title("Counter")),
        frame.area(),
    );
}

pub fn run(fail_after_draw: bool) -> io::Result<()> {
    let _guard = TerminalGuard::enter()?;
    let mut terminal = Terminal::new(CrosstermBackend::new(io::stdout()))?;
    terminal.clear()?;
    let mut counter = Counter::default();
    while !counter.quit {
        terminal.draw(|frame| draw(frame, &counter))?;
        if fail_after_draw {
            return Err(io::Error::other("injected error after draw"));
        }
        if let Event::Key(key) = event::read()? {
            if key.kind != KeyEventKind::Press {
                continue;
            }
            let action = match key.code {
                KeyCode::Char('+') => Some(Action::Increment),
                KeyCode::Char('-') => Some(Action::Decrement),
                KeyCode::Char('r') => Some(Action::Reset),
                KeyCode::Char('q') => Some(Action::Quit),
                _ => None,
            };
            if let Some(action) = action {
                counter.update(action);
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::backend::TestBackend;

    #[test]
    fn updated_count_is_visible_in_rendered_frame() -> io::Result<()> {
        let mut counter = Counter::default();
        counter.update(Action::Increment);
        let mut terminal = Terminal::new(TestBackend::new(80, 10))?;
        terminal.draw(|frame| draw(frame, &counter))?;
        let text: String = terminal
            .backend()
            .buffer()
            .content
            .iter()
            .map(|cell| cell.symbol())
            .collect();
        assert!(text.contains("Count: 1"));
        assert!(text.contains("q quit"));
        Ok(())
    }
}
