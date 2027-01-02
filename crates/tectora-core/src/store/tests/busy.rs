//! Every write waits a bounded time for a lock another process holds, then
//! answers `busy` with nothing done (`DATA-002`, hunt 2026-12-31 WR-08).

use super::*;
use crate::checksession::{FinishInput, NewFinding, StoredRoofCheck};
use std::collections::BTreeMap;
use std::time::{Duration, Instant};

const WAIT: Duration = Duration::from_millis(120);

/// What a refused write answered: its code and its text.
type Said = (String, String);
type Route = (&'static str, Box<dyn FnOnce(&Store) -> Said + Send>);

fn said<T>(r: Result<T, StoreError>) -> Said {
    r.map_or_else(
        |e| (e.code().into(), e.to_string()),
        |_| ("done".into(), String::new()),
    )
}

fn said_file<T>(r: Result<T, FileError>) -> Said {
    r.map_or_else(
        |e| (e.code.into(), e.detail),
        |_| ("done".into(), String::new()),
    )
}

fn said_check<T>(r: Result<T, crate::checksession::CheckError>) -> Said {
    r.map_or_else(
        |e| (e.code.into(), e.detail),
        |_| ("done".into(), String::new()),
    )
}

/// Every file and folder of the library with its bytes; of a lock file its
/// name only (Windows does not let a held one be read).
fn contents(dir: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    let mut out = BTreeMap::new();
    let mut todo = vec![dir.to_path_buf()];
    while let Some(d) = todo.pop() {
        for e in fs::read_dir(d).unwrap() {
            let p = e.unwrap().path();
            let lock = p.extension().is_some_and(|x| x == "lock");
            if p.is_dir() {
                todo.push(p.clone());
            }
            let bytes = if lock || p.is_dir() {
                Vec::new()
            } else {
                fs::read(&p).unwrap()
            };
            out.insert(p, bytes);
        }
    }
    out
}

/// Each route ends with `busy` once the write wait is over, and the library
/// is byte for byte what it was.
fn all_busy(store: &Store, routes: Vec<Route>) {
    let before = contents(&store.dir);
    for (what, route) in routes {
        let s = Store::at(store.dir.clone())
            .with_write_wait(WAIT)
            .with_action_wait(WAIT);
        let (took, (code, text)) = within(5, what, move || {
            let started = Instant::now();
            let said = route(&s);
            (started.elapsed(), said)
        });
        assert_eq!(code, "busy", "{what}: {text}");
        assert!(text.contains("nothing was done"), "{what}: {text}");
        assert!(text.contains("try again"), "{what}: {text}");
        assert!(took >= WAIT, "{what}: {took:?}");
        assert!(contents(&store.dir) == before, "{what}: left something");
    }
}

/// A job with a drawing, another one of it in the trash, and an open check;
/// with the job's id, the trash entry and the check's handle.
fn job_under_check(store: &Store) -> (String, String, String) {
    let p = examples::find("gable").unwrap().project();
    let id = store.save_as(None, &p, USER_ACTOR, "Made.").unwrap();
    store.add_attachment(&id, "gone.pdf", b"%PDF").unwrap();
    let gone = store
        .remove_attachment(&id, "gone.pdf", USER_ACTOR, "Wrong")
        .unwrap();
    store.add_attachment(&id, "plan.pdf", b"%PDF").unwrap();
    let check = store.start_check(&id, "claude (check)", "Check").unwrap();
    (id, gone.entry, check.check.check_id)
}

#[test]
fn every_write_to_a_job_answers_busy_while_another_program_holds_its_lock() {
    let store = temp_store("busy-job");
    let (id, file, check) = job_under_check(&store);
    let base = store.load(&id).unwrap();
    let mut next = base.clone();
    next.notes = "Edited".into();
    let src = store.dir.join("new.pdf");
    fs::write(&src, b"%PDF new").unwrap();
    let finding = NewFinding {
        severity: crate::checksession::Severity::Error,
        checklist: crate::checksession::ChecklistItem::Outline,
        summary: "The outline differs.".into(),
        detail: String::new(),
        about: None,
        target: Default::default(),
        drawing: None,
        expected: None,
        actual: None,
        unit: None,
    };
    let answers = FinishInput {
        summary: "Checked".into(),
        checklist: Vec::new(),
        readings: Vec::new(),
        rechecked: Vec::new(),
    };
    let roof = StoredRoofCheck {
        status: "ok".into(),
        counts: Default::default(),
        items: Vec::new(),
    };
    let held = store.lock(&id).unwrap().expect("a lock");
    let i = || id.clone();
    let (b, n) = (base, next);
    let routes: Vec<Route> = vec![
        ("save", {
            let (i, n) = (i(), n.clone());
            Box::new(move |s| said(s.save(Some(i), &n)))
        }),
        ("the app's save", {
            let (i, b, n) = (i(), b.clone(), n.clone());
            Box::new(move |s| said(s.save_checked(&i, &n, &b)))
        }),
        ("logged save", {
            let (i, n) = (i(), n.clone());
            Box::new(move |s| said(s.save_as(Some(i), &n, "claude", "x")))
        }),
        ("an AI's save", {
            let (i, b, n) = (i(), b.clone(), n.clone());
            Box::new(move |s| said(s.save_as_checked(&i, &n, "claude", "x", Some(&b))))
        }),
        ("delete", {
            let i = i();
            Box::new(move |s| said(s.delete(&i, USER_ACTOR, "x")))
        }),
        ("restore a file", {
            let file = file.clone();
            Box::new(move |s| said(s.restore(&file)))
        }),
        ("attach", {
            let (i, src) = (i(), src.clone());
            Box::new(move |s| said_file(s.attach_file(&i, &src)))
        }),
        ("remove a file", {
            let i = i();
            Box::new(move |s| said_file(s.remove_attachment(&i, "plan.pdf", "user", "x")))
        }),
        ("start a check", {
            let i = i();
            Box::new(move |s| said_check(s.start_check(&i, "claude (check)", "x")))
        }),
        ("store the roof check", {
            let (i, c) = (i(), check.clone());
            Box::new(move |s| said(s.set_check_roof(&i, &c, roof)))
        }),
        ("report a finding", {
            let c = check.clone();
            Box::new(move |s| said_check(s.report_finding(&c, finding)))
        }),
        ("finish the check", {
            let c = check.clone();
            Box::new(move |s| said_check(s.finish_check(&c, answers)))
        }),
        ("keep the check open", {
            let c = check.clone();
            Box::new(move |s| said_check(s.touch_check(&c)))
        }),
        ("cancel the check", {
            let i = i();
            Box::new(move |s| said_check(s.cancel_check(&i, "claude", "x")))
        }),
    ];
    all_busy(&store, routes);
    drop(held);
    // Free again: the same save goes through.
    assert!(matches!(
        store.save_checked(&id, &n, &b).unwrap(),
        CheckedSave::Saved { .. }
    ));
    let _ = fs::remove_dir_all(&store.dir);
}

/// The early gate of a write takes the lock only to close an expired check.
#[test]
fn the_gate_of_an_expired_check_answers_busy_too() {
    let store = temp_store("busy-gate");
    let (id, _, _) = job_under_check(&store);
    let path = store.check_path(&id).unwrap();
    let mut v: serde_json::Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    for k in ["started_ms", "last_call_ms"] {
        assert!(v["open"][k].is_u64(), "{k}: {v:#}");
        v["open"][k] = 1.into();
    }
    fs::write(&path, v.to_string()).unwrap();
    let held = store.lock(&id).unwrap().expect("a lock");
    let i = id.clone();
    let route: Route = ("gate", Box::new(move |s| said(s.check_gate(&i, "claude"))));
    all_busy(&store, vec![route]);
    drop(held);
    store.check_gate(&id, "claude").unwrap();
    let _ = fs::remove_dir_all(&store.dir);
}

#[test]
fn every_new_job_answers_busy_while_another_program_holds_the_librarys_lock() {
    let store = temp_store("busy-library");
    let p = examples::find("gable").unwrap().project();
    let id = store.save_as(None, &p, USER_ACTOR, "Made.").unwrap();
    store.add_attachment(&id, "plan.pdf", b"%PDF").unwrap();
    let gone = store.save_as(None, &p, USER_ACTOR, "Made.").unwrap();
    let gone = store.delete(&gone, USER_ACTOR, "Old").unwrap().entry;
    let bundle = store.dir.join("job.tectorajob");
    crate::bundle::export(&store, &id, &bundle).unwrap();
    let held = store.creation_lock().unwrap().expect("a lock");
    let project = || p.clone();
    let routes: Vec<Route> = vec![
        ("new", {
            let p = project();
            Box::new(move |s| said(s.save(None, &p)))
        }),
        ("an AI's new job", {
            let p = project();
            Box::new(move |s| said(s.save_as(None, &p, "claude", "x")))
        }),
        ("the app's copy", {
            let (p, id) = (project(), id.clone());
            Box::new(move |s| said_file(s.copy_job(&id, &p, true, None)))
        }),
        ("an AI's copy", {
            let (p, id) = (project(), id.clone());
            Box::new(move |s| said_file(s.copy_job(&id, &p, true, Some(("claude", "x")))))
        }),
        ("import", {
            let bundle = bundle.clone();
            Box::new(move |s| said_file(crate::bundle::open_path_named(s, &bundle)))
        }),
        ("restore a job", {
            let gone = gone.clone();
            Box::new(move |s| said(s.restore(&gone)))
        }),
    ];
    all_busy(&store, routes);
    drop(held);
    store.restore(&gone).unwrap();
    let _ = fs::remove_dir_all(&store.dir);
}

/// The job's own lock while it comes back from the trash.
#[test]
fn a_restore_answers_busy_while_the_lock_of_the_job_is_held() {
    let store = temp_store("busy-restore");
    let p = examples::find("gable").unwrap().project();
    let id = store.save_as(None, &p, USER_ACTOR, "Made.").unwrap();
    let gone = store.delete(&id, USER_ACTOR, "Old").unwrap().entry;
    drop(store.creation_lock().unwrap());
    let held = store.lock(&id).unwrap().expect("a lock");
    let entry = gone.clone();
    let route: Route = ("restore", Box::new(move |s| said(s.restore(&entry))));
    all_busy(&store, vec![route]);
    drop(held);
    assert_eq!(store.restore(&gone).unwrap(), id);
    let _ = fs::remove_dir_all(&store.dir);
}

/// Replacing an odd entry at a lock path is one process at a time, and the
/// wait for that turn ends as well.
#[test]
fn the_repair_of_an_odd_lock_waits_a_bounded_time() {
    let store = temp_store("busy-fix");
    fs::create_dir_all(store.activity_dir()).unwrap();
    let path = store.activity_dir().join("x.lock");
    fs::create_dir(&path).unwrap();
    let held = take_lock_file(&store.activity_dir().join("x.lock.fix"))
        .unwrap()
        .expect("a lock");
    let s = Store::at(store.dir.clone()).with_write_wait(WAIT);
    let (code, _) = within(5, "the repair", move || said(s.lock("x")));
    assert_eq!(code, "busy");
    assert!(path.is_dir());
    drop(held);
    assert!(store.lock("x").unwrap().is_some());
    let _ = fs::remove_dir_all(&store.dir);
}

/// The wait is long enough for a save that calculates a large roof (2.6 to
/// 3 s at the limits of a job), and no window hangs longer.
#[test]
fn a_write_waits_ten_seconds() {
    let store = temp_store("busy-wait");
    assert_eq!(store.write_wait, Duration::from_secs(10));
    assert_eq!(store.action_wait, Duration::from_secs(3));
    let _ = fs::remove_dir_all(&store.dir);
}
