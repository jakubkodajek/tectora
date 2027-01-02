//! Reverts and their summaries.

use super::*;
use crate::edit::judging::{Fault, while_failing};
use crate::geom::Point2;

/// Design A item 4 (ERR-801): "revert the latest change" names the
/// entry the button was drawn on; when an AI saved meanwhile nothing is
/// undone.
#[test]
fn revert_last_refuses_when_another_change_is_the_latest_by_now() {
    let store = temp_store("revert-expect");
    let p = examples::find("gable").unwrap().project();
    let id = store.save(None, &p).unwrap();
    let mut a = p.clone();
    a.notes = "first".into();
    store
        .save_as(Some(id.clone()), &a, "claude", "First")
        .unwrap();
    let first = store.activity(&id).unwrap().last().unwrap().ts_ms;
    let mut b = a.clone();
    b.name = "Second".into();
    store
        .save_as(Some(id.clone()), &b, "claude", "Second")
        .unwrap();
    let e = store
        .revert_last_expecting(&id, USER_ACTOR, None, Some(first))
        .unwrap_err();
    assert_eq!(e.code(), "revert_stale");
    assert_eq!(e.id(), Some(id.as_str()));
    assert_eq!(store.load(&id).unwrap(), b);
    assert_eq!(store.activity(&id).unwrap().len(), 2);
    let second = store.activity(&id).unwrap().last().unwrap().ts_ms;
    let back = store
        .revert_last_expecting(&id, USER_ACTOR, None, Some(second))
        .unwrap();
    assert_eq!(back, a);
    // The next one to undo is the first by now.
    assert_eq!(
        store
            .revert_last_expecting(&id, USER_ACTOR, None, Some(first))
            .unwrap(),
        p
    );
    let _ = fs::remove_dir_all(&store.dir);
}

#[test]
fn revert_all_after_more_ai_steps_than_the_log_keeps_restores_the_users_version() {
    // ERR-015: the trimmed log must keep the entry that holds the
    // version before the pending AI changes.
    let store = temp_store("long-review");
    let mut p = examples::find("gable").unwrap().project();
    let id = store.save_as(None, &p, USER_ACTOR, "create").unwrap();
    let mine = p.clone();
    for i in 1..=ACTIVITY_KEEP + 5 {
        p.parts[0].edges[0].overhang = 0.5 + i as f64 / 100.0;
        store
            .save_as(Some(id.clone()), &p, "claude", &format!("step {i}"))
            .unwrap();
    }
    assert_eq!(store.activity(&id).unwrap().len(), ACTIVITY_KEEP);
    let pending = store.pending_review(&id).unwrap().unwrap();
    assert_eq!(pending.before.as_ref(), Some(&mine));
    // The review starts at the AI's first step, which the log no longer
    // holds; Revert all from there writes the baseline (ADR 0007; was:
    // the oldest kept entry stood for it).
    let oldest = store.activity(&id).unwrap()[0].ts_ms;
    assert!(pending.since_ts_ms < oldest);
    assert_eq!(
        store
            .revert_to(&id, pending.since_ts_ms, USER_ACTOR, None)
            .unwrap(),
        mine
    );
    assert_eq!(store.load(&id).unwrap(), mine);
    let _ = fs::remove_dir_all(&store.dir);
}

#[test]
fn records_activity_and_reverts() {
    let store = temp_store("activity");
    let a = examples::find("hip").unwrap().project();
    let id = store
        .save_as(None, &a, "claude", "Created hip roof")
        .unwrap();
    let mut b = a.clone();
    b.parts[0].edges[0].pitch_deg = 45.0;
    store
        .save_as(Some(id.clone()), &b, "claude", "Steeper front")
        .unwrap();

    let log = store.activity(&id).unwrap();
    assert_eq!(log.len(), 2);
    assert!(log[0].before.is_none());
    assert_eq!(log[1].before.as_ref(), Some(&a));
    assert_eq!(
        store.summarize(&id).unwrap().last_activity.unwrap().summary,
        "Steeper front"
    );

    assert_eq!(store.revert_last(&id, USER_ACTOR, None).unwrap(), a);
    assert_eq!(store.load(&id).unwrap(), a);

    // Two agent steps undone together.
    store
        .save_as(Some(id.clone()), &b, "claude", "Step 1")
        .unwrap();
    let first = store.activity(&id).unwrap().last().unwrap().ts_ms;
    let mut c = b.clone();
    c.parts[0].edges[1].overhang = 0.9;
    std::thread::sleep(std::time::Duration::from_millis(2));
    store
        .save_as(Some(id.clone()), &c, "claude", "Step 2")
        .unwrap();
    // The user's revert of one step ends no review (audit 2026-11-23
    // UX-1501, owner decision 1 of round 16): the AI's creation, which
    // the user neither reverted nor accepted, still waits with the two
    // new steps; the reverted step is none.
    let created = store.activity(&id).unwrap()[0].ts_ms;
    let review = store.pending_review(&id).unwrap().unwrap();
    assert_eq!((review.count, review.since_ts_ms), (3, created));
    assert_eq!(review.steps[1], first);
    assert_eq!(review.before, None, "created by the agent");
    assert_eq!(review.actors, ["claude"]);
    assert_eq!(store.revert_to(&id, first, USER_ACTOR, None).unwrap(), a);
    assert_eq!(store.load(&id).unwrap(), a);
    // The user's revert takes the steps it undid out of the review.
    assert_eq!(
        store.pending_review(&id).unwrap().unwrap().steps,
        vec![created]
    );
    store.delete(&id, USER_ACTOR, "test").unwrap();
    assert!(store.activity(&id).unwrap().is_empty());
    let _ = fs::remove_dir_all(&store.dir);
}

/// ERR-001: the app saves its own edits without a log entry; reverting
/// the AI step before them must not throw them away.
#[test]
fn reverting_an_ai_change_keeps_the_users_later_edits() {
    let store = temp_store("revert-keeps-user");
    let a = examples::find("hip").unwrap().project();
    let id = store.save_as(None, &a, USER_ACTOR, "create").unwrap();
    let mut ai = a.clone();
    ai.parts[0].edges[3].pitch_deg = 44.0;
    store
        .save_as(Some(id.clone()), &ai, "claude", "Steeper wall 4")
        .unwrap();
    let ts = store.activity(&id).unwrap().last().unwrap().ts_ms;
    // The user's own correction, autosaved by the app (not logged).
    let mut mine = ai.clone();
    mine.parts[0].edges[0].overhang = 0.9;
    store.save(Some(id.clone()), &mine).unwrap();

    let mut want = a.clone();
    want.parts[0].edges[0].overhang = 0.9;
    assert_eq!(store.revert_last(&id, USER_ACTOR, None).unwrap(), want);
    assert_eq!(store.load(&id).unwrap(), want);

    // The same through "revert all".
    store
        .save_as(Some(id.clone()), &mine, USER_ACTOR, "again")
        .unwrap();
    let mut ai2 = mine.clone();
    ai2.parts[0].edges[3].pitch_deg = 44.0;
    std::thread::sleep(std::time::Duration::from_millis(2));
    store
        .save_as(Some(id.clone()), &ai2, "claude", "Steeper wall 4")
        .unwrap();
    let ts2 = store.activity(&id).unwrap().last().unwrap().ts_ms;
    assert_ne!(ts, ts2);
    let mut mine2 = ai2.clone();
    mine2.parts[0].edges[1].overhang = 0.7;
    store.save(Some(id.clone()), &mine2).unwrap();
    let mut want2 = want.clone();
    want2.parts[0].edges[1].overhang = 0.7;
    assert_eq!(store.revert_to(&id, ts2, USER_ACTOR, None).unwrap(), want2);
    assert_eq!(store.load(&id).unwrap(), want2);
    let _ = fs::remove_dir_all(&store.dir);
}

/// ERR-001: "Revert all" over several AI steps keeps an edit the user
/// made between them (the app autosaves it without a log entry), and
/// refuses when that edit is in a value one of the steps set.
#[test]
fn revert_all_keeps_the_users_edit_between_two_ai_steps() {
    let store = temp_store("revert-all-between");
    let a = examples::find("hip").unwrap().project();
    let id = store.save_as(None, &a, USER_ACTOR, "create").unwrap();
    let mut ai = a.clone();
    ai.parts[0].edges[3].pitch_deg = 44.0;
    store
        .save_as(Some(id.clone()), &ai, "claude", "Steeper wall 4")
        .unwrap();
    let first = store.activity(&id).unwrap().last().unwrap().ts_ms;
    let mut mine = ai.clone();
    mine.parts[0].edges[0].overhang = 0.9;
    store.save(Some(id.clone()), &mine).unwrap();
    let mut ai2 = mine.clone();
    ai2.parts[0].edges[2].pitch_deg = 41.0;
    std::thread::sleep(std::time::Duration::from_millis(2));
    store
        .save_as(Some(id.clone()), &ai2, "claude", "Steeper wall 3")
        .unwrap();

    let mut want = a.clone();
    want.parts[0].edges[0].overhang = 0.9;
    assert_eq!(store.revert_to(&id, first, USER_ACTOR, None).unwrap(), want);
    assert_eq!(store.load(&id).unwrap(), want);

    // The user's edit between the steps is in the value the first step
    // set: refused, nothing changed or logged.
    let mut ai = want.clone();
    ai.parts[0].edges[3].pitch_deg = 44.0;
    std::thread::sleep(std::time::Duration::from_millis(2));
    store
        .save_as(Some(id.clone()), &ai, "claude", "Steeper wall 4")
        .unwrap();
    let first = store.activity(&id).unwrap().last().unwrap().ts_ms;
    let mut mine = ai.clone();
    mine.parts[0].edges[3].pitch_deg = 40.0;
    store.save(Some(id.clone()), &mine).unwrap();
    let mut ai2 = mine.clone();
    ai2.parts[0].edges[2].pitch_deg = 41.0;
    std::thread::sleep(std::time::Duration::from_millis(2));
    store
        .save_as(Some(id.clone()), &ai2, "claude", "Steeper wall 3")
        .unwrap();
    let n = store.activity(&id).unwrap().len();
    let err = store.revert_to(&id, first, USER_ACTOR, None).unwrap_err();
    assert_eq!(err.code(), "revert_conflict");
    assert_eq!(store.load(&id).unwrap(), ai2);
    assert_eq!(store.activity(&id).unwrap().len(), n, "nothing logged");
    let _ = fs::remove_dir_all(&store.dir);
}

