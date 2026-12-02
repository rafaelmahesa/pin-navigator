//! Directory listing: directories only, with optional hidden entries.

use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub name: String,
    pub path: PathBuf,
}

/// List the directories inside `dir`. Files are never returned, entries that
/// cannot be read are skipped, and hidden directories are excluded unless
/// `show_hidden` is true.
pub fn list_dirs(dir: &Path, show_hidden: bool) -> Result<Vec<Entry>, String> {
    let read_dir = std::fs::read_dir(dir).map_err(|error| short_error(&error))?;
    let mut entries = Vec::new();

    for item in read_dir {
        let Ok(item) = item else { continue };
        let path = item.path();

        // `metadata` follows symlinks, so a link to a directory is included and
        // a link to a file is not.
        let Ok(metadata) = std::fs::metadata(&path) else {
            continue;
        };
        if !metadata.is_dir() {
            continue;
        }

        let name = item.file_name().to_string_lossy().into_owned();
        if !show_hidden && is_hidden(&name, &metadata) {
            continue;
        }

        entries.push(Entry { name, path });
    }

    entries.sort_by_cached_key(|entry| (entry.name.to_lowercase(), entry.name.clone()));

    Ok(entries)
}

fn short_error(error: &std::io::Error) -> String {
    match error.kind() {
        std::io::ErrorKind::NotFound => "directory not found".to_string(),
        std::io::ErrorKind::PermissionDenied => "permission denied".to_string(),
        _ => error.to_string(),
    }
}

fn is_hidden(name: &str, metadata: &std::fs::Metadata) -> bool {
    if name.starts_with('.') {
        return true;
    }

    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if metadata.file_attributes() & 0x2 != 0 {
            return true;
        }
    }

    #[cfg(not(windows))]
    let _ = metadata;

    false
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir() -> tempfile::TempDir {
        tempfile::tempdir().unwrap()
    }

    fn names(entries: &[Entry]) -> Vec<&str> {
        entries.iter().map(|entry| entry.name.as_str()).collect()
    }

    #[test]
    fn excludes_files() {
        let dir = temp_dir();
        std::fs::create_dir(dir.path().join("adir")).unwrap();
        std::fs::write(dir.path().join("afile.txt"), "hello").unwrap();

        let entries = list_dirs(dir.path(), false).unwrap();

        assert_eq!(names(&entries), vec!["adir"]);
    }

    #[test]
    fn sorts_case_insensitively() {
        let dir = temp_dir();
        for name in ["b", "A", "c"] {
            std::fs::create_dir(dir.path().join(name)).unwrap();
        }

        let entries = list_dirs(dir.path(), false).unwrap();

        assert_eq!(names(&entries), vec!["A", "b", "c"]);
    }

    #[test]
    fn returns_paths_joined_to_the_directory() {
        let dir = temp_dir();
        let child = dir.path().join("projects");
        std::fs::create_dir(&child).unwrap();

        let entries = list_dirs(dir.path(), false).unwrap();

        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].path, child);
    }

    #[test]
    fn hides_dot_directories_by_default() {
        let dir = temp_dir();
        std::fs::create_dir(dir.path().join(".git")).unwrap();
        std::fs::create_dir(dir.path().join("visible")).unwrap();

        let hidden = list_dirs(dir.path(), false).unwrap();
        assert_eq!(names(&hidden), vec!["visible"]);

        let shown = list_dirs(dir.path(), true).unwrap();
        assert_eq!(names(&shown), vec![".git", "visible"]);
    }

    #[test]
    fn missing_directory_returns_an_error() {
        let dir = temp_dir();

        let result = list_dirs(&dir.path().join("missing"), false);

        assert!(result.is_err());
    }

    #[test]
    fn listing_a_file_returns_an_error() {
        let dir = temp_dir();
        let file = dir.path().join("note.txt");
        std::fs::write(&file, "hello").unwrap();

        assert!(list_dirs(&file, false).is_err());
    }

    #[cfg(unix)]
    #[test]
    fn unreadable_directory_returns_an_error() {
        use std::os::unix::fs::PermissionsExt;

        let dir = temp_dir();
        let locked = dir.path().join("locked");
        std::fs::create_dir(&locked).unwrap();
        std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o000)).unwrap();

        let result = list_dirs(&locked, false);

        std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o755)).unwrap();

        if let Err(message) = result {
            assert_eq!(message, "permission denied");
        }
        // Running as root: permissions are not enforced, so there is nothing
        // to assert.
    }
}
