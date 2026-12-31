//! `INP-007` over MCP: small turns of a chimney one after another leave its
//! size as it is (FIELD-02 of the hunt 2026-12-31 whole-objects).

use serde_json::json;

use super::session::server;

#[test]
fn small_turns_of_a_chimney_one_after_another_keep_its_size() {
    let mut s = server();
    let r = s
        .call_tool("create_standard_roof", &json!({ "name": "House", "type": "gable", "length": 12, "width": 8, "pitch_deg": 40, "eave_height": 3, "summary": "start" }))
        .unwrap();
    let id = r["id"].as_str().unwrap().to_string();
    let mut p = s.store.load(&id).unwrap();
    p.chimneys = vec![tectora_core::edit::probe::chimney_from_rect(
        5.0, 2.0, 0.6, 0.45, 0.0, 9.0,
    )];
    s.store.save(Some(id.clone()), &p).unwrap();
    for i in 1..=45 {
        let r = s
            .call_tool("update_opening", &json!({ "id": id, "kind": "chimney", "index": 0, "rotation_deg": i, "summary": "Turn the chimney" }))
            .unwrap();
        for (key, size) in [("width", 0.6), ("depth", 0.45)] {
            let now = r["box"][key].as_f64().unwrap();
            assert!((now - size).abs() <= 1e-3 + 1e-9, "turn {i}: {key} {now}");
        }
    }
}
