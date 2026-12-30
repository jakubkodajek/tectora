//! `DATA-010` over MCP: a change log that is there but cannot be read is an
//! error of the tools that need it, never "no changes" or "nothing waits"
//! (review 2026-12-27 ERR-002).

use std::path::PathBuf;

use serde_json::{Value, json};

use super::session::server;
use crate::Server;

/// A job with one change of this AI client waiting for review.
fn job(s: &mut Server) -> String {
    let p = tectora_core::examples::find("gable").unwrap().project();
    let id = s.store.save_as(None, &p, "user", "Made.").unwrap();
    edit(s, &id, 31.0).unwrap();
    id
}

fn edit(s: &mut Server, id: &str, pitch: f64) -> Result<Value, String> {
    s.call_tool(
        "update_edges",
        &json!({ "id": id, "changes": [{ "index": 0, "pitch_deg": pitch }], "summary": "Pitch" }),
    )
}

fn call(s: &mut Server, tool: &str, id: &str) -> Result<Value, String> {
    s.call_tool(tool, &json!({ "id": id }))
}

fn log_of(s: &Server, id: &str) -> PathBuf {
    s.store.dir.join(".activity").join(format!("{id}.jsonl"))
}

/// Runs `f` with something else in place of the change log: a folder, and
/// where there are links one nobody can open.
fn while_unread(s: &mut Server, id: &str, f: impl Fn(&mut Server)) {
    let log = log_of(s, id);
    let aside = log.with_extension("aside");
    std::fs::rename(&log, &aside).unwrap();
    std::fs::create_dir(&log).unwrap();
    std::fs::write(log.join("someone's.txt"), "x").unwrap();
    f(s);
    std::fs::remove_dir_all(&log).unwrap();
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(&log, &log).unwrap();
        f(s);
        std::fs::remove_file(&log).unwrap();
    }
    std::fs::rename(&aside, &log).unwrap();
}

/// The error names the job and the file, and is not one of an empty log.
fn reason(e: &str, id: &str) {
    assert!(e.contains(&format!("{id}.jsonl")), "{e}");
    for wrong in ["no recorded change", "revert_stale", "nothing waits"] {
        assert!(!e.contains(wrong), "{e}");
    }
}

#[test]
fn history_and_review_say_that_the_log_cannot_be_read() {
    let mut s = server();
    let id = job(&mut s);
    while_unread(&mut s, &id, |s| {
        for tool in ["get_history", "get_review"] {
            match call(s, tool, &id) {
                Ok(r) => panic!("{tool} answers as if nothing had been changed: {r}"),
                Err(e) => reason(&e, &id),
            }
        }
        // The job itself is read as ever.
        call(s, "calc", &id).unwrap();
    });
    assert_eq!(
        call(&mut s, "get_history", &id).unwrap()[0]["pending_review"],
        true
    );
    assert_eq!(
        call(&mut s, "get_review", &id).unwrap()["pending"]["count"],
        1
    );
    let _ = std::fs::remove_dir_all(&s.store.dir);
}

#[test]
fn a_write_while_the_log_cannot_be_read_saves_nothing() {
    let mut s = server();
    let id = job(&mut s);
    let first = call(&mut s, "get_history", &id).unwrap()[0]["ts_ms"].clone();
    let files = |s: &Server| {
        [
            s.store.dir.join(format!("{id}.tectora")),
            s.store
                .dir
                .join(".activity")
                .join(format!("{id}.baseline.json")),
            s.store
                .dir
                .join(".activity")
                .join(format!("{id}.review.json")),
        ]
        .map(|p| std::fs::read(p).ok())
    };
    let before = files(&s);
    assert!(before[0].is_some() && before[1].is_some());
    while_unread(&mut s, &id, |s| {
        let e = edit(s, &id, 32.0).expect_err("an edit");
        reason(&e, &id);
        for (tool, args) in [
            (
                "revert_last_change",
                json!({ "id": id, "summary": "Back again" }),
            ),
            (
                "revert_to",
                json!({ "id": id, "ts_ms": first, "summary": "Back again" }),
            ),
        ] {
            let e = s.call_tool(tool, &args).expect_err(tool);
            reason(&e, &id);
        }
        assert!(files(s) == before, "something was written");
    });
    // Readable again, the same edit is saved as the second one that waits.
    edit(&mut s, &id, 32.0).unwrap();
    assert_eq!(
        call(&mut s, "get_review", &id).unwrap()["pending"]["count"],
        2
    );
    let _ = std::fs::remove_dir_all(&s.store.dir);
}

