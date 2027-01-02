//! `MODEL-012`, `GEO-009`: a flat roof turned by a general angle, its corners
//! stored to the millimetre as the tools store them, has the area and the eave
//! it has as drawn, in the price-sheet list and in `calc`: the walls are put
//! back on straight, square lines first (`MODEL-026`).

use tectora_core::Project;
use tectora_core::edit::plain_edge;
use tectora_core::export::{ListOptions, dacad_list};
use tectora_core::geom::Point2;
use tectora_core::model::RoofPart;
use tectora_core::report::calc;

const RECTANGLE: [(f64, f64); 4] = [(0.0, 0.0), (10.0, 0.0), (10.0, 8.0), (0.0, 8.0)];
const L_SHAPE: [(f64, f64); 6] = [
    (0.0, 0.0),
    (12.0, 0.0),
    (12.0, 5.0),
    (7.0, 5.0),
    (7.0, 9.0),
    (0.0, 9.0),
];

/// A name, the corners, the overhang, the area and the eave as the list prints
/// them, and as numbers.
type Case = (
    &'static str,
    &'static [(f64, f64)],
    f64,
    [&'static str; 2],
    [f64; 2],
);

/// A flat roof on walls turned by `deg` round the origin, to millimetres.
fn flat(corners: &[(f64, f64)], overhang: f64, deg: f64) -> Project {
    let (sin, cos) = deg.to_radians().sin_cos();
    let mm = |v: f64| (v * 1000.0).round() / 1000.0;
    let wall = |&(x, y): &(f64, f64)| {
        let at = Point2::new(mm(x * cos - y * sin), mm(x * sin + y * cos));
        plain_edge(at, 40.0, 3.0, overhang)
    };
    let mut p = Project::new("House");
    let edges = corners.iter().map(wall).collect();
    p.parts.push(RoofPart::new("House", edges));
    p.flat_roof = true;
    p
}

/// The rows of the list with the roof's area and its eave, and both figures of
/// `calc`, for the roof by hand: a flat roof is the plan grown by the overhang.
///
/// - 10 x 8 m: 80 m2 and 36 m; with 0.5 m, 11 x 9 = 99 m2 and 40 m.
/// - L, 12 x 5 + 7 x 4: 88 m2 and 42 m; with 0.5 m, 13 x 6 + 8 x 4 = 110 m2
///   and 2 (13 + 10) = 46 m.
#[test]
fn a_turned_flat_roof_lists_the_area_and_the_eave_it_has_as_drawn() {
    let cases: [Case; 4] = [
        (
            "rectangle",
            &RECTANGLE,
            0.0,
            ["80,000", "36,000"],
            [80.0, 36.0],
        ),
        (
            "rectangle, overhang",
            &RECTANGLE,
            0.5,
            ["99,000", "40,000"],
            [99.0, 40.0],
        ),
        ("L", &L_SHAPE, 0.0, ["88,000", "42,000"], [88.0, 42.0]),
        (
            "L, overhang",
            &L_SHAPE,
            0.5,
            ["110,000", "46,000"],
            [110.0, 46.0],
        ),
    ];
    let mut wrong = Vec::new();
    for (name, corners, overhang, [area, eave], [area_is, eave_is]) in cases {
        for deg in [0.0, 17.3, 33.7, 61.9, 123.4, 211.1, 300.7] {
            let p = flat(corners, overhang, deg);
            let text = dacad_list(&p, &ListOptions::new("w", "31.12.2026 10:00"));
            let (covering, line) = (
                format!("Škridla -  {area}m˛"),
                format!("6 Odkvap - {eave}m"),
            );
            let rows: Vec<&str> = (text.lines())
                .filter(|r| r.starts_with("Škridla") || r.contains("Odkvap"))
                .collect();
            if rows != [covering.as_str(), line.as_str()] {
                wrong.push(format!("{name}, {deg} degrees: listed {rows:?}"));
            }
            let c = calc(&p);
            let got = [&c["totals"]["roof_area"], &c["codes"]["T"]].map(|v| v.as_f64().unwrap());
            // To 1e-9: the digits a sum of products of coordinates leaves.
            if (got[0] - area_is).abs() > 1e-9 || (got[1] - eave_is).abs() > 1e-9 {
                wrong.push(format!("{name}, {deg} degrees: calc {got:?}"));
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
