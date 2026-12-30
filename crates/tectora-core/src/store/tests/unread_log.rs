//! A change log that is there but cannot be read now (no permission, another
//! program's lock, a link in its place) is not an empty one (`DATA-010`,
//! review 2026-12-27 ERR-002): what reads it answers with the error, what
//! needs it writes nothing, and the editor's own save leaves the review as it
//! was. The same for the review's baseline file.

use super::*;
use std::io::ErrorKind;

/// The answer of a read, whether its type can say that it failed or not: a
/// list or an option that cannot is an answer all the same, which is what
/// these tests refuse.
trait Told {
    type Value;
    fn told(self) -> Result<Self::Value, StoreError>;
}

impl<T> Told for Vec<T> {
    type Value = Vec<T>;
    fn told(self) -> Result<Vec<T>, StoreError> {
        Ok(self)
    }
}

impl<T> Told for Option<T> {
    type Value = Option<T>;
    fn told(self) -> Result<Option<T>, StoreError> {
        Ok(self)
    }
}

impl<T> Told for Result<T, StoreError> {
    type Value = T;
    fn told(self) -> Result<T, StoreError> {
        self
    }
}

fn code<T>(r: Result<T, StoreError>) -> Result<(), &'static str> {
    r.map(|_| ()).map_err(|e| e.code())
}

/// How the change log is kept from being read.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Block {
    /// A link to itself, which nobody can open, root included.
    #[cfg(unix)]
    LinkLoop,
    /// A link to a file that is not there: the read answers "not found", but
    /// the job has a log.
    #[cfg(unix)]
    LinkNowhere,
    /// A folder with a file in it.
    Folder,
    /// The store's own test switch, on every platform: the file itself stays
    /// and could be written.
    Switch(ErrorKind),
    /// A file without read permission; root reads it all the same.
    #[cfg(unix)]
    NoPermission,
}

const BLOCKS: &[Block] = &[
    #[cfg(unix)]
    Block::LinkLoop,
    #[cfg(unix)]
    Block::LinkNowhere,
    Block::Folder,
    Block::Switch(ErrorKind::PermissionDenied),
    Block::Switch(ErrorKind::Other),
    #[cfg(unix)]
    Block::NoPermission,
];

impl Block {
    /// The codes the error may have.
    fn codes(self) -> &'static [&'static str] {
        match self {
            Block::Switch(ErrorKind::PermissionDenied) => &["permission_denied"],
            Block::Switch(_) => &["io"],
            #[cfg(unix)]
            Block::NoPermission => &["permission_denied"],
            _ => &["io", "foreign_entry"],
        }
    }

    fn check<T>(self, what: &str, got: Result<T, StoreError>) {
        let e = match got {
            Ok(_) => panic!("{what}, {self:?}: answered as if the log were empty"),
            Err(e) => e,
        };
        assert!(self.codes().contains(&e.code()), "{what}, {self:?}: {e:?}");
        assert!(e.detail().is_some_and(|d| !d.is_empty()), "{what}: {e:?}");
    }
}

/// Runs `f` while the change log of job `id` cannot be read, and says that
/// nothing was written to it or took its place; `None` where this user reads
/// it all the same.
fn while_unread<T>(store: &Store, id: &str, how: Block, f: impl FnOnce() -> T) -> Option<T> {
    let path = store.activity_path(id).unwrap();
    let log = fs::read(&path).unwrap();
    let aside = path.with_extension("aside");
    let out = match how {
        #[cfg(unix)]
        Block::LinkLoop | Block::LinkNowhere => {
            fs::rename(&path, &aside).unwrap();
            let nowhere = path.with_extension("nowhere");
            let to = if how == Block::LinkLoop {
                &path
            } else {
                &nowhere
            };
            std::os::unix::fs::symlink(to, &path).unwrap();
            let out = f();
            let still = fs::symlink_metadata(&path).unwrap().is_symlink();
            assert!(still, "{how:?}: the log was written over");
            assert!(!nowhere.exists(), "{how:?}: written through the link");
            fs::rename(&aside, &path).unwrap();
            out
        }
        Block::Folder => {
            fs::rename(&path, &aside).unwrap();
            fs::create_dir(&path).unwrap();
            fs::write(path.join("someone's.txt"), "x").unwrap();
            let out = f();
            assert_eq!(fs::read(path.join("someone's.txt")).unwrap(), b"x");
            fs::remove_dir_all(&path).unwrap();
            fs::rename(&aside, &path).unwrap();
            out
        }
        Block::Switch(kind) => {
            FAIL_LOG_READ.with(|k| k.set(Some(kind)));
            let out = f();
            FAIL_LOG_READ.with(|k| k.set(None));
            out
        }
        #[cfg(unix)]
        Block::NoPermission => {
            use std::os::unix::fs::PermissionsExt;
            let mode = |m| fs::set_permissions(&path, fs::Permissions::from_mode(m)).unwrap();
            mode(0o000);
            if fs::read(&path).is_ok() {
                mode(0o644);
                return None;
            }
            let out = f();
            mode(0o644);
            out
        }
    };
    let now = fs::read(&path).unwrap();
    assert!(now == log, "{how:?}: the log was written");
    Some(out)
}

