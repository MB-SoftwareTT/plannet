//! Rendering: the top-level layout, plus the styling helpers the panes share so
//! they all look alike. Each pane draws itself; this decides where each one goes.

use ratatui::{
    Frame,
    layout::{
        Constraint::{Length, Percentage},
        Layout, Margin,
    },
    style::{Color, Modifier, Style},
    text::{Line, Span, Text},
    widgets::{Block, BorderType, Clear, List, ListItem, ListState, Padding, Paragraph, Wrap},
};

use crate::app::{App, Focus};

// Theme. Named ANSI colours only, so the user's terminal palette picks the real
// shades and light and dark themes both work. Colour is never the only cue:
// focus is also bold, edit mode also shows a label, hint and cursor, and done
// items also get a check and strikethrough. So the UI still reads with NO_COLOR
// set, which crossterm honours by dropping colours but keeping bold and dim.

/// Focused borders and titles, and the selection in the focused pane.
pub const ACCENT: Color = Color::Cyan;
/// The accent while typing, so edit mode is obvious at a glance.
pub const EDITING: Color = Color::Yellow;
/// The check mark on done items.
const DONE: Color = Color::Green;
/// Secondary text: key hints, empty states, unfocused borders and titles. This is
/// the terminal's own foreground, dimmed, rather than a fixed black or grey,
/// which would vanish on dark or light themes.
pub const MUTED: Style = Style::new().add_modifier(Modifier::DIM);

/// Below this size the screen-edge inset costs more than it's worth.
const INSET_MIN_WIDTH: u16 = 60;
const INSET_MIN_HEIGHT: u16 = 16;

impl App {
    /// Draw the panes, plus the "changed on disk" prompt on top when it's up.
    pub(crate) fn draw(&mut self, frame: &mut Frame) {
        self.draw_panes(frame);
        if let Some(conflict) = &self.conflict {
            let mut lines = vec![
                Line::from("r: reload (discard my changes)"),
                Line::from("o: overwrite with mine"),
                Line::from("esc: cancel"),
            ];
            if conflict.reload_failed {
                lines.push(Line::styled(
                    "reload failed: file missing or invalid",
                    MUTED,
                ));
            }
            let area = frame
                .area()
                .centered(Length(44), Length(lines.len() as u16 + 2));
            let block = pane_block(" list.md changed on disk ", true, ACCENT);
            frame.render_widget(Clear, area);
            frame.render_widget(Paragraph::new(lines).block(block), area);
        }
    }

    /// Carve the screen into panes and hand each its rectangle to draw into.
    fn draw_panes(&mut self, frame: &mut Frame) {
        // Inset from the screen edge so the panel reads as a floating window,
        // unless the terminal is too small to spare the room.
        let screen = frame.area();
        let panel = if screen.width >= INSET_MIN_WIDTH && screen.height >= INSET_MIN_HEIGHT {
            screen.inner(Margin::new(2, 1))
        } else {
            screen
        };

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

        let notes = selected.map(|t| t.notes.as_str());
        let notes_focused = self.focus == Focus::Notes;
        self.notes_pane
            .render(notes, notes_area, frame, notes_focused);

        let subtasks = selected.map(|t| t.subtasks.as_slice());
        let subtasks_focused = self.focus == Focus::Subtasks;
        self.subtasks_pane
            .render(subtasks, subtasks_area, frame, subtasks_focused);
    }
}

/// The rounded, padded box every pane is drawn in. The focused pane gets an
/// accent border and a bold accent title; the others recede to muted.
pub fn pane_block<'a>(title: impl Into<Span<'a>>, focused: bool, accent: Color) -> Block<'a> {
    let (border, title_style) = if focused {
        (Style::new().fg(accent), Style::new().fg(accent).bold())
    } else {
        (MUTED, MUTED)
    };
    Block::bordered()
        .border_type(BorderType::Rounded)
        .border_style(border)
        .title(title.into().style(title_style))
        .padding(Padding::horizontal(1))
}

/// Key hints for a pane's bottom border, e.g. `" a:add  esc:cancel "`.
pub fn hint(keys: &str) -> Span<'_> {
    Span::styled(keys, MUTED)
}

/// A muted placeholder shown in a pane with nothing to list. Styling the text,
/// not the paragraph, keeps the dim off the border.
pub fn empty_state<'a>(message: &'a str, block: Block<'a>) -> Paragraph<'a> {
    Paragraph::new(Text::styled(message, MUTED))
        .wrap(Wrap { trim: true })
        .block(block)
}

/// One checklist row. Done items recede: green check, title dimmed + struck out.
pub fn check_row(title: &str, done: bool) -> ListItem<'_> {
    if done {
        ListItem::new(Line::from(vec![
            Span::styled("✓ ", Style::new().fg(DONE)),
            Span::styled(title, MUTED.crossed_out()),
        ]))
    } else {
        ListItem::new(format!("☐ {title}"))
    }
}

/// A row being typed into: the live buffer followed by a block cursor.
pub fn input_row(done: bool, buffer: &str) -> ListItem<'static> {
    let checkbox = if done { "✓" } else { "☐" };
    ListItem::new(format!("{checkbox} {buffer}\u{2588}"))
}

/// A checklist with a light-touch selection: an arrow and bold text, in the
/// accent only when the pane has focus. Unfocused panes keep the arrow so the
/// selection stays visible (e.g. which task's notes you're editing).
pub fn checklist<'a>(
    items: impl IntoIterator<Item = ListItem<'a>>,
    block: Block<'a>,
    focused: bool,
    accent: Color,
) -> List<'a> {
    let highlight = if focused {
        Style::new().fg(accent).bold()
    } else {
        Style::new().bold()
    };
    List::new(items)
        .block(block)
        .highlight_style(highlight)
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