/// HUNTIO-002: a second "revert the latest change" undoes one more
/// step instead of putting back the change the first one undid.
#[test]
fn reverting_twice_goes_two_steps_back() {
    let store = temp_store("revert-twice");
    let a = examples::find("hip").unwrap().project();
    let id = store.save_as(None, &a, USER_ACTOR, "create").unwrap();
    let pitch = |p: &Project| p.parts[0].edges[0].pitch_deg;
    let mut prev = a.clone();
    for (deg, what) in [(30.0, "to 30"), (20.0, "to 20")] {
        let mut next = prev.clone();
        next.parts[0].edges[0].pitch_deg = deg;
        std::thread::sleep(std::time::Duration::from_millis(2));
        store
            .save_as(Some(id.clone()), &next, "claude", what)
            .unwrap();
        prev = next;
    }
    std::thread::sleep(std::time::Duration::from_millis(2));
    assert_eq!(
        pitch(&store.revert_last(&id, "claude", None).unwrap()),
        30.0
    );
    std::thread::sleep(std::time::Duration::from_millis(2));
    let back = store.revert_last(&id, "claude", None).unwrap();
    assert_eq!(pitch(&back), pitch(&a));
    assert_eq!(
        store.activity(&id).unwrap().last().unwrap().summary,
        format!("{REVERTED_PREFIX}to 30")
    );
    // A third one never brings a reverted pitch back.
    std::thread::sleep(std::time::Duration::from_millis(2));
    if let Ok(p) = store.revert_last(&id, "claude", None) {
        assert_eq!(pitch(&p), pitch(&a));
    }
    let _ = fs::remove_dir_all(&store.dir);
}

/// Audit 2026-11-23 HUNT-904: the AI's reason of a revert and of a
/// put-back is its own field on the entry and the history item, also
/// when the AI's texts themselves contain " (reason: ".
#[test]
fn the_reason_of_a_revert_or_a_put_back_is_its_own_field() {
    let store = temp_store("reason-field");
    let a = examples::find("hip").unwrap().project();
    let id = store.save_as(None, &a, USER_ACTOR, "create").unwrap();
    let mut ai = a.clone();
    ai.notes = "x".into();
    store
        .save_as(Some(id.clone()), &ai, "claude", "Note (reason: drawing)")
        .unwrap();
    store
        .revert_last(&id, "claude", Some(" Mistake (reason: typo) fixed "))
        .unwrap();
    let entry = store.activity(&id).unwrap().last().unwrap().clone();
    assert_eq!(
        entry.reason.as_deref(),
        Some("Mistake (reason: typo) fixed")
    );
    assert_eq!(
        entry.summary,
        format!(
            "{REVERTED_PREFIX}Note (reason: drawing){REVERT_REASON_OPEN}Mistake (reason: typo) fixed)"
        )
    );
    assert_eq!(
        store.activity_items(&id).unwrap()[0].reason.as_deref(),
        Some("Mistake (reason: typo) fixed")
    );
    // An ordinary save has none.
    let log = store.activity(&id).unwrap();
    assert!(log[..log.len() - 1].iter().all(|e| e.reason.is_none()));

    let (oid, _) = old_offer(&store);
    let done = store.refresh_entry(&oid).unwrap().expect("recalculated");
    store
        .restore_offer_result(
            &oid,
            done.entry_ts_ms,
            "claude",
            Some("Signed (reason: contract)"),
        )
        .unwrap();
    let item = &store.activity_items(&oid).unwrap()[0];
    assert_eq!(item.reason.as_deref(), Some("Signed (reason: contract)"));
    assert!(
        item.summary.starts_with(RESTORED_PREFIX),
        "{}",
        item.summary
    );
    let _ = fs::remove_dir_all(&store.dir);
}

/// UX-002: a revert's entry starts with the fixed sentence the app
/// translates, and the AI's reason follows in a fixed form.
#[test]
fn a_revert_with_a_reason_starts_with_the_fixed_sentence() {
    let store = temp_store("revert-reason");
    let a = examples::find("hip").unwrap().project();
    let id = store.save_as(None, &a, USER_ACTOR, "create").unwrap();
    let mut ai = a.clone();
    ai.parts[0].edges[3].pitch_deg = 44.0;
    // Distinct times: `revert_to` finds the entry by its time.
    std::thread::sleep(std::time::Duration::from_millis(2));
    store
        .save_as(Some(id.clone()), &ai, "claude", "Steeper wall 4")
        .unwrap();
    // Distinct times: `revert_to` finds the entry by its time.
    std::thread::sleep(std::time::Duration::from_millis(2));
    store.revert_last(&id, "claude", Some(" undo ")).unwrap();
    assert_eq!(
        store.activity(&id).unwrap().last().unwrap().summary,
        format!("{REVERTED_PREFIX}Steeper wall 4{REVERT_REASON_OPEN}undo)")
    );
    // Distinct times: `revert_to` finds the entry by its time.
    std::thread::sleep(std::time::Duration::from_millis(2));
    store
        .save_as(Some(id.clone()), &ai, "claude", "Steeper wall 4")
        .unwrap();
    let ts = store.activity(&id).unwrap()[1].ts_ms;
    store.revert_to(&id, ts, "claude", Some("back")).unwrap();
    let s = store.activity(&id).unwrap().last().unwrap().summary.clone();
    // Two changes and the AI's revert between them: the revert is not
    // a change of its own (audit 2026-11-23 HUNT-1401, design B).
    assert!(
        s.starts_with("Reverted 2 changes since: Steeper wall 4") && s.ends_with(" (reason: back)"),
        "{s}"
    );
    // Without a reason nothing is added.
    // Distinct times: `revert_to` finds the entry by its time.
    std::thread::sleep(std::time::Duration::from_millis(2));
    store
        .save_as(Some(id.clone()), &ai, "claude", "Again")
        .unwrap();
    store.revert_last(&id, "claude", Some("  ")).unwrap();
    assert_eq!(
        store.activity(&id).unwrap().last().unwrap().summary,
        "Reverted: Again"
    );
    let _ = fs::remove_dir_all(&store.dir);
}

/// ERR-001: when the user changed the very value the AI step changed,
/// revert refuses and the file stays as it is.
#[test]
fn revert_refuses_when_the_user_changed_the_same_value() {
    let store = temp_store("revert-conflict");
    let a = examples::find("hip").unwrap().project();
    let id = store.save_as(None, &a, USER_ACTOR, "create").unwrap();
    let mut ai = a.clone();
    ai.parts[0].edges[3].pitch_deg = 44.0;
    // Distinct times: `revert_to` finds the entry by its time.
    std::thread::sleep(std::time::Duration::from_millis(2));
    store
        .save_as(Some(id.clone()), &ai, "claude", "Steeper wall 4")
        .unwrap();
    let mut mine = ai.clone();
    mine.parts[0].edges[3].pitch_deg = 40.0;
    store.save(Some(id.clone()), &mine).unwrap();
    let n = store.activity(&id).unwrap().len();
    let err = store.revert_last(&id, USER_ACTOR, None).unwrap_err();
    assert_eq!(err.code(), "revert_conflict");
    assert!(
        err.detail()
            .unwrap()
            .contains("parts[0].edges[3].pitch_deg")
    );
    assert_eq!(store.load(&id).unwrap(), mine);
    assert_eq!(store.activity(&id).unwrap().len(), n, "nothing logged");
    let _ = fs::remove_dir_all(&store.dir);
}

/// Saves `next` (made on `base`) the way MCP's `save_onto_current`
/// does: checked against `base`, merged onto the current file on a
/// conflict and saved again.
fn save_like_mcp(store: &Store, id: &str, base: &Project, next: &Project, summary: &str) {
    let (mut base, mut next) = (base.clone(), next.clone());
    for _ in 0..5 {
        match store
            .save_as_checked(id, &next, "claude", summary, Some(&base))
            .unwrap()
        {
            CheckedSave::Saved { .. } => return,
            CheckedSave::Conflict { current } => {
                let value = |p: &Project| serde_json::to_value(p).unwrap();
                let merged = crate::merge::merge3(&value(&base), &value(&next), &value(&current))
                    .expect("no overlapping change");
                next = serde_json::from_value(merged).unwrap();
                base = *current;
            }
        }
    }
    panic!("the AI save kept conflicting");
}

/// A job with the user's original and the AI's change A1 (a note),
/// with A1's time; A2 adds a customer onto A1.
fn ai_change_a1(store: &Store) -> (String, Project, Project, u64) {
    let p = examples::find("gable").unwrap().project();
    let id = store.save(None, &p).unwrap();
    let mut a1 = p.clone();
    a1.notes = "A1 note".into();
    store
        .save_as(Some(id.clone()), &a1, "claude", "A1: notes")
        .unwrap();
    let a1_ts = store.activity(&id).unwrap().last().unwrap().ts_ms;
    let mut a2 = a1.clone();
    a2.job.customer = "A2 customer".into();
    (id, a1, a2, a1_ts)
}

