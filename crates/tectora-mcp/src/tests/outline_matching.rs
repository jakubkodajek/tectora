//! `INP-007` over MCP, decisions D1, D3 and D4 of 2027-01-02: which old wall each
//! wall of an outline given anew is, in the answer of `set_outline`, in the
//! saved job and in the figures, which are those of the house built so.

use serde_json::{Value, json};

use super::session::server;
use crate::Server;

type Xy = [f64; 2];

const RECT: &[Xy] = &[[0.0, 0.0], [12.0, 0.0], [12.0, 8.0], [0.0, 8.0]];
const SQUARE: &[Xy] = &[[0.0, 0.0], [11.0, 0.0], [11.0, 11.0], [0.0, 11.0]];
const L: &[Xy] = &[
    [0.0, 0.0],
    [18.0, 0.0],
    [18.0, 8.0],
    [7.0, 8.0],
    [7.0, 15.0],
    [0.0, 15.0],
];
const U: &[Xy] = &[
    [0.0, 0.0],
    [16.0, 0.0],
    [16.0, 12.0],
    [11.0, 12.0],
    [11.0, 5.0],
    [4.0, 5.0],
    [4.0, 10.0],
    [0.0, 10.0],
];

fn create(s: &mut Server, points: &[Xy], gables: &[usize]) -> String {
    let edges: Vec<Value> = (0..points.len())
        .map(|i| match gables.contains(&i) {
            true => json!({ "gable": true }),
            false => json!({}),
        })
        .collect();
    let args = json!({ "name": "House", "summary": "x", "parts": [{ "points": points, "edges": edges,
        "defaults": { "pitch_deg": 40, "eave_height": 3, "overhang": 0.5 } }] });
    let r = s.call_tool("create_project", &args).unwrap();
    r["id"].as_str().unwrap().to_string()
}

/// Area, ridge height and the lines by code, as `calc` answers.
fn figures(s: &mut Server, id: &str) -> Value {
    let r = s.call_tool("calc", &json!({ "id": id })).unwrap();
    let t = &r["total"];
    json!([
        t["roof_area_m2"],
        t["ridge_height_m"],
        t["lines_by_dacad_code_m"]
    ])
}

fn set_outline(s: &mut Server, id: &str, points: &[Xy]) -> Value {
    let args = json!({ "id": id, "points": points, "summary": "x" });
    s.call_tool("set_outline", &args).unwrap()
}

/// A house `old` given the outline `points`: the answer names the walls `new`
/// and tells no pitch that did not change, the job has its gables at `want`,
/// and the figures are those of the house built so, with (F, OL + OR, T).
#[track_caller]
fn becomes(
    (old, gables): (&[Xy], &[usize]),
    points: &[Xy],
    want: &[usize],
    new: &[usize],
    (f, o, t): (f64, f64, f64),
) {
    let mut s = server();
    let id = create(&mut s, old, gables);
    let r = set_outline(&mut s, &id, points);
    match new {
        [] => assert!(r.get("new_walls").is_none(), "{r}"),
        _ => assert_eq!(r["new_walls"], json!(new), "{r}"),
    }
    let job = s.store.load(&id).unwrap();
    let edges = &job.parts[0].edges;
    let got: Vec<usize> = (0..edges.len()).filter(|&i| edges[i].is_gable()).collect();
    assert_eq!(got, want, "gables");
    // The changes are those from the walls of the old job to these.
    let pitch = |i: usize, of: &[usize]| if of.contains(&i) { 90.0 } else { 40.0 };
    for c in r["changes"].as_array().unwrap() {
        if c["field"] == "pitch_deg" && old.len() == points.len() {
            let i = c["edge"].as_u64().unwrap() as usize;
            assert_eq!(c["before"], json!(pitch(i, gables)), "{c}");
            assert_eq!(c["after"], json!(pitch(i, want)), "{c}");
        }
    }
    let built = create(&mut s, points, want);
    let (got, want) = (figures(&mut s, &id), figures(&mut s, &built));
    assert_eq!(got, want);
    let m = |code: &str| got[2][code].as_f64().unwrap_or(0.0);
    let lines = [m("F") - f, m("OL") + m("OR") - o, m("T") - t];
    assert!(lines.iter().all(|d| d.abs() < 0.02), "{got}");
}

