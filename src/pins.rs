//! Pin storage: load, save, add, and remove pinned directories.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

/// Environment variable that overrides the pins file path. Testing hook only.
pub const CONFIG_PATH_ENV: &str = "PIN_NAVIGATOR_CONFIG";

const FILE_VERSION: u32 = 1;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pin {
    pub name: String,
    pub path: PathBuf,
}

#[derive(Debug, Serialize, Deserialize)]
struct PinFile {
    version: u32,
    pins: Vec<Pin>,
}

/// Location of the pins file: the override variable, or the OS config directory.
pub fn config_path() -> Result<PathBuf, String> {
    if let Some(override_path) = std::env::var_os(CONFIG_PATH_ENV) {
        let path = PathBuf::from(override_path);
        if !path.as_os_str().is_empty() {
            return Ok(path);
        }
    }

    dirs::config_dir()
        .map(|dir| dir.join("pin-navigator").join("pins.json"))
        .ok_or_else(|| "Could not determine the config directory".to_string())
}

/// Read the pins file. A missing file is an empty list; a parse failure is an
/// error that names the file and leaves it untouched.
pub fn load(path: &Path) -> Result<Vec<Pin>, String> {
    let text = match std::fs::read_to_string(path) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => {
            return Err(format!(
                "Could not read pins file {}: {error}",
                path.display()
            ));
        }
    };

    let file: PinFile = serde_json::from_str(&text)
        .map_err(|error| format!("Could not parse pins file {}: {error}", path.display()))?;

    if file.version != FILE_VERSION {
        return Err(format!(
            "Unsupported pins file version {} in {}",
            file.version,
            path.display()
        ));
    }

    Ok(file.pins)
}

/// Write the pins file atomically: write `pins.json.tmp`, then rename it over
/// the target.
pub fn save(path: &Path, pins: &[Pin]) -> Result<(), String> {
    let file = PinFile {
        version: FILE_VERSION,
        pins: pins.to_vec(),
    };
    let text = serde_json::to_string_pretty(&file)
        .map_err(|error| format!("Could not serialize pins: {error}"))?;

    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        std::fs::create_dir_all(parent).map_err(|error| {
            format!(
                "Could not create config directory {}: {error}",
                parent.display()
            )
        })?;
    }

    let tmp = tmp_path(path);
    if let Err(error) = std::fs::write(&tmp, text.as_bytes()) {
        let _ = std::fs::remove_file(&tmp);
        return Err(format!("Could not write {}: {error}", tmp.display()));
    }

    std::fs::rename(&tmp, path).map_err(|error| {
        let _ = std::fs::remove_file(&tmp);
        format!("Could not replace {}: {error}", path.display())
    })
}

/// Add a pin. The input must be an absolute path to an existing directory that
/// is not already pinned. Returns the new pin's index.
pub fn add_pin(pins: &mut Vec<Pin>, input: &str) -> Result<usize, String> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return Err("Enter a path".to_string());
    }

    let expanded = expand_home(trimmed);
    if !expanded.is_absolute() {
        return Err("Use an absolute path".to_string());
    }

    let canonical =
        dunce::canonicalize(&expanded).map_err(|_| "Directory not found".to_string())?;
    if !canonical.is_dir() {
        return Err("Not a directory".to_string());
    }

    if pins.iter().any(|pin| same_path(&pin.path, &canonical)) {
        return Err("Already pinned".to_string());
    }

    pins.push(Pin {
        name: pin_name(&canonical),
        path: canonical,
    });

    Ok(pins.len() - 1)
}

/// Remove the pin at `index`. Out-of-range indexes are ignored.
pub fn remove_pin(pins: &mut Vec<Pin>, index: usize) {
    if index < pins.len() {
        pins.remove(index);
    }
}

fn expand_home(input: &str) -> PathBuf {
    let rest = if input == "~" {
        Some("")
    } else {
        input
            .strip_prefix("~/")
            .or_else(|| input.strip_prefix("~\\"))
    };

    match rest {
        Some(rest) => match dirs::home_dir() {
            Some(home) => home.join(rest),
            None => PathBuf::from(input),
        },
        None => PathBuf::from(input),
    }
}

fn same_path(left: &Path, right: &Path) -> bool {
    #[cfg(windows)]
    {
        left.to_string_lossy().to_lowercase() == right.to_string_lossy().to_lowercase()
    }
    #[cfg(not(windows))]
    {
        left == right
    }
}

fn pin_name(path: &Path) -> String {
    path.file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.display().to_string())
}

