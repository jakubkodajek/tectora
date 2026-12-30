//! A damaged sidecar beside the job never blocks the user's own act
//! (`DATA-004`): Save, Accept and Revert do what they do with a whole file,
//! and what they write beside the job is read again. The check file has its
//! own tests (`tests/check_file.rs`); here the review's baseline and what the
//! library card (the summary) is made from.

use super::*;
use std::collections::BTreeMap;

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

/// The editor's save without a base, as it saves a job of which it has read
/// nothing yet (review 2026-12-30 TEST-007).
#[test]
fn a_baseline_that_cannot_be_written_is_told_beside_a_plain_save() {
    let store = temp_store("sidecar-unwritten-plain");
    let (id, _) = reviewed_job(&store);
    let mut mine = store.load(&id).unwrap();
    mine.job.customer = "Novák".into();
    while_unwritable(|| store.save(Some(id.clone()), &mine).unwrap());
    assert_eq!(store.load(&id).unwrap(), mine);
    assert!(told(&store, &id).is_some(), "{:?}", store.live());
    let _ = fs::remove_dir_all(&store.dir);
}

/// An AI's save says it in its answer too, for the client that made it
/// (review 2026-12-30 ERR-005): the live line is written over by the next.
#[test]
fn an_ais_save_answers_that_the_baseline_was_not_written() {
    let store = temp_store("sidecar-unwritten-ai");
    let (id, a1) = reviewed_job(&store);
    let save = |number: &str| {
        let was = store.load(&id).unwrap();
        let mut p = was.clone();
        p.job.number = number.into();
        store
            .save_as_checked(&id, &p, "claude", "Number", Some(&was))
            .unwrap()
    };
    let saved = while_unwritable(|| save("N-1"));
    assert_eq!(store.load(&id).unwrap().job.number, "N-1");
    assert_eq!(not_written(&saved), Some(true), "{saved:?}");
    // Nothing of the review is lost, and a save that writes it says nothing.
    let saved = save("N-2");
    assert_eq!(not_written(&saved), None, "{saved:?}");
    let review = store.pending_review(&id).unwrap().expect("waits");
    assert_eq!((review.since_ts_ms, review.count), (a1, 3));
    let _ = fs::remove_dir_all(&store.dir);
}

/// Every file of the library by its name in it, without the live line and
/// the locks.
fn library_files(store: &Store) -> BTreeMap<String, Vec<u8>> {
    fn walk(root: &Path, dir: &Path, out: &mut BTreeMap<String, Vec<u8>>) {
        for e in fs::read_dir(dir).unwrap().flatten() {
            let p = e.path();
            if p.is_dir() {
                walk(root, &p, out);
                continue;
            }
            let name = p.strip_prefix(root).unwrap().to_string_lossy().into_owned();
            if !name.contains("live") && !name.contains("lock") {
                out.insert(name, fs::read(&p).unwrap());
            }
        }
    }
    let mut out = BTreeMap::new();
    walk(&store.dir, &store.dir, &mut out);
    out
}

/// A revert that puts an AI's change back after its removal was accepted opens
/// a review only by its baseline (ADR-0007, R8), which no later read finds in
/// the log: while that cannot be written nothing is, and nothing is told that
/// would not come true (review 2026-12-30 ERR-002).
#[test]
fn a_change_put_back_whose_review_cannot_be_written_is_not_put_back() {
    type Act = fn(&Store, &str, u64) -> Result<RevertedChanges, StoreError>;
    let acts: [(&str, Act); 2] = [
        ("Revert of the revert", |s, id, ts| {
            s.revert_to_counted(id, ts, USER_ACTOR, None)
        }),
        ("the revert taken back", |s, id, ts| {
            s.take_back_revert(id, ts, ts, USER_ACTOR)
        }),
    ];
    for (name, act) in acts {
        let store = temp_store("sidecar-put-back");
        let (id, _) = reviewed_job(&store);
        store.revert_last(&id, USER_ACTOR, None).unwrap();
        let ts = store.activity(&id).unwrap().last().unwrap().ts_ms;
        store.mark_reviewed(&id, ts).unwrap();
        assert!(store.pending_review(&id).unwrap().is_none());
        quiet(&store);
        let before = library_files(&store);
        let got = while_unwritable(|| act(&store, &id, ts));
        match got {
            Ok(r) => panic!(
                "{name}: put back ({:?}) with the review {:?}",
                r.project.notes,
                store.pending_review(&id).unwrap().map(|p| p.count)
            ),
            Err(e) => assert_eq!(e.code(), "disk_full", "{name}: {e:?}"),
        }
        assert!(library_files(&store) == before, "{name}: written");
        assert!(told(&store, &id).is_none(), "{name}: {:?}", store.live());
        // Once it can be written the change is back and waits.
        assert_eq!(act(&store, &id, ts).unwrap().project.notes, "A1", "{name}");
        assert!(store.pending_review(&id).unwrap().is_some(), "{name}");
        let _ = fs::remove_dir_all(&store.dir);
    }
}

