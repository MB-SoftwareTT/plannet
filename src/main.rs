mod app;
mod notes;
mod storage;
mod subtasks;
mod task;
mod ui;

use clap::{Parser, Subcommand};

use crate::app::App;

/// Top-level CLI. With no subcommand we open the TUI.
#[derive(Parser)]
#[command(about)]
struct Cli {
    #[command(subcommand)]
    command: Option<Command>,
}

#[derive(Subcommand)]
enum Command {
    /// Create .plannet/list.toml in the current directory
    Init,
    /// Print the version
    Version,
}

fn main() -> color_eyre::Result<()> {
    color_eyre::install()?;

    match Cli::parse().command {
        Some(Command::Init) => init(),
        Some(Command::Version) => {
            println!("plannet {}", env!("CARGO_PKG_VERSION"));
            Ok(())
        }
        None => run(),
    }
}

/// `plannet init`: create the task list unless it already exists.
fn init() -> color_eyre::Result<()> {
    if storage::init()? {
        println!("Tasks list initialized at \"{}/\"", storage::TASKS_DIR);
    } else {
        println!("Already initialized at \"{}/\"", storage::TASKS_DIR);
    }
    Ok(())
}

/// `plannet`: open the TUI if a list exists, otherwise point the user at `init`.
fn run() -> color_eyre::Result<()> {
    let path = storage::tasks_path();
    if !path.exists() {
        println!("No list.toml found, run plannet init to begin.");
        return Ok(());
    }

    let (tasks, on_disk) = storage::load(&path)?;
    let mut app = App::new(tasks, on_disk, path);
    // Sets up raw mode + the alternate screen and restores them even on panic.
    ratatui::run(|terminal| app.run(terminal))
}
