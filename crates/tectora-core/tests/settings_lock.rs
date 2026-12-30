//! `DATA-011` (review 2026-12-27 ARCH-001): the folder a settings change
//! names is checked and made before the settings lock is taken, so a drive
//! that answers slowly holds nobody else's change; under the lock the change
//! is applied to the file as it is then.
//!
//! The tests hold the lock themselves, as another Tectora would: what the
//! change does before it gets the lock is seen from outside.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant};

use serde_json::{Map, Value, json};
use tectora_core::settings::{Settings, SettingsError};

/// A folder of its own for one test, with a settings file in it.
struct Place {
    dir: PathBuf,
    path: PathBuf,
}

impl Place {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("tectora-lock-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let place = Place {
            path: dir.join("settings.json"),
            dir,
        };
        place.write(&Settings::default());
        place
    }

    /// The file as another process writes it.
    fn write(&self, s: &Settings) {
        fs::write(&self.path, serde_json::to_string(s).unwrap()).unwrap();
    }

    fn now(&self) -> Settings {
        Settings::load_from(&self.path)
    }

    fn lock_path(&self) -> PathBuf {
        self.path.with_extension("json.lock")
    }

    /// Holds the settings lock until dropped.
    fn hold(&self) -> fs::File {
        let f = fs::OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .open(self.lock_path())
            .unwrap();
        f.lock().expect("a file system with locks");
        f
    }
}

impl Drop for Place {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dir);
    }
}

type Answer = Result<(), SettingsError>;

/// Runs `change` as another thread.
fn started(change: impl FnOnce() -> Answer + Send + 'static) -> Receiver<Answer> {
    let (tx, rx) = channel();
    std::thread::spawn(move || {
        let _ = tx.send(change());
    });
    rx
}

fn answered(rx: &Receiver<Answer>) -> Answer {
    rx.recv_timeout(Duration::from_secs(10))
        .expect("the change hangs")
}

/// The user's change of the settings (`update_settings` of the app).
fn patching(place: &Place, patch: Value) -> Receiver<Answer> {
    let (path, in_use) = (place.path.clone(), place.dir.clone());
    started(move || Settings::update_patched_at(&path, Some(&in_use), &patch).map(|_| ()))
}

