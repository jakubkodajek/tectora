//! Project library: one `.tectora` JSON file per design in a plain folder,
//! so the CLI, MCP server and the app can all read and write the same files.
//!
//! Every save made through [`Store::save_as`] is also recorded in an
//! activity log (`.activity/<id>.jsonl`) together with the previous version,
//! so the app can show who changed what and revert it. AI agents publish
//! what they are doing right now in `.activity/live.json`. How far the user
//! has reviewed (accepted) the agents' changes is kept in
//! `.activity/<id>.review.json`, so the app and the agents see the same state;
//! while AI changes wait, the job as the user last settled it is kept in
//! `.activity/<id>.baseline.json` (the review's baseline, [`baseline`],
//! ADR 0007).

use std::collections::HashMap;
use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::diff::{Change, diff};
use crate::model::{JobInfo, Project};
use crate::roof;

mod baseline;
pub use baseline::{Baseline, Replaced};

mod activity;
mod check;
mod check_user;
mod error;
mod files;
mod fsio;
mod ids;
pub mod jobrules;
mod live;
mod recalc;
mod revert;
mod review;
mod save;
mod summary;
#[cfg(test)]
mod test_hooks;
#[cfg(test)]
mod tests;
mod trash;
mod version;

pub use activity::*;
pub use check::*;
pub use error::*;
pub use files::*;
pub use fsio::*;
pub use ids::*;
pub use live::*;
pub use recalc::*;
pub use revert::*;
pub use review::*;
pub use save::*;
pub use summary::*;
#[cfg(test)]
use test_hooks::*;
pub use trash::*;
pub use version::*;

pub const EXTENSION: &str = "tectora";
pub const ACTIVITY_DIR: &str = ".activity";
pub const LIVE_FILE: &str = "live.json";
/// Files attached to a job (drawings, photos), in `.files/<id>/`.
pub const FILES_DIR: &str = ".files";
/// The actor name used for edits made in the desktop app.
pub const USER_ACTOR: &str = "user";
/// Actor of the change-log entries Tectora writes itself (a stored result
/// recalculated by a corrected calculation): neither the user nor an AI,
/// so such an entry neither ends nor joins a pending AI review.
pub const ENGINE_ACTOR: &str = "tectora";
/// What an entry by [`ENGINE_ACTOR`] in a received bundle's change log is
/// renamed to: the sender wrote it, not this Tectora, so it is never shown
/// or trusted as the engine's own (audit 2026-11-22 ARCH-802). The app
/// knows the name (`types.ts`).
pub const RECEIVED_ENGINE_ACTOR: &str = "tectora (received)";
/// What the sender's own entries (by [`USER_ACTOR`]) in a received
/// bundle's change log are renamed to: the colleague who sent the job made
/// them, not the user who imported it (audit 2026-11-24 UX-1801). Read as
/// a user's entry for what it did (a revert, a put-back of the offer's
/// figures), never as this user's review decision. The app knows the name
/// (`types.ts`).
pub const RECEIVED_USER_ACTOR: &str = "user (received)";
/// The actor names only Tectora itself writes: a name from outside (an
/// MCP client's, a received bundle's entry) that reads as one of them is
/// renamed, or its change would skip the user's review (HUNTIO-003, audit
/// 2026-11-23 ARCH-901). One list for every such check; the app's copy
/// (`types.ts`) is compared with it by `actors.test.ts`.
pub const RESERVED_ACTORS: [&str; 4] = [
    USER_ACTOR,
    ENGINE_ACTOR,
    RECEIVED_ENGINE_ACTOR,
    RECEIVED_USER_ACTOR,
];

/// The reserved actor ([`RESERVED_ACTORS`]) `name` reads as, compared as
/// a written entry's actor is (control and invisible characters taken
/// out, trimmed, ASCII case ignored); `None` for any other name.
pub fn reserved_actor(name: &str) -> Option<&'static str> {
    let clean = crate::edit::clean_line(name, crate::edit::MAX_ACTOR_CHARS);
    let clean = clean.trim();
    RESERVED_ACTORS
        .into_iter()
        .find(|r| clean.eq_ignore_ascii_case(r))
}

