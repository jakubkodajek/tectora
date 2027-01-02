//! `PROD-013`: past a gable where the roof goes on, the verge is not
//! counted. The figures are closed forms of a gable rectangle, a roofer's
//! sheet, or derived by hand in the test that uses them.
//!
//! The flag, the list and the report's key are read and written as JSON, as
//! a job file and a client do.

use std::collections::BTreeMap;

use serde_json::Value;
use tectora_core::examples::EXAMPLES;
use tectora_core::export::{
    ListOptions, Shape, SheetInfo, covering_lines_of, dacad_list_of, plan_sheet,
};
use tectora_core::geom::Point2;
use tectora_core::roof::{RoofGeometry, RoofLine};
use tectora_core::{Project, RoofPart};

mod support;

use support::cut_out::{CUT_WALL, WEST, cut_out_roof};
use support::plain_roofs::plain_roofs;
use support::{G, cos, edge, generate_project, posed, project, rect, tan};

/// Raw lengths, metres.
const TOL: f64 = 1e-6;

type Codes = BTreeMap<String, f64>;

// ---------------------------------------------------------------- the job

/// `p` with `roof_continues` on the walls `(building, wall)`, written into
/// the job file and read back.
fn flagged(p: &Project, walls: &[(usize, usize)]) -> Project {
    let mut v = serde_json::to_value(p).unwrap();
    for &(part, wall) in walls {
        let e = &mut v["parts"][part]["edges"][wall];
        assert!(e.is_object(), "no wall {wall} of building {part}");
        e["roof_continues"] = true.into();
    }
    Project::from_json(&v.to_string()).expect("a job with the flag opens")
}

/// 10 x 8 m, eaves on the 10 m sides at 40 degrees from 3 m, gables on the
/// 8 m sides; walls south, east, north, west.
fn house(ov: f64) -> Project {
    rect(
        10.0,
        8.0,
        [(40.0, 3.0, ov), (G, 3.0, ov), (40.0, 3.0, ov), (G, 3.0, ov)],
    )
}

/// [`house`] with the east gable drawn as two walls that meet at `y`: wall 1
/// is the south one, wall 2 the north one.
fn house_cut_at(y: f64, ov: f64) -> Project {
    let e = |x: f64, y: f64, pitch: f64| edge(x, y, pitch, 3.0, ov);
    project(vec![
        e(0.0, 0.0, 40.0),
        e(10.0, 0.0, G),
        e(10.0, y, G),
        e(10.0, 8.0, 40.0),
        e(0.0, 8.0, G),
    ])
}

/// A gable house over `x0..x1` by `y0..y1` with its gables east and west.
fn block(x0: f64, x1: f64, y0: f64, y1: f64, eave: f64, ov: f64) -> RoofPart {
    RoofPart::new(
        format!("at {x0}"),
        vec![
            edge(x0, y0, 40.0, eave, ov),
            edge(x1, y0, G, eave, ov),
            edge(x1, y1, 40.0, eave, ov),
            edge(x0, y1, G, eave, ov),
        ],
    )
}

fn job(parts: Vec<RoofPart>) -> Project {
    let mut p = Project::new("joined");
    p.parts = parts;
    p
}

// ------------------------------------------------------------ the results

fn dist(a: [f64; 3], b: [f64; 3]) -> f64 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
}

/// Length of a verge over the plan length `l` up a plane of 40 degrees, with
/// the plan length `rise` square to the eave.
fn verge(l: f64, rise: f64) -> f64 {
    l.hypot(rise * tan(40.0))
}

/// The counted lines by code, not rounded.
fn counted(geos: &[RoofGeometry]) -> Codes {
    let mut out = Codes::new();
    for l in geos.iter().flat_map(|g| &g.lines) {
        *out.entry(l.dacad_code().into()).or_default() += dist(l.a, l.b);
    }
    out
}

/// The lines of `geometry.uncounted_lines`, by code, not rounded, and how
/// many there are.
fn uncounted(geos: &[RoofGeometry]) -> (Codes, usize) {
    let (mut out, mut n) = (Codes::new(), 0);
    for g in geos {
        let v = serde_json::to_value(g).unwrap();
        for l in v["uncounted_lines"].as_array().into_iter().flatten() {
            let code = match (l["kind"].as_str(), l["side"].as_str()) {
                (Some("verge"), Some("left")) => "OL",
                (Some("verge"), Some("right")) => "OR",
                (Some("verge"), Some("oblique")) => "OS",
                // The top edge of a shed plane has no side, nor has a step
                // along the lower end of one.
                (Some("pult"), None) => "P",
                (Some("eave"), None) => "T",
                other => panic!("no edge of a roof ({other:?}): {l}"),
            };
            let end = |k: &str| serde_json::from_value::<[f64; 3]>(l[k].clone()).unwrap();
            *out.entry(code.into()).or_default() += dist(end("a"), end("b"));
            n += 1;
        }
    }
    (out, n)
}

fn area(geos: &[RoofGeometry]) -> f64 {
    geos.iter()
        .flat_map(|g| &g.faces)
        .map(|f| f.area)
        .sum::<f64>()
}

/// `got` are the codes of `want` with their lengths, and no other.
#[track_caller]
fn same_codes(what: &str, got: &Codes, want: &[(&str, f64)], tol: f64) {
    let want: Codes = want.iter().map(|(c, v)| (c.to_string(), *v)).collect();
    for code in got.keys().chain(want.keys()) {
        let of = |m: &Codes| m.get(code).copied().unwrap_or(0.0);
        assert!(
            (of(got) - of(&want)).abs() <= tol,
            "{what}: {code} is {}, want {}\n got {got:?}\nwant {want:?}",
            of(got),
            of(&want)
        );
    }
}

/// Faces, area and every line are those of `plain`, and nothing is left out.
#[track_caller]
fn as_without_the_flag(what: &str, with: &Project, plain: &Project) {
    let (a, b) = (generate_project(with), generate_project(plain));
    assert_eq!(a.len(), b.len(), "{what}");
    for (x, y) in a.iter().zip(&b) {
        assert_eq!(x.faces, y.faces, "{what}: faces");
        assert_eq!(x.lines, y.lines, "{what}: lines");
        assert_eq!(x.error, y.error, "{what}: error");
    }
    assert_eq!(uncounted(&a), (Codes::new(), 0), "{what}: uncounted");
}

// ------------------------------------------------------------- criterion 1

/// A verge rises over half the 8 m gable: `4 / cos 40` without overhang and
/// `4.5 / cos 40` with 0.5 m; the roof is `10 x 8` and `11 x 9` in plan.
#[test]
fn a_continuing_gable_loses_its_two_verges_and_nothing_else() {
    let c = cos(40.0);
    for (ov, half, eave, ridge, plan) in
        [(0.0, 4.0, 20.0, 10.0, 80.0), (0.5, 4.5, 22.0, 11.0, 99.0)]
    {
        let v = half / c;
        let plain = house(ov);
        let with = flagged(&plain, &[(0, 1)]);
        let (a, b) = (generate_project(&plain), generate_project(&with));
        let what = format!("overhang {ov}");
        // The oracle itself: the plain roof has both pairs.
        let whole = [("T", eave), ("F", ridge), ("OL", 2.0 * v), ("OR", 2.0 * v)];
        same_codes(&format!("{what}, plain"), &counted(&a), &whole, TOL);

        let left = [("OL", v), ("OR", v)];
        same_codes(&format!("{what}, uncounted"), &uncounted(&b).0, &left, TOL);
        let rest = [("T", eave), ("F", ridge), ("OL", v), ("OR", v)];
        same_codes(&format!("{what}, counted"), &counted(&b), &rest, TOL);
        assert_eq!(a[0].faces, b[0].faces, "{what}: the faces stay");
        assert!((area(&b) - plan / c).abs() < TOL, "{what}: {}", area(&b));

        let report = tectora_core::commands::calc(&with).unwrap();
        let cm = |x: f64| (x * 100.0).round() / 100.0;
        let u = &report["uncounted"];
        assert_eq!(u["codes"]["OL"], cm(v), "{what}: {u}");
        assert_eq!(u["codes"]["OR"], cm(v), "{what}: {u}");
        // The sum of what is shown or the rounded sum: a centimetre apart.
        let total = u["total"].as_f64().expect("a total");
        assert!((total - 2.0 * v).abs() < 0.011, "{what}: {u}");
    }
}

// ------------------------------------------------------------- criterion 2

/// Seen from outside the south eave the east gable is on the right, from
/// outside the north eave on the left (`own_cases.rs::
/// verge_sides_do_not_depend_on_the_way_round`, turned about): of the cut
/// gable's south half the south plane's verge, OR, is not counted. The cut
/// at y = 3 leaves `1 / cos 40` of it, the overhang adds its part below the
/// corner, to y = -0.5.
#[test]
fn a_verge_is_cut_at_the_end_of_the_continuing_wall() {
    let c = cos(40.0);
    for (y, ov, left_out) in [
        (4.0, 0.0, 4.0),
        (4.0, 0.5, 4.5),
        (3.0, 0.0, 3.0),
        (3.0, 0.5, 3.5),
    ] {
        let what = format!("cut at {y}, overhang {ov}");
        let geos = generate_project(&flagged(&house_cut_at(y, ov), &[(0, 1)]));
        let (u, n) = uncounted(&geos);
        same_codes(&what, &u, &[("OR", left_out / c)], TOL);
        assert_eq!(n, 1, "{what}: one stretch");
        let pair = 2.0 * (4.0 + ov) / c;
        let want = [
            ("T", 2.0 * (10.0 + 2.0 * ov)),
            ("F", 10.0 + 2.0 * ov),
            ("OL", pair),
            ("OR", pair - left_out / c),
        ];
        same_codes(&what, &counted(&geos), &want, TOL);
    }
}

/// The east gable leans 10 degrees off square: it meets the south eave at
/// 100 degrees and runs from (10, 0) to (10 + 8 / tan 80, 8). A stretch of
/// it over `h` metres square to the eave is `h / sin 80` long in plan and
/// rises `h tan 40`. Cut at y = 3:
/// - the roof edge lies `ov` outside the wall and starts at the corner of
///   the eave outline, at y = -ov;
/// - the two walls in line share the corner at y = 3, and on the roof edge
///   the point square to the wall over it: `ov cos 80` lower.
#[test]
fn a_verge_at_a_corner_that_is_not_square_is_cut_square_to_its_wall() {
    let (s, t) = (80f64.to_radians().sin(), tan(80.0));
    for ov in [0.0, 0.5] {
        let e = |x: f64, y: f64, pitch: f64| edge(x, y, pitch, 3.0, ov);
        let plain = project(vec![
            e(0.0, 0.0, 40.0),
            e(10.0, 0.0, G),
            e(10.0 + 3.0 / t, 3.0, G),
            e(10.0 + 8.0 / t, 8.0, 40.0),
            e(0.0, 8.0, G),
        ]);
        let what = format!("overhang {ov}");
        let both = 2.0 * verge((4.0 + ov) / s, 4.0 + ov);
        let whole = counted(&generate_project(&plain));
        assert!((whole["OS"] - both).abs() < TOL, "{what}, plain: {whole:?}");

        let geos = generate_project(&flagged(&plain, &[(0, 1)]));
        let h = 3.0 + ov - ov * cos(80.0);
        let left_out = verge(h / s, h);
        let u = uncounted(&geos).0;
        same_codes(&what, &u, &[("OS", left_out)], 1e-5);
        let got = counted(&geos)["OS"];
        assert!((got - (both - left_out)).abs() < 1e-5, "{what}: {got}");
    }
}

