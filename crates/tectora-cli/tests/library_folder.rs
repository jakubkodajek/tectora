//! Which jobs folder `import-job`, `export-job` and `mcp` work in, and what
//! they say when it cannot be had (hunt 2026-12-31 ERRJ-03, ERRJ-13).
//!
//! Every command runs with a home and a config folder of its own: the
//! user's settings and library are never read.

use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

use serde_json::{Value, json};
use tectora_core::store::Store;

/// The folders of one test, below the build's own temporary folder.
struct Place {
    root: PathBuf,
}

impl Place {
    fn new(name: &str) -> Self {
        let root = Path::new(env!("CARGO_TARGET_TMPDIR"))
            .join(format!("library-folder-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        for d in ["home", "config"] {
            std::fs::create_dir_all(root.join(d)).unwrap();
        }
        Self { root }
    }

    fn at(&self, rest: &str) -> PathBuf {
        self.root.join(rest)
    }

    fn settings_file(&self) -> PathBuf {
        self.at("config").join("settings.json")
    }

    /// `tectora` that sees nothing of the user's.
    fn tectora(&self) -> Command {
        let mut c = Command::new(env!("CARGO_BIN_EXE_tectora"));
        let home = self.at("home");
        c.env("HOME", &home)
            .env("USERPROFILE", &home)
            .env("APPDATA", self.at("config"))
            .env("LOCALAPPDATA", self.at("config"))
            .env("TECTORA_CONFIG_DIR", self.at("config"))
            .env_remove("XDG_CONFIG_HOME")
            .env_remove("XDG_DOCUMENTS_DIR")
            .env_remove("TECTORA_PROJECTS_DIR")
            .current_dir(&self.root);
        c
    }

    /// A library `name` whose only job is `house`, called `job`.
    fn library(&self, name: &str, job: &str) -> PathBuf {
        let dir = self.at(name);
        let store = Store::new(dir.clone()).unwrap();
        let mut p = tectora_core::examples::find("gable").unwrap().project();
        p.name = "house".into();
        let id = store.save(None, &p).unwrap();
        assert_eq!(id, "house");
        p.name = job.into();
        store.save(Some(id), &p).unwrap();
        dir
    }

    /// Everything below the home folder.
    fn in_home(&self) -> Vec<PathBuf> {
        (std::fs::read_dir(self.at("home")).unwrap())
            .map(|e| e.unwrap().path())
            .collect()
    }
}

impl Drop for Place {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

/// The JSON answer of a command that failed with exit 1: its error.
fn refusal(out: &Output) -> String {
    let v: Value = serde_json::from_slice(&out.stdout).unwrap_or_else(|e| panic!("{e}: {out:?}"));
    assert_eq!(out.status.code(), Some(1), "{v}");
    assert_eq!(v["ok"], false, "{v}");
    v["error"].as_str().unwrap().to_string()
}

fn answer(out: &Output) -> Value {
    assert_eq!(out.status.code(), Some(0), "{out:?}");
    serde_json::from_slice(&out.stdout).unwrap()
}

/// `text` names `path` exactly once.
fn names_once(text: &str, path: &Path) {
    let path = path.display().to_string();
    assert_eq!(text.matches(&path).count(), 1, "{path} in: {text}");
}

/// ERRJ-03: the default folder was used without a word, so a job went where
/// the app does not look, or another job of the same id was handed out.
#[test]
fn a_damaged_settings_file_stops_import_and_export_without_a_folder() {
    let p = Place::new("damaged");
    let lib = p.library("mine", "RIGHT job");
    let file = p.at("in.tectora");
    std::fs::copy(lib.join("house.tectora"), &file).unwrap();
    let good = json!({ "projects_dir": lib }).to_string();

    // A sound file: its folder is used.
    std::fs::write(p.settings_file(), &good).unwrap();
    let out = p
        .tectora()
        .args(["export-job", "house", "before"])
        .output()
        .unwrap();
    assert_eq!(answer(&out)["ok"], true);

    for damaged in [&good[..good.len() - 1], "", r#"{"projects_dir":"rel"}"#] {
        std::fs::write(p.settings_file(), damaged).unwrap();
        let jobs = || Store::at(lib.clone()).list().len();
        let before = jobs();
        for args in [
            vec!["export-job", "house", "after"],
            vec!["import-job", "in.tectora"],
        ] {
            let e = refusal(&p.tectora().args(&args).output().unwrap());
            names_once(&e, &p.settings_file());
            assert!(e.contains("settings file cannot be read"), "{e}");
            assert!(e.contains("nothing was done"), "{e}");
            assert!(e.contains("--dir"), "{e}");
        }
        assert!(!p.at("after.tectorajob").exists());
        assert_eq!(jobs(), before);
        assert_eq!(p.in_home(), Vec::<PathBuf>::new(), "no default library");
        assert_eq!(
            std::fs::read_to_string(p.settings_file()).unwrap(),
            damaged,
            "the file stays as it was"
        );
    }
}

#[test]
fn a_damaged_settings_file_does_not_matter_when_the_folder_is_named() {
    let p = Place::new("named");
    let lib = p.library("mine", "RIGHT job");
    std::fs::write(p.settings_file(), "{ not json").unwrap();
    let file = p.at("in.tectora");
    std::fs::copy(lib.join("house.tectora"), &file).unwrap();
    for (i, by_env) in [false, true].into_iter().enumerate() {
        let run = |args: &[&str]| {
            let mut c = p.tectora();
            c.args(args);
            if by_env {
                c.env("TECTORA_PROJECTS_DIR", &lib);
            } else {
                c.arg("--dir").arg(&lib);
            }
            answer(&c.output().unwrap())
        };
        let to = format!("out{i}");
        assert_eq!(run(&["export-job", "house", &to])["ok"], true);
        assert!(p.at(&format!("{to}.tectorajob")).is_file());
        assert_eq!(run(&["import-job", "in.tectora"])["name"], "RIGHT job");
        assert_eq!(Store::at(lib.clone()).list().len(), i + 2);
    }
    assert_eq!(p.in_home(), Vec::<PathBuf>::new());
}

/// ERRJ-13 (b): a mistyped folder was made, empty, and the job "not found".
#[test]
fn an_export_from_a_missing_folder_says_so_and_makes_none() {
    let p = Place::new("missing");
    let typo = p.at("tpyo").join("lib");
    let out = p
        .tectora()
        .args(["export-job", "house", "out", "--dir"])
        .arg(&typo)
        .output()
        .unwrap();
    let e = refusal(&out);
    names_once(&e, &typo);
    assert!(e.contains("does not exist"), "{e}");
    assert!(!p.at("tpyo").exists());

    // The folder of the settings, on a drive that is not connected.
    std::fs::write(
        p.settings_file(),
        json!({ "projects_dir": typo }).to_string(),
    )
    .unwrap();
    let e = refusal(
        &p.tectora()
            .args(["export-job", "house", "out"])
            .output()
            .unwrap(),
    );
    names_once(&e, &typo);
    assert!(!p.at("tpyo").exists());

    // An import may still make it.
    let lib = p.library("mine", "Job");
    let out = p
        .tectora()
        .arg("import-job")
        .arg(lib.join("house.tectora"))
        .arg("--dir")
        .arg(&typo)
        .output()
        .unwrap();
    assert_eq!(answer(&out)["name"], "Job");
    assert_eq!(Store::at(typo).list().len(), 1);
}

/// ERRJ-13 (a): "File exists (os error 17)" named no folder.
#[test]
fn a_jobs_folder_that_is_a_file_or_below_one_is_named() {
    let p = Place::new("file");
    let lib = p.library("mine", "Job");
    let file = p.at("in.tectora");
    std::fs::copy(lib.join("house.tectora"), &file).unwrap();
    let mut dirs = vec![file.clone(), file.join("lib")];
    // A place where no folder can be made (SES-12).
    if cfg!(target_os = "linux") {
        dirs.push("/proc/tectora-no-such-folder".into());
    }
    for dir in dirs {
        for args in [
            vec!["export-job", "house", "out"],
            vec!["import-job", "in.tectora"],
        ] {
            let out = p
                .tectora()
                .args(&args)
                .arg("--dir")
                .arg(&dir)
                .output()
                .unwrap();
            let e = refusal(&out);
            names_once(&e, &dir);
            assert!(e.contains("jobs folder"), "{e}");
        }
        let out = p
            .tectora()
            .args(["mcp", "--dir"])
            .arg(&dir)
            .stdin(Stdio::null())
            .output()
            .unwrap();
        assert_eq!(out.status.code(), Some(1));
        let e = String::from_utf8(out.stderr).unwrap();
        assert!(e.starts_with("tectora mcp: "), "{e}");
        names_once(&e, &dir);
    }
}

/// ERRJ-13 (c): a damaged file was not named, a missing one twice.
#[test]
fn a_file_that_cannot_be_read_is_named_once() {
    let p = Place::new("input");
    let newer = tectora_core::model::SCHEMA_VERSION + 1;
    for (name, text) in [
        ("cut.tectora", Some(r#"{"name":"#.to_string())),
        ("list.tectora", Some("[]".to_string())),
        (
            "newer.tectora",
            Some(format!(r#"{{"schema_version":{newer}}}"#)),
        ),
        // Read, and refused by the limits.
        (
            "far.tectora",
            Some(
                json!({ "parts": [{ "name": "a", "edges": [
                    { "start": { "x": 1e308, "y": 0 }, "pitch_deg": 40 },
                    { "start": { "x": 9, "y": 0 }, "pitch_deg": 40 },
                    { "start": { "x": 9, "y": 9 }, "pitch_deg": 40 },
                ]}]})
                .to_string(),
            ),
        ),
        ("folder.tectora", None),
        ("missing.tectora", None),
        ("cut.tectorajob", Some("PK".to_string())),
    ] {
        let path = p.at(name);
        match text {
            Some(t) => std::fs::write(&path, t).unwrap(),
            None if name.starts_with("folder") => std::fs::create_dir(&path).unwrap(),
            None => {}
        }
        for cmd in ["calc", "info", "import-job"] {
            let mut c = p.tectora();
            c.arg(cmd).arg(&path);
            if cmd == "import-job" {
                c.arg("--dir").arg(p.at("lib"));
            }
            let e = refusal(&c.output().unwrap());
            names_once(&e, &path);
        }
    }
}