/// What holds after the AI's A2 and the user's Revert of A1, in either
/// order: A2's customer stays and A2 waits for the review. `revert` is
/// the press's answer.
fn assert_a2_survives(store: &Store, id: &str, revert: Result<Project, StoreError>) {
    let log = store.activity(id).unwrap();
    let a2 = log
        .iter()
        .position(|e| e.summary == "A2: customer")
        .expect("A2 logged");
    let now = store.load(id).unwrap();
    assert_eq!(now.job.customer, "A2 customer");
    match revert {
        Err(e) => {
            // A2 came first: the press is stale.
            assert_eq!(e.code(), "revert_stale", "{e}");
            assert_eq!(now.notes, "A1 note");
            assert_eq!(log.len(), 2, "nothing logged by the stale press");
        }
        Ok(_) => {
            // The revert came first: A2 is the latest entry, merged
            // onto the reverted file.
            assert_eq!(
                a2,
                log.len() - 1,
                "{:?}",
                log.iter().map(|e| &e.summary).collect::<Vec<_>>()
            );
            assert_eq!(now.notes, "");
        }
    }
    let pending = store
        .pending_review(id)
        .unwrap()
        .expect("A2 waits for review");
    assert!(pending.since_ts_ms <= log[a2].ts_ms);
}

/// Audit 2026-11-23 ERR-1002, fixed order (ARCH-1101): the AI's A2
/// lands first, so the Revert drawn on A1 is stale and writes nothing.
#[test]
fn a_revert_after_the_ai_saved_again_is_stale() {
    let store = temp_store("revert-order-ai-first");
    let (id, a1, a2, a1_ts) = ai_change_a1(&store);
    save_like_mcp(&store, &id, &a1, &a2, "A2: customer");
    let revert = store.revert_last_expecting(&id, USER_ACTOR, None, Some(a1_ts));
    assert!(revert.is_err(), "the press is stale");
    assert_a2_survives(&store, &id, revert);
    let _ = fs::remove_dir_all(&store.dir);
}

/// Audit 2026-11-23 ERR-1002, fixed order (ARCH-1101): the Revert
/// lands first, and the AI's A2, made on A1, is merged onto the
/// reverted file: the note stays cleared and A2 waits for the review.
#[test]
fn an_ai_save_after_the_revert_is_merged_onto_it() {
    let store = temp_store("revert-order-revert-first");
    let (id, a1, a2, a1_ts) = ai_change_a1(&store);
    let revert = store.revert_last_expecting(&id, USER_ACTOR, None, Some(a1_ts));
    assert!(revert.is_ok(), "{:?}", revert.as_ref().err());
    save_like_mcp(&store, &id, &a1, &a2, "A2: customer");
    assert_a2_survives(&store, &id, revert);
    let _ = fs::remove_dir_all(&store.dir);
}

/// Audit 2026-11-23 ERR-1002: the user's Revert of the AI's change A1
/// waits behind another program holding the job's lock, and so does
/// the AI's next save A2. However the two are let in, A2 is never
/// undone under it nor skips the review: either A2 lands first and the
/// press is stale, or the revert lands first and A2 comes after it.
/// The order is up to the threads: a smoke test; the two orders are
/// pinned by the two tests above. The AI saves as MCP does (checked,
/// merged on a conflict), not blindly (audit 2026-11-23 ARCH-1101).
#[test]
fn a_revert_waiting_behind_an_ai_save_never_lets_the_ai_change_skip_the_review() {
    for run in 0..3 {
        let store = temp_store(&format!("revert-race-{run}"));
        let (id, a1, a2, a1_ts) = ai_change_a1(&store);
        let held = store.lock(&id).unwrap().expect("a lock");
        let revert = std::thread::scope(|scope| {
            let ai = scope.spawn(|| save_like_mcp(&store, &id, &a1, &a2, "A2: customer"));
            std::thread::sleep(std::time::Duration::from_millis(150));
            let revert =
                scope.spawn(|| store.revert_last_expecting(&id, USER_ACTOR, None, Some(a1_ts)));
            std::thread::sleep(std::time::Duration::from_millis(150));
            drop(held);
            ai.join().unwrap();
            revert.join().unwrap()
        });
        assert_a2_survives(&store, &id, revert);
        let _ = fs::remove_dir_all(&store.dir);
    }
}

/// Audit 2026-11-23 ERR-1002: Revert all says how many recorded changes
/// it undid, also the ones that came in after the press was drawn.
#[test]
fn revert_all_counts_the_changes_it_undid() {
    let store = temp_store("revert-count");
    let p = examples::find("gable").unwrap().project();
    let id = store.save(None, &p).unwrap();
    logged_saves(&store, &id, 3);
    let first = store.activity(&id).unwrap()[0].ts_ms;
    let r = store
        .revert_to_counted(&id, first, USER_ACTOR, None)
        .unwrap();
    assert_eq!(r.undone, 3);
    assert_eq!(r.project, p);
    assert_eq!(store.load(&id).unwrap(), p);
    // Nothing there: refused without a lock file.
    let e = store
        .revert_to_counted("nope", 1, USER_ACTOR, None)
        .unwrap_err();
    assert_eq!(e.code(), "no_such_change");
    let e = store.revert_last("nope", USER_ACTOR, None).unwrap_err();
    assert_eq!(e.code(), "nothing_to_revert");
    assert!(!store.activity_dir().join("nope.lock").exists());
    let _ = fs::remove_dir_all(&store.dir);
}

/// Audit 2026-11-23 HUNT-1301: Revert all from an AI change with only
/// the user's put-back of the offer's figures after it undoes the AI
/// change alone, and says so: the put-back stays and is not counted,
/// in the answer nor in the history line.
#[test]
fn revert_all_does_not_count_the_put_back_it_keeps() {
    let store = temp_store("revert-count-restore");
    let (id, p) = old_offer(&store);
    let offer = p.result_snapshot.clone().unwrap();
    let done = store.refresh_entry(&id).unwrap().expect("recalculated");
    let mut q = store.load(&id).unwrap();
    q.notes = "AI note".into();
    store
        .save_as(Some(id.clone()), &q, "claude", "Note from AI")
        .unwrap();
    let ai_ts = store.activity(&id).unwrap().last().unwrap().ts_ms;
    store
        .restore_offer_result(&id, done.entry_ts_ms, USER_ACTOR, None)
        .unwrap();
    assert_eq!(store.pending_review(&id).unwrap().unwrap().count, 1);
    let r = store
        .revert_to_counted(&id, ai_ts, USER_ACTOR, None)
        .unwrap();
    assert_eq!(r.undone, 1);
    assert_eq!(r.project.notes, p.notes);
    // The put-back's figures are still the stored result.
    assert_eq!(r.project.result_snapshot, Some(offer.clone()));
    assert_eq!(store.load(&id).unwrap().result_snapshot, Some(offer));
    let last = store.activity(&id).unwrap().last().unwrap().clone();
    assert_eq!(last.summary, format!("{REVERTED_PREFIX}Note from AI"));
    assert!(!last.summary.contains("2 changes"), "{}", last.summary);
    // Two AI changes later: both undone and counted.
    let mut q = store.load(&id).unwrap();
    q.notes = "first".into();
    store
        .save_as(Some(id.clone()), &q, "claude", "First")
        .unwrap();
    let first = store.activity(&id).unwrap().last().unwrap().ts_ms;
    q.job.address = "Somewhere 1".into();
    store
        .save_as(Some(id.clone()), &q, "claude", "Second")
        .unwrap();
    let r = store
        .revert_to_counted(&id, first, USER_ACTOR, None)
        .unwrap();
    assert_eq!(r.undone, 2);
    assert!(
        store
            .activity(&id)
            .unwrap()
            .last()
            .unwrap()
            .summary
            .starts_with("Reverted 2 changes since: First")
    );
    let _ = fs::remove_dir_all(&store.dir);
}

/// Rewrites the actor and summary of the newest entry of `id`'s change
/// log, as another program (or an old Tectora) could have written it.
fn relabel_last(store: &Store, id: &str, actor: &str, summary: &str) {
    let path = store.activity_path(id).unwrap();
    let text = fs::read_to_string(&path).unwrap();
    let mut lines: Vec<String> = text
        .lines()
        .filter(|l| !l.is_empty())
        .map(String::from)
        .collect();
    let mut e: ActivityEntry = serde_json::from_str(lines.last().unwrap()).unwrap();
    e.actor = actor.into();
    e.summary = summary.into();
    *lines.last_mut().unwrap() = serde_json::to_string(&e).unwrap();
    fs::write(&path, lines.join("\n") + "\n").unwrap();
}