/// Runs `f` while the baseline file cannot be read; the switch alone, as
/// something else in its place is a damaged file (`sidecars.rs`).
fn while_baseline_unread<T>(kind: ErrorKind, f: impl FnOnce() -> T) -> T {
    FAIL_BASELINE_READ.with(|k| k.set(Some(kind)));
    let out = f();
    FAIL_BASELINE_READ.with(|k| k.set(None));
    out
}

const KINDS: [ErrorKind; 2] = [ErrorKind::PermissionDenied, ErrorKind::Other];

/// The files of job `id` that say what is accepted and what waits.
fn files(store: &Store, id: &str) -> [Option<Vec<u8>>; 5] {
    [
        store.path(id),
        store.activity_path(id),
        store.baseline_path(id),
        store.review_path(id),
        store.result_origin_path(id),
    ]
    .map(|p| fs::read(p.unwrap()).ok())
}

/// A job of the user with an AI's change waiting: its id and the change's time.
fn waiting(store: &Store) -> (String, u64) {
    let id = users_job(store);
    let ts = ai_change(store, &id, 1);
    (id, ts)
}

fn since(store: &Store, id: &str) -> Option<u64> {
    let pending = store.pending_review(id).told().unwrap();
    pending.map(|p| p.since_ts_ms)
}

// ---- reading ----

#[test]
fn a_log_that_cannot_be_read_is_an_error_not_an_empty_log() {
    for &how in BLOCKS {
        let store = temp_store("unread-log");
        let (id, ts) = waiting(&store);
        let entries = || store.activity(&id).told().unwrap().len();
        let n = entries();
        assert_eq!(n, 2);
        while_unread(&store, &id, how, || {
            how.check("activity", store.activity(&id).told());
            how.check("history", store.history(&id).told());
            how.check("activity_items", store.activity_items(&id).told());
            how.check("pending_review", store.pending_review(&id).told());
            how.check("review_status", store.review_status(&id).told());
        });
        // Readable again it answers as before.
        assert_eq!(entries(), n, "{how:?}");
        assert_eq!(store.history(&id).told().unwrap().len(), n);
        assert_eq!(store.activity_items(&id).told().unwrap().len(), n);
        assert_eq!(since(&store, &id), Some(ts), "{how:?}");
        let status = store.review_status(&id).unwrap().expect("a review waits");
        assert_eq!(status.pending.since_ts_ms, ts);
        let _ = fs::remove_dir_all(&store.dir);
    }
}

/// Only a job without a log has an empty one, also where no log was ever
/// written in the library; a torn line costs that line only.
#[test]
fn a_job_without_a_log_has_an_empty_one() {
    let store = temp_store("no-log");
    let p = examples::find("gable").unwrap().project();
    let id = store.save(None, &p).unwrap();
    let empty = |id: &str| {
        assert_eq!(store.activity(id).told().unwrap().len(), 0);
        assert_eq!(store.history(id).told().unwrap().len(), 0);
        assert_eq!(store.activity_items(id).told().unwrap().len(), 0);
        assert!(store.pending_review(id).told().unwrap().is_none());
        assert!(store.review_status(id).unwrap().is_none());
        let card = serde_json::to_value(store.summarize(id).unwrap()).unwrap();
        assert!(card.get("review_unread").is_none(), "{card}");
    };
    empty(&id);
    fs::remove_dir_all(store.activity_dir()).unwrap();
    empty(&id);
    let (id, _) = waiting(&store);
    let path = store.activity_path(&id).unwrap();
    let mut text = fs::read(&path).unwrap();
    text.extend(b"{\"ts_ms\": 1, \"act");
    fs::write(&path, text).unwrap();
    assert_eq!(store.activity(&id).told().unwrap().len(), 2);
    let _ = fs::remove_dir_all(&store.dir);
}

