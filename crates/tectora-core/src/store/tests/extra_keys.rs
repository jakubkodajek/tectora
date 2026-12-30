//! `DATA-008`: a top-level key this Tectora does not know stays with the job
//! on every way it goes, so a later one may add job notes without a new
//! format.

use super::*;

fn noted(mut p: Project) -> Project {
    p.extra.insert(
        "later".into(),
        serde_json::json!({ "a": [1, 2.5, "x"], "b": null }),
    );
    p
}

fn job() -> Project {
    noted(examples::find("gable").unwrap().project())
}

#[test]
fn unknown_top_level_keys_survive_a_logged_save_and_its_revert() {
    let store = temp_store("extra-revert");
    let first = job();
    let id = store.save_as(None, &first, USER_ACTOR, "create").unwrap();
    let mut p = store.load(&id).unwrap();
    p.notes = "AI".into();
    store
        .save_as(Some(id.clone()), &p, "claude", "notes")
        .unwrap();
    assert_eq!(store.load(&id).unwrap().extra, first.extra);
    let step = store.activity(&id).unwrap().last().unwrap().ts_ms;
    assert_eq!(store.revert_to(&id, step, USER_ACTOR, None).unwrap(), first);
    assert_eq!(store.load(&id).unwrap(), first);
    let _ = fs::remove_dir_all(&store.dir);
}

/// An AI change, a save of the user during the review, then Revert all.
#[test]
fn unknown_top_level_keys_survive_the_review_and_revert_all() {
    let store = temp_store("extra-review");
    let id = store.save_as(None, &job(), USER_ACTOR, "create").unwrap();
    let mut p = store.load(&id).unwrap();
    p.notes = "AI".into();
    store
        .save_as(Some(id.clone()), &p, "claude", "notes")
        .unwrap();
    let base = store.load(&id).unwrap();
    let mut mine = base.clone();
    mine.job.address = "Mine".into();
    store.save_checked(&id, &mine, &base).unwrap();
    let review = store.pending_review(&id).unwrap().unwrap();
    assert_eq!(review.before.unwrap().extra, job().extra);
    let back = store
        .revert_to(&id, review.since_ts_ms, USER_ACTOR, None)
        .unwrap();
    assert_eq!(
        (back.notes.as_str(), back.job.address.as_str()),
        ("", "Mine")
    );
    assert_eq!(back.extra, job().extra);
    let _ = fs::remove_dir_all(&store.dir);
}

#[test]
fn unknown_top_level_keys_survive_a_trimmed_log() {
    const WINDOW: u64 = 60_000;
    let store = temp_store("extra-trim").with_activity_window(WINDOW);
    let mut p = job();
    let id = store.save_as(None, &p, USER_ACTOR, "create").unwrap();
    let log = store.activity_path(&id).unwrap();
    let line = fs::read_to_string(&log).unwrap();
    fs::write(&log, line.repeat(3 * WINDOW as usize / line.len())).unwrap();
    p.notes = "AI".into();
    store
        .save_as(Some(id.clone()), &p, "claude", "notes")
        .unwrap();
    assert!(fs::metadata(&log).unwrap().len() <= WINDOW);
    let kept = store.activity(&id).unwrap();
    assert!(!kept.is_empty());
    for e in &kept {
        for state in [&e.before, &e.after].into_iter().flatten() {
            assert_eq!(state.extra, job().extra);
        }
    }
    let _ = fs::remove_dir_all(&store.dir);
}

#[test]
fn unknown_top_level_keys_survive_a_copy() {
    let store = temp_store("extra-copy");
    let id = store.save(None, &job()).unwrap();
    let mut copy = store.load(&id).unwrap();
    crate::library::prepare_copy(&mut copy, "Copy", None);
    let new = store.copy_job(&id, &copy, true, None).unwrap();
    assert_eq!(store.load(&new).unwrap().extra, job().extra);
    let _ = fs::remove_dir_all(&store.dir);
}
