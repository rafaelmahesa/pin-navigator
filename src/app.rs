//! Application state, navigation, and key handling. No drawing.

use std::path::{Path, PathBuf};

use crate::fsutil::{self, Entry};
use crate::pins::Pin;

#[derive(Clone, Debug)]
pub struct Column {
    /// The directory this column lists.
    pub dir: PathBuf,
    pub entries: Vec<Entry>,
    pub selected: usize,
    /// For example "permission denied".
    pub error: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Mode {
    Browsing,
    AddPopup(String),
    ConfirmUnpin,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    Cd(PathBuf),
    Quit,
}

pub struct App {
    pub config_path: PathBuf,
    pub pins: Vec<Pin>,
    pub pin_index: usize,
    /// Real columns to the right of the pin column.
    pub trail: Vec<Column>,
    /// Children of the highlighted entry, drawn greyed out.
    pub preview: Option<Column>,
    pub mode: Mode,
    pub show_hidden: bool,
    /// One-line message for the footer.
    pub status: Option<String>,
    pub outcome: Option<Outcome>,
}

impl App {
    pub fn new(config_path: PathBuf, pins: Vec<Pin>) -> Self {
        let mut app = Self {
            config_path,
            pins,
            pin_index: 0,
            trail: Vec::new(),
            preview: None,
            mode: Mode::Browsing,
            show_hidden: false,
            status: None,
            outcome: None,
        };
        app.refresh_preview();
        app
    }

    /// The path Enter would use: the selected pin, or the selected entry of the
    /// deepest real column.
    pub fn highlighted_path(&self) -> Option<PathBuf> {
        match self.trail.last() {
            Some(column) => column
                .entries
                .get(column.selected)
                .map(|entry| entry.path.clone()),
            None => self.pins.get(self.pin_index).map(|pin| pin.path.clone()),
        }
    }

    /// Whether the highlighted path exists and is a directory.
    pub fn highlighted_usable(&self) -> bool {
        self.highlighted_path().is_some_and(|path| path.is_dir())
    }

    /// Rebuild the preview from the highlighted path.
    pub fn refresh_preview(&mut self) {
        let Some(path) = self.highlighted_path() else {
            self.preview = None;
            return;
        };

        if !path.is_dir() {
            self.preview = None;
            return;
        }

        self.preview = Some(column_for(&path, self.show_hidden));
    }

    /// Move the highlight within the active column. Clamps; never wraps. In the
    /// pin column this changes the selected pin and clears the trail.
    pub fn move_selection(&mut self, delta: isize) {
        if self.trail.is_empty() {
            if self.pins.is_empty() {
                return;
            }
            self.pin_index = clamp_index(self.pin_index, delta, self.pins.len());
            self.trail.clear();
        } else {
            let column = self.trail.last_mut().expect("trail is not empty");
            column.selected = clamp_index(column.selected, delta, column.entries.len());
        }

        self.refresh_preview();
    }

    /// Enter the highlighted directory, turning the preview into a real column.
    pub fn enter_right(&mut self) {
        let Some(preview) = self.preview.take() else {
            return;
        };

        if preview.entries.is_empty() {
            self.preview = Some(preview);
            return;
        }

        self.trail.push(preview);
        self.refresh_preview();
    }

    /// Move back to the parent column. A no-op at the pin column.
    pub fn go_left(&mut self) {
        if self.trail.pop().is_some() {
            self.refresh_preview();
        }
    }

    /// Jump back to the pin list from any depth.
    pub fn jump_to_pins(&mut self) {
        self.trail.clear();
        self.refresh_preview();
    }

