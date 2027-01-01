//! The jobs folder the app works in, and the chosen one it could not open.
//!
//! A chosen folder that is gone at start (an unplugged disk, a network drive)
//! must not keep the app from starting: it opens the built-in folder instead
//! and says so, in a start-up warning and in Settings (HOME-05). Until the
//! user chooses a folder again, the app stays where it is.

use std::path::{Path, PathBuf};

use serde_json::{Value, json};
use tectora_core::settings::{self, Settings};
use tectora_core::store::Store;

use crate::error::AppError;

/// The chosen jobs folder the app could not open at start.
#[derive(Debug, Clone, PartialEq)]
pub struct Unreachable {
    pub chosen: PathBuf,
    /// The operating system's reason.
    pub reason: String,
}

/// The library the app starts with.
pub struct Opened {
    pub store: Store,
    /// Set when `store` is not the chosen folder.
    pub unreachable: Option<Unreachable>,
}

/// Opens the `chosen` jobs folder, or `builtin` when that fails. `Err`: why
/// neither opens.
pub fn open(chosen: PathBuf, builtin: PathBuf) -> Result<Opened, (std::io::Error, std::io::Error)> {
    let first = match Store::new(chosen.clone()) {
        Ok(store) => {
            return Ok(Opened {
                store,
                unreachable: None,
            });
        }
        Err(e) => e,
    };
    match Store::new(builtin) {
        Ok(store) => Ok(Opened {
            store,
            unreachable: Some(Unreachable {
                chosen,
                reason: first.to_string(),
            }),
        }),
        Err(second) => Err((first, second)),
    }
}

impl Opened {
    /// Whether this is a first start, whose empty library gets the example
    /// jobs. Not in a folder the user did not choose: the chosen one could
    /// not be opened, or the settings that name it are damaged (ERR-005).
    pub fn first_start(&self, settings_damaged: bool) -> bool {
        self.unreachable.is_none() && !settings_damaged && self.store.list().is_empty()
    }
}

impl Unreachable {
    /// Whether the settings still name the folder that could not be opened
    /// while the app works in `in_use`: no longer once another folder is
    /// chosen, or this one again and it opens.
    pub fn stands(&self, settings: &Settings, in_use: &Path) -> bool {
        self.names(&settings.projects_dir(), in_use)
    }

    fn names(&self, chosen: &Path, in_use: &Path) -> bool {
        chosen == self.chosen && in_use != self.chosen
    }

    /// The start-up warning, naming both folders.
    pub fn warning(&self, in_use: &Path) -> AppError {
        let mut e = AppError::new("projects_dir_unreachable").detail(format!(
            "{}: {}; using {}",
            self.chosen.display(),
            self.reason,
            in_use.display()
        ));
        e.id = Some(self.chosen.display().to_string());
        e.in_use = Some(in_use.display().to_string());
        e
    }

    /// `view` (`Settings::describe`) as the app shows it while this stands:
    /// `effective.projects_dir` is the folder in use, and
    /// `effective.projects_dir_unreachable` the chosen one.
    pub fn shown_in(&self, mut view: Value, in_use: &Path) -> Value {
        let e = &mut view["effective"];
        let named = e["projects_dir"].as_str().map(PathBuf::from);
        if named.is_some_and(|dir| self.names(&dir, in_use)) {
            e["projects_dir"] = json!(in_use.display().to_string());
            e["projects_dir_unreachable"] = json!(self.chosen.display().to_string());
        }
        view
    }
}