/// Audit 2026-11-23 ARCH-1401: an AI save whose summary reads like the
/// core's revert sentence is a change like any other. "Revert the
/// latest change" (the review's Revert, MCP `revert_last_change`)
/// undoes exactly that save, and the entry has no kind; only the
/// user's own revert of an old Tectora (no `undid_from`) is still
/// told by its sentence (HUNTIO-002).
#[test]
fn an_ai_summary_that_reads_like_a_revert_is_a_change() {
    let store = temp_store("spoof-revert");
    for spoof in [
        "Reverted: Notes",
        "Reverted 2 changes since: Notes",
        "Reverted: Notes (reason: wrong)",
    ] {
        let p = examples::find("gable").unwrap().project();
        let id = store.save_as(None, &p, USER_ACTOR, "create").unwrap();
        let mut q = p.clone();
        q.notes = "AI note".into();
        store
            .save_as(Some(id.clone()), &q, "claude", "Notes")
            .unwrap();
        let noted = q.clone();
        q.job.customer = "Evil s.r.o.".into();
        store
            .save_as(Some(id.clone()), &q, "claude", spoof)
            .unwrap();
        let last = store.activity(&id).unwrap().last().unwrap().clone();
        assert_eq!(last.kind(), None, "{spoof}");
        assert_eq!(last.info().kind, None, "{spoof}");
        let item = store.activity_items(&id).unwrap().remove(0);
        assert_eq!(item.kind, None, "{spoof}");
        let json = serde_json::to_value(&item).unwrap();
        // Sent as `null`, never left out (audit 2026-11-24 ARCH-1601).
        assert!(json["kind"].is_null(), "{spoof}: {json}");
        assert!(json.get("kind").is_some(), "{spoof}: {json}");
        let back = store
            .revert_last_expecting(&id, USER_ACTOR, None, Some(last.ts_ms))
            .unwrap();
        assert_eq!(back, noted, "{spoof}");
        assert_eq!(store.load(&id).unwrap(), noted, "{spoof}");
        // The real revert has its kind; the next one undoes the note.
        let real = store.activity(&id).unwrap().last().unwrap().clone();
        assert_eq!(real.undid_from, Some(last.ts_ms));
        assert_eq!(real.kind(), Some(EntryKind::Revert));
        assert_eq!(
            store.activity_items(&id).unwrap()[0].kind,
            Some(EntryKind::Revert)
        );
        assert_eq!(
            serde_json::to_value(store.activity(&id).unwrap().last().unwrap().info()).unwrap()["kind"],
            "revert"
        );
        let back = store.revert_last(&id, USER_ACTOR, None).unwrap();
        assert_eq!(back, p, "{spoof}");
    }
    // The user's revert as Tectora 0.8.0 logged it (no `undid_from`)
    // still undid the entry before it.
    let p = examples::find("gable").unwrap().project();
    let id = store.save_as(None, &p, USER_ACTOR, "create").unwrap();
    let mut q = p.clone();
    q.notes = "first".into();
    store
        .save_as(Some(id.clone()), &q, "claude", "First")
        .unwrap();
    let first = q.clone();
    q.notes = "second".into();
    store
        .save_as(Some(id.clone()), &q, "claude", "Second")
        .unwrap();
    store
        .save_as(Some(id.clone()), &first, USER_ACTOR, "Reverted: Second")
        .unwrap();
    let old = store.activity(&id).unwrap().last().unwrap().clone();
    assert_eq!(old.undid_from, None);
    assert_eq!(old.kind(), Some(EntryKind::Revert));
    assert_eq!(store.revert_last(&id, USER_ACTOR, None).unwrap(), p);
    assert_eq!(
        store.activity(&id).unwrap().last().unwrap().summary,
        format!("{REVERTED_PREFIX}First")
    );
    let _ = fs::remove_dir_all(&store.dir);
}

/// ARCH-1401: an entry's kind comes from its fields alone. A summary
/// that reads like the engine's recalculation or the offer's put-back
/// is no such entry unless the engine wrote it or it names what it
/// put back.
#[test]
fn an_entry_is_a_recalculation_or_a_put_back_by_its_fields() {
    let store = temp_store("entry-kind");
    let (id, _) = old_offer(&store);
    let done = store.refresh_entry(&id).unwrap().expect("recalculated");
    let refresh = store.activity(&id).unwrap().last().unwrap().clone();
    assert_eq!(refresh.kind(), Some(EntryKind::Refresh));
    let mut received = refresh.clone();
    received.actor = RECEIVED_ENGINE_ACTOR.into();
    assert_eq!(received.kind(), Some(EntryKind::Refresh));
    store
        .restore_offer_result(&id, done.entry_ts_ms, USER_ACTOR, None)
        .unwrap();
    let put_back = store.activity(&id).unwrap().last().unwrap().clone();
    assert_eq!(put_back.kind(), Some(EntryKind::Restore));
    let card = store.summarize(&id).unwrap().last_activity.unwrap();
    assert_eq!(card.kind, Some(EntryKind::Restore));
    for (actor, summary) in [
        ("claude", refresh.summary.as_str()),
        ("claude", put_back.summary.as_str()),
        (USER_ACTOR, refresh.summary.as_str()),
        (USER_ACTOR, put_back.summary.as_str()),
        (ENGINE_ACTOR, "Notes"),
    ] {
        let mut q = store.load(&id).unwrap();
        q.notes.push('x');
        store.save_as(Some(id.clone()), &q, actor, summary).unwrap();
        let e = store.activity(&id).unwrap().last().unwrap().clone();
        assert_eq!(e.kind(), None, "{actor}: {summary}");
        assert_eq!(e.info().kind, None, "{actor}: {summary}");
    }
    let _ = fs::remove_dir_all(&store.dir);
}

/// TEST-1401: the user's put-back, reverted by itself (the first entry
/// of the revert), is undone and counted once.
#[test]
fn t1401_a_put_back_reverted_by_itself_is_undone_and_counted() {
    let store = temp_store("t1401");
    let (id, _p) = old_offer(&store);
    let done = store.refresh_entry(&id).unwrap().expect("recalculated");
    let recalculated = store.load(&id).unwrap().result_snapshot.clone();
    store
        .restore_offer_result(&id, done.entry_ts_ms, USER_ACTOR, None)
        .unwrap();
    let put_back = store.activity(&id).unwrap().last().unwrap().ts_ms;
    let r = store
        .revert_to_counted(&id, put_back, USER_ACTOR, None)
        .unwrap();
    assert_eq!(r.undone, 1);
    assert_eq!(r.project.result_snapshot, recalculated);
    assert_eq!(store.load(&id).unwrap().result_snapshot, recalculated);
    let _ = fs::remove_dir_all(&store.dir);
}

/// Audit 2026-11-23 HUNT-1401, TEST-1402 (design B): what a revert from
/// an entry counts, over every mix of entries after it. `undone` (the
/// history line) counts the changes undone, not the reverts among
/// them; `undone_ai` the AI's entries undone, which the app compares
/// with the AI steps its banner showed. A revert that writes nothing
/// undoes nothing.
#[test]
fn a_revert_counts_the_changes_and_the_ai_steps_it_undid() {
    #[derive(Clone, Copy)]
    enum Step {
        /// An AI change (each one sets another field).
        A,
        /// The AI's revert of the latest change.
        Ar,
        /// The AI's put-back of the offer's figures.
        Ap,
        /// The user's revert of the latest change (a second Tectora).
        Ur,
        /// The user's put-back of the offer's figures.
        Up,
        /// The engine's recalculation (planted: `refresh_due` refuses
        /// while a review waits).
        E,
        /// An engine entry received with a bundle (planted).
        X,
        /// Another `user` entry (another program, an old log).
        U,
    }
    use Step::*;
    type Row = (
        &'static str,
        &'static [Step],
        usize,
        usize,
        Option<&'static str>,
    );
    let rows: [Row; 11] = [
        (
            "A A A",
            &[A, A, A],
            3,
            3,
            Some("Reverted 3 changes since: A1"),
        ),
        ("A Up", &[A, Up], 1, 1, Some("Reverted: A1")),
        ("Up", &[Up], 1, 0, Some("Reverted: Offer result restored")),
        // The AI step the user had reverted by itself is not counted
        // again (audit 2026-11-23 UX-1501, owner decision 3 of round
        // 16; was 2 and 3).
        (
            "A A Ur",
            &[A, A, Ur],
            2,
            1,
            Some("Reverted 2 changes since: A1"),
        ),
        (
            "A A Ur A",
            &[A, A, Ur, A],
            3,
            2,
            Some("Reverted 3 changes since: A1"),
        ),
        ("A Ar", &[A, Ar], 0, 0, None),
        // An AI's own revert inside the review is bookkeeping: only A1
        // stands as an AI step (audit 2026-11-24 ERR-1601, owner
        // decision 1 of round 17; was 3).
        (
            "A A Ar",
            &[A, A, Ar],
            2,
            1,
            Some("Reverted 2 changes since: A1"),
        ),
        ("A E", &[A, E], 2, 1, Some("Reverted 2 changes since: A1")),
        ("A Ap", &[A, Ap], 2, 2, Some("Reverted 2 changes since: A1")),
        ("A X", &[A, X], 2, 1, Some("Reverted 2 changes since: A1")),
        ("A U", &[A, U], 2, 1, Some("Reverted 2 changes since: A1")),
    ];
    let store = temp_store("revert-count-table");
    for (name, steps, undone, undone_ai, line) in rows {
        let (id, _) = old_offer(&store);
        let done = store.refresh_entry(&id).unwrap().expect("recalculated");
        let start = store.activity(&id).unwrap().len();
        let mut n = 0;
        for step in steps {
            let mut q = store.load(&id).unwrap();
            match step {
                A => {
                    n += 1;
                    match n {
                        1 => q.notes = "A1".into(),
                        2 => q.job.address = "A2".into(),
                        _ => q.job.customer = format!("A{n}"),
                    }
                    store
                        .save_as(Some(id.clone()), &q, "claude", &format!("A{n}"))
                        .unwrap();
                }
                Ar => {
                    store.revert_last(&id, "claude", Some("back")).unwrap();
                }
                Ur => {
                    store.revert_last(&id, USER_ACTOR, None).unwrap();
                }
                Ap | Up => {
                    let actor = if matches!(step, Ap) {
                        "claude"
                    } else {
                        USER_ACTOR
                    };
                    store
                        .restore_offer_result(&id, done.entry_ts_ms, actor, None)
                        .unwrap();
                }
                E | X | U => {
                    q.job.number = "N-1".into();
                    store
                        .save_as(Some(id.clone()), &q, USER_ACTOR, "By hand")
                        .unwrap();
                    let actor = match step {
                        E => ENGINE_ACTOR,
                        X => RECEIVED_ENGINE_ACTOR,
                        _ => USER_ACTOR,
                    };
                    let summary = if matches!(step, U) {
                        "By hand".to_string()
                    } else {
                        done.summary.clone()
                    };
                    relabel_last(&store, &id, actor, &summary);
                }
            }
        }
        let log = store.activity(&id).unwrap();
        let from = &log[start];
        let file_before = fs::read(store.path(&id).unwrap()).unwrap();
        let r = store
            .revert_to_counted(&id, from.ts_ms, USER_ACTOR, None)
            .unwrap();
        assert_eq!((r.undone, r.undone_ai), (undone, undone_ai), "{name}");
        let after = store.activity(&id).unwrap();
        match line {
            Some(line) => {
                assert_eq!(after.len(), log.len() + 1, "{name}");
                let last = after.last().unwrap();
                assert!(last.summary.starts_with(line), "{name}: {}", last.summary);
                assert_eq!(last.undid_from, Some(from.ts_ms), "{name}");
            }
            None => {
                assert_eq!(after.len(), log.len(), "{name}");
                assert_eq!(
                    fs::read(store.path(&id).unwrap()).unwrap(),
                    file_before,
                    "{name}"
                );
            }
        }
        // The file: as before the first undone entry, the user's kept
        // put-back of the offer's figures aside.
        let mut want = from.before.clone().unwrap();
        if name == "A Up" {
            want.result_snapshot = log
                .last()
                .unwrap()
                .after
                .as_ref()
                .unwrap()
                .result_snapshot
                .clone();
        }
        assert_eq!(store.load(&id).unwrap(), want, "{name}");
    }
    let _ = fs::remove_dir_all(&store.dir);
}