/// A pipe in place of the log answers with the error, at once.
#[cfg(unix)]
#[test]
fn a_pipe_in_place_of_the_log_is_an_error_and_never_hangs() {
    let store = temp_store("pipe-log");
    let (id, _) = waiting(&store);
    let path = store.activity_path(&id).unwrap();
    fs::remove_file(&path).unwrap();
    let made = std::process::Command::new("mkfifo").arg(&path).status();
    if !made.is_ok_and(|s| s.success()) {
        return;
    }
    let dir = store.dir.clone();
    let got = within(10, "a pipe as the change log", move || {
        let store = Store::new(dir).unwrap();
        let a = store.activity(&id).told().map(|l| l.len());
        let r = store.review_status(&id).map(|r| r.is_some());
        (a, r)
    });
    assert!(got.0.is_err(), "{got:?}");
    assert!(got.1.is_err(), "{got:?}");
    let _ = fs::remove_dir_all(&store.dir);
}

// ---- the editor's own save ----

/// The editor's save goes through and the review stays open: today one
/// autosave in that moment closed it for good.
#[test]
fn the_editors_save_keeps_the_review_while_the_log_cannot_be_read() {
    for &how in BLOCKS {
        // The app's checked save and the plain one.
        for checked in [true, false] {
            let store = temp_store("unread-log-save");
            let (id, ts) = waiting(&store);
            let settled = files(&store, &id)[2].clone();
            assert!(settled.is_some(), "a baseline stands");
            let was = store.load(&id).unwrap();
            let mut mine = was.clone();
            mine.job.customer = "Novák".into();
            let done = while_unread(&store, &id, how, || {
                if checked {
                    store.save_checked(&id, &mine, &was).unwrap();
                } else {
                    store.save(Some(id.clone()), &mine).unwrap();
                }
            });
            if done.is_none() {
                continue;
            }
            assert_eq!(store.load(&id).unwrap(), mine, "{how:?}: it is saved");
            assert!(
                files(&store, &id)[2] == settled,
                "{how:?}: the baseline file was written"
            );
            assert_eq!(since(&store, &id), Some(ts), "{how:?}");
            // Revert all takes the AI's change out and keeps the user's.
            let r = store.revert_review(&id, ts, USER_ACTOR, None).unwrap();
            assert_eq!(r.project.job.customer, "Novák", "{how:?}");
            assert_ne!(r.project.notes, "A1", "{how:?}");
            assert_eq!(store.load(&id).unwrap(), r.project);
            let _ = fs::remove_dir_all(&store.dir);
        }
    }
}

/// The same where the user also changed what the AI set: it is a conflict or
/// it is kept, never lost.
#[test]
fn an_edit_of_the_ais_value_is_never_lost_when_the_log_could_not_be_read() {
    for &how in BLOCKS {
        let store = temp_store("unread-log-same");
        let (id, ts) = waiting(&store);
        let was = store.load(&id).unwrap();
        let mut mine = was.clone();
        mine.notes = "mine".into();
        let done = while_unread(&store, &id, how, || {
            store.save_checked(&id, &mine, &was).unwrap();
        });
        if done.is_none() {
            continue;
        }
        assert_eq!(since(&store, &id), Some(ts), "{how:?}");
        match store.revert_review(&id, ts, USER_ACTOR, None) {
            Ok(r) => assert_eq!(r.project.notes, "mine", "{how:?}"),
            Err(e) => assert_eq!(e.code(), "revert_conflict", "{how:?}"),
        }
        assert_eq!(store.load(&id).unwrap().notes, "mine", "{how:?}");
        let _ = fs::remove_dir_all(&store.dir);
    }
}

// ---- what needs the log ----