/// The user's copy carries the review that waits, an AI's waits as its own new
/// job: one whose review cannot be written is no copy, and nothing of it is
/// left, in the trash neither (review 2026-12-30 ERR-003).
#[test]
fn a_copy_whose_review_cannot_be_written_leaves_nothing() {
    for logged in [None, Some(("claude", "Copied"))] {
        let store = temp_store("sidecar-copy");
        let (id, _) = reviewed_job(&store);
        store.add_attachment(&id, "plan.pdf", b"%PDF-1.4").unwrap();
        let copy = store.load(&id).unwrap();
        let before = library_files(&store);
        let got = while_unwritable(|| store.copy_job(&id, &copy, true, logged));
        assert!(got.is_err(), "{logged:?}: copied as {got:?}");
        let now = library_files(&store);
        let left: Vec<_> = now.keys().filter(|k| !before.contains_key(*k)).collect();
        assert!(left.is_empty(), "{logged:?}: {left:?}");
        assert!(now == before, "{logged:?}: the source was written");
        let new = store.copy_job(&id, &copy, true, logged).unwrap();
        assert!(store.pending_review(&new).unwrap().is_some(), "{logged:?}");
        let _ = fs::remove_dir_all(&store.dir);
    }
}

// ---- the record of a recalculated offer (DATA-010) ----

/// A record that is there and cannot be read is not "never recalculated": who
/// asks gets the error, and a save that stores another result leaves the file
/// alone, with the offer's figures in it (review 2026-12-30 ERR-006).
#[test]
fn a_record_of_the_offer_that_cannot_be_read_is_an_error_and_is_kept() {
    // What makes it unreadable: a folder in its place, and where there are
    // links one to itself, which a write would replace.
    let ways: &[&str] = if cfg!(unix) {
        &["folder", "link"]
    } else {
        &["folder"]
    };
    for &way in ways {
        let store = temp_store("sidecar-origin");
        let (id, _) = old_offer(&store);
        store.refresh_entry(&id).unwrap().expect("recalculated");
        let known = store.recalculation(&id).unwrap().expect("known");
        let path = store.result_origin_path(&id).unwrap();
        let aside = path.with_extension("aside");
        fs::rename(&path, &aside).unwrap();
        #[cfg(unix)]
        if way == "link" {
            std::os::unix::fs::symlink(&path, &path).unwrap();
        }
        if way == "folder" {
            fs::create_dir(&path).unwrap();
        }
        let got = store.recalculation(&id);
        assert!(got.is_err(), "{way}: answered {got:?}");
        // The user stores the result anew: saved, the record stays.
        let was = store.load(&id).unwrap();
        let mut mine = was.clone();
        let taken = was.result_snapshot.as_ref().unwrap().taken_ms;
        mine.result_snapshot = Some(crate::snapshot::take(&mine));
        mine.result_snapshot.as_mut().unwrap().taken_ms = taken + 1;
        store.save_checked(&id, &mine, &was).unwrap();
        assert_eq!(store.load(&id).unwrap(), mine, "{way}");
        let kind = fs::symlink_metadata(&path).unwrap().file_type();
        assert!(!kind.is_file(), "{way}: the record was written over");
        // Readable again it is the one it was.
        if kind.is_dir() {
            fs::remove_dir(&path).unwrap();
        } else {
            fs::remove_file(&path).unwrap();
        }
        fs::rename(&aside, &path).unwrap();
        store.save_checked(&id, &was, &mine).unwrap();
        assert_eq!(store.recalculation(&id).unwrap(), Some(known), "{way}");
        let _ = fs::remove_dir_all(&store.dir);
    }
}