/// 3 mm of plan, 3.9 mm of verge, are less than what is drawn (5 mm): the
/// verge goes whole to the side where most of it lies, and no sliver stays.
#[test]
fn no_sliver_is_cut_off_a_verge() {
    let v = 4.0 / cos(40.0);
    // The continuing wall ends 3 mm short of the ridge.
    let geos = generate_project(&flagged(&house_cut_at(3.997, 0.0), &[(0, 1)]));
    same_codes("short of the ridge", &uncounted(&geos).0, &[("OR", v)], TOL);
    assert!((counted(&geos)["OR"] - v).abs() < TOL, "{geos:?}");
    // It ends 3 mm past the ridge: nothing of the north plane's verge.
    let geos = generate_project(&flagged(&house_cut_at(4.003, 0.0), &[(0, 1)]));
    same_codes("past the ridge", &uncounted(&geos).0, &[("OR", v)], TOL);
    assert!((counted(&geos)["OL"] - 2.0 * v).abs() < TOL, "{geos:?}");
}

// ------------------------------------------------------------- criterion 4

/// The walls of `p` in the other direction round, each with its definition
/// and its flag.
fn turned_round(p: &Project) -> Project {
    let mut q = p.clone();
    for part in &mut q.parts {
        let starts: Vec<Point2> = part.edges.iter().map(|e| e.start).collect();
        let n = starts.len();
        part.edges.reverse();
        for (i, e) in part.edges.iter_mut().enumerate() {
            e.start = starts[(n - i) % n];
        }
    }
    q
}

fn moved(p: &Project, f: impl Fn(Point2) -> Point2) -> Project {
    let mut q = p.clone();
    for e in q.parts.iter_mut().flat_map(|p| &mut p.edges) {
        e.start = f(e.start);
    }
    q
}

/// The gable cut at y = 3 (its stretch tells a left from a right verge, as
/// the whole gable does not) in 72 turns with corners on the millimetre,
/// drawn both ways round and mirrored, which makes the right verge a left.
#[test]
fn the_uncounted_verge_does_not_depend_on_the_pose() {
    let mut bad = Vec::new();
    for ov in [0.0, 0.5] {
        let v = |plan: f64| plan / cos(40.0);
        let (left_out, pair) = (v(3.0 + ov), v(2.0 * (4.0 + ov)));
        let drawn = flagged(&house_cut_at(3.0, ov), &[(0, 1)]);
        let mirrored = moved(&drawn, |c| Point2::new(-c.x, c.y));
        let poses = [
            ("as drawn", drawn.clone(), "OR", "OL"),
            ("clockwise", turned_round(&drawn), "OR", "OL"),
            ("mirrored, clockwise", mirrored.clone(), "OL", "OR"),
            ("mirrored", turned_round(&mirrored), "OL", "OR"),
        ];
        for (name, p, cut, whole) in &poses {
            for k in 0..72 {
                let (s, c) = (f64::from(k) * 5.0).to_radians().sin_cos();
                let mm = |x: f64| (x * 1000.0).round() / 1000.0;
                let turn = |q: Point2| Point2::new(mm(q.x * c - q.y * s), mm(q.x * s + q.y * c));
                let geos = generate_project(&moved(p, turn));
                let (sum, u) = (counted(&geos), uncounted(&geos).0);
                let of = |m: &Codes, k: &str| m.get(k).copied().unwrap_or(0.0);
                for (what, got, want) in [
                    ("uncounted", of(&u, cut), left_out),
                    ("uncounted of the other side", of(&u, whole), 0.0),
                    ("counted", of(&sum, cut), pair - left_out),
                    ("counted of the other side", of(&sum, whole), pair),
                    ("eaves", of(&sum, "T"), 2.0 * (10.0 + 2.0 * ov)),
                ] {
                    if (got - want).abs() > 0.01 {
                        let at = 5 * k;
                        bad.push(format!(
                            "{name}, overhang {ov}, {at} degrees: {what} {got}, want {want}"
                        ));
                    }
                }
            }
        }
    }
    let first = bad.iter().take(8).cloned().collect::<Vec<_>>().join("\n");
    assert!(bad.is_empty(), "{} differ:\n{first}", bad.len());
}

// ------------------------------------------------------------- criterion 5

/// The roofer counts the right verges of 7.57 and 5.60 m, 13.17 m in all,
/// and not the 5.10 m of the edge his plan was cut along (the owner's bug
/// report of 2026-12-30). Everything else stays.
#[test]
fn the_part_cut_out_of_a_bigger_roof_has_the_roofers_verges() {
    let plain = cut_out_roof();
    let with = flagged(&plain, &[(WEST, CUT_WALL)]);
    let (a, b) = (generate_project(&plain), generate_project(&with));
    assert!(a.iter().all(|g| g.error.is_none()));
    same_codes("uncounted", &uncounted(&b).0, &[("OR", 5.10)], 0.01);

    let tiles = |p: &Project, g: &[RoofGeometry]| covering_lines_of(p, g).expect("two coverings");
    let (before, after) = (tiles(&plain, &a), tiles(&with, &b));
    let or = after.tiles.codes["OR"];
    // Shown in centimetres, so up to one of them off.
    assert!((or - 13.17).abs() < 0.0101, "tiles OR {or}");
    for (code, len) in &before.tiles.codes {
        if code != "OR" {
            assert_eq!(after.tiles.codes.get(code), Some(len), "tiles {code}");
        }
    }
    assert_eq!(before.other, after.other, "the sheet metal's lines");
    let by_covering = |g: &[RoofGeometry], m: u8| -> f64 {
        let faces = g.iter().flat_map(|g| &g.faces);
        faces.filter(|f| f.material == m).map(|f| f.area).sum()
    };
    for (m, want) in [(1, 221.49), (2, 23.59)] {
        let got = by_covering(&b, m);
        assert_eq!(got, by_covering(&a, m), "covering {m}");
        assert!((got - want).abs() < 0.01, "covering {m}: {got}");
    }
}

// ------------------------------------------------------------- criterion 6

fn sheet_of(p: &Project) -> Vec<Shape> {
    let info = SheetInfo {
        stamp: "x".into(),
        decimals: 2,
    };
    plan_sheet(p, &info)
}

fn dashed(shapes: &[Shape]) -> usize {
    let is = |s: &&Shape| matches!(s, Shape::Line { dashed: true, .. });
    shapes.iter().filter(is).count()
}

fn texts(shapes: &[Shape]) -> Vec<&str> {
    shapes
        .iter()
        .filter_map(|s| match s {
            Shape::Text { text, .. } => Some(text.as_str()),
            _ => None,
        })
        .collect()
}

/// Every place that gives a verge's length for the house without overhang:
/// 5.22 m (`4 / cos 40`) left and right, 10.44 together, not 10.44 and
/// 20.89.
#[test]
fn no_total_and_no_export_holds_an_uncounted_verge() {
    let v = 4.0 / cos(40.0);
    let plain = house(0.0);
    let with = flagged(&plain, &[(0, 1)]);
    let near = |what: &str, got: &Value, want: f64| {
        let got = got.as_f64().unwrap_or_else(|| panic!("{what}: {got}"));
        assert!((got - want).abs() < 0.011, "{what}: {got}, want {want}");
    };

    let r = tectora_core::commands::calc(&with).unwrap();
    near("codes OL", &r["codes"]["OL"], v);
    near("codes OR", &r["codes"]["OR"], v);
    near("code_groups O", &r["code_groups"]["O"], 2.0 * v);
    near("totals", &r["totals"]["verge_length"], 2.0 * v);
    let part = &r["parts"][0];
    near("part", &part["quantities"]["verge_length"], 2.0 * v);
    near("uncounted", &r["uncounted"]["total"], 2.0 * v);
    let list = part["geometry"]["uncounted_lines"].as_array();
    assert_eq!(list.map(Vec::len), Some(2), "the lines to draw");
    // A line of `line_details` is one of `lines`: two eaves, the ridge and
    // the west gable's verges, at x = 0.
    let details = r["line_details"].as_array().unwrap();
    assert_eq!(details.len(), 5, "{details:?}");
    for d in details.iter().filter(|d| d["kind"] == "verge") {
        near("a verge in line_details lies at x", &d["a"][0], 0.0);
    }

    let b = tectora_core::commands::calc_breakdown(&with).unwrap();
    for g in b["lines"].as_array().unwrap() {
        if g["code"].as_str().unwrap().starts_with('O') {
            near("breakdown", &g["sum"], v);
            assert_eq!(g["items"].as_array().map(Vec::len), Some(1), "{g}");
        }
    }
    near("breakdown uncounted", &b["uncounted"]["total"], 2.0 * v);
    let walls = &b["parts"][0]["walls"];
    assert_eq!(walls[1]["roof_continues"], true, "{walls}");
    assert_ne!(walls[3]["roof_continues"], true, "{walls}");

    let stored = tectora_core::commands::take_snapshot(&with).unwrap();
    for code in ["OL", "OR"] {
        near("stored", &stored.lines_by_code[code].into(), v);
    }

    // The list: the plain house's, but for its two verge rows.
    let opts = ListOptions::new("x", "30.12.2026 10:00");
    let list = |p: &Project| dacad_list_of(p, &generate_project(p), &opts);
    let (old, new) = (list(&plain), list(&with));
    let (old, new): (Vec<&str>, Vec<&str>) = (old.lines().collect(), new.lines().collect());
    assert_eq!(old.len(), new.len(), "{new:#?}");
    let differ: Vec<_> = old.iter().zip(&new).filter(|(a, b)| a != b).collect();
    assert_eq!(differ.len(), 2, "{differ:#?}");
    for (was, is) in differ {
        assert!(is.contains("Krajné"), "{is}");
        assert!(was.contains("10,443"), "{was}");
        assert!(is.contains("5,222"), "{is}");
    }

    // The plan sheet: both stretches dashed, without a length; the foot has
    // the counted totals.
    let (old, new) = (sheet_of(&plain), sheet_of(&with));
    // The four walls under the roof's edge are dashed on every sheet.
    assert_eq!((dashed(&old), dashed(&new)), (4, 6));
    let (old, new) = (texts(&old), texts(&new));
    let count = |t: &[&str], s: &str| t.iter().filter(|x| **x == s).count();
    assert_eq!(count(&old, "5,22m"), 4, "{old:?}");
    assert_eq!(count(&new, "5,22m"), 2, "{new:?}");
    assert_eq!(count(&new, "5,22 m"), 2, "the foot: {new:?}");

    // The library card still outlines the whole roof.
    let card = |p: &Project| tectora_core::store::roof_lines(p).len();
    assert_eq!(card(&with), card(&plain));
}

/// `PROD-007`: with a metal lean-to beside the house (4 x 3 m, 10 degrees,
/// apart) the tiles' rows hold their own 5.22 m, the metal's all of its
/// `3 / cos 10`, and the offer's stored figures say the same.
#[test]
fn the_tiles_line_rows_hold_no_uncounted_verge() {
    let mut plain = house(0.0);
    let mut shed = RoofPart::new(
        "lean-to",
        vec![
            edge(20.0, 0.0, 10.0, 2.5, 0.0),
            edge(24.0, 0.0, G, 2.5, 0.0),
            edge(24.0, 3.0, G, 2.5, 0.0),
            edge(20.0, 3.0, G, 2.5, 0.0),
        ],
    );
    shed.edges.iter_mut().for_each(|e| e.material = 2);
    plain.parts.push(shed);
    let with = flagged(&plain, &[(0, 1)]);
    let lines = covering_lines_of(&with, &generate_project(&with)).expect("two coverings");
    let stored = tectora_core::commands::take_snapshot(&with).unwrap();
    let figures = stored.figures.expect("rows by covering");
    for (rows, material, want) in [
        (&lines.tiles, 1, 4.0 / cos(40.0)),
        (&lines.other[0].lines, 2, 3.0 / cos(10.0)),
    ] {
        for code in ["OL", "OR"] {
            let got = rows.codes[code];
            assert!((got - want).abs() < 0.0051, "{material} {code}: {got}");
            let got = figures[&format!("covering:{material}:line:{code}")];
            assert!((got - want).abs() < 0.0051, "stored {material} {code}");
        }
    }
}

