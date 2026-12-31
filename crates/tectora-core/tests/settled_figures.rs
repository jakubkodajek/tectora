//! `GEO-009`: a figure on half of its last shown digit is rounded away from
//! zero on every surface, whichever way it was calculated: the tiles' line
//! rows like every other row, and areas as lengths are. `PROD-007`: a
//! tower's pitch break counts for the coverings it really lies between.
//!
//! The expected figures are closed forms in whole millimetres, never read
//! back from the core.

use std::collections::BTreeMap;

use serde_json::{Value, json};
use tectora_core::Project;
use tectora_core::calc::generate_project;
use tectora_core::commands;
use tectora_core::export::covering_lines_of;
use tectora_core::quantities::{dacad_line_totals, lines_by_material};
use tectora_core::snapshot;

fn project(v: Value) -> Project {
    Project::from_json(&v.to_string()).expect("a job")
}

/// `(x, y, pitch, material)` per wall, eaves at 3 m.
fn walls(name: &str, overhang: f64, w: &[(f64, f64, f64, u8)]) -> Value {
    let edges: Vec<Value> = (w.iter())
        .map(|&(x, y, pitch, material)| {
            json!({ "start": { "x": x, "y": y }, "pitch_deg": pitch, "eave_height": 3.0,
                    "overhang": overhang, "material": material })
        })
        .collect();
    json!({ "name": name, "edges": edges })
}

/// A gable house `mm` millimetres wide along its ridge and 8 m deep, tiles
/// in front and `back` behind.
fn gable(mm: u32, y: f64, back: u8) -> Value {
    let w = f64::from(mm) / 1000.0;
    walls(
        "house",
        0.0,
        &[
            (0.0, y, 40.0, 1),
            (w, y, 90.0, 1),
            (w, y + 8.0, 40.0, back),
            (0.0, y + 8.0, 90.0, 1),
        ],
    )
}

/// `mm` millimetres in metres to the centimetre, half away from zero.
fn cm(mm: u32) -> f64 {
    f64::from((mm + 5) / 10) / 100.0
}

/// The figure of `code` in every place the app shows a covering's line row:
/// the Results, the Calculation tab and (but for the tiles' price list) the
/// stored result.
fn rows(p: &Project, material: u8, code: &str) -> [Option<f64>; 3] {
    let calc = commands::calc(p).expect("calc");
    let c = &calc["covering_lines"];
    let results = if material == 1 {
        c["tiles"]["codes"][code].as_f64()
    } else {
        (c["other"].as_array().unwrap().iter())
            .find(|o| o["material"] == material)
            .and_then(|o| o["codes"][code].as_f64())
    };
    let b = commands::calc_breakdown(p).expect("breakdown");
    let group = (b["lines"].as_array().unwrap().iter()).find(|g| g["code"] == code);
    let breakdown = group.and_then(|g| {
        (g["coverings"].as_array()?.iter()).find(|s| s["material"] == material)?["total"].as_f64()
    });
    let key = format!("covering:{material}:line:{code}");
    let stored = snapshot::take(p).figures.unwrap().get(&key).copied();
    [results, breakdown, stored]
}

/// MATH-01: a ridge of 3.495 m between tiles and sheet metal is 3.50 m for
/// both, and ridges of 3.86 m and 5.395 m are 9.26 m (the rule's example).
/// The tiles' row was the sum of the price list's lengths, printed to five
/// decimals in single precision: 3.49 and 9.25 m.
#[test]
fn the_tiles_line_rows_are_rounded_as_every_other_row() {
    let one = project(json!({ "name": "one", "parts": [gable(3495, 0.0, 2)] }));
    let two = project(json!({ "name": "two",
        "parts": [gable(3860, 0.0, 2), gable(5395, 20.0, 2)] }));
    for (p, want) in [(one, 3.5), (two, 9.26)] {
        for material in [1, 2] {
            for code in ["F", "T"] {
                let got = rows(&p, material, code);
                assert_eq!(got, [Some(want); 3], "{}: {code} of {material}", p.name);
            }
        }
        // The plan sheet's foot is written from the same rows.
        let c = covering_lines_of(&p, &generate_project(&p)).unwrap();
        assert_eq!(c.tiles.codes["F"], want);
        assert_eq!(dacad_line_totals(&p)["F"], want);
    }
}

