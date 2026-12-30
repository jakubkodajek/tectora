//! A job file that is there but cannot be read now (no permission, another
//! program's lock): nothing is written over it (`DATA-002`, issue #109).

use super::*;
use std::io::ErrorKind;

/// How the job file is kept from being read.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Block {
    /// The store's own test switch, on every platform.
    Switch(ErrorKind),
    /// A file without read permission; root reads it all the same.
    #[cfg(unix)]
    NoPermission,
    /// A link to itself, which nobody can open, root included; the file waits
    /// beside it.
    #[cfg(unix)]
    LinkLoop,
}

const BLOCKS: &[Block] = &[
    Block::Switch(ErrorKind::PermissionDenied),
    Block::Switch(ErrorKind::Other),
    #[cfg(unix)]
    Block::NoPermission,
    #[cfg(unix)]
    Block::LinkLoop,
];

/// Runs `f` while the file of job `id` cannot be read, and says that nothing
/// took its place; `None` where this user reads it all the same.
fn while_unread<T>(store: &Store, id: &str, how: Block, f: impl FnOnce() -> T) -> Option<T> {
    let path = store.path(id).unwrap();
    let file = fs::read(&path).unwrap();
    let out = match how {
        Block::Switch(kind) => {
            FAIL_JOB_READ.with(|k| k.set(Some(kind)));
            let out = f();
            FAIL_JOB_READ.with(|k| k.set(None));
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
        #[cfg(unix)]
        Block::LinkLoop => {
            let aside = path.with_extension("aside");
            fs::rename(&path, &aside).unwrap();
            std::os::unix::fs::symlink(&path, &path).unwrap();
            let out = f();
            let still = fs::symlink_metadata(&path).unwrap().is_symlink();
            assert!(still, "{how:?}: the job file was written over");
            fs::rename(&aside, &path).unwrap();
            out
        }
    };
    let now = fs::read(&path).unwrap();
    assert!(now == file, "{how:?}: the job file was written over");
    Some(out)
}

/// A job an AI changed and another program saved since, without a log entry:
/// its id, the job as it is and the time of the AI's entry.
fn changed_outside(store: &Store) -> (String, Project, u64) {
    let id = users_job(store);
    let ts = ai_change(store, &id, 1);
    let now = outside_write(store, &id, |p| p.job.customer = "Novák".into());
    (id, now, ts)
}

/// `call` on a job whose file cannot be read answers so, and writes neither
/// the file nor a log entry.
fn refused_unread(
    name: &str,
    call: impl Fn(&Store, &str, &Project, u64) -> Result<(), &'static str>,
) {
    for &how in BLOCKS {
        let store = temp_store("unread");
        let (id, now, ts) = changed_outside(&store);
        let log = store.activity(&id).unwrap().len();
        let Some(got) = while_unread(&store, &id, how, || call(&store, &id, &now, ts)) else {
            continue;
        };
        let want = match how {
            Block::Switch(ErrorKind::PermissionDenied) => "permission_denied",
            #[cfg(unix)]
            Block::NoPermission => "permission_denied",
            _ => "io",
        };
        assert_eq!(got, Err(want), "{name}, {how:?}");
        assert_eq!(store.activity(&id).unwrap().len(), log, "{name}, {how:?}");
        assert_eq!(store.load(&id).unwrap(), now, "{name}, {how:?}");
        let _ = fs::remove_dir_all(&store.dir);
    }
}

fn code<T>(r: Result<T, StoreError>) -> Result<(), &'static str> {
    r.map(|_| ()).map_err(|e| e.code())
}

fn renamed(p: &Project) -> Project {
    let mut p = p.clone();
    p.notes = "mine".into();
    p
}

#[test]
fn a_logged_save_never_writes_over_a_file_it_cannot_read() {
    refused_unread("with a base", |s, id, now, _| {
        code(s.save_as_checked(id, &renamed(now), "claude", "AI", Some(now)))
    });
    refused_unread("without a base", |s, id, now, _| {
        code(s.save_as(Some(id.into()), &renamed(now), "claude", "AI"))
    });
}

#[test]
fn an_unlogged_save_never_writes_over_a_file_it_cannot_read() {
    refused_unread("save", |s, id, now, _| {
        code(s.save(Some(id.into()), &renamed(now)))
    });
    refused_unread("save_checked", |s, id, now, _| {
        code(s.save_checked(id, &renamed(now), now))
    });
    refused_unread("save_project", |s, id, now, _| {
        crate::jobcommands::save_project(s, Some(id.into()), &renamed(now), None, None)
            .map(|_| ())
            .map_err(|e| e.code)
    });
}

#[test]
fn a_revert_never_writes_over_a_file_it_cannot_read() {
    refused_unread("the last change", |s, id, _, _| {
        code(s.revert_last_reported(id, USER_ACTOR, None, None))
    });
    refused_unread("from a change on", |s, id, _, ts| {
        code(s.revert_to_counted_seen(id, ts, Some(ts), USER_ACTOR, None))
    });
}

#[test]
fn a_revert_all_never_writes_over_a_file_it_cannot_read() {
    refused_unread("from the review's start", |s, id, _, ts| {
        code(s.revert_to_counted(id, ts, "claude", None))
    });
    refused_unread("the review", |s, id, _, ts| {
        code(s.revert_review(id, ts, USER_ACTOR, None))
    });
}

#[test]
fn a_reverts_take_back_never_writes_over_a_file_it_cannot_read() {
    for &how in BLOCKS {
        let store = temp_store("unread-back");
        let (id, _, _) = changed_outside(&store);
        let r = store.revert_last_reported(&id, USER_ACTOR, None, None);
        let ts = r.unwrap().entry_ts_ms.unwrap();
        let log = store.activity(&id).unwrap().len();
        let back = || code(store.take_back_revert(&id, ts, ts, USER_ACTOR));
        if let Some(got) = while_unread(&store, &id, how, back) {
            assert!(
                matches!(got, Err("permission_denied" | "io")),
                "{how:?}: {got:?}"
            );
        }
        assert_eq!(store.activity(&id).unwrap().len(), log, "{how:?}");
        let _ = fs::remove_dir_all(&store.dir);
    }
}

/// An Accept while the job file cannot be read keeps what the user saved
/// without a log entry: Revert all of what is left of the review does not
/// take it out.
#[test]
fn an_accept_over_an_unread_file_loses_no_edit_of_the_user() {
    let store = temp_store("unread-accept");
    let id = users_job(&store);
    let first = ai_change(&store, &id, 1);
    let accepted = store.load(&id).unwrap();
    ai_change(&store, &id, 2);
    let mut mine = store.load(&id).unwrap();
    mine.job.customer = "Novák".into();
    store.save(Some(id.clone()), &mine).unwrap();
    let how = Block::Switch(ErrorKind::PermissionDenied);
    while_unread(&store, &id, how, || {
        store.mark_reviewed(&id, first).unwrap()
    })
    .unwrap();
    let left = store
        .pending_review(&id)
        .unwrap()
        .expect("the second change waits");
    let r = store.revert_review(&id, left.since_ts_ms, USER_ACTOR, None);
    let mut want = accepted;
    want.job.customer = "Novák".into();
    assert_eq!(r.unwrap().project, want);
    let _ = fs::remove_dir_all(&store.dir);
}