/// An edge past which the roof goes on beside a building of another covering,
/// closer than the lines of two coverings are told apart (2 cm in plan, 4 cm in
/// height): it is in no covering's rows either, whichever covering it has.
/// Houses of 10 x 8 m at 45 degrees, verges `4 / cos 45` each; the second one
/// 2 cm higher, 1.5 cm away, or 5 cm higher (told apart before too). Then two
/// sheds back to back: their top edge of 10 m is the metal one's alone.
#[test]
fn an_uncounted_edge_beside_another_covering_is_in_no_covering() {
    let house = |x: f64, eave: f64, material: u8| {
        let mut b = block(x, x + 10.0, 0.0, 8.0, eave, 0.0);
        for (i, e) in b.edges.iter_mut().enumerate() {
            e.pitch_deg = if i % 2 == 0 { 45.0 } else { G };
            e.material = material;
        }
        b
    };
    let rows = |p: &Project| covering_lines_of(p, &generate_project(p)).expect("two coverings");
    let verge = 4.0 / cos(45.0);
    for (gap, up) in [(0.0, 0.02), (0.015, 0.0), (0.0, 0.05)] {
        for (first, second) in [(1, 2), (2, 1)] {
            let what = format!("{gap} m beside, {up} m up, materials {first} and {second}");
            let plain = job(vec![
                house(0.0, 3.0, first),
                house(10.0 + gap, 3.0 + up, second),
            ]);
            let lines = rows(&flagged(&plain, &[(0, 1)]));
            // The first building's own west end, and the second's two ends.
            let of = |m: u8| if m == first { verge } else { 2.0 * verge };
            for code in ["OL", "OR"] {
                let (tiles, metal) = (lines.tiles.codes[code], lines.other[0].lines.codes[code]);
                assert!(
                    (tiles - of(1)).abs() < 0.0051,
                    "{what}: tiles {code} {tiles}"
                );
                assert!(
                    (metal - of(2)).abs() < 0.0051,
                    "{what}: metal {code} {metal}"
                );
            }
        }
    }
    let shed = |walls: [(f64, f64, f64); 4], material: u8| {
        let mut b = RoofPart::new(
            "shed",
            walls
                .map(|(x, y, pitch)| edge(x, y, pitch, 3.0, 0.0))
                .to_vec(),
        );
        b.edges.iter_mut().for_each(|e| e.material = material);
        b
    };
    let plain = job(vec![
        shed(
            [
                (0.0, 0.0, 20.0),
                (10.0, 0.0, G),
                (10.0, 4.0, G),
                (0.0, 4.0, G),
            ],
            1,
        ),
        shed(
            [
                (0.0, 4.015, G),
                (10.0, 4.015, G),
                (10.0, 8.015, 20.0),
                (0.0, 8.015, G),
            ],
            2,
        ),
    ]);
    let cut = flagged(&plain, &[(0, 2)]);
    let lines = rows(&cut);
    assert_eq!(lines.tiles.codes.get("P"), None, "{:?}", lines.tiles.codes);
    assert!((lines.other[0].lines.codes["P"] - 10.0).abs() < 0.0051);
    let list = dacad_list_of(&cut, &generate_project(&cut), &ListOptions::new("", ""));
    assert!(!list.contains("Pult"), "the list of the tiles: {list}");
}

// ------------------------------------------------------------- criterion 7

#[test]
fn a_job_without_the_flag_has_no_trace_of_it() {
    for ex in EXAMPLES {
        let p = ex.project();
        let file = p.to_json().unwrap();
        assert!(!file.contains("roof_continues"), "{}: {file}", ex.id);
        let r = tectora_core::commands::calc(&p).unwrap();
        assert!(r.get("uncounted").is_none(), "{}", ex.id);
        let b = tectora_core::commands::calc_breakdown(&p).unwrap();
        for text in [r.to_string(), b.to_string()] {
            for word in ["uncounted", "roof_continues"] {
                assert!(!text.contains(word), "{}: {word}", ex.id);
            }
        }
        // `false` said in a file is the same as nothing said.
        let mut v: Value = serde_json::from_str(&file).unwrap();
        for e in v["parts"][0]["edges"].as_array_mut().unwrap() {
            e["roof_continues"] = false.into();
        }
        let back = Project::from_json(&v.to_string()).unwrap();
        assert_eq!(back.to_json().unwrap(), file, "{}", ex.id);
    }
}

// ------------------------------------------------------------- criterion 8

/// The join names the edges first, then the flag speaks for its own
/// building's verges. All gables at 40 degrees; an 8 m gable without
/// overhang has verges of `v = 4 / cos 40`, a 12 m one of `6 / cos 40`.
///
/// Two buildings' verges on one line in space: house A over x 0 to 10, and
/// B from there to x = 20, spreading from 8 to 12 m wide (its eaves run
/// `d = 2` m out over 10 m, so its planes of `atan(tan 40 / cos a)` with
/// `tan a = 0.2` hold the very lines of A's east verges). The join keeps
/// them once, as A's OR and OL, for B's are oblique (`MODEL-018`).
#[test]
fn the_join_decides_first_and_the_flag_speaks_for_its_own_building() {
    let v = 4.0 / cos(40.0);
    let pitch_b = (tan(40.0) / 0.2f64.atan().cos()).atan().to_degrees();
    let spreading = RoofPart::new(
        "B",
        vec![
            edge(10.0, 0.0, pitch_b, 3.0, 0.0),
            edge(20.0, -2.0, G, 3.0, 0.0),
            edge(20.0, 10.0, pitch_b, 3.0, 0.0),
            edge(10.0, 8.0, G, 3.0, 0.0),
        ],
    );
    let two = job(vec![block(0.0, 10.0, 0.0, 8.0, 3.0, 0.0), spreading]);
    let whole = counted(&generate_project(&two));
    for code in ["OL", "OR"] {
        assert!((whole[code] - 2.0 * v).abs() < TOL, "{whole:?}");
    }
    // B's own far gable, 12 m wide at x = 20.
    assert!((whole["OS"] - 2.0 * verge(6.0, 6.0)).abs() < 1e-3);
    let geos = generate_project(&flagged(&two, &[(0, 1)]));
    let pair = [("OL", v), ("OR", v)];
    same_codes("the keeper's wall", &uncounted(&geos).0, &pair, TOL);
    assert!((counted(&geos)["OL"] - v).abs() < TOL);
    assert!((counted(&geos)["OR"] - v).abs() < TOL);
    as_without_the_flag("the other wall", &flagged(&two, &[(1, 3)]), &two);

    // Half a metre higher next door: each building has its own pair there,
    // and only the flagged one's is left out.
    let steps = job(vec![
        block(0.0, 10.0, 0.0, 8.0, 3.0, 0.0),
        block(10.0, 20.0, 0.0, 8.0, 3.5, 0.0),
    ]);
    for wall in [(0, 1), (1, 3)] {
        let geos = generate_project(&flagged(&steps, &[wall]));
        same_codes("a step", &uncounted(&geos).0, &pair, TOL);
        assert!((counted(&geos)["OL"] - 3.0 * v).abs() < TOL);
        assert!((counted(&geos)["OR"] - 3.0 * v).abs() < TOL);
        let whose = serde_json::to_value(&geos[1 - wall.0]).unwrap();
        assert!(whose.get("uncounted_lines").is_none(), "{whose}");
    }
    // One roof through both houses has no verge between them.
    let one = job(vec![
        block(0.0, 10.0, 0.0, 8.0, 3.0, 0.0),
        block(10.0, 20.0, 0.0, 8.0, 3.0, 0.0),
    ]);
    let both = flagged(&one, &[(0, 1), (1, 3)]);
    as_without_the_flag("one roof", &both, &one);
}

/// A gable that ends under a higher building's roof, 2 m inside it, or with
/// its overhang of 0.5 m against that building's wall: no verge is left
/// there, the roof meets the wall along its slope (WS, `4 / cos 40` or
/// `4.5 / cos 40` twice), which is counted with the flag as without. The
/// gable at the other end has its two verges left out, so the flag is read.
#[test]
fn a_continuing_gable_against_a_higher_wall_keeps_its_abutment() {
    for (x, ov) in [(8.0, 0.0), (10.0, 0.5)] {
        let v = (4.0 + ov) / cos(40.0);
        let high = 6.0 / cos(40.0);
        let plain = job(vec![
            block(0.0, 10.0, 0.0, 8.0, 3.0, ov),
            block(x, 20.0, -2.0, 10.0, 10.0, 0.0),
        ]);
        let what = format!("higher from x = {x}, overhang {ov}");
        let whole = counted(&generate_project(&plain));
        assert!((whole["WS"] - 2.0 * v).abs() < TOL, "{what}: {whole:?}");
        as_without_the_flag(&what, &flagged(&plain, &[(0, 1)]), &plain);

        let geos = generate_project(&flagged(&plain, &[(0, 1), (0, 3)]));
        let pair = [("OL", v), ("OR", v)];
        same_codes(&what, &uncounted(&geos).0, &pair, TOL);
        let left = counted(&geos);
        assert!((left["WS"] - 2.0 * v).abs() < TOL, "{what}: {left:?}");
        assert!((left["OL"] - 2.0 * high).abs() < TOL, "{what}: {left:?}");
        assert!((left["OR"] - 2.0 * high).abs() < TOL, "{what}: {left:?}");
    }
}

// ------------------------------------------------------------- criterion 9

/// A stored flag stays in the file and changes no figure on a wall it does
/// not belong to.
#[test]
fn a_flag_on_a_wall_it_does_not_belong_to_means_nothing() {
    use tectora_core::edit::dormers::{DormerKind, build_dormer, default_params};
    use tectora_core::model::HalfHip;

    let mut half = house(0.5);
    half.parts[0].edges[1].half_hip = Some(HalfHip {
        height: 5.0,
        pitch_deg: 50.0,
    });
    let mut clad = house(0.5);
    clad.parts[0].edges[1].clad = true;
    let mut leaning = house(0.5);
    leaning.parts[0].edges[1].pitch_deg = 100.0;
    let mut flat = house(0.5);
    flat.flat_roof = true;
    let cases = [
        ("an eave", house(0.5), 0),
        ("a half-hip", half, 1),
        ("a clad gable", clad, 1),
        ("a leaning wall", leaning, 1),
        ("a flat roof", flat, 1),
    ];
    for (what, plain, wall) in cases {
        let with = flagged(&plain, &[(0, wall)]);
        let saved: Value = serde_json::from_str(&with.to_json().unwrap()).unwrap();
        let e = &saved["parts"][0]["edges"][wall];
        assert_eq!(e["roof_continues"], true, "{what}: kept in the file");
        as_without_the_flag(what, &with, &plain);
    }

    let mut plain = house(0.5);
    let at = Point2::new(5.0, 1.0);
    let params = default_params(DormerKind::Gable, at, 0.0, 5.0);
    plain.dormers.push(build_dormer(&params));
    let mut v = serde_json::to_value(&plain).unwrap();
    for e in v["dormers"][0]["edges"].as_array_mut().unwrap() {
        e["roof_continues"] = true.into();
    }
    let with = Project::from_json(&v.to_string()).unwrap();
    let saved: Value = serde_json::from_str(&with.to_json().unwrap()).unwrap();
    let e = &saved["dormers"][0]["edges"][1];
    assert_eq!(e["roof_continues"], true, "a dormer: kept in the file");
    as_without_the_flag("a dormer's walls", &with, &plain);
}