/// `act` on a job with an AI's change waiting ends with the error of the
/// log and writes nothing.
fn writes_nothing(name: &str, act: impl Fn(&Store, &str, u64) -> Result<(), StoreError>) {
    for &how in BLOCKS {
        let store = temp_store("unread-log-act");
        let (id, ts) = waiting(&store);
        let before = files(&store, &id);
        let Some(got) = while_unread(&store, &id, how, || act(&store, &id, ts)) else {
            continue;
        };
        how.check(name, got);
        assert!(files(&store, &id) == before, "{name}, {how:?}: written");
        assert_eq!(since(&store, &id), Some(ts), "{name}, {how:?}");
        // And it is done once the log can be read again.
        act(&store, &id, ts).unwrap_or_else(|e| panic!("{name}, {how:?}: {e:?}"));
        let _ = fs::remove_dir_all(&store.dir);
    }
}

fn edited(store: &Store, id: &str) -> Project {
    let mut p = store.load(id).unwrap();
    p.job.customer = "Novák".into();
    p
}

#[test]
fn a_logged_save_writes_nothing_while_the_log_cannot_be_read() {
    writes_nothing("an AI's checked save", |s, id, _| {
        let base = s.load(id)?;
        s.save_as_checked(id, &edited(s, id), "claude", "AI", Some(&base))
            .map(|_| ())
    });
    writes_nothing("an AI's save", |s, id, _| {
        s.save_as(Some(id.into()), &edited(s, id), "claude", "AI")
            .map(|_| ())
    });
    writes_nothing("the user's logged save", |s, id, _| {
        s.save_as(Some(id.into()), &edited(s, id), USER_ACTOR, "Mine")
            .map(|_| ())
    });
}

#[test]
fn a_revert_writes_nothing_while_the_log_cannot_be_read() {
    writes_nothing("the last change", |s, id, _| {
        s.revert_last_reported(id, USER_ACTOR, None, None)
            .map(|_| ())
    });
    writes_nothing("the last change, by an AI", |s, id, _| {
        s.revert_last(id, "claude", None).map(|_| ())
    });
    writes_nothing("from a change on", |s, id, ts| {
        s.revert_to_counted_seen(id, ts, Some(ts), USER_ACTOR, None)
            .map(|_| ())
    });
}

#[test]
fn a_revert_all_writes_nothing_while_the_log_cannot_be_read() {
    writes_nothing("Revert all", |s, id, ts| {
        s.revert_review(id, ts, USER_ACTOR, None).map(|_| ())
    });
    writes_nothing("from the review's start", |s, id, ts| {
        s.revert_to_counted(id, ts, USER_ACTOR, None).map(|_| ())
    });
}

#[test]
fn accept_writes_nothing_while_the_log_cannot_be_read() {
    writes_nothing("Accept", |s, id, ts| s.mark_reviewed(id, ts).map(|_| ()));
}

/// The recalculation on open, and the put-back of the offer's figures.
#[test]
fn a_recalculation_and_the_put_back_write_nothing_while_the_log_cannot_be_read() {
    for &how in BLOCKS {
        let store = temp_store("unread-log-recalc");
        let (id, mut offer) = old_offer(&store);
        offer.notes = "sent".into();
        store
            .save_as(Some(id.clone()), &offer, USER_ACTOR, "Offer")
            .unwrap();
        let before = files(&store, &id);
        assert!(before[1].is_some(), "it has a log");
        if let Some(got) = while_unread(&store, &id, how, || store.refresh_entry(&id)) {
            how.check("the recalculation", got);
            assert!(files(&store, &id) == before, "{how:?}: written");
        }
        let done = store.refresh_entry(&id).unwrap().expect("recalculated");
        let before = files(&store, &id);
        let back = || store.restore_offer_result(&id, done.entry_ts_ms, USER_ACTOR, None);
        if let Some(got) = while_unread(&store, &id, how, back) {
            how.check("the put-back", got);
            assert!(files(&store, &id) == before, "{how:?}: written");
        }
        let p = back().unwrap();
        assert_eq!(p.result_snapshot, offer.result_snapshot, "{how:?}");
        let _ = fs::remove_dir_all(&store.dir);
    }
}

// ---- the library ----