/// Whether `name` reads as one of [`RESERVED_ACTORS`].
pub fn is_reserved_actor(name: &str) -> bool {
    reserved_actor(name).is_some()
}
// How long the store waits for a lock another process holds (`DATA-002`).
// These two are all there is: nothing in the store waits without an end.

/// The short wait: of the recalculation on open, before the job opens as it
/// is (audit 2026-11-22 ERR-803), and of the user's short actions (Revert,
/// Accept, the answer to a finding), before they answer `busy` (audit
/// 2026-11-23 ERR-1002) [no source: a save of an ordinary job holds the lock
/// for well under a second].
const REFRESH_LOCK_WAIT: std::time::Duration = std::time::Duration::from_secs(3);
/// The write wait: of every other route that takes a job's or the library's
/// lock (saves, deletes, restores, copies, imports, files, the check
/// session), before it answers `busy`. Longer, as the holder may be a save
/// that calculates a large roof: 2.6 to 3 s measured for a job at the limits
/// (hunt 2026-12-31, WR-08).
const WRITE_LOCK_WAIT: std::time::Duration = std::time::Duration::from_secs(10);
/// Activity entries kept per project (each holds a full previous version).
pub(crate) const ACTIVITY_KEEP: usize = 50;
/// Deleted jobs and removed attachments, one folder per deletion
/// (`.trash/<entry>/`), so a delete by mistake or by an AI client can be
/// undone ([`Store::restore`]).
pub const TRASH_DIR: &str = ".trash";
/// What was deleted, by whom and why, in each trash folder.
const TRASH_INFO: &str = "deleted.json";
/// Trash folders older than this are removed for good on the next delete.
pub const TRASH_KEEP_DAYS: u64 = 30;
/// Most files of one name a job keeps (`plan.pdf`, `plan (2).pdf`, …).
const MAX_SAME_NAME: usize = 10_000;
/// Largest file attached from disk, bytes (as in a job bundle).
pub const MAX_ATTACHMENT: u64 = 256 * 1024 * 1024;

pub fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

/// The library folder: `TECTORA_PROJECTS_DIR`, then the folder chosen in
/// the app settings, then `Documents/Tectora`, also when the settings file
/// cannot be read. For the app's start only, which tells the user; all else
/// opens the library with [`Store::open_default`].
pub fn default_dir() -> PathBuf {
    crate::settings::Settings::load().projects_dir()
}

/// [`default_dir`], or `settings_unreadable` while the settings file cannot
/// be read and `TECTORA_PROJECTS_DIR` names no folder: the built-in folder
/// is then not the user's, and a job of the same id there is another job
/// (ERR-005, hunt 2026-12-31 ERRJ-03).
fn default_dir_checked() -> Result<PathBuf, FileError> {
    if let Some(dir) = crate::settings::env_projects_dir() {
        return Ok(dir);
    }
    match crate::settings::Settings::load_checked() {
        (settings, None) => Ok(settings.projects_dir()),
        (_, Some(e)) => Err(FileError::new(
            "settings_unreadable",
            format!(
                "the Tectora settings file cannot be read ({e}), so the jobs folder the app shows is not known; nothing was done"
            ),
        )),
    }
}

pub struct Store {
    pub dir: PathBuf,
    /// Summaries by id with the file stamps they were made from, so listing
    /// a large library does not recalculate every roof each time. Shared
    /// with the threads that finish slow roofs in the background.
    cache: Arc<Mutex<SummaryCache>>,
    /// How long listing waits for one job's roof figures.
    summary_budget: std::time::Duration,
    /// How many bytes of a change log are read, [`MAX_ACTIVITY_FILE`]
    /// (smaller in tests).
    activity_window: u64,
    /// How long a short action of the user (Revert, Revert all, putting
    /// the offer's figures back, Accept) waits for the job's lock before it
    /// answers [`StoreError::Busy`], [`REFRESH_LOCK_WAIT`] (shorter in
    /// tests).
    action_wait: std::time::Duration,
    /// How long every other write waits for the job's or the library's lock
    /// before it answers `busy`, [`WRITE_LOCK_WAIT`] (shorter in tests).
    write_wait: std::time::Duration,
}

