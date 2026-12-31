//! The user's Accept mark that is there but cannot be read is not "nothing was
//! accepted" (`DATA-010`, hunt 2026-12-31 ERRJ-07).

use super::*;

/// What stands in the place of the mark.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Mark {
    Torn,
    Empty,
    Folder,
    /// A link to itself, which nobody can open, root included.
    #[cfg(unix)]
    LinkLoop,
    /// A link to a file that is not there.
    #[cfg(unix)]
    LinkNowhere,
    /// A file without read permission; root reads it all the same.
    #[cfg(unix)]
    NoPermission,
}

const MARKS: &[Mark] = &[
    Mark::Torn,
    Mark::Empty,
    Mark::Folder,
    #[cfg(unix)]
    Mark::LinkLoop,
    #[cfg(unix)]
    Mark::LinkNowhere,
    #[cfg(unix)]
    Mark::NoPermission,
];

/// A job whose AI change the user accepted, with the mark spoilt by `mark` and
/// the baseline file missing or damaged. `None` where this user reads the mark
/// all the same.
fn accepted(store: &Store, mark: Mark, damaged: bool) -> Option<(String, u64)> {
    let id = users_job(store);
    let ts = ai_change(store, &id, 1);
    store.mark_reviewed(&id, ts).unwrap();
    let baseline = store.baseline_path(&id).unwrap();
    if damaged {
        fs::write(&baseline, "{").unwrap();
    } else {
        fs::remove_file(&baseline).unwrap();
    }
    assert!(store.pending_review(&id).unwrap().is_none());
    let path = store.review_path(&id).unwrap();
    match mark {
        Mark::Torn => fs::write(&path, "{\"accepted_ms\":17").unwrap(),
        Mark::Empty => fs::write(&path, "").unwrap(),
        Mark::Folder => {
            fs::remove_file(&path).unwrap();
            fs::create_dir(&path).unwrap();
        }
        #[cfg(unix)]
        Mark::LinkLoop | Mark::LinkNowhere => {
            fs::remove_file(&path).unwrap();
            let nowhere = path.with_extension("nowhere");
            let to = if mark == Mark::LinkLoop {
                &path
            } else {
                &nowhere
            };
            std::os::unix::fs::symlink(to, &path).unwrap();
        }
        #[cfg(unix)]
        Mark::NoPermission => {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&path, fs::Permissions::from_mode(0o000)).unwrap();
            if fs::read(&path).is_ok() {
                return None;
            }
        }
    }
    Some((id, ts))
}

#[test]
fn an_accept_mark_that_cannot_be_read_never_reopens_an_accepted_review() {
    for &mark in MARKS {
        for damaged in [false, true] {
            let what = format!("{mark:?}, damaged baseline {damaged}");
            let store = temp_store("mark");
            let Some((id, ts)) = accepted(&store, mark, damaged) else {
                continue;
            };
            let now = store.load(&id).unwrap();
            let log = store.activity(&id).unwrap().len();
            let refused = |r: Result<(), StoreError>| {
                let e = r.expect_err(&what);
                assert!(["io", "permission_denied"].contains(&e.code()), "{e:?}");
                let detail = e.detail().unwrap_or_default().to_string();
                assert!(detail.contains(".review.json"), "{what}: {detail}");
            };
            refused(store.review_status(&id).map(|_| ()));
            refused(store.pending_review(&id).map(|_| ()));
            refused(store.revert_review(&id, ts, USER_ACTOR, None).map(|_| ()));
            refused(store.revert_to_counted(&id, ts, "claude", None).map(|_| ()));
            assert!(store.summarize(&id).unwrap().review_unread, "{what}");
            assert_eq!(store.load(&id).unwrap(), now, "{what}");
            assert_eq!(store.activity(&id).unwrap().len(), log, "{what}");
            // The editor's own save goes on.
            let mut mine = now.clone();
            mine.job.customer = "Novák".into();
            store.save(Some(id.clone()), &mine).unwrap();
            assert_eq!(store.load(&id).unwrap(), mine, "{what}");
            // Accept writes a damaged mark anew, and the review is known again.
            if matches!(mark, Mark::Torn | Mark::Empty) {
                store.mark_reviewed(&id, ts).unwrap();
                assert!(store.pending_review(&id).unwrap().is_none(), "{what}");
            }
            let _ = fs::remove_dir_all(&store.dir);
        }
    }
}

/// A job no AI changed, and one whose baseline file says it all, need no mark.
#[test]
fn an_accept_mark_that_cannot_be_read_stops_nothing_that_does_not_need_it() {
    let store = temp_store("mark-unneeded");
    let id = users_job(&store);
    fs::write(store.review_path(&id).unwrap(), "{").unwrap();
    assert!(store.pending_review(&id).unwrap().is_none());
    ai_change(&store, &id, 1);
    let open = store.pending_review(&id).unwrap().expect("waits");
    store
        .revert_review(&id, open.since_ts_ms, USER_ACTOR, None)
        .unwrap();
    assert!(store.pending_review(&id).unwrap().is_none());
    let _ = fs::remove_dir_all(&store.dir);
}