fn card(store: &Store, id: &str) -> serde_json::Value {
    let (cards, broken) = store.scan().unwrap();
    assert!(broken.is_empty(), "{broken:?}");
    let card = cards
        .iter()
        .find(|c| c.id == id)
        .expect("the job is listed");
    serde_json::to_value(card).unwrap()
}

#[test]
fn the_card_says_that_the_review_is_not_known() {
    for &how in BLOCKS {
        let store = temp_store("unread-log-card");
        let (id, _) = waiting(&store);
        let known = |c: &serde_json::Value| {
            assert_eq!(c["review_pending"], 1, "{how:?}");
            assert!(c.get("review_unread").is_none(), "{how:?}: {c}");
            assert_eq!(c["last_activity"]["actor"], "claude", "{how:?}");
        };
        // Also over a card that was read just before.
        for warm in [false, true] {
            if warm {
                known(&card(&store, &id));
            }
            let Some(c) = while_unread(&store, &id, how, || {
                // The switch does not change the file, by which a card kept
                // from before would still be good.
                let mut p = store.load(&id).unwrap();
                p.notes.push('!');
                fs::write(store.path(&id).unwrap(), p.to_json().unwrap()).unwrap();
                card(&store, &id)
            }) else {
                continue;
            };
            assert_eq!(c["review_unread"], true, "{how:?}: {c}");
            assert!(c.get("review_pending").is_none(), "{how:?}: {c}");
            assert!(c["last_activity"].is_null(), "{how:?}: {c}");
            assert!(c["roof_area"].as_f64().unwrap() > 0.0, "{how:?}");
            // No stale card once the log can be read again.
            known(&card(&store, &id));
        }
        let _ = fs::remove_dir_all(&store.dir);
    }
}

// ---- the baseline file (part B) ----

#[test]
fn a_baseline_that_cannot_be_read_is_an_error_of_the_review() {
    for kind in KINDS {
        let how = Block::Switch(kind);
        let store = temp_store("unread-base");
        let (id, ts) = waiting(&store);
        while_baseline_unread(kind, || {
            how.check("pending_review", store.pending_review(&id).told());
            how.check("review_status", store.review_status(&id).told());
            let c = card(&store, &id);
            assert_eq!(c["review_unread"], true, "{c}");
            assert!(c.get("review_pending").is_none(), "{c}");
            // The history does not need it.
            assert_eq!(store.activity(&id).told().unwrap().len(), 2);
        });
        assert_eq!(since(&store, &id), Some(ts));
        assert_eq!(card(&store, &id)["review_pending"], 1);
        // A job without a baseline file has none to read.
        let none = store.save(None, &store.load(&id).unwrap()).unwrap();
        assert!(files(&store, &none)[2].is_none());
        while_baseline_unread(kind, || {
            assert!(store.pending_review(&none).told().unwrap().is_none());
        });
        let _ = fs::remove_dir_all(&store.dir);
    }
}

#[test]
fn an_ais_write_and_revert_all_write_nothing_while_the_baseline_cannot_be_read() {
    for kind in KINDS {
        let how = Block::Switch(kind);
        let store = temp_store("unread-base-act");
        let (id, ts) = waiting(&store);
        let before = files(&store, &id);
        while_baseline_unread(kind, || {
            let p = edited(&store, &id);
            let base = store.load(&id).unwrap();
            let r = store.save_as_checked(&id, &p, "claude", "AI", Some(&base));
            how.check("an AI's checked save", r);
            let r = store.save_as(Some(id.clone()), &p, "claude", "AI");
            how.check("an AI's save", r);
            let r = store.revert_review(&id, ts, USER_ACTOR, None);
            how.check("Revert all", r);
        });
        assert!(files(&store, &id) == before, "{kind:?}: written");
        assert_eq!(since(&store, &id), Some(ts));
        let _ = fs::remove_dir_all(&store.dir);
    }
}

