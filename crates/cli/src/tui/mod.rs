mod app;
pub mod preview;
pub mod state;
mod view;

use std::{io, path::PathBuf};

use ratatui::crossterm::event::{self, Event, KeyEventKind};

use crate::{failure::Failure, fields::Fields, wizard};
use app::{Action, App};
use state::State;

struct Restore;

impl Drop for Restore {
    fn drop(&mut self) {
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
        let mut terminal = ratatui::init();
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
        if let Event::Key(key) = event::read()?
            && key.kind == KeyEventKind::Press
        {
            match app.key(key) {
                Action::Continue => {}
                other => return Ok(other),
            }
        }
    }
}
