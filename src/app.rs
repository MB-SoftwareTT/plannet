//! The application shell: state (`App`), the event loop, and the global keys
//! (quit, save, focus, toggling the side column). Each key goes to the focused
//! pane first; the shell only handles what the pane passes back.

use std::path::PathBuf;

use ratatui::DefaultTerminal;
use ratatui::crossterm::event::{self, Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers};

use crate::notes::NotesPane;
use crate::storage;
use crate::subtasks::SubtasksPane;
use crate::task::{Task, TaskListPane};

/// Whether a focused pane handled a key. `Pass` means "not mine", and the shell
/// falls back to its global keys.
#[derive(PartialEq)]
pub enum Outcome {
    Consumed,
    Pass,
}

/// The result of feeding a key to a single-line text input.
pub enum LineEdit {
    Submit(String),
    Cancel,
    Typing,
}

/// Shared key handling for single-line inputs (task titles, new subtasks):
/// `Enter` submits the trimmed text, `Esc` cancels, other keys edit the buffer.
pub fn edit_line(buffer: &mut String, key: KeyEvent) -> LineEdit {
    match key.code {
        KeyCode::Enter => return LineEdit::Submit(buffer.trim().to_string()),
        KeyCode::Esc => return LineEdit::Cancel,
        KeyCode::Backspace => {
            buffer.pop();
        }
        KeyCode::Char(c) => buffer.push(c),
        _ => {}
    }
    LineEdit::Typing
}

/// Which pane has focus. The focused pane gets the accent border.
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Focus {
    List,
    Notes,
    Subtasks,
}

impl Focus {
    /// The pane `Tab` moves to: list → notes → subtasks → list.
    fn next(self) -> Self {
        match self {
            Focus::List => Focus::Notes,
            Focus::Notes => Focus::Subtasks,
            Focus::Subtasks => Focus::List,
        }
    }
}

/// The whole app: the tasks, each pane's state, and where to save.
pub struct App {
    pub(crate) tasks: Vec<Task>,
    pub(crate) tasks_pane: TaskListPane,
    pub(crate) notes_pane: NotesPane,
    pub(crate) subtasks_pane: SubtasksPane,
    /// Whether the notes + subtasks column is visible. Toggled with `n`.
    pub(crate) show_notes: bool,
    pub(crate) focus: Focus,
    /// Where to persist the list (`.plannet/list.toml`).
    path: PathBuf,
    /// The file's contents as we last loaded or saved them, to spot outside edits.
    on_disk: String,
    /// Set while the "changed on disk" prompt is showing.
    pub(crate) conflict: Option<Conflict>,
}

/// A save that found `list.toml` changed by someone else, awaiting a decision.
pub(crate) struct Conflict {
    /// The save was on the way out (`q`/Ctrl-C), so quit once it's resolved.
    quit: bool,
    /// `r` couldn't read the file (gone or invalid); shown in the prompt.
    pub(crate) reload_failed: bool,
}

impl App {
    /// Build the app from tasks loaded off disk and the path they came from.
    pub fn new(tasks: Vec<Task>, on_disk: String, path: PathBuf) -> Self {
        Self {
            tasks,
            tasks_pane: TaskListPane::default(),
            notes_pane: NotesPane::default(),
            subtasks_pane: SubtasksPane::default(),
            show_notes: true,
            focus: Focus::List,
            path,
            on_disk,
            conflict: None,
        }
    }

    /// The main loop. Runs until `q` or Ctrl-C, saving on the way out.
    pub fn run(&mut self, terminal: &mut DefaultTerminal) -> color_eyre::Result<()> {
        loop {
            terminal.draw(|frame| self.draw(frame))?;

            let Event::Key(key) = event::read()? else {
                continue;
            };
            // Some terminals (e.g. on Windows) also report key releases; acting on
            // those would double every toggle.
            if key.kind != KeyEventKind::Press {
                continue;
            }
            if self.conflict.is_some() {
                if self.resolve_conflict(key)? {
                    return Ok(());
                }
                continue;
            }
            // In raw mode Ctrl-C isn't a SIGINT, just a key. Check it before
            // routing so it quits even mid-edit.
            if key.modifiers.contains(KeyModifiers::CONTROL) && key.code == KeyCode::Char('c') {
                if self.persist(true)? {
                    return Ok(());
                }
                continue;
            }

            let selected = self.tasks_pane.selected();
            let outcome = match self.focus {
                Focus::List => self.tasks_pane.handle_key(key, &mut self.tasks),
                Focus::Notes => {
                    let task = selected.and_then(|i| self.tasks.get_mut(i));
                    self.notes_pane.handle_key(key, task.map(|t| &mut t.notes))
                }
                Focus::Subtasks => {
                    let task = selected.and_then(|i| self.tasks.get_mut(i));
                    self.subtasks_pane
                        .handle_key(key, task.map(|t| &mut t.subtasks))
                }
            };
            if outcome == Outcome::Consumed {
                continue;
            }

            match key.code {
                // A save conflict opens the prompt instead of quitting.
                KeyCode::Char('q') if self.persist(true)? => return Ok(()),
                KeyCode::Char('s') => {
                    self.persist(false)?;
                }
                KeyCode::Char('n') => {
                    self.show_notes = !self.show_notes;
                    // A hidden pane can't hold focus.
                    if !self.show_notes {
                        self.focus = Focus::List;
                    }
                }
                KeyCode::Tab if self.show_notes => self.focus = self.focus.next(),
                _ => {}
            }
        }
    }