/// Such a stored flag does not stand in the way of another edit, nor of the
/// way back; put on by the edit itself it is refused (`INP-002`).
#[test]
fn a_stored_flag_on_an_eave_is_carried_and_a_new_one_refused() {
    use tectora_core::commands::check_write;
    let plain = house(0.5);
    let stored = flagged(&plain, &[(0, 0)]);
    let mut edited = stored.clone();
    edited.parts[0].edges[2].eave_height = 3.2;
    assert_eq!(check_write(Some(&stored), &edited).err(), None);
    assert_eq!(check_write(Some(&edited), &stored).err(), None);
    let e = check_write(Some(&plain), &stored).expect_err("a new flag on an eave");
    let text = format!("{e:?}");
    assert!(text.contains("roof_continues_not_plain_gable"), "{text}");
    // On a gable it is an edit like any other.
    let gable = flagged(&plain, &[(0, 1)]);
    assert_eq!(check_write(Some(&plain), &gable).err(), None);
}

// ------------------------------------------------------- hostile and random

/// A comb of 124 teeth, each 1 m wide with a gable at its end, the flag on
/// every one: two verges of `0.5 / cos 35` per tooth are left out and the
/// job stays far under the work bound (`INP-004`).
#[test]
fn a_comb_of_continuing_gables_calculates_under_the_bound() {
    use tectora_core::work::{LIMIT, bounded_by};
    let teeth = 124;
    let w = 2.0 * teeth as f64;
    let mut walls = vec![edge(0.0, 0.0, 35.0, 3.0, 0.0), edge(w, 0.0, 35.0, 3.0, 0.0)];
    let mut ends = Vec::new();
    for t in 0..teeth {
        let x = w - 2.0 * t as f64;
        ends.push((0, walls.len()));
        walls.push(edge(x, 8.0, G, 3.0, 0.0));
        walls.push(edge(x - 1.0, 8.0, 35.0, 3.0, 0.0));
        walls.push(edge(x - 1.0, 5.0, 35.0, 3.0, 0.0));
        walls.push(edge(x - 2.0, 5.0, 35.0, 3.0, 0.0));
    }
    let p = flagged(&project(walls), &ends);
    p.check_limits().unwrap();
    let (r, used) = bounded_by(LIMIT, || generate_project(&p));
    let geos = r.unwrap_or_else(|_| panic!("too complex"));
    assert!(geos[0].error.is_none(), "{:?}", geos[0].error);
    let v = teeth as f64 * 0.5 / cos(35.0);
    same_codes("comb", &uncounted(&geos).0, &[("OL", v), ("OR", v)], 1e-4);
    assert!(used < LIMIT / 10, "{used} steps");
}

/// With every gable of a rectangle flagged no verge is counted at all, and
/// with one of two just that end's pair (a plain rectangle or gambrel has
/// verges at its gables only).
#[test]
fn a_rectangle_whose_gables_all_continue_counts_no_verge() {
    let mut seen = 0;
    for (k, (class, plain)) in plain_roofs().into_iter().enumerate().take(200) {
        let gables: Vec<(usize, usize)> = (plain.parts[0].edges.iter().enumerate())
            .filter(|(_, e)| e.is_gable())
            .map(|(i, _)| (0, i))
            .collect();
        if gables.is_empty() || !matches!(class, "rectangle" | "gambrel") {
            continue;
        }
        seen += 1;
        let whole = counted(&generate_project(&plain));
        let geos = generate_project(&flagged(&plain, &gables));
        let left = counted(&geos);
        for code in ["OL", "OR", "OS"] {
            let of = |m: &Codes| m.get(code).copied().unwrap_or(0.0);
            assert!(of(&left) < TOL, "{class} {k}: {code} {}", of(&left));
            let u = uncounted(&geos).0;
            assert!((of(&u) - of(&whole)).abs() < TOL, "{class} {k}: {code}");
        }
        assert!(whole["OL"] + whole["OR"] > 1.0, "{class} {k}: no verge");
    }
    assert!(seen > 60, "only {seen} roofs");
}

// ------------------------------------- the edge the core made (round 1, D1)

/// A gable house 10 m long whose east gable is drawn as two walls: `south`
/// starts at the south eave, `north` at the corner on them both, each as
/// `(x, y, overhang)`, and the wall of the north eave starts at `(x, 8)`.
/// Eaves of 40 degrees at 3 m with overhang `ov`; walls 1 and 2 are the gable.
fn two_wall_gable(south: (f64, f64), north: (f64, f64, f64), end: f64, ov: f64) -> Project {
    project(vec![
        edge(0.0, 0.0, 40.0, 3.0, ov),
        edge(south.0, 0.0, G, 3.0, south.1),
        edge(north.0, north.1, G, 3.0, north.2),
        edge(end, 8.0, 40.0, 3.0, ov),
        edge(0.0, 8.0, G, 3.0, ov),
    ])
}

/// The verges among `codes`, together: a gable a hair off square has them as
/// OL and OR or as OS.
fn verges(codes: &Codes) -> f64 {
    ["OL", "OR", "OS"]
        .iter()
        .filter_map(|c| codes.get(*c))
        .sum()
}

/// `PROD-013`: whichever overhang the core gave the edge of two walls it took
/// for one line, each wall leaves out the stretch along itself. A verge of a
/// plane of 40 degrees over `l` metres square to the eave is `l / cos 40`
/// (a wall 10 mm off over 3 m makes it 0.02 mm longer). The gable runs from
/// the south eave's edge at y = -ov to the north one's at 8 + ov, the walls
/// meet at `y`: the south wall has `y + ov` of it, the north one `8 + ov - y`.
#[test]
fn each_of_two_walls_drawn_nearly_in_line_leaves_out_its_own_stretch() {
    // (what, gable, y, overhang of the eaves)
    let cases = [
        // 4 mm off each: one line as drawn, with the overhang of the first.
        (
            "4 mm off, overhangs 0.5 and 0.3",
            two_wall_gable((10.004, 0.5), (10.0, 3.0, 0.3), 9.996, 0.5),
            3.0,
            0.5,
        ),
        (
            "3 mm in, overhangs 0.3 and 0",
            two_wall_gable((10.0, 0.3), (9.997, 3.0, 0.0), 10.003, 0.5),
            3.0,
            0.5,
        ),
        (
            "3 mm out, overhangs 0.3 and 0",
            two_wall_gable((10.0, 0.3), (10.003, 3.0, 0.0), 9.997, 0.5),
            3.0,
            0.5,
        ),
        // 6 mm off: more than one line as drawn, and one edge all the same.
        (
            "6 mm out, overhangs 0.5 and 0",
            two_wall_gable((10.0, 0.5), (10.006, 4.0, 0.0), 10.0, 0.0),
            4.0,
            0.0,
        ),
    ];
    let c = cos(40.0);
    let mut bad = Vec::new();
    for (what, plain, y, ov) in &cases {
        let west = 2.0 * (4.0 + ov) / c;
        let whole = verges(&counted(&generate_project(plain)));
        assert!((whole - 2.0 * west).abs() < 0.01, "{what}, plain: {whole}");
        for (walls, want) in [
            (vec![(0, 1)], (y + ov) / c),
            (vec![(0, 2)], (8.0 + ov - y) / c),
            (vec![(0, 1), (0, 2)], west),
        ] {
            let geos = generate_project(&flagged(plain, &walls));
            let (u, rest) = (verges(&uncounted(&geos).0), verges(&counted(&geos)));
            if (u - want).abs() > 0.01 || (rest - (whole - want)).abs() > 0.01 {
                bad.push(format!(
                    "{what}, walls {walls:?}: {u:.3} left out, want {want:.3}"
                ));
            }
        }
    }
    assert!(bad.is_empty(), "{} wrong:\n{}", bad.len(), bad.join("\n"));
}

// ---------------------- only the building's own outer edge (round 1, D2)

/// An opening of 2 x 2 m whose edge lies on the continuing wall, over y 1 to
/// 3 on the south plane; the gable's own edge runs 0.5 m outside it, whole:
/// `4.5 / cos 40` twice. The opening's two edges up the slope are
/// `2 / cos 40` each and stay counted: seen from the south the one at x = 8
/// ends the roof on its right (OR), the one at x = 10 on its left (OL).
#[test]
fn an_opening_on_the_wall_line_keeps_its_edges() {
    let c = cos(40.0);
    let mut v = serde_json::to_value(house(0.5)).unwrap();
    v["roof_openings"] = serde_json::json!([{ "height": 9, "corners": [
        { "x": 8, "y": 1 }, { "x": 10, "y": 1 }, { "x": 10, "y": 3 }, { "x": 8, "y": 3 }
    ]}]);
    let plain = Project::from_json(&v.to_string()).unwrap();
    let whole = counted(&generate_project(&plain));
    for code in ["OL", "OR"] {
        let want = 9.0 / c + 2.0 / c;
        assert!((whole[code] - want).abs() < 1e-4, "plain {code}: {whole:?}");
    }
    let geos = generate_project(&flagged(&plain, &[(0, 1)]));
    let own = 4.5 / c;
    same_codes(
        "uncounted",
        &uncounted(&geos).0,
        &[("OL", own), ("OR", own)],
        1e-4,
    );
    let left = counted(&geos);
    for code in ["OL", "OR"] {
        let want = own + 2.0 / c;
        assert!((left[code] - want).abs() < 1e-4, "counted {code}: {left:?}");
    }
}

/// A house of 10 x 10 m without overhang, eaves at 3 m, ridge at y = 5, and in
/// the same planes a wing 4 m wide from its inside corner (10, 4) on, whose
/// eave overhangs by 0.5 m: along the continuing gable x = 10 the roof ends up
/// to y = 3.5, and from there on it goes on into the wing. An opening over x 10
/// to 12 and y 3.5 to 4.5 cuts the wing off there, and one verge (OR) runs up
/// x = 10 from the eave to y = 4.5. The gable's own are its first `3.5 / cos 40`;
/// the half metre up to the corner lies along the wall too, but the opening made
/// it, and it stays counted.
///
/// Counted are 1 m of plan of the opening on each side (OR, OL), 1.5 m (OR) and
/// 5 m (OL) at the wing's end and 5 m of each at the west gable.
#[test]
fn an_opening_at_the_end_of_the_gables_edge_keeps_its_side() {
    let c = cos(40.0);
    let plain = project(vec![
        edge(0.0, 0.0, 40.0, 3.0, 0.0),
        edge(10.0, 0.0, G, 3.0, 0.0),
        edge(10.0, 4.0, 40.0, 3.0 + 3.5 * tan(40.0), 0.5),
        edge(14.0, 4.0, G, 3.0, 0.0),
        edge(14.0, 10.0, 40.0, 3.0, 0.0),
        edge(0.0, 10.0, G, 3.0, 0.0),
    ]);
    let plain = with_opening(&plain, (10.0, 12.0), (3.5, 4.5));
    let whole = counted(&generate_project(&plain));
    for code in ["OL", "OR"] {
        assert!((whole[code] - 11.0 / c).abs() < 1e-4, "{code}: {whole:?}");
    }
    let geos = generate_project(&flagged(&plain, &[(0, 1)]));
    same_codes("uncounted", &uncounted(&geos).0, &[("OR", 3.5 / c)], 1e-4);
    let left = counted(&geos);
    for (code, want) in [("OR", 7.5 / c), ("OL", 11.0 / c)] {
        assert!((left[code] - want).abs() < 1e-4, "{code}: {left:?}");
    }
}

/// `house(ov)` with a shed dormer of 15 degrees over x 8 to 10 whose front
/// stands at y = 1, its right side on the east gable's wall; its eave is at
/// `eave` metres.
fn house_with_a_dormer_at_the_gable(ov: f64, eave: f64) -> Project {
    let half = std::f64::consts::FRAC_PI_2;
    let wall = |x: f64, pitch: f64, direction: Option<f64>| {
        let mut e = edge(x, 1.0, pitch, eave, 0.0);
        e.direction_rad = direction;
        e
    };
    let mut p = house(ov);
    p.dormers.push(tectora_core::model::Dormer {
        edges: vec![
            wall(8.0, G, Some(3.0 * half)),
            wall(8.0, 15.0, None),
            wall(10.0, G, Some(half)),
        ],
        end: Point2::new(10.0, 1.0),
        host_wall: None,
    });
    p
}