/// The tiles' rows of houses on a 5 mm grid are the closed form's figures,
/// the other covering has the same of what both share, and a covering has
/// alone only what `PROD-007` gives it: the ridge counts for both and is in
/// the total once, the eaves are one each.
#[test]
fn the_tiles_rows_of_houses_on_a_5_mm_grid_are_the_closed_forms() {
    // A fixed sequence, two houses a job.
    let mut seed = 20_261_231_u64;
    let mut next = |n: u64| {
        seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
        (seed >> 33) % n
    };
    for _ in 0..60 {
        let mm = [(); 2].map(|()| 2000 + 5 * next(2400) as u32);
        let job = |back: u8| {
            project(json!({ "name": "j",
                "parts": [gable(mm[0], 0.0, back), gable(mm[1], 20.0, back)] }))
        };
        let (mixed, tiles) = (job(2), job(1));
        let want = cm(mm[0] + mm[1]);
        let c = covering_lines_of(&mixed, &generate_project(&mixed)).unwrap();
        let metal = &c.other[0].lines.codes;
        for code in ["F", "T"] {
            assert_eq!(c.tiles.codes[code], want, "{mm:?} {code} of the tiles");
            assert_eq!(metal[code], want, "{mm:?} {code} of the sheet metal");
        }
        let all = dacad_line_totals(&mixed);
        assert_eq!(all, dacad_line_totals(&tiles), "{mm:?}");
        assert_eq!(all["F"], want, "{mm:?}: the ridge counts once");
        assert_eq!(all["T"], cm(2 * (mm[0] + mm[1])), "{mm:?}");
    }
}

/// A square tower 4 m wide of `(rise, top width, material)` tiers.
fn tower(tiers: &[(f64, f64, u8)]) -> Project {
    let tiers: Vec<Value> = (tiers.iter())
        .map(|(rise, w, m)| json!({ "rise": rise, "top_width": w, "material": m }))
        .collect();
    project(json!({ "name": "tower", "parts": [], "towers": [{
        "center": { "x": 0, "y": 0 }, "shape": "rectangle", "width": 4, "base_height": 5,
        "tiers": tiers }] }))
}

/// `PROD-007`: the pitch break between two tiers counts for both coverings,
/// whatever tier of no size a stored job has between them (TOW-02): that one
/// has no roof the break could lie along. 4 x 3 m = 12 m.
#[test]
fn a_towers_pitch_break_passes_over_a_tier_of_no_size() {
    for (what, tiers) in [
        ("no empty tier", vec![(1.0, 3.0, 1), (1.5, 0.0, 2)]),
        (
            "empty as above",
            vec![(1.0, 3.0, 1), (0.0, 3.0, 2), (1.5, 0.0, 2)],
        ),
        (
            "empty as below",
            vec![(1.0, 3.0, 1), (0.0, 3.0, 1), (1.5, 0.0, 2)],
        ),
        (
            "tiles above",
            vec![(1.0, 3.0, 2), (0.0, 3.0, 1), (1.5, 0.0, 1)],
        ),
        (
            "two empty tiers",
            vec![(1.0, 3.0, 1), (0.0, 3.0, 2), (0.0, 3.0, 2), (1.5, 0.0, 2)],
        ),
    ] {
        let p = tower(&tiers);
        for material in [1, 2] {
            assert_eq!(
                rows(&p, material, "c"),
                [Some(12.0); 3],
                "{what}: {material}"
            );
        }
        assert_eq!(dacad_line_totals(&p)["c"], 12.0, "{what}");
        let b = commands::calc_breakdown(&p).unwrap();
        let c = (b["lines"].as_array().unwrap().iter())
            .find(|g| g["code"] == "c")
            .unwrap();
        assert_eq!(
            c["items"][0]["coverings"],
            json!([{ "material": 1, "total": 12.0 }, { "material": 2, "total": 12.0 }]),
            "{what}"
        );
    }
}

/// A break between two tiers of one covering is that covering's once, on a
/// roof of several too: 12 m between the tile tiers, 8 m to the sheet metal.
#[test]
fn a_towers_break_within_one_covering_counts_once() {
    let p = tower(&[(1.0, 3.0, 1), (2.0, 2.0, 1), (1.0, 0.0, 2)]);
    assert_eq!(rows(&p, 1, "c"), [Some(20.0); 3]);
    assert_eq!(rows(&p, 2, "c"), [Some(8.0); 3]);
    let b = commands::calc_breakdown(&p).unwrap();
    let c = (b["lines"].as_array().unwrap().iter())
        .find(|g| g["code"] == "c")
        .unwrap();
    assert_eq!(
        c["items"][0]["coverings"],
        json!([{ "material": 1, "total": 12.0 }])
    );
}

/// An empty tier in a tower of tiles changes none of its figures, nor gives
/// an empty tier of a third covering a line.
#[test]
fn a_tier_of_no_size_gives_no_covering_a_line() {
    let plain = tower(&[(1.0, 3.0, 1), (1.5, 0.0, 1)]);
    let codes: BTreeMap<String, f64> = dacad_line_totals(&plain);
    for m in [1, 3] {
        let p = tower(&[(1.0, 3.0, 1), (0.0, 3.0, m), (1.5, 0.0, 1)]);
        assert_eq!(dacad_line_totals(&p), codes);
        let figures = snapshot::take(&p).figures;
        assert_eq!(figures, snapshot::take(&plain).figures, "{m}");
    }
    assert_eq!(lines_by_material(&plain), [(1, codes)]);
}