#[test]
fn the_list_says_that_the_review_of_a_job_is_not_known() {
    let mut s = server();
    let id = job(&mut s);
    let card = |s: &mut Server| {
        let r = s.call_tool("list_projects", &json!({})).unwrap();
        let all = r["projects"].as_array().unwrap();
        assert_eq!(all.len(), 1, "{r}");
        all[0].clone()
    };
    assert_eq!(card(&mut s)["review_pending"], 1);
    while_unread(&mut s, &id, |s| {
        let c = card(s);
        assert_eq!(c["review_unread"], true, "{c}");
        assert!(c["review_pending"].is_null(), "{c}");
    });
    let c = card(&mut s);
    assert_eq!(c["review_pending"], 1, "{c}");
    assert_ne!(c["review_unread"], true, "{c}");
    let _ = std::fs::remove_dir_all(&s.store.dir);
}

/// `DATA-004` for the client that wrote: a review state that could not be
/// written stands in its answer (`review_not_written`, and in words in the
/// `note` with the file), and the line the app shows for the write is the one
/// that says it, not `changed` over it (review 2026-12-30 CODE-004, ERR-005).
#[test]
fn a_write_says_that_the_review_state_was_not_written() {
    let mut s = server();
    let id = job(&mut s);
    let file = format!("{id}.baseline.json");
    let path = s.store.dir.join(".activity").join(&file);
    let good = std::fs::read(&path).unwrap();
    std::fs::remove_file(&path).unwrap();
    std::fs::create_dir(&path).unwrap();
    std::fs::write(path.join("someone's.txt"), "x").unwrap();
    let r = edit(&mut s, &id, 32.0).expect("the write itself is done");
    assert_eq!(r["saved"], true, "{r}");
    assert_eq!(r["review_not_written"], true, "{r}");
    assert!(r["note"].as_str().unwrap().contains(&file), "{}", r["note"]);
    let line = s.store.live().expect("a live line");
    assert_eq!(
        line.kind.as_deref(),
        Some("baseline_not_written"),
        "{line:?}"
    );
    assert_eq!(line.project_id.as_deref(), Some(id.as_str()));
    // Written again, nothing says it.
    std::fs::remove_dir_all(&path).unwrap();
    std::fs::write(&path, good).unwrap();
    let r = edit(&mut s, &id, 33.0).unwrap();
    assert!(r.get("review_not_written").is_none(), "{r}");
    assert!(!r["note"].as_str().unwrap().contains(&file), "{r}");
    let line = s.store.live().expect("a live line");
    assert_eq!(line.kind.as_deref(), Some("changed"));
    let _ = std::fs::remove_dir_all(&s.store.dir);
}

/// `DATA-010`: an AI's copy of a job whose review cannot be read is not made.
#[test]
fn a_copy_is_not_made_while_the_log_cannot_be_read() {
    let mut s = server();
    let id = job(&mut s);
    let args = json!({ "id": id, "name": "Copy", "summary": "Variant" });
    while_unread(&mut s, &id, |s| {
        match s.call_tool("duplicate_project", &args) {
            Ok(r) => panic!("copied without a word: {r}"),
            Err(e) => reason(&e, &id),
        }
        assert_eq!(s.store.scan().unwrap().0.len(), 1, "a copy is left");
    });
    s.call_tool("duplicate_project", &args).unwrap();
    let _ = std::fs::remove_dir_all(&s.store.dir);
}

/// An offer whose figures an older engine stored 2 m2 off, accepted by the user
/// and recalculated when the app opened it: `.activity/<id>.result.json` holds
/// the offer's own figures.
fn recalculated_offer(s: &mut Server) -> String {
    let id = job(s);
    s.call_tool(
        "update_job",
        &json!({ "id": id, "status": "offer", "summary": "Offer sent" }),
    )
    .unwrap();
    let mut p = s.store.load(&id).unwrap();
    let r = p.result_snapshot.as_mut().expect("a stored result");
    r.engine_version = "0.0.1".into();
    r.roof_area += 2.0;
    let file = s.store.dir.join(format!("{id}.tectora"));
    std::fs::write(file, p.to_json().unwrap()).unwrap();
    let record = record_of(s, &id);
    let text = std::fs::read_to_string(&record).unwrap();
    let old = text.replace(tectora_core::snapshot::ENGINE_VERSION, "0.0.1");
    std::fs::write(&record, old).unwrap();
    let last = s.store.activity(&id).unwrap().last().unwrap().ts_ms;
    s.store.mark_reviewed(&id, last).unwrap();
    s.store.refresh_entry(&id).unwrap().expect("recalculated");
    id
}

fn record_of(s: &Server, id: &str) -> PathBuf {
    s.store.activity_dir().join(format!("{id}.result.json"))
}

