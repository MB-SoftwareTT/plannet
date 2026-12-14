# plannet

A small terminal task manager built with [Ratatui]. Each folder gets its own
task list in `.plannet/list.toml`, like `.git` per repo.

## Usage

```bash
plannet init      # create .plannet/list.toml in the current directory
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

Saves are atomic. If `list.toml` was changed by something else (an editor, an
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
| `src/storage.rs`  | loading/saving `.plannet/list.toml`           |

Each pane handles its own keys and rendering; `app.rs` sends each key to the
focused pane first, then falls back to the global keys.

File format (`notes` and `subtasks` are optional, so older files still load):

```toml
[[task]]
title = "Render a list with Ratatui"
done = false

[task.notes]
body = "Start with a plain List widget."

[[task.subtasks]]
title = "Add a selection highlight"
done = true
```

## License

MIT — see [LICENSE](./LICENSE).

[Ratatui]: https://ratatui.rs