/// The text of a caught panic payload.
pub fn panic_message(payload: &(dyn std::any::Any + Send)) -> String {
    payload
        .downcast_ref::<&str>()
        .map(|s| s.to_string())
        .or_else(|| payload.downcast_ref::<String>().cloned())
        .unwrap_or_else(|| "unknown panic".into())
}

impl Store {
    /// Refuses to write when the jobs folder itself is gone (deleted, a
    /// network drive or USB disk disconnected): it used to be created
    /// again, empty, and the next saves went into it while the jobs were
    /// elsewhere (audit 2026-11-15 HUNTIO-010).
    fn library_present(&self) -> Result<(), StoreError> {
        if self.dir.is_dir() {
            return Ok(());
        }
        Err(StoreError::io(
            None,
            std::io::Error::new(
                std::io::ErrorKind::NotFound,
                format!("the jobs folder {} is missing", self.dir.display()),
            ),
        ))
    }

    pub fn new(dir: PathBuf) -> std::io::Result<Self> {
        fs::create_dir_all(&dir)?;
        Ok(Self::at(dir))
    }

    /// A store for `dir` without creating the folder.
    pub fn at(dir: PathBuf) -> Self {
        Self {
            dir,
            cache: Arc::default(),
            summary_budget: SUMMARY_BUDGET,
            activity_window: MAX_ACTIVITY_FILE,
            action_wait: REFRESH_LOCK_WAIT,
            write_wait: WRITE_LOCK_WAIT,
        }
    }

    /// The same store waiting at most `budget` for one job's roof figures
    /// when it lists the library.
    pub fn with_summary_budget(mut self, budget: std::time::Duration) -> Self {
        self.summary_budget = budget;
        self
    }

    /// The same store whose short actions wait at most `wait` for the
    /// job's lock ([`Store::lock_briefly`]), for tests.
    pub fn with_action_wait(mut self, wait: std::time::Duration) -> Self {
        self.action_wait = wait;
        self
    }

    /// The same store whose other writes wait at most `wait` for the job's
    /// and the library's lock ([`Store::lock`], [`Store::creation_lock`]),
    /// for tests.
    pub fn with_write_wait(mut self, wait: std::time::Duration) -> Self {
        self.write_wait = wait;
        self
    }

    /// [`Store::new`] whose error names the folder and says what it is.
    pub fn open(dir: PathBuf) -> Result<Self, FileError> {
        fs::create_dir_all(&dir).map_err(|e| Self::cannot_open(&dir, e))?;
        Ok(Self::at(dir))
    }

    /// [`Store::open`] for a command that only reads: a folder that is not
    /// there is told, never made (hunt 2026-12-31 ERRJ-13).
    pub fn open_existing(dir: PathBuf) -> Result<Self, FileError> {
        match fs::metadata(&dir) {
            Ok(m) if m.is_dir() => Ok(Self::at(dir)),
            Ok(_) => Err(Self::cannot_open(
                &dir,
                std::io::ErrorKind::NotADirectory.into(),
            )),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Err(FileError::new(
                "file_not_found",
                format!("the jobs folder {} does not exist", dir.display()),
            )),
            Err(e) => Err(Self::cannot_open(&dir, e)),
        }
    }

    fn cannot_open(dir: &Path, e: std::io::Error) -> FileError {
        let shown = dir.display();
        let detail = if dir.exists() && !dir.is_dir() {
            format!("the jobs folder {shown} is not a folder")
        } else {
            format!("the jobs folder {shown} cannot be opened: {e}")
        };
        FileError::new(FileError::io(dir, e).code, detail)
    }

