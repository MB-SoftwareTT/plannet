# plannet

A small terminal task manager built with [Ratatui]. Each folder gets its own
task list, a plain Markdown checklist in `.plannet/list.md`, like `.git` per
repo.

## Usage

```bash
plannet init      # create .plannet/list.md in the current directory
plannet           # open the TUI
plannet version   # print the version
```

The task list is on the left; the selected task's notes and subtasks are on the
right.

| Key              | Action                                              |
| ---------------- | --------------------------------------------------- |
| `↑`/`k`, `↓`/`j` | move selection (tasks, subtasks)                    |
| `space`          | toggle done (tasks, subtasks)                       |
| `a`              | add a task or subtask                               |
| `e`              | edit the selected task's title                      |
| `i` / `enter`    | edit notes                                          |
| `tab`            | cycle focus: tasks → notes → subtasks               |
| `n`              | show/hide notes + subtasks                          |
| `s`              | save                                                |
| `q` / `ctrl-c`   | save and quit (`ctrl-c` works mid-edit)             |

While typing a title, `enter` saves and `esc` cancels. In notes, `enter` adds a
newline and `esc` saves. To delete a task, clear its title and press `enter`.

Saves are atomic. If `list.md` was changed by something else (an editor, an
agent) since plannet loaded it, saving asks first: `r` reloads the file
(dropping your changes), `o` overwrites it, `esc` goes back without saving.

plannet uses your terminal's own colour palette, so it follows light and dark
themes. Set `NO_COLOR=1` to turn colours off. Focus, edit mode and done items
stay readable through bold, dim, labels and glyphs.

## Development

```bash
cargo run -- init   # run in a scratch dir: it creates a real .plannet/
cargo run
cargo test
```

| File              | Responsibility                                |
| ----------------- | --------------------------------------------- |
| `src/main.rs`     | CLI and command dispatch                      |
| `src/app.rs`      | app state, event loop, focus, global keys     |
| `src/ui.rs`       | layout and shared pane styling                |
| `src/task.rs`     | `Task` model and task list pane               |
| `src/notes.rs`    | `Notes` model and notes pane                  |
| `src/subtasks.rs` | `Subtask` model and subtasks pane             |
| `src/storage.rs`  | loading/saving `.plannet/list.md`             |

Each pane handles its own keys and rendering; `app.rs` sends each key to the
focused pane first, then falls back to the global keys.

File format: a task is `- [ ] title` or `- [x] title` at the start of a line.
Lines under it indented by two spaces are its subtasks (`  - [ ] …`) or its
note (any other text; blank lines inside a note are kept). Blank lines between
items are ignored; any other line is an error, reported with its line number.

```markdown
- [ ] Render a list with Ratatui
  Start with a plain List widget.
  Second line of the note.

  - [x] Add a selection highlight
- [x] Another task
```

## License

MIT — see [LICENSE](./LICENSE).

[Ratatui]: https://ratatui.rs