/// The dormer's plane `eave + (y - 1) tan 15` meets the main one,
/// `3 + (y + ov) tan 40`, `d = (eave - 3 - (1 + ov) tan 40) / (tan 40 -
/// tan 15)` behind its front; each of its two verges is `d / cos 15` long.
///
/// With 0.5 m of overhang the gable's own edge runs outside the dormer,
/// whole. Without, the dormer's right verge is the roof's edge over those
/// `d` metres and stays counted, for it is the dormer's; of the gable's own
/// verge under it nothing is left, so `8 - d` metres of plan are left out.
#[test]
fn a_dormer_on_the_wall_line_keeps_its_verges() {
    let c = cos(40.0);
    for (ov, eave) in [(0.5, 5.26), (0.0, 4.84)] {
        let what = format!("overhang {ov}");
        let plain = house_with_a_dormer_at_the_gable(ov, eave);
        let d = (eave - 3.0 - (1.0 + ov) * tan(40.0)) / (tan(40.0) - tan(15.0));
        let of_dormer = 2.0 * d / cos(15.0);
        let half = (4.0 + ov) / c;
        // Under the dormer the gable has no verge of its own at overhang 0.
        let covered = if ov == 0.0 { d / c } else { 0.0 };
        let whole = verges(&counted(&generate_project(&plain)));
        let want = 4.0 * half - covered + of_dormer;
        assert!((whole - want).abs() < 1e-3, "{what}, plain: {whole} {want}");

        let geos = generate_project(&flagged(&plain, &[(0, 1)]));
        let pair = [("OL", half), ("OR", half - covered)];
        same_codes(&what, &uncounted(&geos).0, &pair, 1e-3);
        let left = verges(&counted(&geos));
        let want = 2.0 * half + of_dormer;
        assert!((left - want).abs() < 1e-3, "{what}, counted: {left} {want}");
    }
}

// ----------------------------------- the top edge of a shed (round 1, D3)

/// A shed of 10 x 8 m at 15 degrees, high along its north wall: that wall's
/// edge is the top of the plane (P), 10 m long. Its two verges are `8 / cos
/// 15`. Whichever of the walls continues, its own edge is left out.
#[test]
fn a_continuing_wall_at_the_top_of_a_shed_leaves_out_its_top_edge() {
    let side = 8.0 / cos(15.0);
    let plain = rect(
        10.0,
        8.0,
        [
            (15.0, 3.0, 0.0),
            (G, 3.0, 0.0),
            (G, 3.0, 0.0),
            (G, 3.0, 0.0),
        ],
    );
    let all = [("T", 10.0), ("P", 10.0), ("OL", side), ("OR", side)];
    same_codes("plain", &counted(&generate_project(&plain)), &all, TOL);

    let top = flagged(&plain, &[(0, 2)]);
    let geos = generate_project(&top);
    same_codes("top, uncounted", &uncounted(&geos).0, &[("P", 10.0)], TOL);
    let rest = [("T", 10.0), ("OL", side), ("OR", side)];
    same_codes("top, counted", &counted(&geos), &rest, TOL);
    let report = tectora_core::commands::calc(&top).unwrap();
    assert_eq!(report["uncounted"]["codes"]["P"], 10.0, "{report:#}");
    assert_eq!(report["uncounted"]["total"], 10.0);

    // A side's flag leaves the top edge where it was.
    let geos = generate_project(&flagged(&plain, &[(0, 1)]));
    same_codes("side", &uncounted(&geos).0, &[("OR", side)], TOL);
    assert!((counted(&geos)["P"] - 10.0).abs() < TOL);
}

/// The south half of the gable has 0.5 m of overhang, the north half none:
/// at their corner, under the ridge at y = 4, the roof's edge steps in by
/// 0.5 m along the top of the south plane. With both halves continuing the
/// whole edge is that of the drawing, the step too.
#[test]
fn the_step_between_two_continuing_walls_is_left_out_with_them() {
    let plain = two_wall_gable((10.0, 0.5), (10.0, 4.0, 0.0), 10.0, 0.5);
    let step = counted(&generate_project(&plain));
    assert!((step["P"] - 0.5).abs() < TOL, "plain: {step:?}");
    let geos = generate_project(&flagged(&plain, &[(0, 1), (0, 2)]));
    let v = 4.5 / cos(40.0);
    let want = [("OL", v), ("OR", v), ("P", 0.5)];
    same_codes("uncounted", &uncounted(&geos).0, &want, TOL);
    let left = counted(&geos);
    assert_eq!(left.get("P"), None, "counted: {left:?}");
}

// ------------------------------------ a gable with a pitch break (D4)

/// Calculated as a half-hip (`break_on_gable`), so it is no plain gable: a
/// stored flag means nothing there and a new one is refused.
#[test]
fn a_gable_with_a_pitch_break_does_not_continue() {
    let mut plain = house(0.0);
    plain.parts[0].edges[1].breaks = vec![tectora_core::model::PitchBreak {
        height: 5.0,
        pitch_deg: 40.0,
    }];
    let with = flagged(&plain, &[(0, 1)]);
    as_without_the_flag("a pitch break", &with, &plain);
    let e = tectora_core::commands::check_write(Some(&plain), &with);
    let text = format!("{:?}", e.expect_err("a new flag on such a gable"));
    assert!(text.contains("roof_continues_not_plain_gable"), "{text}");
}

// ------------------------------ where the edge ends (round 2, E1 and E6)

