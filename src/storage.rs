//! Persistence: where the task list lives on disk and its Markdown checklist
//! format (see README.md).

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

use color_eyre::eyre::{WrapErr, bail};

use crate::subtasks::Subtask;
use crate::task::Task;

/// The hidden per-folder directory, like `.git`.
pub const TASKS_DIR: &str = ".plannet";
const LIST_FILE: &str = "list.md";
const INDENT: &str = "  ";

/// The path to `list.md` relative to the current directory.
pub fn tasks_path() -> PathBuf {
    Path::new(TASKS_DIR).join(LIST_FILE)
}

/// Create `.plannet/` with an empty `list.md`. Returns `false` (touching
/// nothing) if the list already exists, so a user's tasks are never clobbered.
pub fn init() -> color_eyre::Result<bool> {
    let path = tasks_path();
    if path.exists() {
        return Ok(false);
    }
    fs::create_dir_all(TASKS_DIR)?;
    fs::write(&path, "")?;
    Ok(true)
}

/// Read and parse the task list. An empty file yields an empty `Vec`. Also
/// returns the raw contents, so the caller can later tell if the file changed.
pub fn load(path: &Path) -> color_eyre::Result<(Vec<Task>, String)> {
    let contents = fs::read_to_string(path)?;
    let tasks = parse(&contents).wrap_err_with(|| format!("invalid {}", path.display()))?;
    Ok((tasks, contents))
}

/// Write the task list to `path` atomically and return what was written. We
/// write a temp file beside it, flush it to disk, then rename it over `path`, so
/// a crash leaves either the old list or the new one, never half of one.
pub fn save(path: &Path, tasks: &[Task]) -> color_eyre::Result<String> {
    let contents = write(tasks);
    let tmp = path.with_extension("md.tmp");
    let mut file = fs::File::create(&tmp)?;
    file.write_all(contents.as_bytes())?;
    file.sync_all()?;
    fs::rename(&tmp, path)?;
    Ok(contents)
}

/// Whether the file no longer matches `contents` (what we last loaded or saved),
/// e.g. an editor or agent wrote to it. A missing or unreadable file counts.
pub fn changed_on_disk(path: &Path, contents: &str) -> bool {
    !fs::read_to_string(path).is_ok_and(|now| now == contents)
}

/// Parse the checklist. Anything that isn't a task, an indented subtask, an
/// indented note line or a blank line is an error, so no content is dropped.
fn parse(text: &str) -> color_eyre::Result<Vec<Task>> {
    let mut tasks: Vec<Task> = Vec::new();
    for (i, line) in text.lines().enumerate() {
        if let Some((done, title)) = checkbox(line) {
            tasks.push(Task {
                title: title.into(),
                done,
                ..Default::default()
            });
            continue;
        }
        let blank = line.trim().is_empty();
        match (tasks.last_mut(), line.strip_prefix(INDENT)) {
            (None, _) if blank => {}
            (Some(task), _) if blank => task.notes.push('\n'),
            (Some(task), Some(inner)) => match checkbox(inner) {
                Some((done, title)) => task.subtasks.push(Subtask {
                    title: title.into(),
                    done,
                }),
                None => {
                    task.notes.push_str(inner);
                    task.notes.push('\n');
                }
            },
            _ => bail!(
                "line {}: expected `- [ ] task`, or a subtask or note indented by two spaces",
                i + 1
            ),
        }
    }
    for task in &mut tasks {
        task.notes = task.notes.trim().to_string();
    }
    Ok(tasks)
}

/// `- [ ] title` or `- [x] title` (`[X]` too, as editors and GitHub accept it).
fn checkbox(line: &str) -> Option<(bool, &str)> {
    let (mark, title) = line.strip_prefix("- [")?.split_once("] ")?;
    match mark {
        " " => Some((false, title)),
        "x" | "X" => Some((true, title)),
        _ => None,
    }
}

/// Render the checklist. The note is trimmed the same way `parse` trims it, so
/// writing what was parsed reproduces the file byte for byte.
fn write(tasks: &[Task]) -> String {
    let mut out = String::new();
    for task in tasks {
        push_item(&mut out, "", task.done, &task.title);
        let note = task.notes.trim();
        for line in note.lines() {
            if !line.trim().is_empty() {
                out.push_str(INDENT);
                out.push_str(line);
            }
            out.push('\n');
        }
        if !note.is_empty() && !task.subtasks.is_empty() {
            out.push('\n');
        }
        for sub in &task.subtasks {
            push_item(&mut out, INDENT, sub.done, &sub.title);
        }
    }
    out
}

fn push_item(out: &mut String, indent: &str, done: bool, title: &str) {
    let mark = if done { 'x' } else { ' ' };
    out.push_str(&format!("{indent}- [{mark}] {title}\n"));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        std::env::temp_dir().join(name)
    }

    #[test]
    fn round_trips_through_a_file() -> color_eyre::Result<()> {
        let path = temp("tui-tasks-storage-test.md");
        let tasks = vec![
            Task {
                title: "first".into(),
                done: true,
                notes: "line one\n\nline three".into(),
                subtasks: vec![Subtask {
                    title: "child".into(),
                    done: true,
                }],
            },
            Task {
                title: "second".into(),
                ..Default::default()
            },
        ];

        let written = save(&path, &tasks)?;
        let (loaded, contents) = load(&path)?;

        assert_eq!(contents, written);
        assert_eq!(write(&loaded), written);
        assert_eq!(loaded[0].title, "first");
        assert!(loaded[0].done);
        assert_eq!(loaded[0].notes, "line one\n\nline three");
        assert_eq!(loaded[0].subtasks[0].title, "child");
        assert!(loaded[0].subtasks[0].done);
        assert_eq!(loaded[1].title, "second");
        assert!(!loaded[1].done);
        assert!(loaded[1].notes.is_empty() && loaded[1].subtasks.is_empty());
        assert!(!path.with_extension("md.tmp").exists());

        fs::remove_file(&path)?;
        Ok(())
    }

    #[test]
    fn empty_file_is_empty_list() -> color_eyre::Result<()> {
        assert!(parse("")?.is_empty());
        Ok(())
    }

    #[test]
    fn readme_example_loads() -> color_eyre::Result<()> {
        let readme = include_str!("../README.md");
        let (_, rest) = readme.split_once("```markdown\n").expect("example");
        let (example, _) = rest.split_once("```").expect("closing fence");

        let tasks = parse(example)?;

        assert_eq!(tasks.len(), 2);
        assert_eq!(
            tasks[0].notes,
            "Start with a plain List widget.\nSecond line of the note."
        );
        assert!(tasks[0].subtasks[0].done);
        assert!(tasks[1].done);
        assert_eq!(write(&tasks), example);
        Ok(())
    }

    #[test]
    fn invalid_line_errors_with_its_number() {
        let err = parse("- [ ] ok\n\nstray text\n").unwrap_err();
        assert!(err.to_string().contains("line 3"), "{err}");
    }

    #[test]
    fn detects_changes_on_disk() -> color_eyre::Result<()> {
        let path = temp("tui-tasks-storage-changed.md");
        let ours = save(&path, &[])?;
        assert!(!changed_on_disk(&path, &ours));

        fs::write(&path, "- [ ] theirs\n")?;
        assert!(changed_on_disk(&path, &ours));

        fs::remove_file(&path)?;
        assert!(changed_on_disk(&path, &ours));
        Ok(())
    }
}