fn tmp_path(path: &Path) -> PathBuf {
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(".tmp");
    PathBuf::from(tmp)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir() -> tempfile::TempDir {
        tempfile::tempdir().unwrap()
    }

    fn path_string(path: &Path) -> String {
        path.to_string_lossy().into_owned()
    }

    #[test]
    fn missing_file_loads_as_empty() {
        let dir = temp_dir();
        let pins = load(&dir.path().join("pins.json")).unwrap();
        assert!(pins.is_empty());
    }

    #[test]
    fn corrupt_file_errors_and_is_unchanged() {
        let dir = temp_dir();
        let path = dir.path().join("pins.json");
        let bad = "{ not json";
        std::fs::write(&path, bad).unwrap();

        let error = load(&path).unwrap_err();
        assert!(error.contains("pins.json"));
        assert_eq!(std::fs::read_to_string(&path).unwrap(), bad);
    }

    #[test]
    fn save_then_load_round_trips() {
        let dir = temp_dir();
        let path = dir.path().join("pins.json");
        let pins = vec![
            Pin {
                name: "projects".to_string(),
                path: PathBuf::from(r"C:\work\projects"),
            },
            Pin {
                name: "docs".to_string(),
                path: PathBuf::from(r"C:\work\docs"),
            },
        ];

        save(&path, &pins).unwrap();

        assert_eq!(load(&path).unwrap(), pins);
    }

    #[test]
    fn saving_twice_replaces_the_file() {
        let dir = temp_dir();
        let path = dir.path().join("pins.json");
        let first = Pin {
            name: "first".to_string(),
            path: PathBuf::from(r"C:\first"),
        };
        let second = Pin {
            name: "second".to_string(),
            path: PathBuf::from(r"C:\second"),
        };

        save(&path, std::slice::from_ref(&first)).unwrap();
        save(&path, std::slice::from_ref(&second)).unwrap();

        assert_eq!(load(&path).unwrap(), vec![second]);
        assert!(!tmp_path(&path).exists());
    }

    #[test]
    fn saved_file_uses_the_versioned_format() {
        let dir = temp_dir();
        let path = dir.path().join("pins.json");
        let pin = Pin {
            name: "projects".to_string(),
            path: PathBuf::from(r"C:\work\projects"),
        };

        save(&path, std::slice::from_ref(&pin)).unwrap();

        let text = std::fs::read_to_string(&path).unwrap();
        let value: serde_json::Value = serde_json::from_str(&text).unwrap();
        assert_eq!(value["version"], 1);
        assert_eq!(value["pins"][0]["name"], "projects");
    }

    #[test]
    fn adds_an_existing_directory() {
        let dir = temp_dir();
        let target = dir.path().join("projects");
        std::fs::create_dir(&target).unwrap();
        let mut pins = Vec::new();

        let index = add_pin(&mut pins, &path_string(&target)).unwrap();

        assert_eq!(index, 0);
        assert_eq!(pins.len(), 1);
        assert_eq!(pins[0].name, "projects");
        assert_eq!(pins[0].path, dunce::canonicalize(&target).unwrap());
    }

    #[test]
    fn rejects_empty_input() {
        let mut pins = Vec::new();
        assert_eq!(add_pin(&mut pins, "   ").unwrap_err(), "Enter a path");
    }

    #[test]
    fn rejects_a_relative_path() {
        let mut pins = Vec::new();
        assert_eq!(
            add_pin(&mut pins, "relative/dir").unwrap_err(),
            "Use an absolute path"
        );
    }

    #[test]
    fn rejects_a_missing_path() {
        let dir = temp_dir();
        let missing = dir.path().join("missing");
        let mut pins = Vec::new();

        assert_eq!(
            add_pin(&mut pins, &path_string(&missing)).unwrap_err(),
            "Directory not found"
        );
    }

    #[test]
    fn rejects_a_file() {
        let dir = temp_dir();
        let file = dir.path().join("note.txt");
        std::fs::write(&file, "hello").unwrap();
        let mut pins = Vec::new();

        assert_eq!(
            add_pin(&mut pins, &path_string(&file)).unwrap_err(),
            "Not a directory"
        );
    }

    #[test]
    fn rejects_a_duplicate() {
        let dir = temp_dir();
        let target = dir.path().join("projects");
        std::fs::create_dir(&target).unwrap();
        let mut pins = Vec::new();
        let input = path_string(&target);

        add_pin(&mut pins, &input).unwrap();

        assert_eq!(add_pin(&mut pins, &input).unwrap_err(), "Already pinned");
        assert_eq!(pins.len(), 1);
    }

    #[cfg(windows)]
    #[test]
    fn duplicate_detection_ignores_case_on_windows() {
        let dir = temp_dir();
        let target = dir.path().join("projects");
        std::fs::create_dir(&target).unwrap();
        let mut pins = Vec::new();
        let lower = path_string(&target);

        add_pin(&mut pins, &lower).unwrap();

        let upper = lower.to_uppercase();
        assert_eq!(add_pin(&mut pins, &upper).unwrap_err(), "Already pinned");
    }

    #[test]
    fn removes_a_pin() {
        let mut pins = vec![
            Pin {
                name: "first".to_string(),
                path: PathBuf::from(r"C:\first"),
            },
            Pin {
                name: "second".to_string(),
                path: PathBuf::from(r"C:\second"),
            },
        ];

        remove_pin(&mut pins, 0);

        assert_eq!(pins.len(), 1);
        assert_eq!(pins[0].name, "second");
    }

    #[test]
    fn removing_an_out_of_range_index_is_ignored() {
        let mut pins = vec![Pin {
            name: "only".to_string(),
            path: PathBuf::from(r"C:\only"),
        }];

        remove_pin(&mut pins, 5);

        assert_eq!(pins.len(), 1);
    }

    #[test]
    fn expands_tilde_to_the_home_directory() {
        let Some(home) = dirs::home_dir() else {
            return;
        };

        assert_eq!(expand_home("~"), home);
        assert_eq!(expand_home("~/projects"), home.join("projects"));
        assert_eq!(expand_home("~\\projects"), home.join("projects"));
    }
}