/// A line that runs past the end of the continuing wall's edge is cut at the
/// corner itself. Without overhang the wall ends the edge, so by hand:
///
/// - T house, 14 x 6 m with a stem over x 5 to 9: its south plane of 35
///   degrees ends in a top edge at y = 6 through the whole 14 m. The two
///   inner walls run from x = 14 to 9 and from 5 to 0: 5 m each, 4 m stay.
/// - L house of 12 x 6 and 5 x 12 m, eaves of 40 degrees: past the inner
///   gable along y = 6 (x 12 to 5) the south wing's verge rises from x = 12
///   to the hips' point (6, 6), `6 / cos 40`, and falls towards x = 2.5; of
///   that fall the wall has x 6 to 5, `1 / cos 40`.
/// - The same L with the inner wall along x = 5 (y 6 to 12) a gable: the
///   north hip reaches x = 5 at y = 7, so 12 to 7 is a verge of
///   `5 / cos 40`, and the top edge from y = 7 on is the wall's to y = 6.
#[test]
fn an_edge_is_cut_at_the_corner_and_not_beside_it() {
    let e = |x: f64, y: f64, pitch: f64| edge(x, y, pitch, 3.0, 0.0);
    let c = cos(40.0);
    let t_house = project(vec![
        e(0.0, 0.0, 35.0),
        e(14.0, 0.0, G),
        e(14.0, 6.0, G),
        e(9.0, 6.0, 35.0),
        e(9.0, 11.0, G),
        e(5.0, 11.0, 35.0),
        e(5.0, 6.0, G),
        e(0.0, 6.0, G),
    ]);
    let l_house = |along_y: f64, along_x: f64| {
        project(vec![
            e(0.0, 0.0, 40.0),
            e(12.0, 0.0, 40.0),
            e(12.0, 6.0, along_y),
            e(5.0, 6.0, along_x),
            e(5.0, 12.0, 40.0),
            e(0.0, 12.0, 40.0),
        ])
    };
    type Want<'a> = &'a [(&'a str, f64)];
    type Case<'a> = (&'a str, Project, Vec<(usize, usize)>, Want<'a>);
    let cases: [Case; 3] = [
        ("T", t_house, vec![(0, 2), (0, 6)], &[("P", 10.0)]),
        (
            "L, wall along y = 6",
            l_house(G, 40.0),
            vec![(0, 2)],
            &[("OR", 6.0 / c), ("OL", 1.0 / c)],
        ),
        (
            "L, wall along x = 5",
            l_house(40.0, G),
            vec![(0, 3)],
            &[("OL", 5.0 / c), ("P", 1.0)],
        ),
    ];
    let mut bad = Vec::new();
    for (what, plain, walls, want) in cases {
        let whole = counted(&generate_project(&plain));
        let geos = generate_project(&flagged(&plain, &walls));
        let (u, left) = (uncounted(&geos).0, counted(&geos));
        for code in ["OL", "OR", "OS", "P", "T"] {
            let of = |m: &Codes| m.get(code).copied().unwrap_or(0.0);
            let want = want.iter().find(|w| w.0 == code).map_or(0.0, |w| w.1);
            if (of(&u) - want).abs() > 1e-4 || (of(&left) - (of(&whole) - want)).abs() > 1e-4 {
                bad.push(format!(
                    "{what}: {code} {:.4} left out, want {want:.4}",
                    of(&u)
                ));
            }
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// [`house`] with an overhang of 0.5 m whose east gable steps from x = 10 to
/// `10 + jog` over a wall that starts at (10, `y`) and turns `turn` degrees
/// off the gable's line: walls 1, 2 (the short one) and 3, with the
/// overhangs `ovs`.
fn stepped_gable(y: f64, jog: f64, turn: f64, ovs: [f64; 3]) -> Project {
    let rise = if turn < 90.0 {
        jog.abs() / tan(turn)
    } else {
        0.0
    };
    project(vec![
        edge(0.0, 0.0, 40.0, 3.0, 0.5),
        edge(10.0, 0.0, G, 3.0, ovs[0]),
        edge(10.0, y, G, 3.0, ovs[1]),
        edge(10.0 + jog, y + rise, G, 3.0, ovs[2]),
        edge(10.0 + jog, 8.0, 40.0, 3.0, 0.5),
        edge(0.0, 8.0, G, 3.0, 0.5),
    ])
}

/// The gable steps out by 0.3 m at y = 4, the short wall square to it with
/// 0.5 m of overhang, so the outline's corner lies at y = 3.5. The south
/// part's verge runs from the eave's edge at y = -0.5 to there: `4 / cos 40`.
/// Of the north part's, `4.5 / cos 40` lie past the ridge and `0.5 / cos 40`
/// before it, whether its edge lies on the south part's line (0.2 m of
/// overhang) or 0.3 m outside it (0.5 m); no sliver of the south part's
/// verge goes with it.
#[test]
fn a_verge_beside_a_step_is_cut_at_the_corner_of_the_outline() {
    let c = cos(40.0);
    let north = [("OL", 4.5 / c), ("OR", 0.5 / c)];
    let mut bad = Vec::new();
    for ov in [0.2, 0.5] {
        let plain = stepped_gable(4.0, 0.3, 90.0, [0.5, 0.5, ov]);
        for (wall, want) in [(1, &[("OR", 4.0 / c)][..]), (3, &north[..])] {
            let (u, n) = uncounted(&generate_project(&flagged(&plain, &[(0, wall)])));
            let wants: Codes = want.iter().map(|w| (w.0.into(), w.1)).collect();
            let same = u.len() == want.len()
                && u.iter()
                    .all(|(k, v)| (v - wants.get(k).unwrap_or(&0.0)).abs() < 1e-4);
            if !same || n != want.len() {
                bad.push(format!(
                    "overhang {ov}, wall {wall}: {n} lines {u:?}, want {wants:?}"
                ));
            }
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// The stretches of `lines` that are no eave of the house (3 m high), over
/// its east end: `(from, to, code)` in y.
fn at_the_east_end(lines: &[RoofLine]) -> Vec<(f64, f64, &'static str)> {
    (lines.iter())
        .filter(|l| l.a[0].min(l.b[0]) > 9.0 && l.a[2].max(l.b[2]) > 3.0 + 1e-6)
        .map(|l| (l.a[1].min(l.b[1]), l.a[1].max(l.b[1]), l.dacad_code()))
        .collect()
}

/// A wall 0.24 m long turned 12 degrees lies between two gables 5 cm apart,
/// the south one to y = 3, the north one from y = 3.235; the core gives both
/// one edge at first. The south gable's own stretch runs from the eave's edge
/// at y = -0.5 to its corner: `3.5 / cos 40`, and at most to the short wall's
/// far end, 0.235 m of plan more. The short wall's line meets the edge 0.5 m
/// outside only at y = 3 + 0.5 / tan 12 = 5.35, 2.1 m past that wall's end:
/// that is the north gable's.
#[test]
fn an_edge_does_not_run_along_a_short_walls_line_past_that_wall() {
    let c = cos(40.0);
    let plain = stepped_gable(3.0, 0.05, 12.0, [0.5, 0.0, 0.5]);
    let geos = generate_project(&flagged(&plain, &[(0, 1)]));
    let u = verges(&uncounted(&geos).0);
    let (least, most) = (3.5 / c, (3.5 + 0.05 / tan(12.0)) / c);
    assert!(
        least - 1e-3 <= u && u <= most + 1e-3,
        "{u:.3} left out, want {least:.3} to {most:.3}"
    );
}

/// `PROD-013` over gable ends stepped at y = 3 by 5 cm to 1 m, outward and
/// inward, by a short wall square to them or turned by 12 to 45 degrees, with
/// equal and unequal overhangs:
///
/// - a gable's edge reaches no farther past the whole short wall than the
///   widest overhang: the corner of the outline lies that far off a corner of
///   the walls at a wall square to it. Where exactly it ends beside the short
///   wall is not asked here;
/// - what two of the walls leave out is no stretch of both;
/// - with all three continuing nothing of the end is counted, no verge and no
///   step (E7), whatever its code.
#[test]
fn a_stepped_gable_end_is_parted_between_its_walls() {
    let overhangs = [
        [0.5, 0.5, 0.5],
        [0.0, 0.5, 0.5],
        [0.5, 0.5, 0.0],
        [0.5, 0.0, 0.5],
        [1.0, 0.3, 0.3],
        [0.3, 0.3, 1.0],
    ];
    let (mut bad, mut seen) = (Vec::new(), 0);
    for jog in [0.05, 0.2, 0.5, 1.0, -0.05, -0.2, -0.5, -1.0] {
        for turn in [90.0, 45.0, 20.0, 12.0] {
            let rise = if turn < 90.0 {
                f64::abs(jog) / tan(turn)
            } else {
                0.0
            };
            if rise > 4.0 {
                continue;
            }
            for ovs in overhangs {
                let plain = stepped_gable(3.0, jog, turn, ovs);
                let of = |walls: &[(usize, usize)]| {
                    let mut geos = generate_project(&flagged(&plain, walls));
                    geos.remove(0)
                };
                let whole = of(&[]);
                if whole.error.is_some() {
                    continue;
                }
                seen += 1;
                let what = format!("step {jog} at {turn} degrees, overhangs {ovs:?}");
                let widest = ovs[0].max(ovs[1]).max(ovs[2]);
                let [south, short, north, all] = [
                    &[(0, 1)][..],
                    &[(0, 2)],
                    &[(0, 3)],
                    &[(0, 1), (0, 2), (0, 3)],
                ]
                .map(of);
                let past = |g: &RoofGeometry, off: &dyn Fn(f64, f64) -> bool| {
                    let mut at = at_the_east_end(&g.uncounted_lines);
                    at.retain(|&(from, to, _)| off(from, to));
                    at
                };
                let far = past(&south, &|_, to| to > 3.0 + rise + widest + 0.02);
                if !far.is_empty() {
                    bad.push(format!("{what}: the south gable has {far:.2?}"));
                }
                let far = past(&north, &|from, _| from < 3.0 - widest - 0.02);
                if !far.is_empty() {
                    bad.push(format!("{what}: the north gable has {far:.2?}"));
                }
                let sum = |g: &RoofGeometry| -> f64 {
                    g.uncounted_lines.iter().map(|l| dist(l.a, l.b)).sum()
                };
                let (each, both) = (sum(&south) + sum(&short) + sum(&north), sum(&all));
                if each > both + 0.02 {
                    bad.push(format!(
                        "{what}: {each:.3} left out apart, {both:.3} together"
                    ));
                }
                let left = at_the_east_end(&all.lines);
                if !left.is_empty() {
                    bad.push(format!("{what}, all continuing: still counted {left:.2?}"));
                }
            }
        }
    }
    assert!(seen > 120, "only {seen} roofs");
    assert!(
        bad.is_empty(),
        "{} of {seen} roofs' checks:\n{}",
        bad.len(),
        bad.join("\n")
    );
}

// --------------------------- the step between continuing walls (round 2, E7)

/// A gable end stepped by a short wall, all its walls continuing: the end
/// counts nothing, whatever the core made of the corner. What stays is the
/// west gable's `4.5 / cos 40` twice, the eaves from x = -0.5 to the outer
/// edge of the wall they end at, and the ridge to the north wall's.
///
/// - 5 cm out, overhangs 0.5 / 0.5 / 0: edges at x = 10.5 and 10.05;
/// - 20 cm in, overhangs 0 / 0.5 / 0.5: edges at x = 10 and 9.8 + 0.5 = 10.3,
///   and a step of 0.3 m along the lower end of the plane.
#[test]
fn a_stepped_end_whose_walls_all_continue_counts_nothing() {
    let v = 4.5 / cos(40.0);
    for (jog, ovs, south, north) in [
        (0.05, [0.5, 0.5, 0.0], 10.5, 10.05),
        (-0.2, [0.0, 0.5, 0.5], 10.0, 10.3),
    ] {
        let plain = stepped_gable(3.0, jog, 90.0, ovs);
        let geos = generate_project(&flagged(&plain, &[(0, 1), (0, 2), (0, 3)]));
        let want = [
            ("T", south + 0.5 + north + 0.5),
            ("F", north + 0.5),
            ("OL", v),
            ("OR", v),
        ];
        same_codes(&format!("step {jog}"), &counted(&geos), &want, 1e-3);
    }
}

/// Where the north half has the overhang and the south half none, the step
/// under the ridge lies along the lower end of the north half's piece of
/// plane: an eave (T) of 0.5 m, where the mirror image has a top edge (P).
/// With both halves continuing it is left out like that, in the report too;
/// with one of them it is counted.
#[test]
fn a_step_along_an_eave_is_left_out_like_one_along_a_top_edge() {
    let c = cos(40.0);
    for (ovs, code, eaves) in [
        // South eave to the south half's edge, north eave to the north's.
        ((0.0, 0.5), "T", 10.5 + 11.0),
        ((0.5, 0.0), "P", 11.0 + 10.5),
    ] {
        let what = format!("overhangs {ovs:?}");
        let plain = two_wall_gable((10.0, ovs.0), (10.0, 3.0, ovs.1), 10.0, 0.5);
        let step = |t: &Codes| {
            let t = t.get(code).copied().unwrap_or(0.0);
            if code == "T" { t - eaves } else { t }
        };
        for walls in [&[][..], &[(0, 1)], &[(0, 2)]] {
            let whole = counted(&generate_project(&flagged(&plain, walls)));
            assert!(
                (step(&whole) - 0.5).abs() < 1e-4,
                "{what} {walls:?}: {whole:?}"
            );
        }
        let with = flagged(&plain, &[(0, 1), (0, 2)]);
        let geos = generate_project(&with);
        let want = [("OL", 4.5 / c), ("OR", 4.5 / c), (code, 0.5)];
        same_codes(&what, &uncounted(&geos).0, &want, 1e-4);
        let left = counted(&geos);
        assert!(step(&left).abs() < 1e-4, "{what}, counted: {left:?}");
        let report = tectora_core::commands::calc(&with).unwrap();
        assert_eq!(
            report["uncounted"]["codes"][code], 0.5,
            "{what}: {report:#}"
        );
    }
}

/// A chimney or an opening on the step takes its stretch out of it, and the
/// rest is left out all the same. House of 10 and 12 x 8 m at 45 degrees with
/// 0.5 m of overhang, its east gable stepped by 2 m at y = 4: the step's eave
/// runs at y = 3.5 from x = 10.5 to 12.5. Object by object, from `x0` to `x1`:
/// in the middle of it, at its two ends, where it also takes the corner and so
/// 0.1 m in plan off the verge there, and two on it. The eaves counted are the
/// south one of 11 m and the north one of 13 m.
#[test]
fn a_step_with_a_chimney_or_an_opening_on_it_is_left_out_too() {
    let plain = project(
        [
            (0.0, 0.0, 45.0),
            (10.0, 0.0, G),
            (10.0, 4.0, G),
            (12.0, 4.0, G),
            (12.0, 8.0, 45.0),
            (0.0, 8.0, G),
        ]
        .map(|(x, y, pitch)| edge(x, y, pitch, 3.0, 0.5))
        .to_vec(),
    );
    let walls = [(0, 1), (0, 2), (0, 3)];
    let at = |x0: f64, x1: f64, y0: f64, y1: f64| {
        [(x0, y0), (x1, y0), (x1, y1), (x0, y1)]
            .map(|(x, y)| Point2::new(x, y))
            .to_vec()
    };
    for turn in [0.0, 0.3, 2.0] {
        for (spots, step) in [
            (vec![], 2.0),
            (vec![at(10.8, 11.5, 3.3, 4.5)], 1.3),
            (vec![at(10.3, 11.0, 3.4, 3.8)], 1.5),
            (vec![at(12.0, 12.7, 3.4, 3.8)], 1.5),
            (
                vec![at(10.7, 11.1, 3.3, 3.9), at(11.6, 12.0, 3.3, 3.9)],
                1.2,
            ),
        ] {
            for opening in [false, true] {
                let what = format!("turned {turn}, opening {opening}, {spots:?}");
                let mut p = flagged(&plain, &walls);
                for corners in &spots {
                    let corners = corners.clone();
                    let cut = tectora_core::model::Chimney {
                        corners,
                        height: 9.0,
                    };
                    let list = match opening {
                        true => &mut p.roof_openings,
                        false => &mut p.chimneys,
                    };
                    list.push(cut);
                }
                let p = posed(&p, turn);
                let left = uncounted(&generate_project(&p)).0;
                let t = left.get("T").copied().unwrap_or(0.0);
                assert!((t - step).abs() < 1e-4, "{what}: {left:?}");
            }
        }
    }
}

/// PROD-013: what stands on a step may also cover the whole edge of the wall
/// the step ends at, and a step may lie in line with the ridge; the rest of the
/// steps is left out all the same.
#[test]
fn a_step_whose_end_wall_is_covered_whole_is_left_out_too() {
    let house = |corners: &[(f64, f64)], over: f64| {
        let n = corners.len();
        let wall = |(i, &(x, y)): (usize, &(f64, f64))| {
            let pitch = if i == 0 || i == n - 2 { 45.0 } else { G };
            edge(x, y, pitch, 3.0, over)
        };
        project(corners.iter().enumerate().map(wall).collect())
    };
    let ell = [
        (0.0, 0.0),
        (10.0, 0.0),
        (10.0, 7.3),
        (8.0, 7.3),
        (8.0, 8.0),
        (0.0, 8.0),
    ];
    let wing = [
        (0.0, 0.0),
        (8.0, 0.0),
        (8.0, 0.7),
        (10.0, 0.7),
        (10.0, 8.0),
        (0.0, 8.0),
    ];
    let two = [
        (0.0, 0.0),
        (10.0, 0.0),
        (10.0, 3.0),
        (10.8, 3.0),
        (10.8, 4.0),
        (11.8, 4.0),
        (11.8, 8.0),
        (0.0, 8.0),
    ];
    let cases = [
        // The last wall of the run and, mirrored, the first.
        (house(&ell, 0.5), [(7.9, 7.2), (8.7, 8.55)], 1.8),
        (house(&wing, 0.5), [(7.9, -0.55), (8.7, 0.8)], 1.8),
        // The wall between two steps, the second in line with the ridge.
        (house(&two, 0.0), [(10.421, 2.9), (11.421, 4.3)], 0.8),
    ];
    for (k, (plain, [(x0, y0), (x1, y1)], step)) in cases.into_iter().enumerate() {
        let n = plain.parts[0].edges.len();
        let walls: Vec<_> = (1..n - 2).map(|i| (0, i)).collect();
        let corners = [(x0, y0), (x1, y0), (x1, y1), (x0, y1)].map(|(x, y)| Point2::new(x, y));
        for (turn, opening) in [(0.0, false), (0.0, true), (0.3, false), (2.0, true)] {
            let mut p = flagged(&plain, &walls);
            let cut = tectora_core::model::Chimney {
                corners: corners.to_vec(),
                height: 9.0,
            };
            match opening {
                true => p.roof_openings.push(cut),
                false => p.chimneys.push(cut),
            }
            let left = uncounted(&generate_project(&posed(&p, turn))).0;
            // In line with the ridge it is the top edge of the one plane there.
            let t: f64 = ["T", "P"].iter().filter_map(|c| left.get(*c)).sum();
            let what = format!("case {k}, turned {turn}, opening {opening}");
            assert!((t - step).abs() < 1e-4, "{what}: {left:?}, want {step}");
        }
    }
}

/// PROD-013: an eave that does not continue, a few decimetres long between two
/// runs of continuing walls, stays counted: with a chimney in the middle of the
/// roof or on another house as without one, and from every start corner.
#[test]
fn an_eave_between_two_runs_stays_counted_whatever_stands_on_the_roof() {
    let house = |from: usize| {
        let mut walls = [
            (0.0, 0.0, 45.0, false),
            (10.0, 0.0, G, false),
            (10.0, 5.0, G, true),
            (9.5, 5.0, G, true),
            (9.5, 6.0, 45.0, false),
            (9.0, 6.0, G, true),
            (9.0, 8.0, 45.0, false),
            (0.0, 8.0, G, false),
        ];
        walls.rotate_left(from);
        let flags = (walls.iter().enumerate()).filter(|(_, w)| w.3);
        let flags: Vec<(usize, usize)> = flags.map(|(i, _)| (0, i)).collect();
        let edges = walls.map(|(x, y, pitch, _)| edge(x, y, pitch, 3.0, 1.0));
        flagged(&project(edges.to_vec()), &flags)
    };
    let figures = |p: &Project| uncounted(&generate_project(p)).0;
    let plain = figures(&house(0));
    let t = plain.get("T").copied().unwrap_or(0.0);
    assert!(t.abs() < 1e-6, "{plain:?}");
    let far = {
        let corners = [(50.0, 0.0), (58.0, 0.0), (58.0, 8.0), (50.0, 8.0)];
        corners.map(|(x, y)| edge(x, y, 40.0, 3.0, 0.5)).to_vec()
    };
    for from in 0..8 {
        for at in [None, Some((4.0, 1.5)), Some((53.0, 3.0))] {
            let mut p = house(from);
            p.parts.push(RoofPart::new("far", far.clone()));
            if let Some((x, y)) = at {
                let corners = [(x, y), (x + 0.5, y), (x + 0.5, y + 0.5), (x, y + 0.5)];
                p.chimneys.push(tectora_core::model::Chimney {
                    corners: corners.map(|(x, y)| Point2::new(x, y)).to_vec(),
                    height: 9.0,
                });
            }
            let got = figures(&p);
            let same = got.len() == plain.len()
                && got
                    .iter()
                    .all(|(c, v)| (plain.get(c).copied().unwrap_or(0.0) - v).abs() < 1e-6);
            assert!(same, "from corner {from}, {at:?}: {got:?}, not {plain:?}");
        }
    }
}

/// On a shed's top wall, 9 x 5 m at 12 degrees, the step between two
/// continuing halves of 0.5 m and no overhang runs up the slope, so it is a
/// verge: `0.5 / cos 12`. It is left out with their top edges, from x = 9.2 to
/// 4 and from 4 to -0.2 (the sides have 0.2 m of overhang).
#[test]
fn a_step_along_a_verge_is_left_out_too() {
    let plain = project(vec![
        edge(0.0, 0.0, 12.0, 3.0, 0.5),
        edge(9.0, 0.0, G, 3.0, 0.2),
        edge(9.0, 5.0, G, 3.0, 0.5),
        edge(4.0, 5.0, G, 3.0, 0.0),
        edge(0.0, 5.0, G, 3.0, 0.2),
    ]);
    let geos = generate_project(&flagged(&plain, &[(0, 2), (0, 3)]));
    let u = uncounted(&geos).0;
    assert!((u["P"] - 9.4).abs() < 1e-4, "{u:?}");
    assert!((verges(&u) - 0.5 / cos(12.0)).abs() < 1e-4, "{u:?}");
}

/// A generated end of four gable walls, each turned a little from the last,
/// with overhangs of 0.5, 1, 0 and 0 m; every gable of the house continues,
/// so its eaves, at 3 m, and its ridge are all that is counted.
#[test]
fn a_bent_end_of_unequal_overhangs_counts_nothing_when_it_all_continues() {
    let plain = project(vec![
        edge(0.0, 0.0, 40.0, 3.0, 1.0),
        edge(7.648421872844885, 6.44217687237691, G, 3.0, 0.5),
        edge(5.706803293070958, 8.74734767231891, G, 3.0, 1.0),
        edge(5.334168940160115, 9.403114985695703, G, 3.0, 0.0),
        edge(3.8618914199857803, 11.151064446146405, G, 3.0, 0.0),
        edge(2.8775199010067443, 12.883375655038002, 40.0, 3.0, 0.2),
        edge(-5.153741497901528, 6.118737498275908, G, 3.0, 0.2),
    ]);
    let geos = generate_project(&flagged(&plain, &[1, 2, 3, 4, 6].map(|w| (0, w))));
    let left: Vec<_> = (geos[0].lines.iter())
        .filter(|l| l.dacad_code() != "F" && l.a[2].max(l.b[2]) > 3.0 + 1e-6)
        .map(|l| (l.dacad_code(), dist(l.a, l.b)))
        .collect();
    assert!(left.is_empty(), "still counted: {left:.2?}");
}

// ------------- the step beside another edge that starts at its end (MATH-R1-03)

/// A T house at 35 degrees, eaves at 3 m: a body of 14 x 5 m and on it a wing
/// from x = 5 to 9 that goes on to y = 11. The three walls at y = 5 and the
/// wing's east wall are gables; walls 2 and 3 are the two at the inside corner
/// (9, 5), with the overhangs `ovs`, and `west` is that of the wall beyond the
/// wing.
fn t_house(ovs: [f64; 2], west: f64) -> Project {
    project(vec![
        edge(0.0, 0.0, 35.0, 3.0, 0.5),
        edge(14.0, 0.0, 35.0, 3.0, 0.2),
        edge(14.0, 5.0, G, 3.0, ovs[0]),
        edge(9.0, 5.0, G, 3.0, ovs[1]),
        edge(9.0, 11.0, 35.0, 3.0, 0.8),
        edge(5.0, 11.0, 35.0, 3.0, 0.2),
        edge(5.0, 5.0, G, 3.0, west),
        edge(0.0, 5.0, 35.0, 3.0, 0.0),
    ])
}

/// `p`, walls and flags, as it is drawn elsewhere, corners on the millimetre:
/// turned, moved, mirrored, the other way round and from each corner on.
fn in_every_pose(p: &Project) -> Vec<(String, Project)> {
    let mut out = Vec::new();
    let mirror = moved(p, |c| Point2::new(-c.x, c.y));
    let drawn = [
        ("", p.clone()),
        ("clockwise, ", turned_round(p)),
        ("mirrored, ", turned_round(&mirror)),
        ("mirrored, clockwise, ", mirror),
    ];
    for (how, p) in &drawn {
        for deg in [0.0, 0.37, 10.0, 37.0, 45.0, 89.9, 90.0, 123.4, 180.0] {
            let (s, c) = f64::to_radians(deg).sin_cos();
            for (dx, dy) in [(0.0, 0.0), (1234.567, -987.654)] {
                let mm = |v: f64| (v * 1000.0).round() / 1000.0;
                let posed = moved(p, |q| {
                    Point2::new(mm(q.x * c - q.y * s + dx), mm(q.x * s + q.y * c + dy))
                });
                for first in 0..posed.parts[0].edges.len() {
                    let mut q = posed.clone();
                    q.parts[0].edges.rotate_left(first);
                    let what = format!("{how}turned {deg}, moved {dx}, from corner {first}");
                    out.push((what, q));
                }
            }
        }
    }
    out
}

/// The T house with the overhangs `ovs` and `west`, walls 2 and 3 continuing,
/// has `eaves` counted and `left_out` uncounted in every pose, and no length is
/// lost. All poses that fail are told.
#[track_caller]
fn t_house_in_every_pose(ovs: [f64; 2], west: f64, eaves: f64, left_out: [(&'static str, f64); 4]) {
    let drawn = flagged(&t_house(ovs, west), &[(0, 2), (0, 3)]);
    let poses = in_every_pose(&drawn);
    let mut bad = Vec::new();
    for (what, p) in &poses {
        let mut plain = p.clone();
        for e in &mut plain.parts[0].edges {
            e.roof_continues = false;
        }
        let geos = generate_project(p);
        let (counted, whole) = (counted(&geos), counted(&generate_project(&plain)));
        let u = uncounted(&geos).0;
        let of = |m: &Codes, code: &str| m.get(code).copied().unwrap_or(0.0);
        // Mirrored a left verge is a right one.
        let swap = what.starts_with("mirrored");
        let name = |code: &'static str| match code {
            "OL" if swap => "OR",
            "OR" if swap => "OL",
            c => c,
        };
        // Corners on the millimetre move a line's end by a few of them.
        let off = |a: f64, b: f64| (a - b).abs() > 4e-3;
        let wrong = left_out.iter().any(|(c, v)| off(of(&u, name(c)), *v))
            || off(u.values().sum(), left_out.iter().map(|(_, v)| v).sum())
            || off(of(&counted, "T"), eaves);
        let lost = (whole.keys().chain(counted.keys()).chain(u.keys()))
            .any(|c| (of(&counted, c) + of(&u, c) - of(&whole, c)).abs() > TOL);
        if wrong || lost {
            bad.push(format!(
                "{what}: T {:.3}, uncounted {u:.3?}",
                of(&counted, "T")
            ));
        }
    }
    let (n, all) = (bad.len(), poses.len());
    bad.truncate(6);
    assert!(n == 0, "{ovs:?}, {n} of {all} poses:\n{}", bad.join("\n"));
}

/// Overhangs of 0.5 and 0.2 m: the body's edge runs along y = 5.5 from
/// x = 14.2 to 9.2, the wing's along x = 9.2 from y = 11.8, up the slope to 7.4
/// and level to 5.8, where the verge of the wall beyond the wing (0.8 m) meets
/// it. The step between them, from y = 5.5 to 5.8, is the body's lower end
/// there. The verge that starts at the same corner goes back over the wing's
/// roof and joins nothing. The eaves are 4.4 + 6 + 6.3 + 14.2 + 6 m.
#[test]
fn a_step_beside_a_verge_at_its_end_is_left_out_in_every_pose() {
    let c = cos(35.0);
    let left_out = [("OL", 4.4 / c), ("OR", 5.0 / c), ("P", 1.6), ("T", 0.3)];
    t_house_in_every_pose([0.5, 0.2], 0.8, 36.9, left_out);
}

/// The same with the two overhangs swapped: edges along y = 5.2, from 14.2 to
/// 9.5, and x = 9.5, from 11.8 to 7.1 and on to 5.8; the step is 0.6 m, the
/// eaves 4.7 + 6 + 6.3 + 14.2 + 5.7 m.
#[test]
fn a_step_of_swapped_overhangs_is_left_out_in_every_pose() {
    let c = cos(35.0);
    let left_out = [("OL", 4.7 / c), ("OR", 4.7 / c), ("P", 1.3), ("T", 0.6)];
    t_house_in_every_pose([0.2, 0.5], 0.8, 36.9, left_out);
}

/// With 0.5 m on both walls and beyond the wing the edges meet at (9.5, 5.5):
/// no step, and every eave counted, 4.7 + 6.3 + 6 + 14.2 + 6 m.
/// The body's verge goes on over the wing's roof, as far as wall 3 at x = 9.
#[test]
fn equal_overhangs_at_an_inside_corner_have_no_step() {
    let c = cos(35.0);
    let left_out = [("OL", 4.7 / c), ("OR", 5.2 / c), ("P", 1.6), ("T", 0.0)];
    t_house_in_every_pose([0.5, 0.5], 0.5, 37.2, left_out);
}

/// Equal overhangs with the 0.8 m beyond the wing: the body's edge still ends
/// 0.3 m short of the wing's, and that step is left out: 4.7 + 6 + 6.3 + 14.2 +
/// 6 m of eaves are counted.
#[test]
fn a_step_made_by_the_wall_beyond_the_wing_is_left_out_in_every_pose() {
    let c = cos(35.0);
    let left_out = [("OL", 4.7 / c), ("OR", 4.7 / c), ("P", 1.3), ("T", 0.3)];
    t_house_in_every_pose([0.5, 0.5], 0.8, 37.2, left_out);
}

/// A jog of 5 cm in a gable end is an eave wall that does not continue, between
/// two gable walls that do: its eave, from the edge of the one at x = 10.8 to
/// that of the other at 11.05, is no step and stays counted with the south eave
/// of 11.1 m. The two edges run on to the shed's top at y = 9, where another
/// chain of edges leads back to that eave.
#[test]
fn the_eave_of_a_jog_that_does_not_continue_stays_counted_in_every_pose() {
    let plain = project(vec![
        edge(0.0, 0.0, 25.0, 3.0, 0.3),
        edge(10.0, 0.0, G, 3.0, 0.8),
        edge(10.0, 3.0, 25.0, 3.0, 0.5),
        edge(10.05, 3.0, G, 3.0, 1.0),
        edge(10.05, 8.0, G, 3.0, 1.0),
        edge(0.0, 8.0, G, 3.0, 0.3),
    ]);
    let drawn = flagged(&plain, &[(0, 1), (0, 3), (0, 4)]);
    for (what, p) in in_every_pose(&drawn) {
        let geos = generate_project(&p);
        let t = counted(&geos)["T"];
        assert!((t - 11.35).abs() < 4e-3, "{what}: T {t}");
        assert!(!uncounted(&geos).0.contains_key("T"), "{what}");
    }
}

// ----------------------------------- another roof's opening (round 2, E5)

/// `p` with a roof opening over `x` by `y`.
fn with_opening(p: &Project, x: (f64, f64), y: (f64, f64)) -> Project {
    let mut v = serde_json::to_value(p).unwrap();
    v["roof_openings"] = serde_json::json!([{ "height": 9, "corners": [
        { "x": x.0, "y": y.0 }, { "x": x.1, "y": y.0 },
        { "x": x.1, "y": y.1 }, { "x": x.0, "y": y.1 }
    ]}]);
    Project::from_json(&v.to_string()).unwrap()
}

/// An opening whose side lies on the continuing gable's edge, but outside the
/// building: in the lower or higher house beside it, or in no roof at all. It
/// cuts nothing of this roof, so the gable leaves out its whole verge, `4 /
/// cos 40` twice, or `4.5 / cos 40` with 0.5 m of overhang at the eaves or
/// all round.
///
/// Beside a house of the same height the two are one roof with no verge
/// between them. An opening in that house over y 0 to 4 ends this roof there:
/// `4 / cos 40` of verge that is this building's own outer edge.
#[test]
fn an_opening_that_does_not_cut_this_roof_changes_nothing() {
    let c = cos(40.0);
    // Overhang at the eaves only: the houses stand wall to wall.
    let beside = |eave: f64, ov: f64| {
        let part = |x0: f64, x1: f64, eave: f64| {
            RoofPart::new(
                format!("at {x0}"),
                vec![
                    edge(x0, 0.0, 40.0, eave, ov),
                    edge(x1, 0.0, G, eave, 0.0),
                    edge(x1, 8.0, 40.0, eave, ov),
                    edge(x0, 8.0, G, eave, 0.0),
                ],
            )
        };
        job(vec![part(0.0, 10.0, 3.0), part(10.0, 20.0, eave)])
    };
    let next = (10.0, 12.0);
    let cases = [
        ("lower house, none", beside(2.0, 0.5), 9.0),
        (
            "lower, half",
            with_opening(&beside(2.0, 0.5), next, (-0.5, 4.0)),
            9.0,
        ),
        (
            "lower, all",
            with_opening(&beside(2.0, 0.5), next, (-0.5, 8.5)),
            9.0,
        ),
        (
            "higher, half",
            with_opening(&beside(3.5, 0.0), next, (0.0, 4.0)),
            8.0,
        ),
        (
            "higher, y 0 to 3",
            with_opening(&beside(3.5, 0.0), next, (0.0, 3.0)),
            8.0,
        ),
        (
            "higher, y 1 to 3",
            with_opening(&beside(3.5, 0.0), next, (1.0, 3.0)),
            8.0,
        ),
        (
            "higher, all",
            with_opening(&beside(3.5, 0.0), next, (0.0, 8.0)),
            8.0,
        ),
        (
            "one roof, half",
            with_opening(&beside(3.0, 0.0), next, (0.0, 4.0)),
            4.0,
        ),
        (
            "no roof, flush",
            with_opening(&house(0.0), next, (-1.0, 9.0)),
            8.0,
        ),
        (
            "no roof, at the overhang",
            with_opening(&house(0.5), (10.5, 12.0), (-1.0, 9.0)),
            9.0,
        ),
    ];
    let mut bad = Vec::new();
    for (what, plain, metres) in cases {
        let geos = generate_project(&flagged(&plain, &[(0, 1)]));
        let (u, want) = (verges(&uncounted(&geos).0), metres / c);
        if (u - want).abs() > 1e-3 {
            bad.push(format!("{what}: {u:.3} left out, want {want:.3}"));
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

// ------------------------- walls that only share a point (round 3, F2 and F3)

/// Two houses in one outline that touch at (6, 4), without overhang, eaves of
/// 40 degrees at 3 m: the first is 6 x 4 m, a shed of one plane from its south
/// eave to a top edge along y = 4, the second 6 x 4 m from (6, 4) with eaves
/// south and north. Walls 1, the first's east gable, and 6, its north wall,
/// continue and meet at the shared point, but in the outline wall 6 follows
/// wall 5 and is followed by wall 7: no step joins 1 and 6.
///
/// Left out are wall 1's verge, `4 / cos 40` (OR), and wall 6's top edge, 6 m
/// (P). Counted are the three eaves of 6 m, the second's ridge, the first's
/// west verge (OL, `4 / cos 40`) and the second's gables, `2 / cos 40` OL and
/// OR each. It does not matter which corner the outline starts from.
#[test]
fn walls_that_only_share_a_point_leave_out_no_eave() {
    let c = cos(40.0);
    let e = |x: f64, y: f64, pitch: f64| edge(x, y, pitch, 3.0, 0.0);
    let mut walls = vec![
        e(0.0, 0.0, 40.0),
        e(6.0, 0.0, G),
        e(6.0, 4.0, 40.0),
        e(12.0, 4.0, G),
        e(12.0, 8.0, 40.0),
        e(6.0, 8.0, G),
        e(6.0, 4.0, G),
        e(0.0, 4.0, G),
    ];
    walls[1].roof_continues = true;
    walls[6].roof_continues = true;
    let left_out = [("OR", 4.0 / c), ("P", 6.0)];
    let rest = [("T", 18.0), ("F", 6.0), ("OL", 8.0 / c), ("OR", 4.0 / c)];
    let mut bad = Vec::new();
    for start in 0..walls.len() {
        let mut turned = walls.clone();
        turned.rotate_left(start);
        let geos = generate_project(&project(turned));
        for (what, got, want) in [
            ("uncounted", uncounted(&geos).0, &left_out[..]),
            ("counted", counted(&geos), &rest[..]),
        ] {
            let same = got.len() == want.len()
                && (want.iter()).all(|(k, v)| got.get(*k).is_some_and(|g| (g - v).abs() < 1e-4));
            if !same {
                bad.push(format!(
                    "from corner {start}, {what}: {got:.2?}, want {want:.2?}"
                ));
            }
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// A continuing house, a lower one beside it with an opening on the shared line
/// over y -0.5 to 4, and three long houses of `n` bays each: 12 `n` + 20 walls,
/// whose work grows with the square of `n`.
fn near_the_bound(n: u32) -> Project {
    let width = f64::from(3 * n + 3);
    let row = |x0: f64, eave: f64| {
        RoofPart::new(
            format!("at {x0}"),
            vec![
                edge(x0, 0.0, 40.0, eave, 0.5),
                edge(x0 + 10.0, 0.0, G, eave, 0.0),
                edge(x0 + 10.0, 8.0, 40.0, eave, 0.5),
                edge(x0, 8.0, G, eave, 0.0),
            ],
        )
    };
    let bays = |y: f64| {
        let e = |x: f64, y: f64, pitch: f64| edge(x, y, pitch, 3.0, 0.3);
        let mm = |x: f64| (x * 1000.0).round() / 1000.0;
        let mut walls = vec![e(0.0, y, 35.0), e(width, y, G), e(width, y + 10.0, 35.0)];
        for k in (0..n).rev() {
            let x = 3.0 * f64::from(k) + 3.3;
            walls.push(e(mm(x + 1.5), y + 10.0, 35.0));
            walls.push(e(mm(x + 1.5), y + 12.0, G));
            walls.push(e(mm(x), y + 12.0, 35.0));
            walls.push(e(mm(x), y + 10.0, 35.0));
        }
        walls.push(e(0.0, y + 10.0, G));
        RoofPart::new(format!("bays at {y}"), walls)
    };
    let parts = vec![
        row(0.0, 3.0),
        row(10.0, 2.0),
        bays(20.0),
        bays(40.0),
        bays(60.0),
    ];
    with_opening(&job(parts), (10.0, 12.0), (-0.5, 4.0))
}

/// A job that calculates without the flag calculates with it, however near the
/// work bound (`INP-004`) it is. With 110 bays, 1,340 walls, `calc` needs some
/// 215 of its 250 million steps for the roof and for the roof without openings
/// that the objects are measured on. The flag may not cost it another whole
/// roof on top: the first version did, about 284 million, and the job was
/// refused (`too_complex`).
///
/// The verge north of the ridge lies beside no opening, so it is left out
/// whatever becomes of the one beside it: `4.5 / cos 40` (OL).
#[test]
fn a_job_near_the_work_bound_calculates_with_a_continuing_wall_too() {
    let plain = near_the_bound(110);
    if let Err(e) = tectora_core::commands::calc(&plain) {
        panic!("too large a job for this test, refused without the flag: {e:?}");
    }
    let r = tectora_core::commands::calc(&flagged(&plain, &[(0, 1)]));
    let r = r.unwrap_or_else(|e| panic!("the flag alone makes it: {e:?}"));
    let ol = r["uncounted"]["codes"]["OL"].as_f64().expect("a verge");
    assert!((ol - 4.5 / cos(40.0)).abs() < 0.0051, "{ol}");
}
