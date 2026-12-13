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
}

impl App {
    /// Build the app from tasks loaded off disk and the path they came from.
    pub fn new(tasks: Vec<Task>, path: PathBuf) -> Self {
        Self {
            tasks,
            tasks_pane: TaskListPane::default(),
            notes_pane: NotesPane::default(),
            subtasks_pane: SubtasksPane::default(),
            show_notes: true,
            focus: Focus::List,
            path,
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
            // In raw mode Ctrl-C isn't a SIGINT, just a key. Check it before
            // routing so it quits even mid-edit.
            if key.modifiers.contains(KeyModifiers::CONTROL) && key.code == KeyCode::Char('c') {
                return self.persist();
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
                KeyCode::Char('q') => return self.persist(),
                KeyCode::Char('s') => self.persist()?,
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

    /// Write the list to disk. A task still being added is discarded rather than
    /// saved blank, and a note being typed is committed so it's never lost.
    fn persist(&mut self) -> color_eyre::Result<()> {
        self.tasks_pane.cancel_edit(&mut self.tasks);
        let task = self
            .tasks_pane
            .selected()
            .and_then(|i| self.tasks.get_mut(i));
        self.notes_pane.commit(task.map(|t| &mut t.notes));
        storage::save(&self.path, &self.tasks)
    }
}
