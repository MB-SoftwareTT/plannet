//! The task slice: the `Task` model (which composes its notes and subtasks) and
//! the task list pane that navigates and edits it.

use ratatui::{
    Frame,
    crossterm::event::{KeyCode, KeyEvent},
    layout::Rect,
    style::Stylize,
    widgets::{ListState, Paragraph},
};
use serde::{Deserialize, Serialize};

use crate::app::{LineEdit, Outcome, edit_line};

use crate::notes::Notes;
use crate::subtasks::Subtask;
use crate::ui::{ACCENT, EDITING, check_row, checklist, clamp_selection, input_row, pane_block};

/// A single to-do item, plus the notes and subtasks attached to it.
///
/// `notes` and `subtasks` are `#[serde(default)]` so a `list.toml` written
/// before they existed still loads.
#[derive(Debug, Default, Serialize, Deserialize)]
pub struct Task {
    pub title: String,
    pub done: bool,
    #[serde(default)]
    pub notes: Notes,
    #[serde(default)]
    pub subtasks: Vec<Subtask>,
}

/// The task list pane: the selection, plus the title buffer while typing.
///
/// `editing` is `Some` while a title is being typed, for both `a` (a fresh blank
/// task) and `e` (an existing one). A half-typed title never touches the `Task`
/// until it's submitted.
#[derive(Default)]
pub struct TaskListPane {
    state: ListState,
    editing: Option<String>,
}

impl TaskListPane {
    /// The highlighted task's index, if any. `None` when the list is empty.
    pub fn selected(&self) -> Option<usize> {
        self.state.selected()
    }

    /// Handle a key while the list has focus. While editing a title every key is
    /// ours, so globals like `q`/`Tab` never fire mid-edit.
    pub fn handle_key(&mut self, key: KeyEvent, tasks: &mut Vec<Task>) -> Outcome {
        if let Some(buffer) = &mut self.editing {
            match edit_line(buffer, key) {
                LineEdit::Typing => {}
                LineEdit::Cancel => self.cancel_edit(tasks),
                LineEdit::Submit(title) => {
                    self.editing = None;
                    // Clearing a title and pressing Enter deletes the task. This
                    // also cleans up an `a` that was never filled in.
                    if title.is_empty() {
                        self.remove_selected(tasks);
                    } else if let Some(task) = self.selected().and_then(|i| tasks.get_mut(i)) {
                        task.title = title;
                    }
                }
            }
            return Outcome::Consumed;
        }

        match key.code {
            KeyCode::Down | KeyCode::Char('j') => self.state.select_next(),
            KeyCode::Up | KeyCode::Char('k') => self.state.select_previous(),
            KeyCode::Char(' ') => {
                if let Some(task) = self.selected().and_then(|i| tasks.get_mut(i)) {
                    task.done = !task.done;
                }
            }
            KeyCode::Char('a') => {
                // Adding is "append a blank task and edit its title".
                tasks.push(Task::default());
                self.state.select(Some(tasks.len() - 1));
                self.editing = Some(String::new());
            }
            KeyCode::Char('e') => match self.selected().and_then(|i| tasks.get(i)) {
                Some(task) => self.editing = Some(task.title.clone()),
                None => return Outcome::Pass,
            },
            _ => return Outcome::Pass,
        }
        Outcome::Consumed
    }

    /// Drop any in-progress title edit. A still-blank task (an unfinished `a`) is
    /// removed rather than left behind as an empty row.
    pub fn cancel_edit(&mut self, tasks: &mut Vec<Task>) {
        let blank = self
            .selected()
            .and_then(|i| tasks.get(i))
            .is_some_and(|t| t.title.is_empty());
        if self.editing.take().is_some() && blank {
            self.remove_selected(tasks);
        }
    }

    /// Remove the highlighted task. The next render re-clamps the selection.
    fn remove_selected(&self, tasks: &mut Vec<Task>) {
        if let Some(i) = self.selected().filter(|&i| i < tasks.len()) {
            tasks.remove(i);
        }
    }

    /// Paint the list: title + key hints on the border, the tasks, and a live
    /// cursor on the row being edited.
    pub fn render(&mut self, tasks: &[Task], area: Rect, frame: &mut Frame, focused: bool) {
        clamp_selection(&mut self.state, tasks.len());

        let accent = if self.editing.is_some() {
            EDITING
        } else {
            ACCENT
        };
        let done = tasks.iter().filter(|t| t.done).count();
        let title = format!(" plannet · {}/{} done ", done, tasks.len());
        let hint = if self.editing.is_some() {
            " enter:save  esc:cancel "
        } else {
            " a:add  e:edit  space:done  n:notes  tab:focus  s:save  q:quit "
        };
        let block = pane_block(title, focused, accent).title_bottom(hint.gray());

        if tasks.is_empty() {
            let msg = Paragraph::new("No tasks yet — press 'a' to add one")
                .centered()
                .dim()
                .block(block);
            frame.render_widget(msg, area);
            return;
        }

        let selected = self.selected();
        let items = tasks
            .iter()
            .enumerate()
            .map(|(i, task)| match &self.editing {
                Some(buffer) if Some(i) == selected => input_row(task.done, buffer),
                _ => check_row(&task.title, task.done),
            });
        let list = checklist(items, block, accent);
        frame.render_stateful_widget(list, area, &mut self.state);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn task(title: &str) -> Task {
        Task {
            title: title.into(),
            ..Default::default()
        }
    }

    #[test]
    fn cancel_edit_discards_an_unfinished_new_task() {
        let mut pane = TaskListPane::default();
        let mut tasks = vec![task("keep")];
        pane.handle_key(KeyCode::Char('a').into(), &mut tasks);
        pane.handle_key(KeyCode::Char('x').into(), &mut tasks);

        pane.cancel_edit(&mut tasks);

        assert_eq!(tasks.len(), 1);
        assert_eq!(tasks[0].title, "keep");
    }

    #[test]
    fn cancel_edit_keeps_an_existing_task() {
        let mut pane = TaskListPane::default();
        let mut tasks = vec![task("keep")];
        pane.state.select(Some(0));
        pane.handle_key(KeyCode::Char('e').into(), &mut tasks);
        pane.handle_key(KeyCode::Backspace.into(), &mut tasks);

        pane.cancel_edit(&mut tasks);

        assert_eq!(tasks.len(), 1);
        assert_eq!(tasks[0].title, "keep");
    }
}