/// D1, OUTA-01: a wing down and a recess or a bay in the wall it stood on.
#[test]
fn set_outline_gives_the_gable_of_a_wing_that_is_gone_to_no_wall() {
    for (y, f) in [(6.5, 13.0), (9.5, 16.0)] {
        let points = [
            [0.0, 0.0],
            [18.0, 0.0],
            [18.0, 8.0],
            [12.0, 8.0],
            [12.0, y],
            [9.0, y],
            [9.0, 8.0],
            [0.0, 8.0],
        ];
        becomes((L, &[1, 4]), &points, &[1], &[3, 4, 5, 6], (f, 11.74, 50.0));
    }
}

/// D1, OUTA-02: the east gable 4 m out and a porch of 3 x 3 m at its corner.
#[test]
fn set_outline_keeps_a_gable_pushed_out_off_the_cheek_of_a_porch() {
    let points = [
        [0.0, 0.0],
        [13.0, 0.0],
        [13.0, 3.0],
        [16.0, 3.0],
        [16.0, 8.0],
        [0.0, 8.0],
    ];
    becomes(
        (RECT, &[1, 3]),
        &points,
        &[3, 5],
        &[1, 2],
        (15.5, 19.58, 37.0),
    );
}

/// D3, OUTA-04: the east gable bent, its corners stored 3 mm off.
#[test]
fn set_outline_finds_a_corner_written_to_the_centimetre() {
    let old = [[0.0, 0.0], [15.003, 0.0], [15.003, 10.0], [0.0, 10.0]];
    let points = [
        [0.0, 0.0],
        [15.0, 0.0],
        [15.8, 6.0],
        [15.0, 10.0],
        [0.0, 10.0],
    ];
    becomes(
        (&old, &[1, 3]),
        &points,
        &[1, 4],
        &[2],
        (11.4, 14.36, 36.42),
    );
}

/// D4, OUTA-05: a U mirrored onto itself, from two corners.
#[test]
fn set_outline_reads_a_mirrored_u_that_stands_in_place_from_every_corner() {
    let points = [
        [0.0, 0.0],
        [16.0, 0.0],
        [16.0, 10.0],
        [12.0, 10.0],
        [12.0, 5.0],
        [5.0, 5.0],
        [5.0, 12.0],
        [0.0, 12.0],
    ];
    becomes((U, &[2]), &points, &[2], &[], (25.5, 6.52, 65.0));
    let mut next = points;
    next.rotate_left(1);
    becomes((U, &[2]), &next, &[1], &[], (25.5, 6.52, 65.0));
}

/// CODE-001: two recesses where the wall of a wing was: both walls beside them
/// are named and neither is the gable.
#[test]
fn set_outline_gives_one_gable_to_no_two_walls() {
    let old = [
        [0.0, 0.0],
        [12.0, 0.0],
        [12.0, 11.0],
        [6.0, 11.0],
        [6.0, 8.0],
        [0.0, 8.0],
    ];
    let points = [
        [0.0, 0.0],
        [12.0, 0.0],
        [12.0, 11.0],
        [7.5, 11.0],
        [7.5, 8.0],
        [6.0, 8.0],
        [6.0, 11.0],
        [2.5, 11.0],
        [2.5, 8.0],
        [0.0, 8.0],
    ];
    let mut s = server();
    let id = create(&mut s, &old, &[3]);
    let r = set_outline(&mut s, &id, &points);
    let new = r["new_walls"].as_array().unwrap();
    assert!(new.contains(&json!(3)) && new.contains(&json!(7)), "{r}");
    let job = s.store.load(&id).unwrap();
    assert!(job.parts[0].edges.iter().all(|e| !e.is_gable()));
}

/// CODE-002: a nearly square house moved by 37 m and made 20 cm wider.
#[test]
fn set_outline_turns_no_nearly_square_house() {
    let old = [[0.0, 0.0], [6.9, 0.0], [6.9, 7.0], [0.0, 7.0]];
    let points = [[37.0, 0.0], [44.1, 0.0], [44.1, 7.0], [37.0, 7.0]];
    let mut s = server();
    let id = create(&mut s, &old, &[1, 3]);
    let r = set_outline(&mut s, &id, &points);
    assert!(r.get("new_walls").is_none(), "{r}");
    let built = create(&mut s, &points, &[1, 3]);
    assert_eq!(figures(&mut s, &id), figures(&mut s, &built));
    let job = s.store.load(&id).unwrap();
    let gable: Vec<bool> = job.parts[0].edges.iter().map(|e| e.is_gable()).collect();
    assert_eq!(gable, [false, true, false, true]);
}