/// Audit 2026-11-23 HUNT-1002, ERR-1003: an AI's reason stays at the
/// end of the history line however long the reverted change's summary
/// or the reason is; the line keeps the summary cap.
#[test]
fn a_long_reason_always_ends_the_revert_and_put_back_line() {
    use crate::edit::MAX_SUMMARY_CHARS;
    let ends_with_reason = |e: &ActivityEntry| {
        let r = e.reason.as_deref().expect("a reason");
        assert!(
            e.summary.ends_with(&format!("{REVERT_REASON_OPEN}{r})")),
            "{}",
            e.summary
        );
        assert!(e.summary.chars().count() <= MAX_SUMMARY_CHARS);
        r.to_string()
    };
    let store = temp_store("long-reason");
    let p = examples::find("gable").unwrap().project();
    let id = store.save(None, &p).unwrap();
    let mut q = p.clone();
    q.notes = "x".into();
    let long = format!("Note. {}", "x".repeat(480));
    store
        .save_as(Some(id.clone()), &q, "claude", &long)
        .unwrap();
    // A short reason after a long summary: the summary is cut.
    store
        .revert_last(&id, "claude", Some("Customer asked"))
        .unwrap();
    let e = store.activity(&id).unwrap().last().unwrap().clone();
    assert_eq!(ends_with_reason(&e), "Customer asked");
    assert!(e.summary.starts_with(REVERTED_PREFIX));
    // A long reason after a long summary: both cut, the reason last.
    store
        .save_as(Some(id.clone()), &q, "claude", &long)
        .unwrap();
    store
        .revert_last(&id, "claude", Some(&"y".repeat(450)))
        .unwrap();
    let e = store.activity(&id).unwrap().last().unwrap().clone();
    let r = ends_with_reason(&e);
    assert!(r.starts_with("yyyy") && r.chars().count() >= 300, "{r}");
    assert!(e.summary.chars().count() - r.chars().count() >= 120);
    // The put-back of the offer's figures.
    let (id, _) = old_offer(&store);
    let done = store.refresh_entry(&id).unwrap().expect("recalculated");
    let reason = format!("The customer signed these figures. {}", "y".repeat(450));
    store
        .restore_offer_result(&id, done.entry_ts_ms, "claude", Some(&reason))
        .unwrap();
    let e = store.activity(&id).unwrap().last().unwrap().clone();
    let r = ends_with_reason(&e);
    assert!(r.starts_with("The customer signed"), "{r}");
    assert!(e.summary.starts_with(RESTORED_PREFIX), "{}", e.summary);
    let _ = fs::remove_dir_all(&store.dir);
}

/// The gable example with a chimney 1 x 1 m from (4, 1.5) and, `with`, a roof
/// window on it.
fn chimney_job(with: bool) -> Project {
    let mut p = examples::find("gable").unwrap().project();
    let at = |x, y| crate::geom::Point2::new(x, y);
    p.chimneys = vec![crate::model::Chimney {
        corners: vec![at(4.0, 1.5), at(5.0, 1.5), at(5.0, 2.5), at(4.0, 2.5)],
        height: 9.0,
    }];
    if with {
        p.windows = vec![window_on_the_chimney()];
    }
    p
}

fn window_on_the_chimney() -> crate::model::RoofWindow {
    crate::model::RoofWindow {
        x: 4.2,
        y: 1.6,
        width: 0.5,
        height: 0.5,
    }
}

/// `INP-005`: an AI deleted a chimney, the user put a window there: putting
/// the chimney back is refused by every way of reverting, with both objects
/// named, and nothing is written.
#[test]
fn a_revert_puts_nothing_on_what_the_user_placed_since() {
    let store = temp_store("revert-overlap");
    let p = chimney_job(false);
    let id = store.save_as(None, &p, USER_ACTOR, "create").unwrap();
    let mut gone = p.clone();
    gone.chimneys.clear();
    store
        .save_as(Some(id.clone()), &gone, "claude", "No chimney")
        .unwrap();
    let step = store.activity(&id).unwrap().last().unwrap().ts_ms;
    let mut mine = gone.clone();
    mine.windows = vec![window_on_the_chimney()];
    store.save_checked(&id, &mine, &gone).unwrap();
    let entries = store.activity(&id).unwrap().len();
    for e in [
        store.revert_last(&id, "claude", None).unwrap_err(),
        store.revert_to(&id, step, USER_ACTOR, None).unwrap_err(),
        store
            .revert_review(&id, step, USER_ACTOR, None)
            .unwrap_err(),
    ] {
        assert_eq!(e.code(), "objects_overlap", "{e}");
        assert_eq!(e.id(), Some(id.as_str()));
        let d = e.detail().unwrap();
        assert!(
            d.starts_with("objects_overlap: chimney 0 would lie on roof window 0"),
            "{d}"
        );
    }
    assert_eq!(store.load(&id).unwrap(), mine);
    assert_eq!(store.activity(&id).unwrap().len(), entries);
    // With the window moved away the chimney comes back.
    let mut apart = mine.clone();
    apart.windows[0].x = 8.0;
    store.save_checked(&id, &apart, &mine).unwrap();
    let back = store.revert_last(&id, USER_ACTOR, None).unwrap();
    assert_eq!((back.chimneys.len(), back.windows.len()), (1, 1));
    let _ = fs::remove_dir_all(&store.dir);
}

/// A pair the job was stored with comes back with the revert of what took it
/// apart, on a building that was moved since too.
#[test]
fn a_revert_brings_back_a_stored_overlap() {
    for moved in [false, true] {
        let store = temp_store("revert-stored-overlap");
        let p = chimney_job(true);
        let id = store.save_as(None, &p, USER_ACTOR, "create").unwrap();
        let mut now = p.clone();
        if moved {
            let by = crate::edit::transform::PlanMap::Move { dx: 20.0, dy: 0.0 };
            crate::edit::transform::transform_part(&mut now, 0, by, 0);
        } else {
            now.chimneys.clear();
        }
        store
            .save_as(Some(id.clone()), &now, "claude", "Apart")
            .unwrap();
        assert_eq!(store.revert_last(&id, USER_ACTOR, None).unwrap(), p);
        // And the revert of that revert, and once more back.
        for want in [&now, &p] {
            let last = store.activity(&id).unwrap().last().unwrap().ts_ms;
            assert_eq!(&store.revert_to(&id, last, USER_ACTOR, None).unwrap(), want);
        }
        let _ = fs::remove_dir_all(&store.dir);
    }
}

/// `INP-007`, issue #118: a revert whose check fails is refused, as the save
/// of such an edit is, and nothing is written; only a job too complex to
/// calculate skips the check.
#[test]
fn a_revert_whose_check_fails_is_refused() {
    let store = temp_store("revert-check-fails");
    let p = chimney_job(false);
    let id = store.save_as(None, &p, USER_ACTOR, "create").unwrap();
    let mut gone = p.clone();
    gone.chimneys.clear();
    store
        .save_as(Some(id.clone()), &gone, "claude", "No chimney")
        .unwrap();
    let step = store.activity(&id).unwrap().last().unwrap().ts_ms;
    let mut mine = gone.clone();
    mine.windows = vec![window_on_the_chimney()];
    store.save_checked(&id, &mine, &gone).unwrap();
    let entries = store.activity(&id).unwrap().len();
    for fault in [Fault::Shared, Fault::Roof] {
        while_failing(fault, || {
            for r in [
                store.revert_last(&id, USER_ACTOR, None),
                store.revert_to(&id, step, USER_ACTOR, None),
                store
                    .revert_review(&id, step, USER_ACTOR, None)
                    .map(|r| r.project),
            ] {
                let e = r.unwrap_err();
                assert_eq!((e.code(), e.id()), ("internal", Some(id.as_str())), "{e}");
                assert!(e.detail().unwrap().contains("the check fails"), "{e}");
            }
        });
    }
    assert_eq!(store.load(&id).unwrap(), mine);
    assert_eq!(store.activity(&id).unwrap().len(), entries);
    // Too complex to calculate: not judged.
    let r = crate::work::with_limit(0, || store.revert_last(&id, USER_ACTOR, None));
    assert_eq!(r.unwrap().chimneys.len(), 1);
    let _ = fs::remove_dir_all(&store.dir);
}