    /// The library of the settings ([`default_dir`]), made when missing;
    /// refused while the settings file cannot be read (`settings_unreadable`).
    pub fn open_default() -> Result<Self, FileError> {
        Self::open(default_dir_checked()?)
    }

    /// [`Store::open_default`] for a command that only reads
    /// ([`Store::open_existing`]).
    pub fn open_default_existing() -> Result<Self, FileError> {
        Self::open_existing(default_dir_checked()?)
    }

    pub fn path(&self, id: &str) -> Result<PathBuf, StoreError> {
        if !valid_id(id) {
            return Err(StoreError::InvalidId(id.to_string()));
        }
        Ok(self.dir.join(format!("{id}.{EXTENSION}")))
    }

    pub fn activity_dir(&self) -> PathBuf {
        self.dir.join(ACTIVITY_DIR)
    }

    pub(crate) fn activity_path(&self, id: &str) -> Result<PathBuf, StoreError> {
        self.path(id)?;
        Ok(self.activity_dir().join(format!("{id}.jsonl")))
    }

    pub fn exists(&self, id: &str) -> bool {
        self.path(id).is_ok_and(|p| p.exists())
    }

    /// Takes the lock file `name` in `.activity` for [`Store::lock`] and
    /// [`Store::creation_lock`]: `Ok(None)` where no lock can be had (no
    /// library, a read-only folder), an error for a link in place of
    /// `.activity` or a lock path that cannot be made a lock file
    /// ([`take_lock_file_within`]). Waits at most the store's write wait
    /// ([`WRITE_LOCK_WAIT`]) for a lock that is held, then `busy`.
    fn lock_file(&self, id: Option<&str>, name: &str) -> Result<Option<fs::File>, StoreError> {
        self.lock_file_within(id, name, self.write_wait)
    }

    /// [`Store::lock_file`] waiting at most `wait` for a lock that is held.
    fn lock_file_within(
        &self,
        id: Option<&str>,
        name: &str,
        wait: std::time::Duration,
    ) -> Result<Option<fs::File>, StoreError> {
        if self.library_present().is_err() {
            return Ok(None);
        }
        let dir = self.activity_dir();
        match own_folder(&dir) {
            Ok(()) => {}
            Err(e) if is_foreign(&e) => return Err(StoreError::io(id, e)),
            Err(_) => return Ok(None),
        }
        take_lock_file_within(&dir.join(name), wait).map_err(|e| match (e.kind(), id) {
            // Only the wait for the lock gives up with `WouldBlock`.
            (std::io::ErrorKind::WouldBlock, Some(id)) => StoreError::Busy(id.to_string()),
            (std::io::ErrorKind::WouldBlock, None) => StoreError::LibraryBusy,
            _ => StoreError::io(id, e),
        })
    }

    /// Takes the job's lock file (`.activity/<id>.lock`), held until the
    /// returned file is dropped, so that reading the current file and
    /// writing the next one is one step for every process saving the job.
    /// Best effort: where the folder cannot hold a lock file (read-only,
    /// a file system without locks), saving goes on without it and the
    /// write reports its own error. Held by another process for longer than
    /// the write wait ([`WRITE_LOCK_WAIT`]) it is [`StoreError::Busy`] and
    /// nothing is done (hunt 2026-12-31, WR-08: it waited forever).
    fn lock(&self, id: &str) -> Result<Option<fs::File>, StoreError> {
        self.path(id)?;
        self.lock_file(Some(id), &format!("{id}.lock"))
    }

    /// [`Store::lock`] for a short action of the user, which must not hang
    /// the window behind another writer: waits at most the store's action
    /// wait ([`REFRESH_LOCK_WAIT`]), then fails with [`StoreError::Busy`]
    /// and nothing is done (audit 2026-11-23 ERR-1002, ARCH-1001).
    fn lock_briefly(&self, id: &str) -> Result<Option<fs::File>, StoreError> {
        self.path(id)?;
        self.lock_file_within(Some(id), &format!("{id}.lock"), self.action_wait)
    }
}