    /// Show or hide hidden directories, keeping each real column's selection.
    pub fn toggle_hidden(&mut self) {
        self.show_hidden = !self.show_hidden;

        for column in &mut self.trail {
            let selected_path = column
                .entries
                .get(column.selected)
                .map(|entry| entry.path.clone());

            let mut fresh = column_for(&column.dir, self.show_hidden);
            fresh.selected = selected_path
                .and_then(|path| fresh.entries.iter().position(|entry| entry.path == path))
                .unwrap_or(0);
            *column = fresh;
        }

        self.refresh_preview();
    }
}

fn column_for(dir: &Path, show_hidden: bool) -> Column {
    match fsutil::list_dirs(dir, show_hidden) {
        Ok(entries) => Column {
            dir: dir.to_path_buf(),
            entries,
            selected: 0,
            error: None,
        },
        Err(error) => Column {
            dir: dir.to_path_buf(),
            entries: Vec::new(),
            selected: 0,
            error: Some(error),
        },
    }
}

fn clamp_index(index: usize, delta: isize, len: usize) -> usize {
    if len == 0 {
        return 0;
    }

    let max = len - 1;
    if delta >= 0 {
        index.saturating_add(delta as usize).min(max)
    } else {
        index.saturating_sub(delta.unsigned_abs()).min(max)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Tree {
        _temp: tempfile::TempDir,
        root: PathBuf,
    }

    fn tree() -> Tree {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().join("root");

        std::fs::create_dir_all(root.join("a/b/c/d")).unwrap();
        std::fs::create_dir(root.join("empty")).unwrap();
        std::fs::create_dir(root.join(".git")).unwrap();
        std::fs::write(root.join("note.txt"), "hello").unwrap();

        Tree { _temp: temp, root }
    }

    fn pin(name: &str, path: &Path) -> Pin {
        Pin {
            name: name.to_string(),
            path: path.to_path_buf(),
        }
    }

    fn app_with(pins: Vec<Pin>) -> App {
        App::new(PathBuf::from("config/pins.json"), pins)
    }

    fn entry_names(column: &Column) -> Vec<&str> {
        column
            .entries
            .iter()
            .map(|entry| entry.name.as_str())
            .collect()
    }

    #[test]
    fn right_goes_down_and_left_goes_up_one_column_at_a_time() {
        let tree = tree();
        let mut app = app_with(vec![pin("root", &tree.root)]);

        app.enter_right();
        assert_eq!(app.trail.len(), 1);
        assert_eq!(app.trail[0].dir, tree.root);
        assert_eq!(app.highlighted_path(), Some(tree.root.join("a")));

        app.enter_right();
        assert_eq!(app.trail.len(), 2);
        assert_eq!(app.trail[1].dir, tree.root.join("a"));
        assert_eq!(app.highlighted_path(), Some(tree.root.join("a/b")));

        app.enter_right();
        assert_eq!(app.trail.len(), 3);
        assert_eq!(app.highlighted_path(), Some(tree.root.join("a/b/c")));

        app.enter_right();
        assert_eq!(app.trail.len(), 4);
        assert_eq!(app.highlighted_path(), Some(tree.root.join("a/b/c/d")));

        // d has no subdirectories, so there is nothing more to enter.
        app.enter_right();
        assert_eq!(app.trail.len(), 4);

        app.go_left();
        assert_eq!(app.trail.len(), 3);
        assert_eq!(app.highlighted_path(), Some(tree.root.join("a/b/c")));

        app.go_left();
        assert_eq!(app.trail.len(), 2);
        assert_eq!(app.highlighted_path(), Some(tree.root.join("a/b")));

        app.go_left();
        assert_eq!(app.trail.len(), 1);
        assert_eq!(app.highlighted_path(), Some(tree.root.join("a")));

        app.go_left();
        assert_eq!(app.trail.len(), 0);
        assert_eq!(app.highlighted_path(), Some(tree.root.clone()));
    }

    #[test]
    fn left_at_the_pin_column_does_nothing() {
        let tree = tree();
        let mut app = app_with(vec![pin("root", &tree.root)]);

        app.go_left();

        assert!(app.trail.is_empty());
        assert_eq!(app.highlighted_path(), Some(tree.root.clone()));
    }

    #[test]
    fn changing_the_pin_clears_the_trail() {
        let tree = tree();
        let mut app = app_with(vec![
            pin("root", &tree.root),
            pin("empty", &tree.root.join("empty")),
        ]);

        app.enter_right();
        assert_eq!(app.trail.len(), 1);

        app.go_left();
        assert!(app.trail.is_empty());

        app.move_selection(1);

        assert_eq!(app.pin_index, 1);
        assert!(app.trail.is_empty());
        assert_eq!(app.highlighted_path(), Some(tree.root.join("empty")));
        assert!(app.preview.as_ref().unwrap().entries.is_empty());
    }

    #[test]
    fn jump_to_pins_clears_the_trail() {
        let tree = tree();
        let mut app = app_with(vec![pin("root", &tree.root)]);

        app.enter_right();
        app.enter_right();
        app.enter_right();
        assert_eq!(app.trail.len(), 3);

        app.jump_to_pins();

        assert!(app.trail.is_empty());
        assert_eq!(app.highlighted_path(), Some(tree.root.clone()));
    }

    #[test]
    fn highlighted_path_is_correct_at_every_depth() {
        let tree = tree();
        let mut app = app_with(vec![pin("root", &tree.root)]);

        assert_eq!(app.highlighted_path(), Some(tree.root.clone()));

        app.enter_right();
        assert_eq!(app.highlighted_path(), Some(tree.root.join("a")));

        app.enter_right();
        assert_eq!(app.highlighted_path(), Some(tree.root.join("a/b")));

        app.enter_right();
        assert_eq!(app.highlighted_path(), Some(tree.root.join("a/b/c")));
    }

    #[test]
    fn right_on_an_empty_directory_does_nothing() {
        let tree = tree();
        let mut app = app_with(vec![
            pin("root", &tree.root),
            pin("empty", &tree.root.join("empty")),
        ]);

        app.move_selection(1);
        assert_eq!(app.highlighted_path(), Some(tree.root.join("empty")));

        app.enter_right();

        assert!(app.trail.is_empty());
        assert_eq!(app.highlighted_path(), Some(tree.root.join("empty")));
    }

    #[test]
    fn selection_clamps_and_does_not_wrap() {
        let tree = tree();
        let mut app = app_with(vec![
            pin("root", &tree.root),
            pin("empty", &tree.root.join("empty")),
        ]);

        app.move_selection(-1);
        assert_eq!(app.pin_index, 0);

        app.move_selection(100);
        assert_eq!(app.pin_index, 1);

        app.move_selection(1);
        assert_eq!(app.pin_index, 1);
    }

    #[test]
    fn moving_in_the_pin_column_resets_the_preview() {
        let tree = tree();
        let mut app = app_with(vec![
            pin("root", &tree.root),
            pin("empty", &tree.root.join("empty")),
        ]);

        app.move_selection(1);

        let preview = app.preview.as_ref().unwrap();
        assert_eq!(preview.dir, tree.root.join("empty"));
        assert!(preview.entries.is_empty());
    }

    #[test]
    fn toggling_hidden_shows_dot_directories_and_keeps_selection() {
        let tree = tree();
        let mut app = app_with(vec![pin("root", &tree.root)]);

        let preview = app.preview.as_ref().unwrap();
        assert_eq!(entry_names(preview), vec!["a", "empty"]);

        app.enter_right();
        app.enter_right();
        assert_eq!(app.trail.len(), 2);
        let selected_before: Vec<PathBuf> = app
            .trail
            .iter()
            .map(|column| column.entries[column.selected].path.clone())
            .collect();

        app.toggle_hidden();

        let shown = entry_names(app.preview.as_ref().unwrap());
        assert_eq!(shown, vec!["c"]);
        assert!(!shown.contains(&"note.txt"));

        let selected_after: Vec<PathBuf> = app
            .trail
            .iter()
            .map(|column| column.entries[column.selected].path.clone())
            .collect();
        assert_eq!(selected_before, selected_after);

        app.go_left();
        app.go_left();
        let pin_preview = app.preview.as_ref().unwrap();
        assert_eq!(entry_names(pin_preview), vec![".git", "a", "empty"]);

        app.toggle_hidden();
        assert_eq!(
            entry_names(app.preview.as_ref().unwrap()),
            vec!["a", "empty"]
        );
    }

    #[test]
    fn a_deleted_pin_is_not_usable_and_has_no_preview() {
        let tree = tree();
        let mut app = app_with(vec![pin("root", &tree.root)]);

        std::fs::remove_dir_all(&tree.root).unwrap();
        app.refresh_preview();

        assert!(!app.highlighted_usable());
        assert!(app.preview.is_none());

        app.enter_right();
        assert!(app.trail.is_empty());
    }

    #[test]
    fn no_pins_means_no_highlight_and_no_preview() {
        let mut app = app_with(Vec::new());

        assert_eq!(app.highlighted_path(), None);
        assert!(!app.highlighted_usable());
        assert!(app.preview.is_none());

        app.move_selection(1);
        assert!(app.preview.is_none());
    }

    #[test]
    fn enter_right_without_a_preview_does_nothing() {
        let mut app = app_with(Vec::new());

        app.enter_right();

        assert!(app.trail.is_empty());
    }
}
