mod app;
mod fsutil;
mod pins;
mod ui;

use std::path::{Path, PathBuf};

use clap::Parser;
use ratatui::crossterm::event::{self, Event};

use crate::app::{App, Outcome};

#[derive(Debug, Parser)]
#[command(version, about)]
struct Args {
    /// Write the chosen directory to FILE instead of stdout.
    #[arg(long, value_name = "FILE")]
    out: Option<PathBuf>,
}

fn main() -> anyhow::Result<()> {
    let args = Args::parse();

    let config_path = match pins::config_path() {
        Ok(path) => path,
        Err(error) => {
            eprintln!("{error}");
            std::process::exit(2);
        }
    };

    let pins = match pins::load(&config_path) {
        Ok(pins) => pins,
        Err(error) => {
            eprintln!("{error}");
            std::process::exit(2);
        }
    };

    let mut app = App::new(config_path, pins);
    let mut terminal = ratatui::init();
    let result = run(&mut terminal, &mut app);
    ratatui::restore();
    result?;

    emit_outcome(args.out.as_deref(), app.outcome.as_ref())?;

    Ok(())
}

fn run(terminal: &mut ratatui::DefaultTerminal, app: &mut App) -> anyhow::Result<()> {
    while app.outcome.is_none() {
        terminal.draw(|frame| ui::draw(frame, app))?;

        if let Event::Key(key) = event::read()? {
            app.on_key(key);
        }
    }

    Ok(())
}

/// Write the chosen directory only when the user pressed Enter. On quit the
/// `--out` file is left exactly as the caller created it.
fn emit_outcome(out: Option<&Path>, outcome: Option<&Outcome>) -> std::io::Result<()> {
    let Some(Outcome::Cd(path)) = outcome else {
        return Ok(());
    };

    let text = path.to_string_lossy();
    match out {
        Some(file) => std::fs::write(file, text.as_bytes()),
        None => {
            println!("{text}");
            Ok(())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quit_writes_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let out = dir.path().join("out.txt");
        std::fs::write(&out, "").unwrap();

        emit_outcome(Some(&out), Some(&Outcome::Quit)).unwrap();

        assert_eq!(std::fs::read_to_string(&out).unwrap(), "");
    }

    #[test]
    fn cd_writes_the_path_without_a_newline() {
        let dir = tempfile::tempdir().unwrap();
        let out = dir.path().join("out.txt");
        std::fs::write(&out, "").unwrap();
        let chosen = dir.path().join("chosen");

        emit_outcome(Some(&out), Some(&Outcome::Cd(chosen.clone()))).unwrap();

        assert_eq!(
            std::fs::read_to_string(&out).unwrap(),
            chosen.to_string_lossy().to_string()
        );
    }

    #[test]
    fn cd_creates_the_out_file_when_missing() {
        let dir = tempfile::tempdir().unwrap();
        let out = dir.path().join("out.txt");

        emit_outcome(Some(&out), Some(&Outcome::Cd(PathBuf::from("chosen")))).unwrap();

        assert_eq!(std::fs::read(&out).unwrap(), b"chosen");
    }
}
