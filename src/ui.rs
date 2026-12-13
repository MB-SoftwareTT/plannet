//! Rendering: the top-level layout, plus the styling helpers the panes share so
//! they all look alike. Each pane draws itself; this decides where each one goes.

use ratatui::{
    Frame,
    layout::{Constraint::Percentage, Layout, Margin},
    style::{Color, Style, Stylize},
    text::{Line, Span},
    widgets::{Block, BorderType, List, ListItem, ListState, Padding},
};

use crate::app::{App, Focus};

/// The normal accent colour for titles, highlights and focused borders.
pub const ACCENT: Color = Color::Cyan;
/// The accent while typing, so edit mode is obvious at a glance.
pub const EDITING: Color = Color::Yellow;

impl App {
    /// Carve the screen into panes and hand each its rectangle to draw into.
    pub(crate) fn draw(&mut self, frame: &mut Frame) {
        // Inset from the screen edge so the panel reads as a floating window.
        let panel = frame.area().inner(Margin::new(2, 1));

        // Task list on the left; when shown (`n`), a side column on the right.
        let (list_area, side_area) = if self.show_notes {
            let [list, side] = Layout::horizontal([Percentage(60), Percentage(40)]).areas(panel);
            (list, Some(side))
        } else {
            (panel, None)
        };

        // The list must render first: it clamps the selection the side panes read.
        let list_focused = self.focus == Focus::List;
        self.tasks_pane
            .render(&self.tasks, list_area, frame, list_focused);

        let Some(side_area) = side_area else {
            return;
        };
        let [notes_area, subtasks_area] = Layout::vertical([Percentage(50); 2]).areas(side_area);
        let selected = self.tasks_pane.selected().and_then(|i| self.tasks.get(i));

        let notes = selected.map(|t| &t.notes);
        let notes_focused = self.focus == Focus::Notes;
        self.notes_pane
            .render(notes, notes_area, frame, notes_focused);

        let subtasks = selected.map_or(&[][..], |t| &t.subtasks);
        let subtasks_focused = self.focus == Focus::Subtasks;
        self.subtasks_pane
            .render(subtasks, subtasks_area, frame, subtasks_focused);
    }
}

/// The rounded, padded box every pane is drawn in. The border only lights up
/// when the pane has focus.
pub fn pane_block<'a>(title: impl Into<Span<'a>>, focused: bool, accent: Color) -> Block<'a> {
    Block::bordered()
        .border_type(BorderType::Rounded)
        .border_style(Style::new().fg(if focused { accent } else { Color::Black }))
        .title(title.into().fg(accent).bold())
        .padding(Padding::horizontal(1))
}

/// One checklist row. Done items recede: green check, title dimmed + struck out.
pub fn check_row(title: &str, done: bool) -> ListItem<'_> {
    if done {
        ListItem::new(Line::from(vec!["✓ ".green(), title.dim().crossed_out()]))
    } else {
        ListItem::new(format!("☐ {title}"))
    }
}

/// A row being typed into: the live buffer followed by a block cursor.
pub fn input_row(done: bool, buffer: &str) -> ListItem<'static> {
    let checkbox = if done { "✓" } else { "☐" };
    ListItem::new(format!("{checkbox} {buffer}\u{2588}"))
}

/// A checklist with a light-touch selection: bold accent text and an arrow.
pub fn checklist<'a>(
    items: impl IntoIterator<Item = ListItem<'a>>,
    block: Block<'a>,
    accent: Color,
) -> List<'a> {
    List::new(items)
        .block(block)
        .highlight_style(Style::new().fg(accent).bold())
        .highlight_symbol("❯ ")
}

/// Keep a list selection valid as the item count changes.
pub fn clamp_selection(state: &mut ListState, len: usize) {
    match state.selected() {
        _ if len == 0 => state.select(None),
        None => state.select(Some(0)),
        Some(i) if i >= len => state.select(Some(len - 1)),
        _ => {}
    }
}