/// Waits until the folder is made while the lock is held.
fn made(dir: &Path) {
    let until = Instant::now() + Duration::from_millis(2500);
    while !dir.is_dir() {
        assert!(
            Instant::now() < until,
            "the folder is not made while another Tectora holds the lock"
        );
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// Waits until the folder is made and its check is over, so that the folder
/// can be removed: the check writes a probe file into the folder right after
/// making it, and a folder removed in between is one that cannot be written
/// to (seen on Windows). The check is over when the folder has stayed empty
/// for a quarter of a second.
fn checked(dir: &Path) {
    made(dir);
    let mut quiet = Instant::now();
    while quiet.elapsed() < Duration::from_millis(250) {
        if fs::read_dir(dir).unwrap().next().is_some() {
            quiet = Instant::now();
        }
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn a_folder_is_checked_before_the_lock_is_taken() {
    let place = Place::new("before");
    let jobs = place.dir.join("Zakázky/Nový Dům");
    let held = place.hold();
    let rx = patching(&place, json!({ "projects_dir": jobs }));
    checked(&jobs);
    // Under the lock it is only compared: gone again, it is not made anew.
    fs::remove_dir(&jobs).unwrap();
    drop(held);
    answered(&rx).unwrap();
    assert_eq!(place.now().projects_dir, Some(jobs.clone()));
    assert!(!jobs.exists(), "the folder was made under the lock");
}

/// The change is made to the file as it is under the lock, not as it was
/// when the folder was checked.
#[test]
fn a_change_made_while_the_folder_is_checked_is_kept() {
    let place = Place::new("kept");
    let jobs = place.dir.join("jobs");
    let held = place.hold();
    let rx = patching(
        &place,
        json!({ "projects_dir": jobs, "roof_defaults": { "pitch_deg": 33 } }),
    );
    made(&jobs);
    let mut other = place.now();
    other.locale = Some("de".into());
    other.roof_defaults.overhang = 0.7;
    place.write(&other);
    drop(held);
    answered(&rx).unwrap();
    let s = place.now();
    assert_eq!(s.projects_dir, Some(jobs));
    assert_eq!(s.roof_defaults.pitch_deg, 33.0);
    assert_eq!(s.roof_defaults.overhang, 0.7, "the other's change");
    assert_eq!(s.locale.as_deref(), Some("de"), "the other's change");
}

/// The folder may not be allowed any more by then: judged again.
#[test]
fn the_folders_are_judged_again_under_the_lock() {
    let place = Place::new("again");
    let library = place.dir.join("library");
    fs::create_dir_all(&library).unwrap();
    // In the own folders of the library the other change sets.
    let inbox = library.join(".files").join("inbox");
    let held = place.hold();
    let rx = patching(&place, json!({ "drawings_dir": inbox }));
    made(&inbox);
    let mut other = place.now();
    other.projects_dir = Some(library.clone());
    place.write(&other);
    drop(held);
    assert_eq!(answered(&rx).unwrap_err().code(), "folder_not_allowed");
    assert_eq!(place.now(), other, "nothing was changed");
}

#[test]
fn a_change_refused_for_its_folder_takes_no_lock() {
    let place = Place::new("refused");
    let file = place.dir.join("a file");
    fs::write(&file, "x").unwrap();
    let root = place.dir.ancestors().last().unwrap().to_path_buf();
    let before = fs::read(&place.path).unwrap();
    let cases = [
        (json!({ "projects_dir": file }), "not_a_folder"),
        (json!({ "drawings_dir": root }), "folder_not_allowed"),
        (json!({ "projects_dir": "jobs" }), "not_absolute"),
        (json!({ "theme": 7 }), "invalid_value"),
    ];
    for (patch, code) in &cases {
        let e = Settings::update_patched_at(&place.path, Some(&place.dir), patch).unwrap_err();
        assert_eq!(e.code(), *code, "{patch}: {e:?}");
        assert!(!place.lock_path().exists(), "{patch}: it took the lock");
    }
    // So it is answered while another Tectora holds it, too.
    let _held = place.hold();
    for (patch, code) in cases {
        let e = answered(&patching(&place, patch.clone())).unwrap_err();
        assert_eq!(e.code(), code, "{patch}: {e:?}");
    }
    assert!(fs::read(&place.path).unwrap() == before);
}

#[test]
fn a_change_of_a_folder_ends_with_busy_too() {
    let place = Place::new("busy");
    let before = fs::read(&place.path).unwrap();
    let _held = place.hold();
    let rx = patching(&place, json!({ "projects_dir": place.dir.join("jobs") }));
    assert_eq!(answered(&rx).unwrap_err().code(), "busy");
    assert!(fs::read(&place.path).unwrap() == before);
}

/// The settings with an AI's request to move the jobs folder to `to`, and
/// what the dialog shows of it.
fn asking(s: &Settings, to: &Path) -> (Settings, Map<String, Value>) {
    let (s, asked) = s
        .patched_by_ai(&json!({ "projects_dir": to }), "Claude", "move")
        .unwrap();
    assert!(asked);
    let shown = s.folder_request.clone().unwrap().changes;
    (s, shown)
}

fn answering(place: &Place, shown: &Map<String, Value>, allow: bool) -> Receiver<Answer> {
    let (path, shown) = (place.path.clone(), shown.clone());
    started(move || Settings::update_folder_answer_at(&path, &shown, allow).map(|_| ()))
}

#[test]
fn an_allowed_folder_request_makes_its_folder_before_the_lock() {
    let place = Place::new("answer");
    let one = place.dir.join("one");
    let (s, shown) = asking(&place.now(), &one);
    place.write(&s);
    let held = place.hold();
    let rx = answering(&place, &shown, true);
    checked(&one);
    fs::remove_dir(&one).unwrap();
    drop(held);
    answered(&rx).unwrap();
    assert_eq!(place.now().projects_dir, Some(one.clone()));
    assert_eq!(place.now().folder_request, None, "answered");
    assert!(!one.exists(), "the folder was made under the lock");
}

/// A request replaced after its folder was made is not answered (ARCH-005).
#[test]
fn a_folder_request_replaced_before_the_lock_is_not_answered() {
    let place = Place::new("replaced");
    let (one, two) = (place.dir.join("one"), place.dir.join("two"));
    let (first, shown) = asking(&place.now(), &one);
    place.write(&first);
    let held = place.hold();
    let rx = answering(&place, &shown, true);
    made(&one);
    let (second, _) = asking(&first, &two);
    place.write(&second);
    drop(held);
    answered(&rx).unwrap();
    assert_eq!(place.now(), second, "not moved, and two still waits");
    assert!(!two.exists());
}

/// A request that is another one already, or that the user denies, makes no
/// folder at all.
#[test]
fn a_denied_or_outdated_folder_request_makes_no_folder() {
    let place = Place::new("denied");
    let (one, two) = (place.dir.join("one"), place.dir.join("two"));
    let (first, shown_one) = asking(&place.now(), &one);
    let (second, shown_two) = asking(&first, &two);
    place.write(&second);
    answered(&answering(&place, &shown_one, true)).unwrap();
    assert_eq!(place.now(), second, "two still waits");
    answered(&answering(&place, &shown_two, false)).unwrap();
    assert_eq!(place.now().folder_request, None, "denied");
    assert_eq!(place.now().projects_dir, None);
    assert!(!one.exists() && !two.exists());
}

/// Only the user's own save writes over a damaged file (ERR-301, CODE-001).
#[test]
fn a_damaged_file_is_replaced_by_the_users_own_change_only() {
    let place = Place::new("damaged");
    let (_, shown) = asking(&Settings::default(), &place.dir.join("one"));
    let bad = "{ not json";
    fs::write(&place.path, bad).unwrap();
    let r = Settings::update_patched_at(&place.path, None, &json!({ "locale": "de" }));
    assert_eq!(r.unwrap_err().code(), "settings_unreadable");
    let r = Settings::update_folder_answer_at(&place.path, &shown, true);
    assert_eq!(r.unwrap_err().code(), "settings_unreadable");
    assert_eq!(fs::read_to_string(&place.path).unwrap(), bad);
    assert!(!place.dir.join("one").exists());
    answered(&patching(&place, json!({ "locale": "de" }))).unwrap();
    assert_eq!(place.now().locale.as_deref(), Some("de"));
    assert_eq!(place.now().projects_dir, Some(place.dir.clone()), "in use");
}