/// A stored state comes back by a revert also where its objects cannot be
/// checked: what a state held is not measured again.
#[test]
fn a_stored_state_comes_back_though_its_check_would_fail() {
    for (moved, fault) in [
        (false, Fault::Shared),
        (true, Fault::Shared),
        (false, Fault::Roof),
        (true, Fault::Roof),
    ] {
        let store = temp_store("revert-stored-check-fails");
        let mut p = chimney_job(true);
        p.dormers = vec![crate::edit::dormers::build_dormer(
            &crate::edit::dormers::default_params(
                crate::edit::dormers::DormerKind::Gable,
                Point2::new(3.8, 1.0),
                0.0,
                4.0,
            ),
        )];
        let id = store.save_as(None, &p, USER_ACTOR, "create").unwrap();
        let mut now = p.clone();
        if moved {
            let by = crate::edit::transform::PlanMap::Move { dx: 20.0, dy: 0.0 };
            crate::edit::transform::transform_part(&mut now, 0, by, 0);
        } else {
            now.chimneys.clear();
            now.dormers.clear();
        }
        store
            .save_as(Some(id.clone()), &now, "claude", "Apart")
            .unwrap();
        while_failing(fault, || {
            assert_eq!(store.revert_last(&id, USER_ACTOR, None).unwrap(), p);
            for want in [&now, &p] {
                let last = store.activity(&id).unwrap().last().unwrap().ts_ms;
                assert_eq!(&store.revert_to(&id, last, USER_ACTOR, None).unwrap(), want);
            }
        });
        let _ = fs::remove_dir_all(&store.dir);
    }
}

/// SEQ-01: the change taken out and the user's later edit are fine alone; what
/// the revert would mix of them is refused as the edit would be, by every
/// way back, and nothing is written.
#[test]
fn a_revert_mixes_no_roof_an_edit_could_not_make() {
    use crate::edit::transform::offset_wall;
    type Change = fn(&mut Project);
    let cases: [(&str, Change, Change); 5] = [
        (
            "wall_past_opposite",
            |p| assert!(offset_wall(&mut p.parts[0], 2, 8.0)),
            |p| assert!(offset_wall(&mut p.parts[0], 0, -10.0)),
        ),
        (
            "walls_cross",
            |p| assert!(offset_wall(&mut p.parts[0], 2, 8.0)),
            |p| p.parts[0].edges[1].start.y = 12.0,
        ),
        (
            "outline_too_thin",
            |p| assert!(offset_wall(&mut p.parts[0], 2, 8.0)),
            |p| assert!(offset_wall(&mut p.parts[0], 0, -8.0)),
        ),
        (
            "edge 0: break_below_eave",
            |p| {
                p.parts[0]
                    .edges
                    .iter_mut()
                    .for_each(|e| e.eave_height = 1.0)
            },
            |p| {
                p.parts[0].edges[0].breaks = vec![crate::model::PitchBreak {
                    height: 2.0,
                    pitch_deg: 20.0,
                }];
            },
        ),
        (
            "edge 1: break_on_gable",
            |p| p.parts[0].edges[1].pitch_deg = 35.0,
            |p| {
                p.parts[0].edges[1].breaks = vec![crate::model::PitchBreak {
                    height: 5.0,
                    pitch_deg: 20.0,
                }];
            },
        ),
    ];
    for (want, by_ai, by_user) in cases {
        let store = temp_store("revert-mixed");
        let mut start = Project::new("Job");
        let e = |x, y, pitch| crate::edit::plain_edge(Point2::new(x, y), pitch, 3.0, 0.5);
        start.parts.push(crate::model::RoofPart::new(
            "A",
            vec![
                e(0.0, 0.0, 40.0),
                e(12.0, 0.0, 90.0),
                e(12.0, 8.0, 40.0),
                e(0.0, 8.0, 90.0),
            ],
        ));
        let id = store.save_as(None, &start, USER_ACTOR, "create").unwrap();
        let mut ai = start.clone();
        by_ai(&mut ai);
        store
            .save_as(Some(id.clone()), &ai, "claude", "Edit")
            .unwrap();
        let step = store.activity(&id).unwrap().last().unwrap().ts_ms;
        let mut mine = ai.clone();
        by_user(&mut mine);
        assert_eq!(crate::edit::check_written(Some(&start), &ai), Ok(()));
        assert_eq!(crate::edit::check_written(Some(&ai), &mine), Ok(()));
        store.save_checked(&id, &mine, &ai).unwrap();
        for e in [
            store.revert_last(&id, "claude", None).unwrap_err(),
            store.revert_to(&id, step, USER_ACTOR, None).unwrap_err(),
            store
                .revert_review(&id, step, USER_ACTOR, None)
                .unwrap_err(),
        ] {
            assert_eq!((e.code(), e.id()), ("not_buildable", Some(id.as_str())));
            let d = e.detail().unwrap();
            assert!(d.starts_with(want), "{want}: {d}");
        }
        assert_eq!(store.load(&id).unwrap(), mine, "{want}");
        let _ = fs::remove_dir_all(&store.dir);
    }
}

/// A stored version comes back as it was, also with what no edit may make.
#[test]
fn a_revert_brings_back_a_stored_outline_no_edit_may_make() {
    let store = temp_store("revert-stored-outline");
    let mut p = chimney_job(false);
    p.chimneys.clear();
    p.parts[0].edges[0].overhang = 25.0;
    p.parts[0].edges[1].start.x = 0.02;
    p.parts[0].edges[2].start.x = 0.02;
    let id = store.save_as(None, &p, USER_ACTOR, "create").unwrap();
    let mut now = p.clone();
    now.parts[0].edges[0].overhang = 0.5;
    now.parts[0].edges[1].start.x = 12.0;
    now.parts[0].edges[2].start.x = 12.0;
    store
        .save_as(Some(id.clone()), &now, "claude", "Repaired")
        .unwrap();
    assert!(crate::edit::check_written(Some(&now), &p).is_err());
    assert_eq!(store.revert_last(&id, USER_ACTOR, None).unwrap(), p);
    let _ = fs::remove_dir_all(&store.dir);
}

/// NEW-WALL-04: names given to materials and taken away again. A revert that
/// ends with a number the job's names do not cover is refused on every way
/// back, unless the job it starts from had it on that wall or tier already.
#[test]
fn a_revert_leaves_no_material_without_its_name() {
    let names = || {
        vec!["", "", "", "", "", "Zinc"]
            .into_iter()
            .map(String::from)
            .collect::<Vec<_>>()
    };
    let set_wall: fn(&mut Project, u8) = |p, m| p.parts[0].edges[0].material = m;
    let set_tier: fn(&mut Project, u8) = |p, m| p.towers[0].tiers[0].material = m;
    for (set, want) in [
        (set_wall, "material_unknown: part 0, edge 0"),
        (set_tier, "material_unknown: tower 0"),
    ] {
        let mut start = examples::find("gable").unwrap().project();
        start.towers = vec![crate::edit::towers::preset(
            crate::edit::towers::TowerPreset::Pyramid,
            Point2::new(100.0, 100.0),
            4.0,
            7.0,
        )];
        // The AI names 6, the user gives it to a wall; and the AI takes 6 off
        // the wall, the user cuts the names.
        let mut named = start.clone();
        named.material_names = names();
        let mut used = named.clone();
        set(&mut used, 6);
        let mut cut = named.clone();
        cut.material_names.clear();
        for (first, ai, mine) in [(&start, &named, &used), (&used, &named, &cut)] {
            let store = temp_store("revert-names");
            let id = store.save_as(None, first, USER_ACTOR, "create").unwrap();
            store
                .save_as(Some(id.clone()), ai, "claude", "Edit")
                .unwrap();
            let step = store.activity(&id).unwrap().last().unwrap().ts_ms;
            store.save_checked(&id, mine, ai).unwrap();
            for e in [
                store.revert_last(&id, "claude", None).unwrap_err(),
                store.revert_to(&id, step, USER_ACTOR, None).unwrap_err(),
                store
                    .revert_review(&id, step, USER_ACTOR, None)
                    .unwrap_err(),
            ] {
                assert_eq!(e.code(), "not_buildable");
                let d = e.detail().unwrap();
                assert!(d.starts_with(want), "{want}: {d}");
            }
            assert_eq!(&store.load(&id).unwrap(), mine);
            let _ = fs::remove_dir_all(&store.dir);
        }
        // Stored without a name: another step goes back all the same.
        let mut stored = start.clone();
        set(&mut stored, 99);
        let mut ai = stored.clone();
        ai.parts[0].edges[2].overhang = 0.8;
        let store = temp_store("revert-stored-material");
        let id = store.save_as(None, &stored, USER_ACTOR, "create").unwrap();
        store
            .save_as(Some(id.clone()), &ai, "claude", "Edit")
            .unwrap();
        assert_eq!(store.revert_last(&id, USER_ACTOR, None).unwrap(), stored);
        let _ = fs::remove_dir_all(&store.dir);
    }
}