/// The user's Save and Accept go on (`DATA-004`) and leave the file alone.
#[test]
fn save_and_accept_go_on_while_the_baseline_cannot_be_read() {
    for kind in KINDS {
        let store = temp_store("unread-base-user");
        let (id, ts) = waiting(&store);
        let settled = files(&store, &id)[2].clone();
        let was = store.load(&id).unwrap();
        let mine = edited(&store, &id);
        while_baseline_unread(kind, || store.save_checked(&id, &mine, &was).unwrap());
        assert_eq!(store.load(&id).unwrap(), mine);
        assert!(files(&store, &id)[2] == settled, "{kind:?}: written");
        assert_eq!(since(&store, &id), Some(ts), "{kind:?}: still open");
        let r = while_baseline_unread(kind, || store.mark_reviewed(&id, ts));
        assert_eq!(code(r), Ok(()), "{kind:?}");
        assert!(files(&store, &id)[2] == settled, "{kind:?}: written");
        assert_eq!(since(&store, &id), None, "{kind:?}: accepted");
        // The next AI change is a review of its own, from the accepted job.
        let next = ai_change(&store, &id, 2);
        let review = store.pending_review(&id).told().unwrap().expect("waits");
        assert_eq!(review.since_ts_ms, next, "{kind:?}");
        assert_eq!(review.before, Some(mine), "{kind:?}");
        let _ = fs::remove_dir_all(&store.dir);
    }
}

/// What takes the review or the history along ends with the error too: a
/// copy or a bundle without them would call the AI's change settled.
#[test]
fn a_copy_and_an_export_are_not_made_while_the_log_cannot_be_read() {
    for &how in BLOCKS {
        let store = temp_store("unread-log-out");
        let (id, _) = waiting(&store);
        let out = std::env::temp_dir().join(format!("tectora-unread-{}.tectorajob", now_ms()));
        let copy = store.load(&id).unwrap();
        let done = while_unread(&store, &id, how, || {
            let copied = store.copy_job(&id, &copy, false, None);
            assert!(copied.is_err(), "{how:?}: {copied:?}");
            assert_eq!(store.scan().unwrap().0.len(), 1, "{how:?}: a copy is left");
            assert!(crate::bundle::export(&store, &id, &out).is_err(), "{how:?}");
            assert!(!out.exists(), "{how:?}: a bundle is left");
        });
        if done.is_some() {
            let new = store.copy_job(&id, &copy, false, None).unwrap();
            assert!(
                since(&store, &new).is_some(),
                "{how:?}: the review came along"
            );
            crate::bundle::export(&store, &id, &out).unwrap();
            let _ = fs::remove_file(&out);
        }
        let _ = fs::remove_dir_all(&store.dir);
    }
}

/// A card whose review is not known is read again on every listing, its roof
/// is not calculated again.
#[test]
fn a_card_with_an_unknown_review_keeps_its_figures() {
    let store = temp_store("unread-log-figures");
    let (id, _) = waiting(&store);
    let how = Block::Switch(ErrorKind::Other);
    let unread = || while_unread(&store, &id, how, || store.summarize(&id).unwrap()).unwrap();
    let first = unread();
    assert!(first.review_unread && first.roof_area > 0.0);
    let again = unread();
    assert!(again.review_unread && again.review_pending.is_none());
    assert_eq!(again.roof_area, first.roof_area);
    assert_eq!(again.lines, first.lines);
    let now = store.summarize(&id).unwrap();
    assert_eq!(now.review_pending, Some(1));
    assert!(!now.review_unread);
    assert_eq!(now.roof_area, first.roof_area);
    let _ = fs::remove_dir_all(&store.dir);
}

/// The same for an AI's copy: the job it copies may hold a change nobody has
/// accepted, which its answer could not say (review 2026-12-30 ERR-003). And
/// for either copy while the review's baseline cannot be read.
#[test]
fn no_copy_is_made_while_the_log_or_the_baseline_cannot_be_read() {
    const BY: [Option<(&str, &str)>; 2] = [None, Some(("claude", "Copied"))];
    for logged in BY {
        let refused = |how: Block, store: &Store, id: &str| {
            let copy = store.load(id).unwrap();
            let got = store.copy_job(id, &copy, false, logged);
            assert!(got.is_err(), "{logged:?}, {how:?}: copied as {got:?}");
            assert_eq!(
                store.scan().unwrap().0.len(),
                1,
                "{logged:?}, {how:?}: a copy is left"
            );
        };
        for &how in BLOCKS {
            let store = temp_store("unread-log-copy");
            let (id, _) = waiting(&store);
            while_unread(&store, &id, how, || refused(how, &store, &id));
            let copy = store.load(&id).unwrap();
            store.copy_job(&id, &copy, false, logged).unwrap();
            let _ = fs::remove_dir_all(&store.dir);
        }
        for kind in KINDS {
            let store = temp_store("unread-base-copy");
            let (id, _) = waiting(&store);
            while_baseline_unread(kind, || refused(Block::Switch(kind), &store, &id));
            let copy = store.load(&id).unwrap();
            store.copy_job(&id, &copy, false, logged).unwrap();
            let _ = fs::remove_dir_all(&store.dir);
        }
    }
}

