//! The notes slice: free-form refinement text attached to a task, and the pane
//! that shows and edits it.

use ratatui::{
    Frame,
    crossterm::event::{KeyCode, KeyEvent},
    layout::Rect,
    style::Style,
    widgets::{Paragraph, Wrap},
};
use ratatui_textarea::TextArea;
use serde::{Deserialize, Serialize};

use crate::app::Outcome;
use crate::ui::{ACCENT, EDITING, empty_state, hint, pane_block};

/// The notes on a single task. Stored as a `[task.notes]` table on disk.
#[derive(Debug, Default, Serialize, Deserialize)]
pub struct Notes {
    #[serde(default)]
    pub body: String,
}

impl Notes {
    /// Whether there's anything to show; drives the empty-state placeholder.
    pub fn is_empty(&self) -> bool {
        self.body.trim().is_empty()
    }
}

/// The notes pane. `editor` is `Some` only while editing; the text area holds
/// the live buffer, so a half-typed note never touches `Notes` until committed.
#[derive(Default)]
pub struct NotesPane {
    editor: Option<TextArea<'static>>,
}

impl NotesPane {
    /// Handle a key while the notes pane has focus. In edit mode every key is
    /// ours; in read mode only `i`/`Enter` (start editing) are.
    pub fn handle_key(&mut self, key: KeyEvent, notes: Option<&mut Notes>) -> Outcome {
        if let Some(editor) = &mut self.editor {
            // `Enter` inserts a newline here, so unlike the single-line inputs
            // `Esc` is what saves (and keeps the text).
            if key.code == KeyCode::Esc {
                self.commit(notes);
            } else {
                editor.input(key);
            }
            return Outcome::Consumed;
        }

        match (key.code, notes) {
            (KeyCode::Char('i') | KeyCode::Enter, Some(notes)) => {
                self.editor = Some(editor_for(&notes.body));
                Outcome::Consumed
            }
            _ => Outcome::Pass,
        }
    }

    /// Commit any in-progress edit back into `notes` and return to read mode. A
    /// no-op when not editing.
    pub fn commit(&mut self, notes: Option<&mut Notes>) {
        if let Some(editor) = self.editor.take()
            && let Some(notes) = notes
        {
            notes.body = editor.lines().join("\n");
        }
    }

    /// Paint the live editor when editing, otherwise the saved note (or a muted
    /// prompt when empty / nothing selected).
    pub fn render(&self, notes: Option<&Notes>, area: Rect, frame: &mut Frame, focused: bool) {
        if let Some(editor) = &self.editor {
            frame.render_widget(editor, area);
            return;
        }

        let mut block = pane_block(" notes ", focused, ACCENT);
        if focused && notes.is_some() {
            block = block.title_bottom(hint(" i:edit "));
        }
        let widget = match notes {
            Some(notes) if !notes.is_empty() => Paragraph::new(notes.body.as_str())
                .wrap(Wrap { trim: false })
                .block(block),
            Some(_) => empty_state("No notes yet. Press 'i' to write one.", block),
            None => empty_state("No task selected.", block),
        };
        frame.render_widget(widget, area);
    }
}

/// A text area seeded with the existing note, in the editing accent. The title
/// and hint say "editing" too, so the mode doesn't rely on colour alone.
fn editor_for(body: &str) -> TextArea<'static> {
    let mut editor = TextArea::from(body.lines());
    editor
        .set_block(pane_block(" notes · editing ", true, EDITING).title_bottom(hint(" esc:save ")));
    // Keep just the block cursor; a highlighted cursor line clashes with the
    // otherwise minimal UI.
    editor.set_cursor_line_style(Style::default());
    editor
}
