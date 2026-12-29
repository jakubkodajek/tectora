//! A damaged sidecar beside the job never blocks the user's own act
//! (`DATA-004`): Save, Accept and Revert do what they do with a whole file,
//! and what they write beside the job is read again. The check file has its
//! own tests (`tests/check_file.rs`); here the review's baseline and what the
//! library card (the summary) is made from.

use super::*;

/// What stands in place of a sidecar file.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Damage {
    Empty,
    /// The first half of the good file, as a write a crash cut off.
    CutOff,
    /// Bytes that are no text.
    Binary,
    /// JSON, but of another shape.
    OtherShape,
    /// Not a file at all: it can be neither read nor written over.
    Folder,
}

const DAMAGES: &[Damage] = &[
    Damage::Empty,
    Damage::CutOff,
    Damage::Binary,
    Damage::OtherShape,
    Damage::Folder,
];

fn damage(path: &Path, how: Damage) {
    let good = fs::read(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    assert!(good.len() > 2, "{}: nothing to damage", path.display());
    let bytes = match how {
        Damage::Empty => Vec::new(),
        Damage::CutOff => good[..good.len() / 2].to_vec(),
        Damage::Binary => vec![0xff, 0x00, 0xfe, 0x80],
        Damage::OtherShape => b"[{\"format\":\"one\"}]".to_vec(),
        Damage::Folder => {
            fs::remove_file(path).unwrap();
            fs::create_dir(path).unwrap();
            fs::write(path.join("someone's.txt"), "x").unwrap();
            return;
        }
    };
    fs::write(path, bytes).unwrap();
}

/// A job of the user with one AI change (A1, the notes) waiting for review
/// and the user's own unlogged edit (the number) after it, its baseline file
/// damaged: its id, the job as created and the time of the AI's entry.
fn job_with_damaged_baseline(store: &Store, how: Damage) -> (String, Project, u64) {
    let id = users_job(store);
    let created = store.load(&id).unwrap();
    let a1 = ai_change(store, &id, 1);
    let mut p = store.load(&id).unwrap();
    p.job.number = "N-1".into();
    store.save(Some(id.clone()), &p).unwrap();
    damage(&store.baseline_path(&id).unwrap(), how);
    (id, created, a1)
}

/// The baseline file is one Tectora reads again, or what stood in its place
/// is still there untouched.
fn baseline_is_whole_or_foreign(store: &Store, id: &str, how: Damage) {
    let path = store.baseline_path(id).unwrap();
    if how == Damage::Folder {
        assert_eq!(fs::read(path.join("someone's.txt")).unwrap(), b"x");
    } else {
        assert_eq!(baseline_json(store, id)["format"], 1, "{how:?}");
    }
}

#[test]
fn a_damaged_baseline_never_blocks_the_users_save() {
    for &how in DAMAGES {
        let store = temp_store("sidecar-save");
        let (id, created, a1) = job_with_damaged_baseline(&store, how);
        let mut p = store.load(&id).unwrap();
        p.job.customer = "Novák".into();
        // The editor's autosave, then a logged save.
        store.save(Some(id.clone()), &p).unwrap();
        assert_eq!(store.load(&id).unwrap(), p, "{how:?}");
        let review = store
            .pending_review(&id)
            .unwrap()
            .expect("the AI's change waits");
        assert_eq!(review.since_ts_ms, a1, "{how:?}");
        // The user's own edits are not what the review offers to undo.
        let mut settled = created.clone();
        settled.job.number = "N-1".into();
        settled.job.customer = "Novák".into();
        assert_eq!(review.before.as_ref(), Some(&settled), "{how:?}");
        p.job.address = "Brno".into();
        store
            .save_as(Some(id.clone()), &p, USER_ACTOR, "Address")
            .unwrap();
        assert_eq!(store.load(&id).unwrap(), p, "{how:?}");
        baseline_is_whole_or_foreign(&store, &id, how);
        let _ = fs::remove_dir_all(&store.dir);
    }
}

#[test]
fn a_damaged_baseline_never_blocks_accept() {
    for &how in DAMAGES {
        let store = temp_store("sidecar-accept");
        let (id, _, a1) = job_with_damaged_baseline(&store, how);
        let before = store.load(&id).unwrap();
        assert_eq!(store.mark_reviewed(&id, a1).unwrap(), a1, "{how:?}");
        assert!(
            store.pending_review(&id).unwrap().is_none(),
            "{how:?}: settled"
        );
        assert_eq!(store.load(&id).unwrap(), before, "{how:?}");
        // The next AI change is a review of its own, from the accepted job.
        let a2 = ai_change(&store, &id, 2);
        let review = store.pending_review(&id).unwrap().expect("a new review");
        assert_eq!(review.since_ts_ms, a2, "{how:?}");
        assert_eq!(review.before.as_ref(), Some(&before), "{how:?}");
        baseline_is_whole_or_foreign(&store, &id, how);
        let _ = fs::remove_dir_all(&store.dir);
    }
}

#[test]
fn a_damaged_baseline_never_blocks_a_revert() {
    for &how in DAMAGES {
        let store = temp_store("sidecar-revert");
        // The three ways the user takes the AI's change out: Revert all of
        // the banner, a history entry's Revert, the last change's Revert.
        for way in 0..3 {
            let (id, created, a1) = job_with_damaged_baseline(&store, how);
            let mut want = created;
            want.job.number = "N-1".into();
            let r = match way {
                0 => store.revert_review(&id, a1, USER_ACTOR, None),
                1 => store.revert_to_counted(&id, a1, USER_ACTOR, None),
                _ => store.revert_last_reported(&id, USER_ACTOR, None, Some(a1)),
            }
            .unwrap_or_else(|e| panic!("{how:?}, way {way}: {e}"));
            assert_eq!(r.project, want, "{how:?}, way {way}");
            assert_eq!((r.undone, r.undone_ai), (1, 1), "{how:?}, way {way}");
            assert_eq!(store.load(&id).unwrap(), want, "{how:?}, way {way}");
            assert!(
                store.pending_review(&id).unwrap().is_none(),
                "{how:?}, way {way}"
            );
            baseline_is_whole_or_foreign(&store, &id, how);
        }
        let _ = fs::remove_dir_all(&store.dir);
    }
}

/// The library card is made from the job and the files beside it. A damaged
/// one costs at most what it said: the job is listed with its figures and
/// opens, saves, accepts and reverts.
#[test]
fn a_damaged_file_behind_the_library_card_never_hides_or_blocks_the_job() {
    for &how in DAMAGES {
        for which in ["baseline", "review", "result", "log"] {
            let store = temp_store("sidecar-card");
            let (id, _) = old_offer(&store);
            store.refresh_stored_result(&id).unwrap();
            let log = store.activity(&id).unwrap();
            store.mark_reviewed(&id, log.last().unwrap().ts_ms).unwrap();
            let a1 = ai_change(&store, &id, 1);
            let good = store.summarize(&id).unwrap();
            assert_eq!(good.review_pending, Some(1));
            assert!(good.roof_area > 0.0);
            damage(
                &match which {
                    "baseline" => store.baseline_path(&id),
                    "review" => store.review_path(&id),
                    "result" => store.result_origin_path(&id),
                    _ => store.activity_path(&id),
                }
                .unwrap(),
                how,
            );
            let case = format!("{which} {how:?}");
            let (cards, broken) = store.scan().unwrap();
            assert!(broken.is_empty(), "{case}: {broken:?}");
            assert_eq!(cards.len(), 1, "{case}");
            let card = &cards[0];
            assert_eq!(card.id, id, "{case}");
            assert_eq!(card.name, good.name, "{case}");
            assert_eq!(card.roof_area, good.roof_area, "{case}");
            assert_eq!(card.stored_area, good.stored_area, "{case}");
            assert_eq!(card.has_result, good.has_result, "{case}");
            if which == "baseline" {
                assert_eq!(card.review_pending, Some(1), "{case}");
            }
            // The user's own acts go on.
            let mut p = store.load(&id).unwrap();
            p.job.customer = "Novák".into();
            store.save(Some(id.clone()), &p).unwrap();
            assert_eq!(store.load(&id).unwrap(), p, "{case}");
            if which == "baseline" || which == "result" {
                store
                    .revert_review(&id, a1, USER_ACTOR, None)
                    .unwrap_or_else(|e| panic!("{case}: {e}"));
                assert_eq!(store.load(&id).unwrap().job.customer, "Novák", "{case}");
                assert_ne!(store.load(&id).unwrap().notes, "A1", "{case}");
            }
            let _ = fs::remove_dir_all(&store.dir);
        }
    }
}

/// The summary itself is kept in memory only: listing the library writes no
/// file, so there is no summary file that could be damaged or fail.
#[test]
fn listing_the_library_writes_no_file() {
    fn files(dir: &Path) -> Vec<(PathBuf, u64)> {
        let mut out = Vec::new();
        for e in fs::read_dir(dir).unwrap().flatten() {
            let p = e.path();
            if p.is_dir() {
                out.extend(files(&p));
            } else {
                out.push((p, e.metadata().unwrap().len()));
            }
        }
        out.sort();
        out
    }
    let store = temp_store("sidecar-none");
    let id = users_job(&store);
    ai_change(&store, &id, 1);
    let before = files(&store.dir);
    assert_eq!(store.scan().unwrap().0.len(), 1);
    store.summarize(&id).unwrap();
    assert_eq!(files(&store.dir), before);
    let _ = fs::remove_dir_all(&store.dir);
}

// ---- a baseline that cannot be written (DATA-004) ----

/// Runs `f` while the baseline file cannot be written.
fn while_unwritable<T>(f: impl FnOnce() -> T) -> T {
    FAIL_BASELINE_WRITE.with(|k| k.set(true));
    let out = f();
    FAIL_BASELINE_WRITE.with(|k| k.set(false));
    out
}

/// The live line says that the baseline of `id` was not written, and names
/// the file; `None` when it says anything else.
fn told(store: &Store, id: &str) -> Option<LiveStatus> {
    let l = store.live()?;
    (l.kind.as_deref() == Some("baseline_not_written")).then(|| {
        assert_eq!(l.actor, ENGINE_ACTOR);
        assert_eq!(l.project_id.as_deref(), Some(id));
        let file = format!(".activity/{id}.baseline.json");
        assert_eq!(l.name.as_deref(), Some(file.as_str()));
        assert!(!l.message.is_empty());
        assert!(!l.follow, "it opens no job");
        l
    })
}

fn quiet(store: &Store) {
    let status: LiveStatus = serde_json::from_value(serde_json::json!({
        "ts_ms": 1, "actor": "claude", "message": "m", "project_id": null
    }))
    .unwrap();
    store.set_live(&status);
}

/// What the save answers the app with, its field for the baseline.
fn not_written(saved: &CheckedSave) -> Option<bool> {
    let answer = serde_json::to_value(saved).unwrap();
    assert_eq!(answer["status"], "saved", "{answer}");
    answer.get("review_not_written").and_then(|v| v.as_bool())
}

/// A job of the user with an AI's change waiting, and nothing told yet.
fn reviewed_job(store: &Store) -> (String, u64) {
    let id = users_job(store);
    let a1 = ai_change(store, &id, 1);
    quiet(store);
    (id, a1)
}

#[test]
fn a_baseline_that_cannot_be_written_is_told_beside_the_save() {
    let store = temp_store("sidecar-unwritten");
    let (id, a1) = reviewed_job(&store);
    let good = fs::read(store.baseline_path(&id).unwrap()).unwrap();
    let was = store.load(&id).unwrap();
    let mut mine = was.clone();
    mine.job.customer = "Novák".into();
    let saved = while_unwritable(|| store.save_checked(&id, &mine, &was).unwrap());
    // The act is done, the file is as it was, and the app is told.
    assert_eq!(store.load(&id).unwrap(), mine);
    let now = fs::read(store.baseline_path(&id).unwrap()).unwrap();
    assert!(now == good, "it was written all the same");
    assert_eq!(not_written(&saved), Some(true), "{saved:?}");
    assert!(told(&store, &id).is_some(), "{:?}", store.live());
    // The next read catches it up, and the next save that writes it says
    // nothing.
    let review = store
        .pending_review(&id)
        .unwrap()
        .expect("the AI's change waits");
    assert_eq!(review.since_ts_ms, a1);
    assert_eq!(review.before.unwrap().job.customer, "Novák");
    let mut next = mine.clone();
    next.job.address = "Brno".into();
    let saved = store.save_checked(&id, &next, &mine).unwrap();
    assert_eq!(not_written(&saved), None, "{saved:?}");
    let r = store.revert_review(&id, a1, USER_ACTOR, None).unwrap();
    assert_eq!(r.project.job.customer, "Novák");
    assert_eq!(r.project.job.address, "Brno");
    // The app and AI clients know the kind.
    assert!(LIVE_KINDS.contains(&"baseline_not_written"));
    let _ = fs::remove_dir_all(&store.dir);
}

/// The acts that are logged: done as with a file that is written, and told.
#[test]
fn a_baseline_that_cannot_be_written_is_told_beside_accept_and_revert() {
    type Act = fn(&Store, &str, u64);
    let acts: [(&str, Act); 5] = [
        ("an AI's save", |s, id, _| {
            ai_change(s, id, 2);
            assert_eq!(s.load(id).unwrap().job.address, "A2");
        }),
        ("the user's logged save", |s, id, _| {
            let mut p = s.load(id).unwrap();
            p.job.customer = "Novák".into();
            s.save_as(Some(id.into()), &p, USER_ACTOR, "Mine").unwrap();
            assert_eq!(s.load(id).unwrap(), p);
        }),
        ("Accept", |s, id, a1| {
            assert_eq!(s.mark_reviewed(id, a1).unwrap(), a1);
            assert_eq!(s.load(id).unwrap().notes, "A1");
        }),
        ("Revert all", |s, id, a1| {
            let r = s.revert_review(id, a1, USER_ACTOR, None).unwrap();
            assert_eq!((r.undone, r.undone_ai), (1, 1));
            assert_ne!(s.load(id).unwrap().notes, "A1");
        }),
        ("a revert", |s, id, a1| {
            s.revert_last_reported(id, USER_ACTOR, None, Some(a1))
                .unwrap();
            assert_ne!(s.load(id).unwrap().notes, "A1");
        }),
    ];
    for (name, act) in acts {
        // Also with a folder of another program in its place: what is there
        // cannot be written over.
        for foreign in [false, true] {
            let store = temp_store("sidecar-unwritten-act");
            let (id, a1) = reviewed_job(&store);
            if foreign {
                damage(&store.baseline_path(&id).unwrap(), Damage::Folder);
                act(&store, &id, a1);
                baseline_is_whole_or_foreign(&store, &id, Damage::Folder);
            } else {
                while_unwritable(|| act(&store, &id, a1));
            }
            assert!(
                told(&store, &id).is_some(),
                "{name}, folder {foreign}: {:?}",
                store.live()
            );
            let _ = fs::remove_dir_all(&store.dir);
        }
    }
}

/// What the switch left behind is caught up from the log and the job, and a
/// baseline that is written tells nothing.
#[test]
fn a_baseline_that_is_written_tells_nothing() {
    let store = temp_store("sidecar-written");
    let (id, a1) = reviewed_job(&store);
    let was = store.load(&id).unwrap();
    let mut mine = was.clone();
    mine.job.customer = "Novák".into();
    let saved = store.save_checked(&id, &mine, &was).unwrap();
    let answer = serde_json::to_value(&saved).unwrap();
    assert!(answer.get("review_not_written").is_none(), "{answer}");
    ai_change(&store, &id, 2);
    store.mark_reviewed(&id, a1).unwrap();
    store.revert_last(&id, USER_ACTOR, None).unwrap();
    assert!(told(&store, &id).is_none(), "{:?}", store.live());
    // An Accept, an AI's first change and Revert all whose baseline was not
    // written are what the next read finds.
    for lost in [true, false] {
        let on = |f: &dyn Fn()| if lost { while_unwritable(f) } else { f() };
        let (id, a1) = reviewed_job(&store);
        on(&|| assert_eq!(store.mark_reviewed(&id, a1).unwrap(), a1));
        assert!(
            store.pending_review(&id).unwrap().is_none(),
            "accepted, {lost}"
        );
        let accepted = store.load(&id).unwrap();
        on(&|| assert!(ai_change(&store, &id, 2) > a1));
        let review = store.pending_review(&id).unwrap().expect("a new review");
        assert_eq!(review.before.as_ref(), Some(&accepted), "{lost}");
        let since = review.since_ts_ms;
        on(&|| drop(store.revert_review(&id, since, USER_ACTOR, None).unwrap()));
        assert!(
            store.pending_review(&id).unwrap().is_none(),
            "reverted, {lost}"
        );
        assert_eq!(store.load(&id).unwrap(), accepted, "{lost}");
    }
    let _ = fs::remove_dir_all(&store.dir);
}