    /// Save the list, returning whether to quit (`quit` and the save went
    /// through). A task still being added is discarded rather than saved blank,
    /// and a note being typed is committed so it's never lost. If someone else
    /// changed the file, nothing is written; the conflict prompt asks instead.
    fn persist(&mut self, quit: bool) -> color_eyre::Result<bool> {
        self.tasks_pane.cancel_edit(&mut self.tasks);
        let task = self
            .tasks_pane
            .selected()
            .and_then(|i| self.tasks.get_mut(i));
        self.notes_pane.commit(task.map(|t| &mut t.notes));
        if storage::changed_on_disk(&self.path, &self.on_disk) {
            self.conflict = Some(Conflict {
                quit,
                reload_failed: false,
            });
            return Ok(false);
        }
        self.write()?;
        Ok(quit)
    }

    fn write(&mut self) -> color_eyre::Result<()> {
        self.on_disk = storage::save(&self.path, &self.tasks)?;
        Ok(())
    }

    /// Keys for the conflict prompt; returns whether to quit. `r` takes the disk
    /// version, `o` writes ours, `esc` goes back unsaved (cancelling a quit).
    /// Every other key, Ctrl-C included, is ignored so nothing is lost by accident.
    fn resolve_conflict(&mut self, key: KeyEvent) -> color_eyre::Result<bool> {
        let Some(conflict) = &mut self.conflict else {
            return Ok(false);
        };
        let quit = conflict.quit;
        match key.code {
            KeyCode::Char('r') => match storage::load(&self.path) {
                Ok((tasks, on_disk)) => {
                    // Fresh panes: old selections and edits may not fit the new list.
                    let show_notes = self.show_notes;
                    *self = App::new(tasks, on_disk, self.path.clone());
                    self.show_notes = show_notes;
                    return Ok(quit);
                }
                Err(_) => conflict.reload_failed = true,
            },
            KeyCode::Char('o') => {
                self.write()?;
                self.conflict = None;
                return Ok(quit);
            }
            KeyCode::Esc => self.conflict = None,
            _ => {}
        }
        Ok(false)
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    /// An app holding one task "mine", whose file was since rewritten as "theirs".
    fn app_with_conflict(name: &str) -> color_eyre::Result<App> {
        let path = std::env::temp_dir().join(name);
        let mine = vec![Task {
            title: "mine".into(),
            ..Default::default()
        }];
        let on_disk = storage::save(&path, &mine)?;
        fs::write(&path, "[[task]]\ntitle = \"theirs\"\ndone = false\n")?;
        Ok(App::new(mine, on_disk, path))
    }

    #[test]
    fn quitting_over_a_changed_file_prompts_then_overwrites() -> color_eyre::Result<()> {
        let mut app = app_with_conflict("tui-tasks-app-overwrite.toml")?;

        assert!(!app.persist(true)?, "must not quit or write yet");
        assert!(fs::read_to_string(&app.path)?.contains("theirs"));
        assert!(app.conflict.is_some());

        assert!(
            app.resolve_conflict(KeyCode::Char('o').into())?,
            "o then quits"
        );
        assert!(fs::read_to_string(&app.path)?.contains("mine"));

        fs::remove_file(&app.path)?;
        Ok(())
    }

    #[test]
    fn reload_takes_the_disk_version() -> color_eyre::Result<()> {
        let mut app = app_with_conflict("tui-tasks-app-reload.toml")?;

        assert!(!app.persist(false)?);
        assert!(!app.resolve_conflict(KeyCode::Char('r').into())?);
        assert_eq!(app.tasks[0].title, "theirs");
        assert!(app.conflict.is_none());
        assert!(!app.persist(false)?, "disk now matches, so a plain save");
        assert!(app.conflict.is_none());

        fs::remove_file(&app.path)?;
        Ok(())
    }
}