/// CODE-003, NEW-4: what reads the tool, its guide and the skill is told that a
/// building mirrored where it stands does not keep its roofs.
#[test]
fn set_outline_says_that_a_building_that_stands_is_not_mirrored() {
    let tool = super::super::tools::walls::set_outline_tool();
    for (what, text) in [
        ("tool", tool["description"].as_str().unwrap()),
        ("guide", include_str!("../guide.md")),
        (
            "skill",
            include_str!("../../../../integrations/skills/tectora-roof/SKILL.md"),
        ),
    ] {
        let words = text.split_whitespace().collect::<Vec<_>>().join(" ");
        let says = "a mirrored outline keeps its roofs only when the building is placed elsewhere; in place use `transform_part`";
        assert!(words.contains(says), "{what}");
    }
}

/// NEW-4: an L mirrored where it stands: the end of its wing is named.
#[test]
fn set_outline_names_the_wing_of_an_l_mirrored_in_its_place() {
    let old = [
        [0.0, 0.0],
        [14.0, 0.0],
        [14.0, 6.0],
        [6.0, 6.0],
        [6.0, 11.0],
        [0.0, 11.0],
    ];
    let points = [
        [0.0, 0.0],
        [14.0, 0.0],
        [14.0, 11.0],
        [8.0, 11.0],
        [8.0, 6.0],
        [0.0, 6.0],
    ];
    let mut s = server();
    let id = create(&mut s, &old, &[1, 4]);
    let r = set_outline(&mut s, &id, &points);
    let new = r["new_walls"].as_array().unwrap();
    assert!(new.contains(&json!(2)), "{r}");
    let job = s.store.load(&id).unwrap();
    assert!(!job.parts[0].edges[2].is_gable());
}

/// D4, OUTB-04: the same corners from another one, or the other way round,
/// are no change: the file stays as it is, byte for byte, and no entry of the
/// log is written.
#[test]
fn set_outline_with_the_same_corners_in_another_order_saves_nothing() {
    let mut s = server();
    for (shape, gables) in [(RECT, &[1, 3][..]), (SQUARE, &[1]), (L, &[1, 4]), (U, &[2])] {
        let id = create(&mut s, shape, gables);
        let file = s.store.path(&id).unwrap();
        let bytes = std::fs::read(&file).unwrap();
        let log = s.call_tool("get_history", &json!({ "id": id })).unwrap();
        for first in 0..shape.len() {
            for back in [false, true] {
                let mut points = shape.to_vec();
                points.rotate_left(first);
                if back {
                    points.reverse();
                }
                let r = set_outline(&mut s, &id, &points);
                let what = format!("{points:?}: {r}");
                assert_eq!(r["saved"], false, "{what}");
                assert_eq!(r["changes"], json!([]), "{what}");
                assert!(
                    r["note"].as_str().unwrap().contains("Nothing changed"),
                    "{what}"
                );
                assert!(r.get("new_walls").is_none(), "{what}");
                assert_eq!(std::fs::read(&file).unwrap(), bytes, "{what}");
            }
        }
        let now = s.call_tool("get_history", &json!({ "id": id })).unwrap();
        assert_eq!(now, log);
    }
}

/// OUTB-06: what reads the tool, its guide and the skill is told that the
/// objects of a building stay where they were.
#[test]
fn set_outline_says_that_objects_stay_where_they_are() {
    let tool = super::super::tools::walls::set_outline_tool();
    let guide = include_str!("../guide.md");
    let skill = include_str!("../../../../integrations/skills/tectora-roof/SKILL.md");
    for (what, text) in [
        ("tool", tool["description"].as_str().unwrap()),
        ("guide", guide),
        ("skill", skill),
    ] {
        let words = text.split_whitespace().collect::<Vec<_>>().join(" ");
        let says = "chimneys, roof windows, openings and dormers stay where they were";
        assert!(words.contains(says), "{what}");
    }
}
