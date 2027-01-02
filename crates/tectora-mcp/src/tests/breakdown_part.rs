//! `calc_breakdown` with `part`: the tool says "Only this part's walls, faces
//! and lines", and that the totals stay the whole roof's (hunt 2026-12-31,
//! R3-TEST-26).

use serde_json::{Value, json};
use tectora_core::Project;
use tectora_core::store::{Store, now_ms};

use crate::Server;

fn house(x: f64, l: f64, w: f64) -> Value {
    let wall = |x: f64, y: f64, pitch: f64| json!({ "start": { "x": x, "y": y }, "pitch_deg": pitch, "eave_height": 3.0, "overhang": 0.0 });
    json!({ "name": "House", "edges": [
        wall(x, 0.0, 40.0), wall(x + l, 0.0, 90.0), wall(x + l, w, 40.0), wall(x, w, 90.0)
    ] })
}

/// Houses of 10 x 8 and 6 x 4 m: ridges of 10 and 6 m.
#[test]
fn a_part_lists_its_own_lines_and_the_totals_of_the_whole_roof() {
    let dir = std::env::temp_dir().join(format!(
        "tectora-mcp-breakdown-part-{}-{}",
        now_ms(),
        std::process::id()
    ));
    let mut s = Server::new(Store::new(dir).unwrap());
    let job = json!({ "name": "Two", "parts": [house(0.0, 10.0, 8.0), house(20.0, 6.0, 4.0)] });
    let p = Project::from_json(&job.to_string()).unwrap();
    let id = s.store.save(None, &p).unwrap();
    for (part, ridge, eave) in [(0, 10.0, 10.0), (1, 6.0, 6.0)] {
        let r = (s.call_tool("calc_breakdown", &json!({ "id": id, "part": part }))).unwrap();
        for (code, total, lengths) in [("F", 16.0, vec![ridge]), ("T", 32.0, vec![eave, eave])] {
            let g = (r["lines"].as_array().unwrap().iter())
                .find(|g| g["code"] == code)
                .unwrap();
            assert_eq!(g["total"], total, "{code} of the whole roof");
            let items = g["items"].as_array().unwrap();
            assert!(items.iter().all(|i| i["part"] == part), "{items:?}");
            assert_eq!(items.len(), lengths.len(), "{code} of part {part}");
            for (i, want) in items.iter().zip(lengths) {
                let length = i["length"].as_f64().unwrap();
                assert!((length - want).abs() < 1e-9, "{code} of part {part}: {i}");
            }
        }
    }
}
