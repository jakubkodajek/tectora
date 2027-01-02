//! The trash over MCP: what cannot be read or updated is said, never shown as
//! empty or done (`DATA-003`, `DATA-004`); and the library list beside it.

use serde_json::{Value, json};
use tectora_core::Project;

use super::session::server;
use crate::Server;

/// A job of the user with `plan.pdf` removed from it: its id, and the file's
/// trash entry.
fn job_with_a_removed_file(s: &mut Server) -> (String, String) {
    let p = tectora_core::examples::find("gable").unwrap().project();
    let id = s.store.save_as(None, &p, "user", "Made.").unwrap();
    s.store.add_attachment(&id, "plan.pdf", b"%PDF").unwrap();
    let args = json!({ "id": id, "name": "plan.pdf", "summary": "Wrong drawing" });
    let r = s.call_tool("remove_file", &args).unwrap();
    (id, r["trash"]["entry"].as_str().unwrap().to_string())
}

fn delete(s: &mut Server, id: &str) -> Value {
    s.call_tool("delete_project", &json!({ "id": id, "summary": "Old" }))
        .unwrap()
}

fn restore(s: &mut Server, entry: &str) -> Result<Value, String> {
    s.call_tool(
        "restore_project",
        &json!({ "entry": entry, "summary": "Back" }),
    )
}

/// Hunt 2026-12-31 SES-06.
#[test]
fn a_file_whose_job_is_in_the_trash_is_refused_with_what_to_restore_first() {
    let mut s = server();
    let (id, file) = job_with_a_removed_file(&mut s);
    let r = delete(&mut s, &id);
    assert!(r.get("trash_note_not_written").is_none(), "{r}");
    let job = r["trash"]["entry"].as_str().unwrap().to_string();
    let e = restore(&mut s, &file).unwrap_err();
    assert!(e.starts_with("file_job_in_trash: "), "{e}");
    assert!(e.contains(&job) && !e.contains("not found"), "{e}");
    restore(&mut s, &job).unwrap();
    restore(&mut s, &file).unwrap();
    assert_eq!(s.store.attachments(&id).len(), 1);
    let _ = std::fs::remove_dir_all(&s.store.dir);
}

/// Hunt 2026-12-31 ERRJ-06, ERR-10: `list_deleted` answered `[]`.
#[test]
fn a_trash_that_cannot_be_read_is_an_error_of_the_tools() {
    let mut s = server();
    let (id, _) = job_with_a_removed_file(&mut s);
    let job = delete(&mut s, &id)["trash"]["entry"]
        .as_str()
        .unwrap()
        .to_string();
    let (trash, aside) = (s.store.trash_dir(), s.store.dir.join("aside"));
    std::fs::rename(&trash, &aside).unwrap();
    assert_eq!(s.call_tool("list_deleted", &json!({})).unwrap(), json!([]));
    std::fs::write(&trash, "x").unwrap();
    for e in [
        s.call_tool("list_deleted", &json!({})).unwrap_err(),
        restore(&mut s, &job).unwrap_err(),
    ] {
        assert!(e.contains(".trash") && !e.contains("not found"), "{e}");
    }
    std::fs::remove_file(&trash).unwrap();
    std::fs::rename(&aside, &trash).unwrap();
    restore(&mut s, &job).unwrap();
    let _ = std::fs::remove_dir_all(&s.store.dir);
}

/// Hunt 2026-12-31 ERRJ-05: a note that could not be updated stands in the
/// answer, and the store's live line is not covered by `deleted`. Only where a
/// folder can be closed to its owner (not on Windows, not as root).
#[cfg(unix)]
#[test]
fn a_delete_says_that_the_note_of_a_removed_file_was_not_updated() {
    use std::os::unix::fs::PermissionsExt;
    let mut s = server();
    let (id, file) = job_with_a_removed_file(&mut s);
    let folder = s.store.trash_dir().join(&file);
    let mode = |m| std::fs::set_permissions(&folder, PermissionsExt::from_mode(m)).unwrap();
    mode(0o555);
    let probe = folder.join("probe");
    if std::fs::write(&probe, "x").is_err() {
        let r = delete(&mut s, &id);
        assert_eq!(r["deleted"], true, "{r}");
        assert_eq!(r["trash_note_not_written"], true, "{r}");
        assert!(r["note"].as_str().unwrap().contains(".trash"), "{r}");
        let line = s.store.live().expect("a live line");
        assert_eq!(line.kind.as_deref(), Some("trash_note_not_written"));
    }
    mode(0o755);
    let _ = std::fs::remove_dir_all(&s.store.dir);
}

