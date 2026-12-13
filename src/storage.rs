//! Persistence: where the task list lives on disk and how it's (de)serialized.

use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::task::Task;

/// The hidden per-folder directory, like `.git`.
pub const TASKS_DIR: &str = ".plannet";
const LIST_FILE: &str = "list.toml";

/// On-disk shape of `list.toml`: the `task` key makes it an array of
/// `[[task]]` tables. `#[serde(default)]` lets an empty file load as no tasks.
/// Generic so `load` can own a `Vec` while `save` just borrows a slice.
#[derive(Serialize, Deserialize)]
struct TaskFile<T> {
    #[serde(default)]
    task: T,
}

/// The path to `list.toml` relative to the current directory.
pub fn tasks_path() -> PathBuf {
    Path::new(TASKS_DIR).join(LIST_FILE)
}

/// Create `.plannet/` with an empty `list.toml`. Returns `false` (touching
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

/// Read and parse the task list. An empty file yields an empty `Vec`.
pub fn load(path: &Path) -> color_eyre::Result<Vec<Task>> {
    let file: TaskFile<Vec<Task>> = toml::from_str(&fs::read_to_string(path)?)?;
    Ok(file.task)
}

/// Write the task list to `path`, replacing any existing file.
pub fn save(path: &Path, tasks: &[Task]) -> color_eyre::Result<()> {
    fs::write(path, toml::to_string(&TaskFile { task: tasks })?)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::notes::Notes;
    use crate::subtasks::Subtask;

    #[test]
    fn round_trips_through_a_file() -> color_eyre::Result<()> {
        let path = std::env::temp_dir().join("tui-tasks-storage-test.toml");

        let tasks = vec![
            Task {
                title: "first".into(),
                done: true,
                notes: Notes {
                    body: "line one\nline two".into(),
                },
                subtasks: vec![Subtask {
                    title: "child".into(),
                    done: true,
                }],
            },
            Task {
                title: "second".into(),
                done: false,
                ..Default::default()
            },
        ];
        save(&path, &tasks)?;
        let loaded = load(&path)?;

        assert_eq!(loaded.len(), 2);
        assert_eq!(loaded[0].title, "first");
        assert!(loaded[0].done);
        assert_eq!(loaded[0].notes.body, "line one\nline two");
        assert_eq!(loaded[0].subtasks.len(), 1);
        assert_eq!(loaded[0].subtasks[0].title, "child");
        assert!(loaded[0].subtasks[0].done);
        assert_eq!(loaded[1].title, "second");
        assert!(!loaded[1].done);
        assert!(loaded[1].subtasks.is_empty());

        fs::remove_file(&path)?;
        Ok(())
    }

    #[test]
    fn legacy_file_without_notes_or_subtasks_loads() -> color_eyre::Result<()> {
        let path = std::env::temp_dir().join("tui-tasks-storage-legacy.toml");
        fs::write(&path, "[[task]]\ntitle = \"old\"\ndone = false\n")?;

        let loaded = load(&path)?;
        assert_eq!(loaded.len(), 1);
        assert_eq!(loaded[0].title, "old");
        assert!(loaded[0].notes.body.is_empty());
        assert!(loaded[0].subtasks.is_empty());

        fs::remove_file(&path)?;
        Ok(())
    }

    #[test]
    fn readme_example_loads() -> color_eyre::Result<()> {
        // Keep in sync with the on-disk format example in README.md.
        let path = std::env::temp_dir().join("tui-tasks-storage-readme.toml");
        fs::write(
            &path,
            r#"[[task]]
title = "Render a list with Ratatui"
done = false

[task.notes]
body = "Start with a plain List widget."

[[task.subtasks]]
title = "Add a selection highlight"
done = true
"#,
        )?;

        let loaded = load(&path)?;
        assert_eq!(loaded.len(), 1);
        assert_eq!(loaded[0].notes.body, "Start with a plain List widget.");
        assert_eq!(loaded[0].subtasks[0].title, "Add a selection highlight");
        assert!(loaded[0].subtasks[0].done);

        fs::remove_file(&path)?;
        Ok(())
    }

    #[test]
    fn empty_file_is_empty_list() -> color_eyre::Result<()> {
        let path = std::env::temp_dir().join("tui-tasks-storage-empty.toml");
        fs::write(&path, "")?;

        assert!(load(&path)?.is_empty());

        fs::remove_file(&path)?;
        Ok(())
    }
}
