//! `tectora calc` gives the figures of the app and of MCP `calc` (`GEO-009`):
//! the line rows by covering and by group (`PROD-007`), areas to the
//! hundredth, and an English error in the geometry too (hunt 2026-12-31,
//! R3-TEST-24 and 25).

use std::process::Command;

use serde_json::{Value, json};

fn calc(name: &str, project: &Value, args: &[&str]) -> Value {
    let dir = std::env::temp_dir().join(format!("tectora-cli-rows-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join(format!("{name}.tectora"));
    std::fs::write(&path, project.to_string()).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_tectora"))
        .arg("calc")
        .args(args)
        .arg(&path)
        .output()
        .unwrap();
    serde_json::from_slice(&out.stdout).unwrap()
}

/// A house without overhang from `x`, `l` x `w` m: gables of 90 degrees and
/// slopes of `pitch`.
fn house(x: f64, l: f64, w: f64, pitch: f64, material: u8) -> Value {
    let wall = |x: f64, y: f64, pitch: f64| json!({ "start": { "x": x, "y": y }, "pitch_deg": pitch, "eave_height": 3, "overhang": 0, "material": material });
    json!({ "name": "House", "edges": [
        wall(x, 0.0, pitch), wall(x + l, 0.0, 90.0), wall(x + l, w, pitch), wall(x, w, 90.0)
    ] })
}

/// Tiles 10 x 8 m: 104.43 m², verges of `4 / cos 40` = 5.22 m. Sheet metal
/// 6 x 4 m: `24 / cos 40` = 31.33 m², verges of 2.61 m, two of each hand.
#[test]
fn a_roof_of_two_coverings_has_its_rows_and_rounded_areas() {
    let p = json!({ "name": "Two", "parts": [
        house(0.0, 10.0, 8.0, 40.0, 1), house(20.0, 6.0, 4.0, 40.0, 2)] });
    for args in [&["--summary"][..], &[]] {
        let r = calc("two", &p, args);
        let q = &r["quantities"];
        let c = &q["covering_lines"];
        assert_eq!(
            c["tiles"]["codes"],
            json!({ "F": 10.0, "OL": 10.44, "OR": 10.44, "T": 20.0 }),
            "{r}"
        );
        assert_eq!(c["other"].as_array().map(Vec::len), Some(1), "{r}");
        assert_eq!(c["other"][0]["material"], 2);
        assert_eq!(
            c["other"][0]["codes"],
            json!({ "F": 6.0, "OL": 5.22, "OR": 5.22, "T": 12.0 }),
            "{r}"
        );
        // The O row is the sum of the rows OL and OR, 15.66 m each.
        assert_eq!(q["line_groups"], json!({ "O": 31.32, "W": 0.0 }), "{r}");
        let areas: Vec<&Value> = (q["area_by_material"].as_array().unwrap().iter())
            .map(|m| &m["area"])
            .collect();
        assert_eq!(areas, [&json!(104.43), &json!(31.33)], "{r}");
    }
}

/// A building of four gables has no roof. Its geometry gives the same error
/// as the building, a code and a sentence, never the core's own words.
#[test]
fn a_geometrys_error_is_the_buildings() {
    let p = json!({ "name": "Failed", "parts": [
        house(0.0, 10.0, 8.0, 40.0, 1), house(20.0, 6.0, 4.0, 90.0, 1)] });
    let r = calc("failed", &p, &[]);
    let part = &r["parts"][1];
    assert!(part["error"].is_object(), "{part}");
    assert_eq!(part["geometry"]["error"], part["error"]);
    assert!(!r.to_string().contains("NoPlanes"), "{part}");
    assert!(r["parts"][0].get("error").is_none());
}