/// Hunt 2026-12-31 SUM-01, LIB-10: the list gives the `roof_state` of `calc`,
/// and names no hidden file as a broken job.
#[test]
fn the_list_has_the_roof_state_of_calc_and_no_hidden_files() {
    let mut s = server();
    let mut ids = Vec::new();
    for (corners, pitch) in [(4, 90.0), (2, 30.0), (4, 30.0)] {
        for house in [false, true] {
            let mut p = if house {
                tectora_core::examples::find("gable").unwrap().project()
            } else {
                Project::new("Face")
            };
            let points = [[50, 0], [60, 0], [60, 8], [50, 8]];
            let points: Vec<Value> = (points[..corners].iter())
                .map(|[x, y]| json!({ "x": x, "y": y }))
                .collect();
            let face = json!({ "points": points, "pitch_deg": pitch });
            p.manual_faces.push(serde_json::from_value(face).unwrap());
            ids.push(s.store.save(None, &p).unwrap());
        }
    }
    std::fs::write(s.store.dir.join("._face.tectora"), b"\x00\x05").unwrap();
    let list = s.call_tool("list_projects", &json!({})).unwrap();
    assert!(!list.to_string().contains("._face"), "{list}");
    let cards = list["projects"].as_array().expect("projects").clone();
    let mut states = std::collections::BTreeSet::new();
    for id in ids {
        let calc = s.call_tool("calc", &json!({ "id": id })).unwrap();
        let card = cards.iter().find(|c| c["id"] == id.as_str()).unwrap();
        assert_eq!(card["roof_state"], calc["roof_state"], "{id}: {card}");
        states.insert(calc["roof_state"].to_string());
    }
    assert_eq!(states.len(), 3, "{states:?}");
    let _ = std::fs::remove_dir_all(&s.store.dir);
}

/// Hunt 2026-12-31 JOBS-R4-01: `restore_project` answered `restored: true` and
/// no more for a job no tool could open afterwards.
#[test]
fn a_restored_job_that_cannot_be_opened_is_told_with_its_file() {
    let mut s = server();
    let p = tectora_core::examples::find("gable").unwrap().project();
    for (code, text, said) in [
        ("unreadable", "{ x", "damaged"),
        (
            "newer_format",
            r#"{"schema_version": 999}"#,
            "newer Tectora",
        ),
    ] {
        let id = s.store.save_as(None, &p, "user", "Made.").unwrap();
        let entry = delete(&mut s, &id)["trash"]["entry"]
            .as_str()
            .unwrap()
            .to_string();
        let file = s.store.trash_dir().join(&entry);
        std::fs::write(file.join(format!("{id}.tectora")), text).unwrap();
        let r = restore(&mut s, &entry).unwrap();
        assert_eq!((&r["id"], &r["restored"]), (&json!(id), &json!(true)));
        assert_eq!(r["restored_unreadable"], true, "{r}");
        assert_eq!(r["code"], code, "{r}");
        let note = r["note"].as_str().expect("a note");
        assert!(note.contains(&format!("{id}.tectora")), "{note}");
        assert!(note.contains(said), "{note}");
        // The app's live line names the job and does not open it.
        let line = s.store.live().expect("a live line");
        assert_eq!(line.kind.as_deref(), Some("restored_unreadable"));
        assert_eq!(line.name.as_deref(), Some(p.name.as_str()));
        assert!(!line.follow);
        std::fs::remove_file(s.store.path(&id).unwrap()).unwrap();
    }
    let id = s.store.save_as(None, &p, "user", "Made.").unwrap();
    let entry = delete(&mut s, &id)["trash"]["entry"].clone();
    let r = restore(&mut s, entry.as_str().unwrap()).unwrap();
    assert!(r.get("restored_unreadable").is_none(), "{r}");
    assert!(r.get("code").is_none() && r.get("note").is_none(), "{r}");
    let _ = std::fs::remove_dir_all(&s.store.dir);
}