/// The other tools that write a job in the log say it as an edit does: a
/// revert of the last change, one from a change on, and the offer's figures put
/// back.
#[test]
fn a_revert_and_a_put_back_say_that_the_review_state_was_not_written() {
    for tool in ["revert_last_change", "revert_to", "restore_offer_result"] {
        for blocked in [true, false] {
            let what = format!("{tool}, blocked: {blocked}");
            let mut s = server();
            let mut args = json!({ "summary": "Back again" });
            let id = if tool == "restore_offer_result" {
                recalculated_offer(&mut s)
            } else {
                job(&mut s)
            };
            args["id"] = json!(id);
            if tool == "revert_to" {
                args["ts_ms"] = json!(s.store.activity(&id).unwrap().last().unwrap().ts_ms);
            }
            let file = format!("{id}.baseline.json");
            let path = s.store.activity_dir().join(&file);
            if blocked {
                let _ = std::fs::remove_file(&path);
                std::fs::create_dir(&path).unwrap();
                std::fs::write(path.join("someone's.txt"), "x").unwrap();
            }
            let before = s.store.load(&id).unwrap();
            let r = s.call_tool(tool, &args).expect(&what);
            assert_ne!(s.store.load(&id).unwrap(), before, "{what}: done");
            let named = r["note"].as_str().is_some_and(|n| n.contains(&file));
            let line = s.store.live().expect("a live line");
            let told = line.kind.as_deref() == Some("baseline_not_written");
            assert_eq!((named, told), (blocked, blocked), "{what}: {line:?} {r}");
            if blocked {
                assert_eq!(r["review_not_written"], true, "{what}: {r}");
                assert_eq!(line.project_id.as_deref(), Some(id.as_str()), "{what}");
            } else {
                assert!(r.get("review_not_written").is_none(), "{what}: {r}");
            }
            let _ = std::fs::remove_dir_all(&s.store.dir);
        }
    }
}

/// Runs `f` with something else in place of the offer's record.
fn while_record_unread(s: &mut Server, id: &str, f: impl Fn(&mut Server)) {
    let record = record_of(s, id);
    let aside = record.with_extension("aside");
    std::fs::rename(&record, &aside).unwrap();
    std::fs::create_dir(&record).unwrap();
    f(s);
    std::fs::remove_dir(&record).unwrap();
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(&record, &record).unwrap();
        f(s);
        std::fs::remove_file(&record).unwrap();
    }
    std::fs::rename(&aside, &record).unwrap();
}

/// A record of the offer that cannot be read costs `get_project` that answer
/// alone, as the app still opens the job: the rest is there, and the answer
/// says what is not known (`offer_record_unreadable` and a `note`), never that
/// the result is no recalculation.
#[test]
fn a_job_is_read_while_the_record_of_its_offer_cannot_be() {
    let mut s = server();
    let id = recalculated_offer(&mut s);
    let whole = call(&mut s, "get_project", &id).unwrap();
    assert!(whole["result_recalculation"].is_object(), "{whole}");
    assert!(whole.get("offer_record_unreadable").is_none(), "{whole}");
    while_record_unread(&mut s, &id, |s| {
        let r = call(s, "get_project", &id).expect("the job is there to read");
        assert_eq!(r["offer_record_unreadable"], true, "{r}");
        let note = r["note"].as_str().expect("a note");
        assert!(note.contains(&format!("{id}.result.json")), "{note}");
        assert!(r["result_recalculation"].is_null(), "{r}");
        for key in ["name", "job", "parts", "quantities", "stored_result"] {
            assert!(!r[key].is_null(), "{key}");
            assert_eq!(r[key], whole[key], "{key}");
        }
    });
    assert_eq!(call(&mut s, "get_project", &id).unwrap(), whole);
    let _ = std::fs::remove_dir_all(&s.store.dir);
}

/// A bundle would lose the record and the history could not mark the
/// recalculation: both end with the error, and no bundle is left.
#[test]
fn the_history_and_an_export_need_the_record_of_the_offer() {
    let mut s = server();
    let id = recalculated_offer(&mut s);
    let export = json!({ "id": id, "summary": "For the customer" });
    let bundles = |s: &Server| {
        let dir = std::fs::read_dir(s.store.dir.join("exports"));
        dir.map_or(0, |d| d.count())
    };
    while_record_unread(&mut s, &id, |s| {
        for (tool, args) in [
            ("get_history", json!({ "id": id })),
            ("export_job", export.clone()),
        ] {
            match s.call_tool(tool, &args) {
                Ok(r) => panic!("{tool} answers without a word: {r}"),
                Err(e) => assert!(e.contains(&format!("{id}.result.json")), "{tool}: {e}"),
            }
        }
        assert_eq!(bundles(s), 0, "a bundle is left");
    });
    call(&mut s, "get_history", &id).unwrap();
    s.call_tool("export_job", &export).unwrap();
    assert_eq!(bundles(&s), 1);
    let _ = std::fs::remove_dir_all(&s.store.dir);
}
