//! A review that waited when Tectora was updated: the job, its change log and
//! its baseline are of an older format (`DATA-001`, hunt 2026-12-31 WR-03).

use super::*;

const FIXTURES: [(&str, u32, &str); 2] = [
    (
        "0.15.1",
        5,
        include_str!("../../../../../tests/fixtures/formats/5_from_0.15.1.tectora"),
    ),
    (
        "1.0.0",
        6,
        include_str!("../../../../../tests/fixtures/formats/6_from_1.0.0.tectora"),
    ),
];

/// The pitch the AI sets on the first wall.
const AI: f64 = 50.0;

/// The fixture `text` as an older Tectora left it with an AI's change waiting:
/// job, change log and (when `with_baseline`) baseline in the old format.
/// Returns the pitch before the change.
fn old_job(store: &Store, id: &str, text: &str, with_baseline: bool) -> f64 {
    let before: serde_json::Value = serde_json::from_str(text).unwrap();
    let mut after = before.clone();
    let pitch = &mut after["parts"][0]["edges"][0]["pitch_deg"];
    let was = pitch.as_f64().unwrap();
    *pitch = AI.into();
    let file = serde_json::to_string_pretty(&after).unwrap();
    fs::write(store.path(id).unwrap(), &file).unwrap();
    let ts = 1_700_000_000_000_u64;
    let entry = serde_json::json!({
        "ts_ms": ts, "actor": "claude", "summary": "AI: 50", "changes": [],
        "before": before, "after": after,
    });
    fs::create_dir_all(store.activity_dir()).unwrap();
    fs::write(store.activity_path(id).unwrap(), format!("{entry}\n")).unwrap();
    if with_baseline {
        let baseline = serde_json::json!({
            "format": 1, "log_ts_ms": ts, "accepted_ms": 0,
            "baseline": {
                "since_ts_ms": ts, "project": before,
                "job_digest": baseline::job_digest(file.as_bytes()),
            },
        });
        fs::write(store.baseline_path(id).unwrap(), baseline.to_string()).unwrap();
    }
    was
}

/// Every way back to the job as it was ends a review an older Tectora began.
#[test]
fn a_review_an_older_tectora_began_closes_when_the_job_is_as_before_again() {
    type Back = fn(&Store, &str, f64);
    let ways: [(&str, Back); 4] = [
        ("the last change", |s, id, _| {
            let r = s.revert_last_reported(id, USER_ACTOR, None, None).unwrap();
            assert_eq!(r.undone, 1);
        }),
        ("the review", |s, id, _| {
            let since = s.pending_review(id).unwrap().unwrap().since_ts_ms;
            let r = s.revert_review(id, since, USER_ACTOR, None).unwrap();
            assert_eq!(r.undone, 1);
        }),
        ("the AI itself", |s, id, _| {
            s.revert_last_reported(id, "claude", None, None).unwrap();
        }),
        ("typed back", |s, id, was| {
            let mut p = s.load(id).unwrap();
            p.parts[0].edges[0].pitch_deg = was;
            s.save(Some(id.to_string()), &p).unwrap();
        }),
    ];
    for (release, format, text) in FIXTURES {
        for with_baseline in [true, false] {
            for (way, back) in ways {
                let what = format!("{release}, baseline {with_baseline}, {way}");
                let store = temp_store("formats");
                let was = old_job(&store, "old", text, with_baseline);
                let raw = fs::read_to_string(store.path("old").unwrap()).unwrap();
                assert!(raw.contains(&format!("\"schema_version\": {format}")));
                let open = store.review_status("old").unwrap().expect(&what);
                assert_eq!(open.changes.len(), 1, "{what}");
                back(&store, "old", was);
                let now = store.load("old").unwrap();
                assert_eq!(now.parts[0].edges[0].pitch_deg, was, "{what}");
                assert!(store.review_status("old").unwrap().is_none(), "{what}");
                let _ = fs::remove_dir_all(&store.dir);
            }
        }
    }
}

/// The user's edit of something else keeps the review open, and Revert all
/// keeps the edit.
#[test]
fn revert_all_of_a_review_an_older_tectora_began_keeps_the_users_edit() {
    for (release, _, text) in FIXTURES {
        let store = temp_store("formats-edit");
        let was = old_job(&store, "old", text, true);
        let mut p = store.load("old").unwrap();
        p.job.customer = "Novák".into();
        store.save(Some("old".into()), &p).unwrap();
        let open = store.pending_review("old").unwrap().expect(release);
        let r = store
            .revert_review("old", open.since_ts_ms, USER_ACTOR, None)
            .unwrap();
        assert_eq!(r.project.job.customer, "Novák", "{release}");
        assert_eq!(r.project.parts[0].edges[0].pitch_deg, was, "{release}");
        assert!(store.pending_review("old").unwrap().is_none(), "{release}");
        let _ = fs::remove_dir_all(&store.dir);
    }
}