/// The app's Export brings the record of the recalculation along, so while it
/// cannot be read there is no bundle: one without the offer's figures would say
/// they never changed (`DATA-010`, review round 2, R2-1).
#[test]
fn the_apps_export_fails_while_the_record_of_the_offer_cannot_be_read() {
    let ways: &[&str] = if cfg!(unix) {
        &["folder", "link"]
    } else {
        &["folder"]
    };
    for &way in ways {
        let store = temp_store("sidecar-origin-export");
        let (id, _) = old_offer(&store);
        store.refresh_entry(&id).unwrap().expect("recalculated");
        let path = store.result_origin_path(&id).unwrap();
        let aside = path.with_extension("aside");
        fs::rename(&path, &aside).unwrap();
        in_place_of(&path, way);
        let out = store.dir.join("out");
        fs::create_dir(&out).unwrap();
        let to = out.join("Offer");
        let left = || -> Vec<_> {
            (fs::read_dir(&out).unwrap().flatten())
                .map(|e| e.file_name())
                .collect()
        };
        let got = crate::jobcommands::export_job(&store, &id, &to);
        assert!(got.is_err(), "{way}: exported {:?}", left());
        assert!(left().is_empty(), "{way}: {:?}", left());
        clear(&path);
        fs::rename(&aside, &path).unwrap();
        crate::jobcommands::export_job(&store, &id, &to).unwrap();
        assert_eq!(left().len(), 1, "{way}");
        let _ = fs::remove_dir_all(&store.dir);
    }
}

// ---- a review without a usable baseline (review round 2, R2-4) ----

/// Puts at `path`, where nothing is, what no baseline is read from.
fn in_place_of(path: &Path, what: &str) {
    match what {
        "missing" => {}
        "damaged" => fs::write(path, "{").unwrap(),
        "folder" => fs::create_dir(path).unwrap(),
        #[cfg(unix)]
        "dangling link" => std::os::unix::fs::symlink("/nonexistent/x", path).unwrap(),
        #[cfg(unix)]
        "link" => std::os::unix::fs::symlink(path, path).unwrap(),
        _ => unreachable!("{what}"),
    }
}

/// Takes away what [`in_place_of`] put there.
fn clear(path: &Path) {
    if fs::symlink_metadata(path).unwrap().is_dir() {
        fs::remove_dir(path).unwrap();
    } else {
        fs::remove_file(path).unwrap();
    }
}

fn no_baselines() -> Vec<&'static str> {
    let mut all = vec!["missing", "damaged", "folder"];
    if cfg!(unix) {
        all.push("dangling link");
    }
    all
}

/// The AI sets a pitch, the baseline is not written; the user sets that pitch
/// anew and a value the AI never touched. What the job was before the AI cannot
/// be told from what the user made of it: Revert all says so and takes nothing
/// away.
#[test]
fn revert_all_without_a_baseline_never_takes_the_users_edits() {
    // Also with the one from before the AI's save still there.
    for what in std::iter::once("as it was").chain(no_baselines()) {
        let store = temp_store("sidecar-no-baseline");
        let id = users_job(&store);
        let mut ai = store.load(&id).unwrap();
        ai.parts[0].edges[0].pitch_deg = 31.0;
        while_unwritable(|| {
            store
                .save_as(Some(id.clone()), &ai, "claude", "Wall 1: 31")
                .unwrap()
        });
        let a1 = store.activity(&id).unwrap().last().unwrap().ts_ms;
        let path = store.baseline_path(&id).unwrap();
        if what != "as it was" {
            let _ = fs::remove_file(&path);
            in_place_of(&path, what);
        }
        // `.activity` takes files again; the user edits and saves.
        let mut mine = ai.clone();
        mine.parts[0].edges[0].pitch_deg = 50.0;
        mine.parts[0].edges[2].overhang = 0.77;
        store.save_checked(&id, &mine, &ai).unwrap();
        assert_eq!(store.load(&id).unwrap(), mine, "{what}");
        assert!(store.pending_review(&id).unwrap().is_some(), "{what}");
        let got = store.revert_review(&id, a1, USER_ACTOR, None);
        let now = store.load(&id).unwrap();
        let edges = &now.parts[0].edges;
        assert_eq!(
            (edges[0].pitch_deg, edges[2].overhang),
            (50.0, 0.77),
            "{what}: the user's own pitch and overhang"
        );
        assert_eq!(now, mine, "{what}");
        match got {
            Ok(r) => panic!("{what}: undone {}", r.undone),
            Err(e) => assert_eq!(e.code(), "revert_conflict", "{what}: {e:?}"),
        }
        // Accept still settles it.
        store.mark_reviewed(&id, a1).unwrap();
        assert!(store.pending_review(&id).unwrap().is_none(), "{what}");
        assert_eq!(store.load(&id).unwrap(), mine, "{what}");
        let _ = fs::remove_dir_all(&store.dir);
    }
}

