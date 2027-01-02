//! The default material names.

use serde_json::json;
use tectora_core::store::{Store, now_ms};

use crate::Server;

fn server() -> Server {
    static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let n = N.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!(
        "tectora-mcp-materials-{}-{}-{n}",
        now_ms(),
        std::process::id()
    ));
    Server::new(Store::new(dir).unwrap())
}

#[test]
fn default_material_names_are_english_never_the_reference_programs_german() {
    // ERR-004: `calc`, `get_project` and every write named the default
    // materials "Ziegel", "Blech", "Stein", "Schiefer".
    let mut s = server();
    let r = s
        .call_tool(
            "create_standard_roof",
            &json!({ "name": "A", "type": "gable", "length": 10, "width": 8, "pitch_deg": 40, "summary": "x" }),
        )
        .unwrap();
    let id = r["id"].as_str().unwrap().to_string();
    let calc = s.call_tool("calc", &json!({ "id": id })).unwrap();
    let project = s.call_tool("get_project", &json!({ "id": id })).unwrap();
    for text in [r.to_string(), calc.to_string(), project.to_string()] {
        for german in ["Ziegel", "Blech", "Stein", "Schiefer", "Solarpanel"] {
            assert!(!text.contains(german), "{german} in {text}");
        }
    }
    assert!(calc.to_string().contains("\"tiles\""), "{calc}");
    assert!(project.to_string().contains("\"sheet metal\""), "{project}");
    let _ = std::fs::remove_dir_all(&s.store.dir);
}

/// A job an earlier Tectora wrote with 300 names: `set_roof_options` took
/// them. The names no material number has are left out when it is read.
#[test]
fn a_stored_job_with_300_material_names_opens_and_is_saved_with_255() {
    let mut s = server();
    let names = |n: usize| (1..=n).map(|i| format!("n{i}")).collect::<Vec<_>>();
    let mut p = tectora_core::examples::find("gable").unwrap().project();
    for (e, m) in p.parts[0].edges.iter_mut().zip([1, 2, 3, 1]) {
        e.material = m;
    }
    p.material_names = names(255);
    let same = s.store.save(None, &p).unwrap();
    p.material_names = names(300);
    let file = s.store.dir.join("old.tectora");
    std::fs::write(&file, p.to_json().unwrap()).unwrap();
    s.call_tool("get_project", &json!({ "id": "old" })).unwrap();
    let mut calc = |id: &str| s.call_tool("calc", &json!({ "id": id })).unwrap();
    assert_eq!(calc("old")["quantities"], calc(&same)["quantities"]);
    s.call_tool(
        "update_job",
        &json!({ "id": "old", "customer": "Q", "summary": "x" }),
    )
    .unwrap();
    assert_eq!(s.store.load("old").unwrap().material_names, names(255));
    let text = std::fs::read_to_string(&file).unwrap();
    let written: serde_json::Value = serde_json::from_str(&text).unwrap();
    assert_eq!(written["material_names"], json!(names(255)));
    // More than that in a write is refused.
    let e = s
        .call_tool(
            "set_roof_options",
            &json!({ "id": "old", "material_names": names(256), "summary": "x" }),
        )
        .unwrap_err();
    assert!(
        e.contains("too many material names: 256 (at most 255)"),
        "{e}"
    );
    assert_eq!(std::fs::read_to_string(&file).unwrap(), text);
    let _ = std::fs::remove_dir_all(&s.store.dir);
}
