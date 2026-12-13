//! The subtasks slice: the `Subtask` model and the checklist pane under a task.

use ratatui::{
    Frame,
    crossterm::event::{KeyCode, KeyEvent},
    layout::Rect,
    widgets::ListState,
};
use serde::{Deserialize, Serialize};

use crate::app::{LineEdit, Outcome, edit_line};
use crate::ui::{
    ACCENT, check_row, checklist, clamp_selection, empty_state, hint, input_row, pane_block,
};

/// A single child item under a task. Kept separate from `Task` so the two can
/// evolve independently.
#[derive(Debug, Serialize, Deserialize)]
pub struct Subtask {
    pub title: String,
    pub done: bool,
}

/// The subtasks pane: the selection, plus the buffer while adding a subtask.
#[derive(Default)]
pub struct SubtasksPane {
    state: ListState,
    adding: Option<String>,
}

impl SubtasksPane {
    /// Handle a key while the subtasks pane has focus. While adding, every key is
    /// ours; otherwise unknown keys pass back to the shell.
    pub fn handle_key(&mut self, key: KeyEvent, subtasks: Option<&mut Vec<Subtask>>) -> Outcome {
        // Without a selected task there's nothing to attach subtasks to.
        let Some(subtasks) = subtasks else {
            return Outcome::Pass;
        };

        if let Some(buffer) = &mut self.adding {
            match edit_line(buffer, key) {
                LineEdit::Typing => {}
                LineEdit::Cancel => self.adding = None,
                LineEdit::Submit(title) => {
                    self.adding = None;
                    if !title.is_empty() {
                        subtasks.push(Subtask { title, done: false });
                        self.state.select(Some(subtasks.len() - 1));
                    }
                }
            }
            return Outcome::Consumed;
        }

        match key.code {
            KeyCode::Char('a') => self.adding = Some(String::new()),
            KeyCode::Down | KeyCode::Char('j') => self.state.select_next(),
            KeyCode::Up | KeyCode::Char('k') => self.state.select_previous(),
            KeyCode::Char(' ') => {
                if let Some(sub) = self.state.selected().and_then(|i| subtasks.get_mut(i)) {
                    sub.done = !sub.done;
                }
            }
            _ => return Outcome::Pass,
        }
        Outcome::Consumed
    }

    /// Paint the checklist, plus a live input row while adding. `subtasks` is
    /// `None` when no task is selected.
    pub fn render(
        &mut self,
        subtasks: Option<&[Subtask]>,
        area: Rect,
        frame: &mut Frame,
        focused: bool,
    ) {
        let mut block = pane_block(" subtasks ", focused, ACCENT);
        let Some(subtasks) = subtasks else {
            frame.render_widget(empty_state("No task selected.", block), area);
            return;
        };
        clamp_selection(&mut self.state, subtasks.len());

        if focused {
            let keys = if self.adding.is_some() {
                " enter:save  esc:cancel "
            } else {
                " a:add  space:done "
            };
            block = block.title_bottom(hint(keys));
        }

        if subtasks.is_empty() && self.adding.is_none() {
            let msg = empty_state("No subtasks yet. Press 'a' to add one.", block);
            frame.render_widget(msg, area);
            return;
        }

        let items = subtasks
            .iter()
            .map(|sub| check_row(&sub.title, sub.done))
            .chain(
                self.adding
                    .as_deref()
                    .map(|buffer| input_row(false, buffer)),
            );
        let list = checklist(items, block, focused, ACCENT);
        frame.render_stateful_widget(list, area, &mut self.state);
    }
}