/// The same with a baseline that was written and then lost.
#[test]
fn revert_all_after_the_baseline_was_lost_never_takes_the_users_edits() {
    for what in no_baselines() {
        let store = temp_store("sidecar-lost-baseline");
        let id = users_job(&store);
        let mut ai = store.load(&id).unwrap();
        ai.parts[0].edges[0].pitch_deg = 31.0;
        store
            .save_as(Some(id.clone()), &ai, "claude", "Wall 1: 31")
            .unwrap();
        let a1 = store.activity(&id).unwrap().last().unwrap().ts_ms;
        let path = store.baseline_path(&id).unwrap();
        fs::remove_file(&path).unwrap();
        in_place_of(&path, what);
        let mut mine = ai.clone();
        mine.parts[0].edges[0].pitch_deg = 50.0;
        mine.parts[0].edges[2].overhang = 0.77;
        store.save_checked(&id, &mine, &ai).unwrap();
        let got = store.revert_review(&id, a1, USER_ACTOR, None);
        assert_eq!(
            got.map(|r| r.undone).map_err(|e| e.code()),
            Err("revert_conflict"),
            "{what}"
        );
        assert_eq!(store.load(&id).unwrap(), mine, "{what}");
        let _ = fs::remove_dir_all(&store.dir);
    }
}

/// The review that is left when only the AI's first step is accepted is taken
/// from the log the same way, though the baseline file is whole.
#[test]
fn revert_all_after_an_accept_of_the_first_step_never_takes_the_users_edits() {
    let store = temp_store("sidecar-accepted-baseline");
    let id = users_job(&store);
    let a1 = ai_change(&store, &id, 1);
    let mut ai = store.load(&id).unwrap();
    ai.parts[0].edges[0].pitch_deg = 31.0;
    store
        .save_as(Some(id.clone()), &ai, "claude", "Wall 1: 31")
        .unwrap();
    let a2 = store.activity(&id).unwrap().last().unwrap().ts_ms;
    let mut mine = ai.clone();
    mine.parts[0].edges[0].pitch_deg = 50.0;
    mine.parts[0].edges[2].overhang = 0.77;
    store.save_checked(&id, &mine, &ai).unwrap();
    store.mark_reviewed(&id, a1).unwrap();
    let got = store.revert_review(&id, a2, USER_ACTOR, None);
    assert_eq!(
        got.map(|r| r.undone).map_err(|e| e.code()),
        Err("revert_conflict")
    );
    assert_eq!(store.load(&id).unwrap(), mine);
    store.mark_reviewed(&id, a2).unwrap();
    assert!(store.pending_review(&id).unwrap().is_none());
    let _ = fs::remove_dir_all(&store.dir);
}

/// With a folder or a link in the baseline's place nothing of the review is
/// written, and the editor's save answers so (`DATA-004`).
#[test]
fn a_save_tells_of_a_folder_or_a_link_in_the_place_of_the_baseline() {
    for what in no_baselines() {
        if !["folder", "dangling link"].contains(&what) {
            continue;
        }
        let store = temp_store("sidecar-foreign-baseline");
        let (id, _) = reviewed_job(&store);
        let path = store.baseline_path(&id).unwrap();
        fs::remove_file(&path).unwrap();
        in_place_of(&path, what);
        let was = store.load(&id).unwrap();
        let mut mine = was.clone();
        mine.job.customer = "Novák".into();
        let saved = store.save_checked(&id, &mine, &was).unwrap();
        assert_eq!(store.load(&id).unwrap(), mine, "{what}");
        assert_eq!(not_written(&saved), Some(true), "{what}: {saved:?}");
        assert!(told(&store, &id).is_some(), "{what}: {:?}", store.live());
        let _ = fs::remove_dir_all(&store.dir);
    }
}