/// The folder "Open folder" shows, ready to be shown; an error is a code of
/// `settings.err.<code>`. The jobs folder is `library`, the one in use, which
/// `get_settings` names too (FOLDER-01), and is never made anew: an empty
/// folder in its place would hide that the jobs are elsewhere.
pub fn to_show(which: &str, library: &Path, settings: &Settings) -> Result<PathBuf, &'static str> {
    let dir = match which {
        "projects" if library.is_dir() => return Ok(library.to_path_buf()),
        "projects" => return Err("not_writable"),
        "drawings" => settings.drawings_dir(),
        "settings" => settings::config_dir(),
        _ => return Err("invalid_value"),
    };
    std::fs::create_dir_all(&dir).map_err(|_| "not_writable")?;
    Ok(dir)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A scratch folder of its own, removed at the end.
    struct Scratch(PathBuf);

    impl Scratch {
        fn new(name: &str) -> Self {
            let dir = std::env::temp_dir().join(format!(
                "tectora-folder-{name}-{}-{}",
                std::process::id(),
                tectora_core::store::now_ms()
            ));
            std::fs::create_dir_all(&dir).unwrap();
            Self(dir)
        }

        /// A folder that cannot be opened on any system: it lies in a file.
        fn unreachable(&self) -> PathBuf {
            std::fs::write(self.0.join("file"), "x").unwrap();
            self.0.join("file").join("Jobs")
        }
    }

    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn choosing(dir: &Path) -> Settings {
        Settings {
            projects_dir: Some(dir.to_path_buf()),
            ..Settings::default()
        }
    }

    #[test]
    fn a_chosen_folder_that_opens_is_the_one_in_use() {
        let s = Scratch::new("opens");
        let opened = open(s.0.join("chosen"), s.0.join("builtin")).ok().unwrap();
        assert_eq!(opened.store.dir, s.0.join("chosen"));
        assert_eq!(opened.unreachable, None);
        assert!(opened.first_start(false));
        assert!(!opened.first_start(true), "damaged settings (ERR-005)");
        assert!(!s.0.join("builtin").exists());
    }

    #[test]
    fn a_folder_opened_in_place_of_the_chosen_one_is_told_and_gets_no_examples() {
        let s = Scratch::new("fallback");
        let (chosen, builtin) = (s.unreachable(), s.0.join("builtin"));
        let opened = open(chosen.clone(), builtin.clone()).ok().unwrap();
        assert_eq!(opened.store.dir, builtin);
        assert!(!opened.first_start(false));
        let warning = opened.unreachable.unwrap().warning(&builtin);
        assert_eq!(warning.code, "projects_dir_unreachable");
        assert_eq!(warning.id, Some(chosen.display().to_string()));
        assert_eq!(warning.in_use, Some(builtin.display().to_string()));
    }

    #[test]
    fn neither_folder_opening_gives_both_reasons() {
        let s = Scratch::new("neither");
        assert!(open(s.unreachable(), s.unreachable()).is_err());
    }

    #[test]
    fn the_unreachable_folder_stands_until_a_folder_is_chosen() {
        let (chosen, in_use) = (Path::new("/gone/Jobs"), Path::new("/home/Tectora"));
        let gone = Unreachable {
            chosen: chosen.into(),
            reason: "gone".into(),
        };
        assert!(gone.names(chosen, in_use));
        assert!(!gone.names(in_use, in_use), "the folder in use was chosen");
        assert!(
            !gone.names(chosen, chosen),
            "it was chosen again and opened"
        );
        assert!(!gone.names(Path::new("/other"), in_use));
    }

    #[test]
    fn settings_show_the_folder_in_use_and_the_unreachable_one() {
        let (chosen, in_use) = (Path::new("/gone/Jobs"), Path::new("/home/Tectora"));
        let gone = Unreachable {
            chosen: chosen.into(),
            reason: "gone".into(),
        };
        let view = |dir: &Path| json!({ "effective": { "projects_dir": dir } });
        let shown = gone.shown_in(view(chosen), in_use);
        assert_eq!(
            shown["effective"],
            json!({ "projects_dir": in_use, "projects_dir_unreachable": chosen })
        );
        // Another folder chosen meanwhile, or a damaged file, whose view
        // names the folder in use already.
        for dir in [Path::new("/other"), in_use] {
            assert_eq!(gone.shown_in(view(dir), in_use), view(dir));
        }
    }

    #[test]
    fn open_folder_shows_the_jobs_folder_in_use_not_the_one_in_the_settings() {
        let s = Scratch::new("show");
        let library = s.0.join("in-use");
        std::fs::create_dir_all(&library).unwrap();
        let settings = choosing(&s.0.join("other"));
        assert_eq!(to_show("projects", &library, &settings), Ok(library));
        assert!(!s.0.join("other").exists(), "nothing is made");
        // A folder that went away is not made anew, empty.
        let gone = s.0.join("gone");
        assert_eq!(to_show("projects", &gone, &settings), Err("not_writable"));
        assert!(!gone.exists());
        assert_eq!(to_show("etc", &gone, &settings), Err("invalid_value"));
    }
}