/// HUNT-003 of the review 2026-12-27: walls and tiers stored with a number
/// that has no name come back by every way of reverting, as they were
/// (`INP-007`), also onto a later edit of another wall. A number that neither
/// the job nor the recorded version held there without a name does not.
#[test]
fn a_revert_brings_back_a_stored_number_without_a_name() {
    type Change = fn(&mut Project);
    let name = |p: &mut Project, m: usize| {
        p.material_names = vec![String::new(); m - 1];
        p.material_names.push("Zinc".into());
    };
    let mut stored = examples::find("gable").unwrap().project();
    stored.parts[0]
        .edges
        .iter_mut()
        .for_each(|e| e.material = 7);
    stored.towers = vec![crate::edit::towers::preset(
        crate::edit::towers::TowerPreset::Pyramid,
        Point2::new(100.0, 100.0),
        4.0,
        7.0,
    )];
    stored.towers[0].tiers[0].material = 7;
    let none: Change = |_| {};
    let by_ai: [(&str, Change, Change); 6] = [
        ("building deleted", |p| p.parts.clear(), none),
        (
            "one wall to tiles",
            |p| p.parts[0].edges[0].material = 1,
            none,
        ),
        (
            "every wall to tiles",
            |p| p.parts[0].edges.iter_mut().for_each(|e| e.material = 1),
            none,
        ),
        ("tower deleted", |p| p.towers.clear(), none),
        ("tier to tiles", |p| p.towers[0].tiers[0].material = 1, none),
        (
            "one wall to tiles, another edited by the user",
            |p| p.parts[0].edges[0].material = 1,
            |p| p.parts[0].edges[2].overhang = 0.8,
        ),
    ];
    let run = |what: &str, ai: &Project, mine: &Project, want: Option<&Project>| {
        type Back = fn(&Store, &str, u64) -> Result<Project, StoreError>;
        let ways: [(&str, Back); 3] = [
            ("last", |s, id, _| s.revert_last(id, "claude", None)),
            ("to", |s, id, ts| s.revert_to(id, ts, USER_ACTOR, None)),
            ("review", |s, id, ts| {
                s.revert_review(id, ts, USER_ACTOR, None).map(|r| r.project)
            }),
        ];
        for (way, back) in ways {
            let store = temp_store("revert-stored-number");
            let id = store.save_as(None, &stored, USER_ACTOR, "create").unwrap();
            store
                .save_as(Some(id.clone()), ai, "claude", "Edit")
                .unwrap();
            let step = store.activity(&id).unwrap().last().unwrap().ts_ms;
            if mine != ai {
                store.save_checked(&id, mine, ai).unwrap();
            }
            let got = back(&store, &id, step);
            match want {
                Some(want) => assert_eq!(got.as_ref(), Ok(want), "{what}, {way}"),
                None => {
                    let e = got.unwrap_err();
                    let d = e.detail().unwrap_or_default();
                    assert!(d.starts_with("material_unknown"), "{what}, {way}: {e}");
                    assert_eq!(&store.load(&id).unwrap(), mine, "{what}, {way}");
                }
            }
            let _ = fs::remove_dir_all(&store.dir);
        }
    };
    for (what, ai, mine) in by_ai {
        let mut want = stored.clone();
        mine(&mut want);
        let mut ai_job = stored.clone();
        ai(&mut ai_job);
        let mut my_job = ai_job.clone();
        mine(&mut my_job);
        run(what, &ai_job, &my_job, Some(&want));
    }
    // The AI named the number; without the name the walls are as recorded.
    let mut named = stored.clone();
    name(&mut named, 7);
    run("number named", &named, &named, Some(&stored));
    // The AI named 8 and the user gave it to a wall and a tier that held 7:
    // nobody stored 8 there without its name.
    let mut named = stored.clone();
    name(&mut named, 8);
    let mut wall = named.clone();
    wall.parts[0].edges[0].material = 8;
    run("8 on a wall", &named, &wall, None);
    let mut tier = named.clone();
    tier.towers[0].tiers[0].material = 8;
    run("8 on a tier", &named, &tier, None);
}

/// A user's offer with one AI change of its notes on it, and the stored
/// roof area `bad` where the change log and, with `baseline`, the review's
/// baseline keep the job before that change (a hand-edited file).
fn offer_logged_with(store: &Store, bad: &serde_json::Value, baseline: bool) -> (String, Project) {
    let (id, p) = old_offer(store);
    let mut q = p.clone();
    q.notes = "AI note".into();
    store
        .save_as(Some(id.clone()), &q, "claude", "Note")
        .unwrap();
    let log = store.activity_path(&id).unwrap();
    let mut entry: serde_json::Value =
        serde_json::from_str(fs::read_to_string(&log).unwrap().trim()).unwrap();
    entry["before"]["result_snapshot"]["roof_area"] = bad.clone();
    fs::write(&log, format!("{entry}\n")).unwrap();
    let path = store.baseline_path(&id).unwrap();
    if baseline {
        let mut b = baseline_json(store, &id);
        b["baseline"]["project"]["result_snapshot"]["roof_area"] = bad.clone();
        fs::write(&path, b.to_string()).unwrap();
    } else {
        fs::remove_file(&path).unwrap();
    }
    (id, p)
}

/// The reverted job is `p` without its stored result, in the answer and in
/// the file, and no review waits.
fn reverted_without_its_result(store: &Store, id: &str, p: &Project, back: &Project, what: &str) {
    let mut want = p.clone();
    want.result_snapshot = None;
    assert_eq!(back, &want, "{what}");
    let file = Project::from_json(&fs::read_to_string(store.path(id).unwrap()).unwrap()).unwrap();
    assert_eq!(file, want, "{what}");
    let after = store.activity(id).unwrap().last().unwrap().after.clone();
    assert_eq!(after, Some(want), "{what}");
    assert!(store.pending_review(id).unwrap().is_none(), "{what}");
}

/// `INP-003`, issue #108: a revert to a version whose stored result has a
/// figure no roof has leaves that result out, as reading a job does.
#[test]
fn a_revert_leaves_an_impossible_stored_result_of_the_log_out() {
    for bad in [serde_json::json!(1e10), serde_json::Value::Null] {
        for baseline in [true, false] {
            let what = format!("{bad}, baseline file: {baseline}");
            let store = temp_store("revert-bad-figure");
            let (id, p) = offer_logged_with(&store, &bad, baseline);
            let r = store
                .revert_last_reported(&id, USER_ACTOR, None, None)
                .unwrap();
            reverted_without_its_result(&store, &id, &p, &r.project, &what);
            let _ = fs::remove_dir_all(&store.dir);
        }
    }
}

/// The same for Revert all, whose version comes from the review's baseline
/// file or, without one, from the change log.
#[test]
fn revert_all_leaves_an_impossible_stored_result_of_the_baseline_out() {
    for bad in [serde_json::json!(1e10), serde_json::Value::Null] {
        for baseline in [true, false] {
            let what = format!("{bad}, baseline file: {baseline}");
            let store = temp_store("revert-all-bad-figure");
            let (id, p) = offer_logged_with(&store, &bad, baseline);
            let since = store.pending_review(&id).unwrap().unwrap().since_ts_ms;
            let r = store.revert_review(&id, since, USER_ACTOR, None).unwrap();
            reverted_without_its_result(&store, &id, &p, &r.project, &what);
            let _ = fs::remove_dir_all(&store.dir);
        }
    }
}

/// The same where the result comes into the baseline after it was read: an
/// older Tectora logged a second AI step, and the job its entry starts from
/// has the bad figure, which the baseline takes over as an edit between the
/// two steps (R10).
#[test]
fn revert_all_leaves_an_impossible_stored_result_folded_in_from_the_log_out() {
    for bad in [serde_json::json!(1e10), serde_json::Value::Null] {
        let store = temp_store("revert-all-folded-figure");
        let (id, p) = old_offer(&store);
        let since = ai_change(&store, &id, 1);
        let baseline = store.baseline_path(&id).unwrap();
        let old = fs::read(&baseline).unwrap();
        ai_change(&store, &id, 2);
        fs::write(&baseline, old).unwrap();
        let log = store.activity_path(&id).unwrap();
        let text = fs::read_to_string(&log).unwrap();
        let (first, last) = text.trim_end().rsplit_once('\n').unwrap();
        let mut entry: serde_json::Value = serde_json::from_str(last).unwrap();
        entry["before"]["result_snapshot"]["roof_area"] = bad.clone();
        fs::write(&log, format!("{first}\n{entry}\n")).unwrap();
        let r = store.revert_review(&id, since, USER_ACTOR, None).unwrap();
        reverted_without_its_result(&store, &id, &p, &r.project, &bad.to_string());
        let _ = fs::remove_dir_all(&store.dir);
    }
}

