//! `INP-007` over MCP: a list of operations is one write, judged by the job
//! it ends in; the same edits as calls of their own are writes of their own.

use serde_json::{Value, json};

use super::session::server;

/// A corner put into a wall with a stored overhang of 25 m, and another corner
/// deleted: refused as one list, for the wall it cannot tell from the stored
/// one, and saved one call at a time, as the guide says.
#[test]
fn edits_refused_as_one_list_pass_one_call_at_a_time() {
    let mut s = server();
    let r = s
        .call_tool(
            "create_standard_roof",
            &json!({ "name": "Hip", "type": "hip", "length": 10, "width": 8, "pitch_deg": 35, "eave_height": 3, "overhang": 0.5, "summary": "start" }),
        )
        .unwrap();
    let id = r["id"].as_str().unwrap().to_string();
    let mut p = s.store.load(&id).unwrap();
    p.parts[0].edges[0].overhang = 25.0;
    s.store.save(Some(id.clone()), &p).unwrap();
    let ops = [
        json!({ "op": "insert_point", "after": 0, "x": 5, "y": 0 }),
        json!({ "op": "delete_point", "index": 3 }),
    ];
    let mut edit = |ops: Value| {
        s.call_tool(
            "edit_walls",
            &json!({ "id": id, "operations": ops, "summary": "walls" }),
        )
    };
    let e = edit(json!(ops)).expect_err("as one list");
    assert!(e.contains("overhang_range: part 0, edge 1"), "{e}");
    for op in ops {
        edit(json!([op.clone()])).unwrap_or_else(|e| panic!("{op}: {e}"));
    }
    let now = s.store.load(&id).unwrap();
    assert_eq!(now.parts[0].edges.len(), 4);
    assert_eq!(now.parts[0].edges[1].overhang, 25.0);
    let _ = std::fs::remove_dir_all(&s.store.dir);
}

/// What an AI client reads says it: the guide and the skill of the end users.
#[test]
fn the_guide_says_to_send_a_refused_list_one_call_at_a_time() {
    let skill = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../integrations/skills/tectora-roof/SKILL.md"
    );
    for (what, text) in [
        ("guide.md", include_str!("../guide.md").to_string()),
        ("SKILL.md", std::fs::read_to_string(skill).unwrap()),
    ] {
        let words: Vec<&str> = text.split_whitespace().collect();
        let says = words.join(" ").contains("one call at a time");
        assert!(says, "{what} does not say it");
    }
}
