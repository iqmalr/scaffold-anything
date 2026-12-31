mod app;
pub mod preview;
pub mod state;
mod tree;
mod view;

use std::{io, path::PathBuf};

use ratatui::crossterm::{
    event::{self, DisableMouseCapture, EnableMouseCapture, Event, KeyEventKind},
    execute,
};

use crate::{failure::Failure, fields::Fields, wizard};
use app::{Action, App};
use state::State;

struct Restore;

impl Drop for Restore {
    fn drop(&mut self) {
        execute!(io::stdout(), DisableMouseCapture).ok();
        ratatui::restore();
    }
}

pub fn run(fields: Box<Fields>, dir: PathBuf) -> Result<String, Failure> {
    if !wizard::available() {
        return Err(Failure::Io(
            "the TUI needs a terminal; use sany create".into(),
        ));
    }
    let raw = fields.into_raw()?;
    let mut app = App::new(State::new(&raw), dir);
    let action = {
        let previous = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            execute!(io::stdout(), DisableMouseCapture).ok();
            previous(info);
        }));
        let mut terminal = ratatui::init();
        execute!(io::stdout(), EnableMouseCapture).ok();
        let _restore = Restore;
        event_loop(&mut terminal, &mut app).map_err(|e| Failure::Io(e.to_string()))?
    };
    let command = app
        .state
        .preview
        .ready
        .as_ref()
        .map(|r| format!("\nSame run without the TUI:\n  {}", r.command))
        .unwrap_or_default();
    Ok(match (action, app.outcome) {
        (Action::Done, Some(done)) => format!("{done}{command}"),
        _ => format!("nothing written{command}"),
    })
}

fn event_loop(terminal: &mut ratatui::DefaultTerminal, app: &mut App) -> io::Result<Action> {
    loop {
        terminal.draw(|frame| view::draw(frame, app))?;
        match event::read()? {
            Event::Key(key) if key.kind == KeyEventKind::Press => match app.key(key) {
                Action::Continue => {}
                other => return Ok(other),
            },
            Event::Mouse(mouse) => app.mouse(mouse),
            _ => {}
        }
    }
}