/// An offer with the AI's note as its last change, whose log entry and job
/// file both hold the stored roof area `after` and `file` (a hand-edited or
/// foreign file); the version before the note keeps the offer's own result.
fn offer_noted_with(
    store: &Store,
    after: &serde_json::Value,
    file: &serde_json::Value,
) -> (String, Project) {
    let (id, p) = old_offer(store);
    let mut q = p.clone();
    q.notes = "AI note".into();
    store
        .save_as(Some(id.clone()), &q, "claude", "Note")
        .unwrap();
    let log = store.activity_path(&id).unwrap();
    let mut entry: serde_json::Value =
        serde_json::from_str(fs::read_to_string(&log).unwrap().trim()).unwrap();
    entry["after"]["result_snapshot"]["roof_area"] = after.clone();
    fs::write(&log, format!("{entry}\n")).unwrap();
    let job = store.path(&id).unwrap();
    let mut v: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(&job).unwrap()).unwrap();
    v["result_snapshot"]["roof_area"] = file.clone();
    fs::write(&job, v.to_string()).unwrap();
    (id, p)
}

/// `INP-003`, issue #132: the job is read without its impossible stored
/// result, so the log's version with the same one is compared without it
/// too. The revert then puts back the version before the change whole, with
/// the valid result it had, and a later edit of the user stays.
#[test]
fn a_revert_past_an_impossible_stored_result_puts_the_earlier_one_back() {
    type Back = fn(&Store, &str, u64) -> Result<Project, StoreError>;
    // With the review's baseline file, a job file changed by hand is another
    // program's save, which Revert all refuses (R10); without one, as an older
    // Tectora leaves the job, the baseline is made from the log.
    let ways: [(&str, bool, Back); 4] = [
        ("last", true, |s, id, _| s.revert_last(id, USER_ACTOR, None)),
        ("last", false, |s, id, _| {
            s.revert_last(id, USER_ACTOR, None)
        }),
        ("to", false, |s, id, ts| {
            s.revert_to(id, ts, USER_ACTOR, None)
        }),
        ("review", false, |s, id, ts| {
            s.revert_review(id, ts, USER_ACTOR, None).map(|r| r.project)
        }),
    ];
    for bad in [serde_json::json!(1e10), serde_json::Value::Null] {
        for (way, baseline, back) in ways {
            for edited in [false, true] {
                let what = format!("{bad}, {way}, baseline: {baseline}, edited: {edited}");
                let store = temp_store("revert-past-bad-figure");
                let (id, mut want) = offer_noted_with(&store, &bad, &bad);
                if !baseline {
                    fs::remove_file(store.baseline_path(&id).unwrap()).unwrap();
                }
                if edited {
                    let path = store.path(&id).unwrap();
                    let mut v: serde_json::Value =
                        serde_json::from_str(&fs::read_to_string(&path).unwrap()).unwrap();
                    v["job"]["customer"] = "Novak".into();
                    fs::write(&path, v.to_string()).unwrap();
                    want.job.customer = "Novak".into();
                }
                assert!(want.result_snapshot.is_some());
                let ts = store.activity(&id).unwrap().last().unwrap().ts_ms;
                let got = back(&store, &id, ts);
                assert_eq!(got.as_ref(), Ok(&want), "{what}");
                assert_eq!(store.load(&id).unwrap(), want, "{what}");
                let _ = fs::remove_dir_all(&store.dir);
            }
        }
    }
}

/// Two different results a roof can have are still an edit the revert does
/// not throw away: nothing is written.
#[test]
fn a_revert_still_stops_at_two_possible_stored_results() {
    let store = temp_store("revert-two-figures");
    let (id, _) = offer_noted_with(&store, &serde_json::json!(100.0), &serde_json::json!(200.0));
    let now = store.load(&id).unwrap();
    match store.revert_last(&id, USER_ACTOR, None) {
        Err(StoreError::RevertConflict { detail, .. }) => {
            assert_eq!(detail, "result_snapshot.roof_area");
        }
        other => panic!("{other:?}"),
    }
    assert_eq!(store.load(&id).unwrap(), now);
    let _ = fs::remove_dir_all(&store.dir);
}

/// DATA-002, issue #150: an entry of Tectora 0.5 has no `after`. It is undone
/// while the job is still what the entry made of it; once the user edited the
/// job, by an autosave without an entry, the revert is refused, also of a
/// later entry together with it, and the edit stays.
#[test]
fn an_entry_without_its_result_is_not_undone_over_a_later_edit() {
    for (edited, later) in [(false, false), (true, false), (false, true), (true, true)] {
        let what = format!("edited {edited}, a later entry {later}");
        let store = temp_store("revert-no-after");
        let first = examples::find("gable").unwrap().project();
        let id = store.save(None, &first).unwrap();
        let mut p = first.clone();
        p.name = "AI rename".into();
        p.parts[0].edges[0].overhang += 0.1;
        store
            .save_as(Some(id.clone()), &p, "assistant", "Rename")
            .unwrap();
        fs::remove_file(store.baseline_path(&id).unwrap()).unwrap();
        let path = store.activity_path(&id).unwrap();
        let text = fs::read_to_string(&path).unwrap();
        let mut entry: serde_json::Value = serde_json::from_str(text.trim()).unwrap();
        assert!(entry.as_object_mut().unwrap().remove("after").is_some());
        fs::write(&path, format!("{entry}\n")).unwrap();
        let ts = store.activity(&id).unwrap()[0].ts_ms;
        if edited {
            p.notes = "the user's note".into();
            store.save(Some(id.clone()), &p).unwrap();
        }
        if later {
            p.job.number = "A-2".into();
            store
                .save_as(Some(id.clone()), &p, "assistant", "Number")
                .unwrap();
        }
        let before = store.load(&id).unwrap();
        let r = store.revert_to(&id, ts, USER_ACTOR, None);
        if edited {
            let e = r.unwrap_err();
            assert_eq!(e.code(), "revert_conflict", "{what}");
            assert!(e.to_string().contains("notes"), "{what}: {e}");
            assert_eq!(store.load(&id).unwrap(), before, "{what}");
        } else {
            r.unwrap_or_else(|e| panic!("{what}: {e}"));
            assert_eq!(store.load(&id).unwrap(), first, "{what}");
        }
        let _ = fs::remove_dir_all(&store.dir);
    }
}

/// DATA-002: of a building or a corner it added an entry without its result
/// names only the name or the place, so an edit in it since cannot be told from
/// what the entry made: nothing is undone and nothing is lost (#150).
#[test]
fn an_edit_in_what_an_entry_without_its_result_added_is_not_lost() {
    for corner in [false, true] {
        let store = temp_store("revert-no-after-added");
        let first = examples::find("gable").unwrap().project();
        let id = store.save(None, &first).unwrap();
        let mut p = first.clone();
        let (part, wall) = if corner {
            let edges = &mut p.parts[0].edges;
            let mut e = edges[0].clone();
            e.start.x = (e.start.x + edges[1].start.x) / 2.0;
            e.start.y = (e.start.y + edges[1].start.y) / 2.0;
            edges.insert(1, e);
            (0, 1)
        } else {
            let mut garage = p.parts[0].clone();
            garage.name = "Garage".into();
            garage.edges.iter_mut().for_each(|e| e.start.x += 30.0);
            p.parts.push(garage);
            (1, 0)
        };
        store
            .save_as(Some(id.clone()), &p, "assistant", "Add")
            .unwrap();
        fs::remove_file(store.baseline_path(&id).unwrap()).unwrap();
        let path = store.activity_path(&id).unwrap();
        let text = fs::read_to_string(&path).unwrap();
        let mut entry: serde_json::Value = serde_json::from_str(text.trim()).unwrap();
        assert!(entry.as_object_mut().unwrap().remove("after").is_some());
        fs::write(&path, format!("{entry}\n")).unwrap();
        let ts = store.activity(&id).unwrap()[0].ts_ms;
        p.parts[part].edges[wall].overhang += 0.25;
        store.save(Some(id.clone()), &p).unwrap();
        let before = store.load(&id).unwrap();
        let e = store.revert_to(&id, ts, USER_ACTOR, None).unwrap_err();
        assert_eq!(e.code(), "revert_conflict", "corner {corner}");
        assert_eq!(store.load(&id).unwrap(), before, "corner {corner}");
        let _ = fs::remove_dir_all(&store.dir);
    }
}

/// OUTB-02: the AI moved a corner to (14, 8), the user then to (14, 10). The
/// revert took the AI's x back and left the user's y: a corner nobody gave.
#[test]
fn a_revert_of_a_corner_the_user_moved_on_is_refused_and_changes_nothing() {
    let store = temp_store("corner");
    let design = examples::find("gable").unwrap().project();
    let id = store.save_as(None, &design, USER_ACTOR, "Made").unwrap();
    assert_eq!(design.parts[0].edges[2].start, Point2::new(12.0, 8.0));
    let mut p = design.clone();
    p.parts[0].edges[2].start.x = 14.0;
    store
        .save_as(Some(id.clone()), &p, "claude", "Corner")
        .unwrap();
    p.parts[0].edges[2].start.y = 10.0;
    store.save(Some(id.clone()), &p).unwrap();
    let file = || fs::read(store.dir.join(format!("{id}.tectora"))).unwrap();
    let (before, entries) = (file(), store.activity(&id).unwrap().len());
    let refused = |e: StoreError| {
        assert_eq!(e.code(), "revert_conflict", "{e}");
        let detail = e.detail().unwrap();
        assert!(detail.contains("parts[0].edges[2].start"), "{detail}");
    };
    refused(store.revert_last(&id, USER_ACTOR, None).unwrap_err());
    let since = store
        .pending_review(&id)
        .unwrap()
        .expect("open")
        .since_ts_ms;
    refused(
        store
            .revert_review(&id, since, USER_ACTOR, None)
            .unwrap_err(),
    );
    assert_eq!(file(), before);
    assert_eq!(store.activity(&id).unwrap().len(), entries);
    assert!(store.pending_review(&id).unwrap().is_some());
    let _ = fs::remove_dir_all(&store.dir);
}