// ---- the check file, the revert taken back (review 2026-12-30 TEST-004, TEST-006) ----

const BRIEF: &str = "10 x 8 m hip roof, 35 degrees, eave 3 m";

#[test]
fn a_check_is_not_known_while_the_log_cannot_be_read() {
    for &how in BLOCKS {
        let store = temp_store("unread-log-check");
        let (id, _) = waiting(&store);
        store.start_check(&id, "Claude (check)", BRIEF).unwrap();
        let file = || store.check_status(&id).unwrap().file.to_string();
        assert_eq!(file(), "ok");
        if let Some(got) = while_unread(&store, &id, how, file) {
            assert_eq!(got, "unreadable", "{how:?}");
        }
        assert_eq!(file(), "ok", "{how:?}: readable again");
        let _ = fs::remove_dir_all(&store.dir);
    }
}

#[test]
fn no_check_starts_while_the_log_cannot_be_read() {
    for &how in BLOCKS {
        let store = temp_store("unread-log-start");
        let (id, _) = waiting(&store);
        let start = || store.start_check(&id, "Claude (check)", BRIEF).map(|_| ());
        let file = store.activity_dir().join(format!("{id}.check.json"));
        if let Some(got) = while_unread(&store, &id, how, start) {
            assert!(got.is_err(), "{how:?}: started");
            assert!(!file.exists(), "{how:?}: a check file is left");
        }
        start().unwrap();
        assert!(file.exists());
        let _ = fs::remove_dir_all(&store.dir);
    }
}

/// The reason is the log's, not that another change came meanwhile.
#[test]
fn a_revert_is_not_taken_back_while_the_log_cannot_be_read() {
    for &how in BLOCKS {
        let store = temp_store("unread-log-back");
        let (id, _) = waiting(&store);
        store.revert_last(&id, USER_ACTOR, None).unwrap();
        let ts = store.activity(&id).unwrap().last().unwrap().ts_ms;
        let before = files(&store, &id);
        let back = || store.take_back_revert(&id, ts, ts, USER_ACTOR);
        if let Some(got) = while_unread(&store, &id, how, back) {
            how.check("the revert taken back", got);
            assert!(files(&store, &id) == before, "{how:?}: written");
        }
        assert_eq!(back().unwrap().project.notes, "A1");
        let _ = fs::remove_dir_all(&store.dir);
    }
}

/// A link to nowhere in place of the library's `.activity` folder is no job
/// without a log.
#[cfg(unix)]
#[test]
fn a_dangling_link_in_place_of_the_activity_folder_is_no_empty_log() {
    let store = temp_store("unread-log-folder");
    let (id, _) = waiting(&store);
    let dir = store.activity_dir();
    let aside = store.dir.join("aside");
    fs::rename(&dir, &aside).unwrap();
    std::os::unix::fs::symlink(store.dir.join("nowhere"), &dir).unwrap();
    let got = store.activity(&id);
    assert!(got.is_err(), "{:?}", got.map(|l| l.len()));
    let _ = fs::remove_dir_all(&store.dir);
}

/// The library's filter "waiting for review" keeps a job of which that is not
/// known.
#[test]
fn the_filter_of_waiting_reviews_keeps_a_job_whose_review_is_not_known() {
    let query = crate::library::Query {
        review_pending: true,
        ..Default::default()
    };
    for &how in BLOCKS {
        let store = temp_store("unread-log-filter");
        let (id, _) = waiting(&store);
        let found = || {
            let (cards, _) = store.scan().unwrap();
            crate::library::search(cards, &query).unwrap().len()
        };
        if let Some(n) = while_unread(&store, &id, how, found) {
            assert_eq!(n, 1, "{how:?}");
        }
        assert_eq!(found(), 1, "{how:?}");
        let _ = fs::remove_dir_all(&store.dir);
    }
}
