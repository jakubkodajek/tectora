//! The own roof core (`tectora_core::own`, ADR-0013) on the joined path:
//! roofs with objects, several buildings and dormers, where the join
//! (`tectora_roof::join`) and the adapter put the result together. Each
//! expected value is derived by hand in the test's comment; nothing is
//! taken from the own core or from the port.

mod support;
use std::collections::BTreeMap;

use support::*;
use tectora_core::geom::Point2;
use tectora_core::model::Chimney;
use tectora_core::own::generate_project;

/// Line totals by DACAD code.
fn codes(p: &tectora_core::Project) -> BTreeMap<String, f64> {
    let mut out = BTreeMap::new();
    for g in generate_project(p).expect("the own core calculates the roof") {
        for l in &g.lines {
            *out.entry(l.dacad_code().to_string()).or_default() += l.length();
        }
    }
    out.retain(|_, v| *v > 1e-9);
    out
}

/// `p` mirrored in the plane `x = 0`, its walls given the other way round
/// so that the building stays on their left.
fn mirrored(p: &tectora_core::Project) -> tectora_core::Project {
    let mut q = p.clone();
    for part in &mut q.parts {
        let n = part.edges.len();
        let starts: Vec<Point2> = part
            .edges
            .iter()
            .map(|e| Point2::new(-e.start.x, e.start.y))
            .collect();
        let mut edges = Vec::with_capacity(n);
        for i in (0..n).rev() {
            let mut e = part.edges[i].clone();
            e.start = starts[(i + 1) % n];
            edges.push(e);
        }
        part.edges = edges;
    }
    for c in &mut q.chimneys {
        for v in &mut c.corners {
            v.x = -v.x;
        }
    }
    q
}

/// MODEL-019, MODEL-012: the minimal case the mirror property found. A
/// rectangle of 12.6139 by 13.9971 m, eaves at 2 m: south at 13.07° without
/// overhang, east at 10° with 0.3405 m, north a gable, west at 61.71° with
/// 0.5285 m. A chimney turned by about 2.26° stands in the east plane,
/// whose height `2 + (12.9544 - x)·tan 10°` depends on `x` alone.
///
/// Its side from (6.40654, 6.73057) to (6.43904, 7.55263) runs 0.03250 m
/// across the slope, so it rises `0.03250·tan 10° = 5.73 mm` > `FLAT_RISE`
/// (5 mm) over its 0.8227 m: a sloped line, `WS`, and so is the opposite
/// side (the same run in `x`). The two long sides run along the slope: `WS`.
/// So `WS` = 2·0.82270 + 2·1.10060 m (each side's length in space, its plan
/// length with that rise) and no `WV`, mirrored or not. Before, the side
/// was named piece by piece where the join had cut the face under it, and
/// a piece of 0.6821 m rising 4.8 mm was booked `WV` in one pose only.
#[test]
fn a_chimney_side_is_named_by_the_whole_side_in_every_pose() {
    let mut p = project(vec![
        edge(0.0, 0.0, 13.068138057375851, 2.0, 0.0),
        edge(12.613885233748698, 0.0, 10.0, 2.0, 0.3405240774469601),
        edge(12.613885233748698, 13.997112253070878, 90.0, 2.0, 0.0),
        edge(
            0.0,
            13.997112253070878,
            61.70734973678968,
            2.0,
            0.5284673268438655,
        ),
    ]);
    let corners = [
        (6.406539768460695, 6.7305742296908075),
        (6.439041322283245, 7.552628206994844),
        (5.3559652817047105, 7.595449791949916),
        (5.32346372788216, 6.7733958146458795),
    ];
    p.chimneys.push(Chimney {
        corners: corners.iter().map(|&(x, y)| Point2::new(x, y)).collect(),
        height: 9.0,
    });
    let t = tan(10.0);
    // Each side in space: its plan length and its rise in the east plane.
    let side = |i: usize| {
        let ((ax, ay), (bx, by)) = (corners[i], corners[(i + 1) % 4]);
        let run = (bx - ax).hypot(by - ay);
        run.hypot((bx - ax) * t)
    };
    let rise = (corners[1].0 - corners[0].0) * t;
    assert!(rise.abs() > 0.005 && rise.abs() < 0.006, "rise {rise}");
    let ws: f64 = (0..4).map(side).sum();
    for (name, q) in [("as drawn", p.clone()), ("mirrored", mirrored(&p))] {
        let got = codes(&q);
        assert!(
            (got.get("WS").copied().unwrap_or(0.0) - ws).abs() <= 1e-6,
            "{name}: WS {:?}, want {ws}",
            got.get("WS")
        );
        assert!(!got.contains_key("WV"), "{name}: WV {:?}", got.get("WV"));
        assert!(!got.contains_key("WH"), "{name}: WH {:?}", got.get("WH"));
    }
}

/// MODEL-019: a roof window that lies inside a chimney is deducted as if the
/// chimney were not there, like one that lies partly in it. A hip roof of
/// 10 by 6 m at 45° from eaves at 0 without overhang has `60·√2` m²; a
/// chimney over (4, 1) to (5, 2), in the south plane, takes `√2`. A
/// window of 0.3 by 0.3 m (in the roof plane) with its corner at
/// (4.3, 1.3) lies wholly inside the chimney (0.3/√2 up the slope in
/// plan) and takes its `0.09` m² all the same: `59·√2 - 0.09`. So does the
/// same window at (6, 1), clear of the chimney on the south plane.
#[test]
fn a_window_inside_a_chimney_is_deducted_whole() {
    use tectora_core::model::RoofWindow;
    use tectora_core::roof::OpeningKind;
    let mut p = uniform(
        &[(0.0, 0.0), (10.0, 0.0), (10.0, 6.0), (0.0, 6.0)],
        45.0,
        0.0,
        0.0,
    );
    p.chimneys.push(Chimney {
        corners: vec![
            Point2::new(4.0, 1.0),
            Point2::new(5.0, 1.0),
            Point2::new(5.0, 2.0),
            Point2::new(4.0, 2.0),
        ],
        height: 9.0,
    });
    let s = 2f64.sqrt();
    let area = |p: &tectora_core::Project| -> (f64, usize, usize) {
        let geos = generate_project(p).expect("the own core calculates the roof");
        (
            geos.iter().flat_map(|g| &g.faces).map(|f| f.area).sum(),
            geos.iter()
                .flat_map(|g| &g.openings)
                .filter(|o| o.kind == OpeningKind::Window)
                .count(),
            geos.iter().map(|g| g.window_cuts.len()).sum(),
        )
    };
    let window = |x: f64, y: f64| RoofWindow {
        x,
        y,
        width: 0.3,
        height: 0.3,
    };
    for (what, x, y) in [("inside", 4.3, 1.3), ("beside", 6.0, 1.0)] {
        let mut p = p.clone();
        p.windows.push(window(x, y));
        let (a, listed, cuts) = area(&p);
        assert!((a - (59.0 * s - 0.09)).abs() <= 1e-6, "{what}: area {a}");
        assert_eq!((listed, cuts), (1, 1), "{what}: the window");
    }
}

/// A face that such a window and its chimney take more than whole (MODEL-019:
/// what they share counts twice) has one warning, the one that names the
/// window (GEO-005): the south face of a hip roof of 4 x 2 m at 35 degrees,
/// `3 / cos 35 = 3.66` m², under a chimney of 1.58 m² in plan and a window of
/// 1.6 x 1.18 m half in it. The chimney leaves `1.425 / cos 35` = 1.7396 m²;
/// the window, of 1.888, takes no more than that, and is 0.1484 too large.
#[test]
fn a_face_overcut_by_a_window_in_a_chimney_has_one_warning() {
    use tectora_core::check::WarningKind;
    let mut p = uniform(
        &[(0.0, 0.0), (4.0, 0.0), (4.0, 2.0), (0.0, 2.0)],
        35.0,
        0.0,
        0.0,
    );
    let chimney = [(0.9, 0.05), (3.0, 0.05), (3.0, 0.8), (0.9, 0.8)];
    p.chimneys.push(Chimney {
        corners: chimney.map(|(x, y)| Point2::new(x, y)).to_vec(),
        height: 9.0,
    });
    p.windows.push(tectora_core::model::RoofWindow {
        x: 1.2,
        y: 0.1,
        width: 1.6,
        height: 1.18,
    });
    let geos = tectora_core::calc::generate_project(&p);
    let south = geos[0].faces.iter().find(|f| f.edge == 0).unwrap();
    assert!(south.area.abs() < 1e-9, "{}", south.area);
    let left = 1.425 / 35f64.to_radians().cos();
    assert!((geos[0].window_cuts[0].taken - left).abs() < 1e-9);
    let over: Vec<_> = (geos[0].warnings.iter())
        .filter(|w| w.kind == WarningKind::CutExceedsFace)
        .map(|w| {
            assert!((w.value - (1.888 - left)).abs() < 1e-9, "{w:?}");
            (w.edges.clone(), w.item)
        })
        .collect();
    assert_eq!(over, [(vec![0], Some(0))]);
}

/// A stored window that lies partly in a chimney or an opening is deducted
/// as if the object were not there (MODEL-019), so what the two share is off
/// the roof twice, as the price-sheet list books it (GEO-009). The hip roof
/// of 10 by 6 m at 45° has `60·√2` m², the chimney over (4, 1) to (5, 2)
/// takes `√2`, and a window 0.6 m wide and `0.5·√2` m up the slope (0.5 m in
/// plan) takes `0.3·√2` whichever half of it is in the chimney: `58.7·√2` m².
/// Before, the window with its corner on the roof took `0.15·√2` and the one
/// with its corner in the chimney nothing.
#[test]
fn a_window_partly_in_a_chimney_or_an_opening_is_deducted_whole() {
    use tectora_core::roof::OpeningKind;
    let s = 2f64.sqrt();
    let square: Vec<Point2> = [(4.0, 1.0), (5.0, 1.0), (5.0, 2.0), (4.0, 2.0)]
        .map(|(x, y)| Point2::new(x, y))
        .to_vec();
    let block = Chimney {
        corners: square,
        height: 9.0,
    };
    for (what, x) in [("corner on the roof", 3.7), ("corner in the object", 4.7)] {
        for chimney in [true, false] {
            let mut p = uniform(
                &[(0.0, 0.0), (10.0, 0.0), (10.0, 6.0), (0.0, 6.0)],
                45.0,
                0.0,
                0.0,
            );
            if chimney {
                p.chimneys.push(block.clone());
            } else {
                p.roof_openings.push(block.clone());
            }
            p.windows.push(tectora_core::model::RoofWindow {
                x,
                y: 1.2,
                width: 0.6,
                height: 0.5 * s,
            });
            let geos = generate_project(&p).expect("the own core calculates the roof");
            let area: f64 = geos[0].faces.iter().map(|f| f.area).sum();
            assert!((area - 58.7 * s).abs() <= 1e-6, "{what}: {area}");
            let windows: Vec<f64> = (geos[0].openings.iter())
                .filter(|o| o.kind == OpeningKind::Window)
                .map(|o| o.area)
                .collect();
            assert_eq!(windows.len(), 1, "{what}: {windows:?}");
            assert!((windows[0] - 0.3 * s).abs() <= 1e-6, "{what}: {windows:?}");
            let cut = &geos[0].window_cuts[0];
            assert!((cut.taken - 0.3 * s).abs() <= 1e-6, "{what}: {cut:?}");
        }
    }
}

/// The T-shaped house of `figure_cases.rs` (`t_house`): a house of 15 by
/// 5 m (y 2.5 to 7.5) with eaves north and south at 40° and 5 m, gables
/// east and west, and a wing of 5 by 2.5 m in front (x 5 to 10) with its
/// eave at `front` and gables; every overhang 0.5 m.
fn t_house(front: f64) -> tectora_core::Project {
    let pts = [
        (5.0, 0.0),
        (10.0, 0.0),
        (10.0, 2.5),
        (15.0, 2.5),
        (15.0, 7.5),
        (0.0, 7.5),
        (0.0, 2.5),
        (5.0, 2.5),
    ];
    project(
        pts.iter()
            .enumerate()
            .map(|(i, &(x, y))| {
                edge(
                    x,
                    y,
                    if i % 2 == 1 { 90.0 } else { 40.0 },
                    if i == 0 { front } else { 5.0 },
                    0.5,
                )
            })
            .collect(),
    )
}

/// MODEL-017: on `t_house(2.9)` the wing's plane, `2.9 + (y + 0.5)·tan 40°`,
/// lies under the house's south overhang, `5 + (y - 2)·tan 40°`, by
/// `5 - 2.9 - 2.5·tan 40° = 2.3 mm` (1.8 mm square to them): one plane as
/// drawn. The wing stops at the house's eave line y = 2, which is no line
/// there; the house overhang roofs the strip over it once.
///
/// Plan: the house's eave outline 16 by 6 m (96 m²) and the wing's from
/// y = -0.5 to 2 over x 4.5 to 10.5 (15 m²): area `111 / cos 40°`. Eaves:
/// the wing's 6 m, the house's north 16 m and south 5 + 5 m beside the
/// wing; no `WV`. Verges: the wing's two of plan 2.5 m rising
/// `2.5·tan 40°` and the house's four of plan 3 m (eave line to ridge).
/// Two faces: the wing goes on in the house's front plane (MODEL-011,
/// MODEL-027). With the wing's eave at 2.0 its plane is 0.9 m below the
/// overhang: it runs under it to the wall (`WV` 6 m along the wall line
/// over x 4.5 to 10.5), both surfaces count (`114 / cos 40°`) and the
/// house's south eave is 16 m. A chimney on the ridge only adds its own
/// lines either way.
#[test]
fn a_wing_plane_millimetres_under_the_house_overhang_is_one_plane_with_it() {
    let (t, c) = (tan(40.0), cos(40.0));
    let total = |p: &tectora_core::Project| -> (f64, usize) {
        let geos = generate_project(p).expect("the own core calculates the roof");
        (
            geos.iter().flat_map(|g| &g.faces).map(|f| f.area).sum(),
            geos.iter().map(|g| g.faces.len()).sum(),
        )
    };
    let verges = 2.0 * 2.5f64.hypot(2.5 * t) + 4.0 * 3.0f64.hypot(3.0 * t);
    let near = |what: &str, got: Option<&f64>, want: f64| {
        let got = got.copied().unwrap_or(0.0);
        assert!((got - want).abs() <= 1e-6, "{what}: {got}, want {want}");
    };
    let drawn = t_house(2.9);
    let got = codes(&drawn);
    near("2.9: T", got.get("T"), 6.0 + 16.0 + 10.0);
    near("2.9: WV", got.get("WV"), 0.0);
    near("2.9: OL + OR", Some(&(got["OL"] + got["OR"])), verges);
    near("2.9: F", got.get("F"), 16.0);
    let (area, faces) = total(&drawn);
    near("2.9: area", Some(&area), 111.0 / c);
    assert_eq!(faces, 2);
    let under = t_house(2.0);
    let got = codes(&under);
    near("2.0: T", got.get("T"), 6.0 + 16.0 + 16.0);
    near("2.0: WV", got.get("WV"), 6.0);
    near("2.0: area", Some(&total(&under).0), 114.0 / c);
    // With a chimney 0.6 m square across the ridge the roof's own lines
    // stay: the ridge loses 0.6 m, and nothing else changes but the
    // chimney's two `WV` and four `WS`.
    for front in [2.9, 2.0] {
        let mut p = t_house(front);
        p.chimneys.push(Chimney {
            corners: vec![
                Point2::new(12.0, 4.7),
                Point2::new(12.6, 4.7),
                Point2::new(12.6, 5.3),
                Point2::new(12.0, 5.3),
            ],
            height: 9.0,
        });
        let (bare, with) = (codes(&t_house(front)), codes(&p));
        for code in ["T", "OL", "OR", "WH"] {
            near(
                &format!("{front} with the chimney: {code}"),
                with.get(code),
                bare.get(code).copied().unwrap_or(0.0),
            );
        }
        near(&format!("{front}: F"), with.get("F"), 16.0 - 0.6);
        near(
            &format!("{front}: WV"),
            with.get("WV"),
            bare.get("WV").copied().unwrap_or(0.0) + 1.2,
        );
        near(&format!("{front}: WS"), with.get("WS"), 4.0 * 0.3 / c);
    }
}

/// MODEL-018: a house A of 10 by 6 m, eaves south and north at 45° and
/// 4 m with 0.3 m overhang, gables east and west; and a wing B of 5 by
/// 6 m (x 3 to 8) north of it, its south wall on A's north wall line
/// y = 6, its eaves south, east and west at 45° and `h` with 0.5 m
/// overhang, a gable north. A's north plane is `4 + (6.3 - y)`, B's
/// south plane `h + (y - 5.5)`: they meet at `y = 7.9 - h / 2`.
///
/// With `h = 3.796` that is y = 6.002, 2 mm beyond A's wall, at
/// z = 4.298; B's plane is at 4.296 on the wall line, 2.8 mm from that
/// line in space. The strip of B under A's overhang between them is
/// narrower than drawn: A ends on B's roof in a gutter, where B's hips
/// (from its eave corners (2.5, 5.5) and (8.5, 5.5) at 45°) are at that
/// height, x = 2.5 + 0.502 to 8.5 - 0.502: `S` = 4.996 m and no `WH`.
/// B's south face is the triangle from that gutter to its hips' meeting
/// point (5.5, 8.5): `4.996 · 2.498 / 2 · √2` m². With `h = 3.788` the
/// two lie 6 mm apart in plan and in height (y = 6.006, z = 4.294 and
/// 4.288): built as drawn, the gutter from x = 2.5 + 0.506 to
/// 8.5 - 0.506 (4.988 m) and B's rear abutment on A's wall of 5 m.
#[test]
fn a_gutter_millimetres_beside_a_rear_abutment_is_one_line() {
    use tectora_core::RoofPart;
    let job = |h: f64| {
        let mut p = tectora_core::Project::new("side by side");
        let part = |name: &str, edges| RoofPart {
            height: None,
            drawn_to: 0.0,
            name: name.into(),
            edges,
        };
        p.parts.push(part(
            "A",
            vec![
                edge(0.0, 0.0, 45.0, 4.0, 0.3),
                edge(10.0, 0.0, 90.0, 4.0, 0.3),
                edge(10.0, 6.0, 45.0, 4.0, 0.3),
                edge(0.0, 6.0, 90.0, 4.0, 0.3),
            ],
        ));
        p.parts.push(part(
            "B",
            vec![
                edge(3.0, 6.0, 45.0, h, 0.5),
                edge(8.0, 6.0, 45.0, h, 0.5),
                edge(8.0, 12.0, 90.0, h, 0.0),
                edge(3.0, 12.0, 45.0, h, 0.5),
            ],
        ));
        p
    };
    let near = |what: &str, got: Option<&f64>, want: f64| {
        let got = got.copied().unwrap_or(0.0);
        assert!((got - want).abs() <= 1e-6, "{what}: {got}, want {want}");
    };
    let close = job(3.796);
    let got = codes(&close);
    near("2 mm: S", got.get("S"), 4.996);
    near("2 mm: WH", got.get("WH"), 0.0);
    let geos = generate_project(&close).expect("the own core calculates the roof");
    let south: f64 = geos[1]
        .faces
        .iter()
        .filter(|f| f.edge == 0)
        .map(|f| f.area)
        .sum();
    near(
        "2 mm: B's south face",
        Some(&south),
        4.996 * 2.498 / 2.0 * 2f64.sqrt(),
    );
    let apart = codes(&job(3.788));
    near("6 mm: S", apart.get("S"), 6.0 - 2.0 * 0.506);
    near("6 mm: WH", apart.get("WH"), 5.0);
}

/// MODEL-025: a face is reported with the wall it rises from, also where
/// two walls in line share its plane. A house 10 × 6 m, eaves at 3 m and
/// 30°, no overhang, with a notch 2 m wide and 1 m deep in its front:
/// walls 1 (x 0..4) and 5 (x 6..10) stand on y = 0, wall 3 at the back of
/// the notch on y = 1, the notch's sides and the ends are gables. Walls 1
/// and 5 have one plane, `z = 3 + y·tan 30°`; wall 3's plane lies
/// `tan 30°` below it, parallel, so beside the notch the front plane ends
/// in a step on x = 4 and x = 6 and the ridge with the back plane runs at
/// y = 3. The front plane is two faces, each 4 m by 3 m in plan,
/// 12 / cos 30° = 13.8564 m² each: the one over x 0..4 is wall 1's, the
/// one over x 6..10 is wall 5's, as the breakdown names them.
#[test]
fn a_plane_two_walls_in_line_share_names_each_face_by_its_own_wall() {
    let mut p = tectora_core::Project::new("notch");
    p.parts.push(tectora_core::RoofPart {
        height: None,
        drawn_to: 0.0,
        name: "A".into(),
        edges: vec![
            edge(0.0, 0.0, 30.0, 3.0, 0.0),
            edge(4.0, 0.0, 90.0, 3.0, 0.0),
            edge(4.0, 1.0, 30.0, 3.0, 0.0),
            edge(6.0, 1.0, 90.0, 3.0, 0.0),
            edge(6.0, 0.0, 30.0, 3.0, 0.0),
            edge(10.0, 0.0, 90.0, 3.0, 0.0),
            edge(10.0, 6.0, 30.0, 3.0, 0.0),
            edge(0.0, 6.0, 90.0, 3.0, 0.0),
        ],
    });
    let want = 12.0 / 30f64.to_radians().cos();
    let geos = generate_project(&p).expect("the own core calculates the roof");
    let front: Vec<(usize, f64, f64, f64)> = geos[0]
        .faces
        .iter()
        .filter(|f| f.polygon.iter().all(|v| v[1] <= 3.0 + 1e-9))
        .filter(|f| f.polygon.iter().any(|v| v[1].abs() <= 1e-9))
        .map(|f| {
            let xs = f.polygon.iter().map(|v| v[0]);
            let lo = xs.clone().fold(f64::MAX, f64::min);
            let hi = xs.fold(f64::MIN, f64::max);
            (f.edge, lo, hi, f.area)
        })
        .collect();
    assert_eq!(front.len(), 2, "{front:?}");
    for (edge, lo, hi, area) in front {
        assert!((area - want).abs() <= 1e-6, "{edge}: {area}, want {want}");
        let wall = if hi <= 4.0 + 1e-9 { 0 } else { 4 };
        assert!(lo >= 6.0 - 1e-9 || hi <= 4.0 + 1e-9, "{lo}..{hi}");
        assert_eq!(edge, wall, "the face over x {lo}..{hi}");
    }
}

/// The sloped area of a roof by the own core, with what its objects take
/// off deducted.
fn total_area(p: &tectora_core::Project) -> f64 {
    generate_project(p)
        .expect("the own core calculates the roof")
        .iter()
        .flat_map(|g| &g.faces)
        .map(|f| f.area)
        .sum()
}

/// MODEL-020: a shed dormer at the pitch of the roof it stands on never
/// meets that roof, and its roof ends with an upright face at the host's
/// eave outline instead of running on past the ridge.
/// The house is 10.8 x 8.41 m, every plane at 15 degrees from 4.2 m,
/// overhangs 0.9 south and 0.3 elsewhere; the east gable's half-hip at
/// 5.96 m lies above the ridge (4.2 + 4.805 tan 15 = 5.49 m) and changes
/// nothing. The dormer's front runs from (4.48, 2) to (6.84, 2), its eave
/// at 5.18 m, its cheeks gables with a 0.2 m overhang: its plane is the
/// south plane 0.20 m higher, so it lies above every plane of the house
/// and runs back to the north eave line, y = 8.71. Its face is 2.76 x 6.71
/// m of plan at 15 degrees; the house loses what lies within the dormer's
/// walls, 2.36 x 6.71 m of plan at 15 degrees (its roof under the cheeks'
/// overhangs stays). The roof grows by 0.4 x 6.71 / cos 15 = 2.7787 m².
#[test]
fn a_dormer_parallel_to_its_roof_ends_at_the_host_outline() {
    let (house, with) = shed_on_the_south_plane(15.0);
    let grown = total_area(&with) - total_area(&house);
    let want = 0.4 * 6.71 / 15f64.to_radians().cos();
    assert!((grown - want).abs() < 1e-6, "grown by {grown}, want {want}");
}

/// The house of `a_dormer_parallel_to_its_roof_ends_at_the_host_outline`
/// without and with its shed dormer, the dormer's face at `pitch` degrees.
fn shed_on_the_south_plane(pitch: f64) -> (tectora_core::Project, tectora_core::Project) {
    let mut gable = edge(10.8, 0.0, 90.0, 4.2, 0.3);
    gable.half_hip = Some(tectora_core::model::HalfHip {
        height: 5.96,
        pitch_deg: 45.0,
    });
    let house = project(vec![
        edge(0.0, 0.0, 15.0, 4.2, 0.9),
        gable,
        edge(10.8, 8.41, 15.0, 4.2, 0.3),
        edge(0.0, 8.41, 15.0, 4.2, 0.3),
    ]);
    let mut d = tectora_core::edit::dormers::default_params(
        tectora_core::edit::dormers::DormerKind::Shed,
        Point2::new(4.48, 2.0),
        0.0,
        5.18,
    );
    d.width = 2.36;
    d.front_pitch_deg = pitch;
    d.side_overhang = 0.2;
    let mut with = house.clone();
    with.dormers
        .push(tectora_core::edit::dormers::build_dormer(&d));
    (house, with)
}

/// How much the shed dormer of `shed_on_the_south_plane(pitch)` adds to the
/// roof, by hand, for a pitch a little below the host's 15 degrees: the
/// dormer's face descends towards the south plane by `tan 15 - tan pitch`
/// per metre back, from 0.203 m above it at its front (see
/// `a_dormer_parallel_to_its_roof_ends_at_the_host_outline`), so it would
/// meet that plane `0.203 / (tan 15 - tan pitch)` m behind its front:
/// 51.7 m at 14.79 degrees, 54.3 m at 14.8, 1085 m at 14.99, never at 15,
/// in every case behind the north eave line 6.71 m back. So its roof ends at the eave outline as at 15 degrees: a
/// face of 2.76 x 6.71 m of plan at `pitch`, the house losing 2.36 x 6.71
/// m of plan at 15 degrees.
fn shed_grows_by(pitch: f64) -> f64 {
    6.71 * (2.76 / pitch.to_radians().cos() - 2.36 / 15f64.to_radians().cos())
}

/// MODEL-020, MODEL-012: a dormer that comes down to its host plane only
/// far behind the host's eave outline ends at that outline wherever the
/// job lies. The house and dormer of
/// `a_dormer_parallel_to_its_roof_ends_at_the_host_outline` at 14.8
/// degrees, at the origin and moved by (100, 100) and (1000, 0): before,
/// the moved job ran on to where it met the plane, 54 m behind, and grew
/// by 138.6 m² instead of 2.76 m².
#[test]
fn a_dormer_ends_at_the_host_outline_wherever_the_job_lies() {
    let want = shed_grows_by(14.8);
    // By hand: 6.71 x (2.76 / cos 14.8 - 2.36 / cos 15) = 2.7609 m².
    assert!((want - 2.7609).abs() < 1e-4, "{want}");
    for (dx, dy) in [(0.0, 0.0), (100.0, 100.0), (1000.0, 0.0), (-350.0, 720.0)] {
        let (house, with) = shed_on_the_south_plane(14.8);
        let (house, with) = (moved(&house, dx, dy), moved(&with, dx, dy));
        let grown = total_area(&with) - total_area(&house);
        assert!(
            (grown - want).abs() < 1e-6,
            "moved by ({dx}, {dy}): grown by {grown}, want {want}"
        );
    }
}

/// MODEL-020: what the dormer adds is continuous in its pitch: at 14.79,
/// 14.80, 14.99 and 15.00 degrees it ends at the host's eave outline
/// (`shed_grows_by`); before, 14.79 degrees ran on 51.7 m behind its front
/// and grew by 131.2 m² against 2.76 m² at 14.80.
#[test]
fn what_a_dormer_adds_is_continuous_in_its_pitch() {
    for (pitch, by_hand) in [
        (14.79, 2.759_999),
        (14.80, 2.760_882),
        (14.99, 2.777_785),
        (15.00, 2.778_681),
    ] {
        let want = shed_grows_by(pitch);
        assert!((want - by_hand).abs() < 1e-6, "{pitch}: {want}");
        let (house, with) = shed_on_the_south_plane(pitch);
        let grown = total_area(&with) - total_area(&house);
        assert!(
            (grown - want).abs() < 1e-6,
            "at {pitch} degrees: grown by {grown}, want {want}"
        );
    }
}

/// A job put in another pose.
type Pose = fn(&tectora_core::Project) -> tectora_core::Project;

/// MODEL-020, MODEL-012: the dormer of
/// `a_dormer_ends_at_the_host_outline_wherever_the_job_lies` adds the same
/// turned by 37 degrees about (3, -2), mirrored, and both.
#[test]
fn a_dormer_ends_at_the_host_outline_in_every_pose() {
    let want = shed_grows_by(14.8);
    let (house, with) = shed_on_the_south_plane(14.8);
    let poses: [(&str, Pose); 3] = [
        ("turned", |p| turned(p, 37.0)),
        ("mirrored", mirrored_with_dormers),
        ("turned and mirrored", |p| {
            turned(&mirrored_with_dormers(p), 37.0)
        }),
    ];
    for (name, pose) in poses {
        let grown = total_area(&pose(&with)) - total_area(&pose(&house));
        assert!(
            (grown - want).abs() < 1e-6,
            "{name}: grown by {grown}, want {want}"
        );
    }
}

/// `p` moved by `(dx, dy)`, its dormers with it.
fn moved(p: &tectora_core::Project, dx: f64, dy: f64) -> tectora_core::Project {
    posed(p, |v| Point2::new(v.x + dx, v.y + dy), |a| a)
}

/// `p` turned by `deg` degrees about (3, -2), its dormers with it.
fn turned(p: &tectora_core::Project, deg: f64) -> tectora_core::Project {
    let (s, c) = deg.to_radians().sin_cos();
    posed(
        p,
        |v| {
            let (x, y) = (v.x - 3.0, v.y + 2.0);
            Point2::new(3.0 + c * x - s * y, -2.0 + s * x + c * y)
        },
        |a| a + deg.to_radians(),
    )
}

/// `p` mirrored in the plane `x = 0`, the walls of its buildings and the
/// chains of its dormers given the other way round so that the roof stays
/// on their left.
fn mirrored_with_dormers(p: &tectora_core::Project) -> tectora_core::Project {
    let mut q = posed(p, |v| Point2::new(-v.x, v.y), |a| std::f64::consts::PI - a);
    for part in &mut q.parts {
        let n = part.edges.len();
        let starts: Vec<Point2> = part.edges.iter().map(|e| e.start).collect();
        part.edges = (0..n)
            .rev()
            .map(|i| {
                let mut e = part.edges[i].clone();
                e.start = starts[(i + 1) % n];
                e.direction_rad = e.direction_rad.map(|a| a + std::f64::consts::PI);
                e
            })
            .collect();
    }
    for d in &mut q.dormers {
        let n = d.edges.len();
        let ends: Vec<Point2> = (0..n)
            .map(|i| d.edges.get(i + 1).map_or(d.end, |e| e.start))
            .collect();
        let first = d.edges[0].start;
        d.edges = (0..n)
            .rev()
            .map(|i| {
                let mut e = d.edges[i].clone();
                e.start = ends[i];
                e.direction_rad = e.direction_rad.map(|a| a + std::f64::consts::PI);
                e
            })
            .collect();
        d.end = first;
    }
    q
}

/// `p` with every point taken by `f` and every wall direction by `dir`.
fn posed(
    p: &tectora_core::Project,
    f: impl Fn(Point2) -> Point2,
    dir: impl Fn(f64) -> f64,
) -> tectora_core::Project {
    let mut q = p.clone();
    for e in q.parts.iter_mut().flat_map(|part| &mut part.edges) {
        e.start = f(e.start);
        e.direction_rad = e.direction_rad.map(&dir);
    }
    for c in &mut q.chimneys {
        for v in &mut c.corners {
            *v = f(*v);
        }
    }
    for d in &mut q.dormers {
        for e in &mut d.edges {
            e.start = f(e.start);
            e.direction_rad = e.direction_rad.map(&dir);
        }
        d.end = f(d.end);
    }
    q
}

/// MODEL-020: a gable dormer whose valleys with the roof run parallel to
/// its ridge never closes; it ends with an upright face at the host's eave
/// outline.
/// The house is 10.18 x 10.8 m, its south, east and north planes at 15
/// degrees from 6 m with a 0.5 m overhang (the west gable's half-hip is far
/// from the dormer). The dormer's front is a gable from (7, 2.5) to
/// (9.4, 2.5), its cheeks planes at 45 degrees from 6.3 m rising to a
/// ridge on x = 8.2 that runs north. It stands on the east plane
/// `z = 6 + (10.68 - x) tan 15`, which its west cheek plane
/// `z = 6.3 + (x - 7)` meets on x = 9.5617 / 1.2679 = 7.5411 and its east
/// one `z = 6.3 + (9.4 - x)` on x = 6.8383 / 0.7321 = 9.3413: between them
/// the dormer stands above every plane of the house, from y = 2.5 to the
/// north eave line, y = 11.3. Its faces are 1.8002 x 8.8 m of plan at 45
/// degrees; the house loses the same plan at 15 degrees. The roof grows by
/// 1.8002 x 8.8 x (sqrt 2 - 1 / cos 15) = 6.0031 m².
#[test]
fn a_dormer_whose_valleys_never_close_ends_at_the_host_outline() {
    let mut e0 = edge(0.0, 0.0, 15.0, 6.0, 0.5);
    e0.breaks.push(tectora_core::model::PitchBreak {
        height: 7.31,
        pitch_deg: 15.0,
    });
    let mut e3 = edge(0.0, 10.8, 90.0, 6.0, 0.5);
    e3.half_hip = Some(tectora_core::model::HalfHip {
        height: 7.7,
        pitch_deg: 60.0,
    });
    let mut p = project(vec![
        e0,
        edge(10.18, 0.0, 15.0, 6.0, 0.5),
        edge(10.18, 10.8, 15.0, 6.0, 0.5),
        e3,
    ]);
    let bare = total_area(&p);
    let wall = |x: f64, pitch: f64, dir: Option<f64>| {
        let mut e = edge(x, 2.5, pitch, 6.3, 0.0);
        e.direction_rad = dir;
        e
    };
    p.dormers.push(tectora_core::Dormer {
        edges: vec![
            wall(7.0, 45.0, Some(3.0 * std::f64::consts::FRAC_PI_2)),
            wall(7.0, 90.0, None),
            wall(9.4, 45.0, Some(std::f64::consts::FRAC_PI_2)),
        ],
        end: Point2::new(9.4, 2.5),
        host_wall: None,
    });
    let t = 15f64.to_radians().tan();
    let (west, east) = ((6.7 + 10.68 * t) / (1.0 + t), (9.7 - 10.68 * t) / (1.0 - t));
    let want = (east - west) * 8.8 * (2f64.sqrt() - 1.0 / 15f64.to_radians().cos());
    let grown = total_area(&p) - bare;
    assert!((grown - want).abs() < 1e-6, "grown by {grown}, want {want}");
}

/// A hip roof of 10 x 9 m, every plane at 35 degrees from 3 m without
/// overhang, with two gable dormers 2 m wide (cheeks at 45 degrees, eaves
/// at `h`, upright fronts on `y = y0`), the second `overlap` m over the
/// first: the first's left cheek on `x = x0`, the second's on
/// `x = x0 + 2 - overlap`; with `swapped` the second is given first.
fn two_dormers_side_by_side(
    x0: f64,
    y0: f64,
    h: f64,
    overlap: f64,
    swapped: bool,
) -> tectora_core::Project {
    let mut p = project(vec![
        edge(0.0, 0.0, 35.0, 3.0, 0.0),
        edge(10.0, 0.0, 35.0, 3.0, 0.0),
        edge(10.0, 9.0, 35.0, 3.0, 0.0),
        edge(0.0, 9.0, 35.0, 3.0, 0.0),
    ]);
    let dormer = |x: f64| {
        let mut d = tectora_core::edit::dormers::default_params(
            tectora_core::edit::dormers::DormerKind::Gable,
            Point2::new(x, y0),
            0.0,
            h,
        );
        d.width = 2.0;
        d.pitch_deg = 45.0;
        tectora_core::edit::dormers::build_dormer(&d)
    };
    let (a, b) = (dormer(x0), dormer(x0 + 2.0 - overlap));
    p.dormers = if swapped { vec![b, a] } else { vec![a, b] };
    p
}

/// The plan area of an outline.
fn plan_area(ring: &[Point2]) -> f64 {
    let n = ring.len();
    (0..n)
        .map(|i| {
            let (a, b) = (ring[i], ring[(i + 1) % n]);
            a.x * b.y - b.x * a.y
        })
        .sum::<f64>()
        .abs()
        / 2.0
}

/// MODEL-025 (MATH-005): a dormer's footprint is the plan it takes of the
/// roof the dormers before it left, also where it stands over an earlier
/// one. A gable house of 10 x 9 m at 35 degrees from 3 m (t = tan 35), its
/// south plane `z = 3 + y t`; shed dormers at 15 degrees (s = tan 15),
/// cheeks upright: A from x = 4 to 5 on y = 1 with its eave at 4 m, B from
/// x = 3.5 to 5.5 on y = 0.8 at 4.3 m. A shed from `y0` at `h` meets the
/// south plane on `y = (h - 3 - y0 s) / (t - s)`: A takes the rectangle
/// `1 x (yA - 1)`, B `2 x (yB - 0.8)`, which holds A's (B's roof lies
/// above A's: 0.3 + 0.2 s higher). Given A first, B takes its rectangle
/// less A's, a frame round it: no footprint holds more than that frame
/// (it comes in pieces, for an outline has no hole), and together they
/// cover B's rectangle. Given B first, A takes nothing more. Before, B's
/// footprint was its whole rectangle, A's plan included.
#[test]
fn footprints_of_a_dormer_over_an_earlier_one_are_the_plan_it_takes() {
    use tectora_core::edit::dormers::{DormerKind, build_dormer, default_params};
    let house = project(vec![
        edge(0.0, 0.0, 35.0, 3.0, 0.0),
        edge(10.0, 0.0, 90.0, 3.0, 0.0),
        edge(10.0, 9.0, 35.0, 3.0, 0.0),
        edge(0.0, 9.0, 90.0, 3.0, 0.0),
    ]);
    let shed = |x: f64, y: f64, width: f64, h: f64| {
        let mut d = default_params(DormerKind::Shed, Point2::new(x, y), 0.0, h);
        d.width = width;
        d.front_pitch_deg = 15.0;
        build_dormer(&d)
    };
    let (a, b) = (shed(4.0, 1.0, 1.0, 4.0), shed(3.5, 0.8, 2.0, 4.3));
    let (t, s) = (35f64.to_radians().tan(), 15f64.to_radians().tan());
    let meets = |y0: f64, h: f64| (h - 3.0 - y0 * s) / (t - s);
    let plan_a = 1.0 * (meets(1.0, 4.0) - 1.0);
    let plan_b = 2.0 * (meets(0.8, 4.3) - 0.8);
    let frame = plan_b - plan_a;
    for (first, second, name) in [(&a, &b, "A, B"), (&b, &a, "B, A")] {
        let mut p = house.clone();
        p.dormers = vec![first.clone(), second.clone()];
        let g = generate_project(&p).expect("the own core calculates the roof");
        let areas: Vec<f64> = g
            .iter()
            .flat_map(|g| &g.footprints)
            .map(|r| plan_area(r))
            .collect();
        let total: f64 = areas.iter().sum();
        assert!(
            (total - plan_b).abs() < 1e-6,
            "{name}: {areas:?}, together {total}, want {plan_b}"
        );
        if name == "A, B" {
            for &x in &areas {
                assert!(
                    x <= plan_a.max(frame) + 1e-6,
                    "{name}: a footprint of {x} in {areas:?}; A {plan_a}, frame {frame}"
                );
            }
            assert!(
                areas.iter().any(|x| (x - plan_a).abs() < 1e-6),
                "{name}: {areas:?}, A {plan_a}"
            );
        } else {
            assert_eq!(areas.len(), 1, "{name}: {areas:?}");
        }
    }
}

/// MODEL-020, MODEL-025: a dormer's footprint is the plan it takes of the
/// roof the dormers before it left, in either order. The roof of
/// `two_dormers_side_by_side` is the south plane `z = 3 + y tan 35` under
/// the dormers. A dormer's cheek planes `z = h + u` (`u` in from its
/// cheek) come down to it on `y1 = (h - 3) / tan 35` at the cheeks and
/// `y2 = (h - 2) / tan 35` under the ridge, 1 m in: its footprint is the
/// pentagon from its front `y0` to those valleys, `2 (y1 - y0) + (y2 - y1)`
/// m². Where two overlap by `o`, the second takes the pentagon less the
/// strip `o` wide the first took: `o (y1 - y0)` up to its eaves, and above
/// them under the lower of the two valleys, which cross in the middle of
/// the strip, two triangles of `o / 2` by `(o / 2)(y2 - y1)`:
/// `o (y1 - y0) + (o / 2)² (y2 - y1)`. Each footprint is one outline
/// without a corner where it turns back. Before, given second, a dormer's
/// footprint ran round a piece of the roof it left (3.37 m² for 1.98 m²)
/// or came in two pieces.
#[test]
fn footprints_of_dormers_side_by_side_are_their_plan_in_either_order() {
    let t = 35f64.to_radians().tan();
    for (x0, y0, h, o) in [(1.648, 0.924, 3.84, 0.001), (2.138, 1.113, 4.153, 0.001)] {
        let (y1, y2) = ((h - 3.0) / t, (h - 2.0) / t);
        let whole = 2.0 * (y1 - y0) + (y2 - y1);
        let less = whole - (o * (y1 - y0) + (o / 2.0).powi(2) * (y2 - y1));
        for swapped in [false, true] {
            let p = two_dormers_side_by_side(x0, y0, h, o, swapped);
            let g = generate_project(&p).expect("the own core calculates the roof");
            let rings: Vec<&Vec<Point2>> = g.iter().flat_map(|g| &g.footprints).collect();
            let got: Vec<f64> = rings.iter().map(|r| plan_area(r)).collect();
            let at = format!("x0 {x0}, swapped {swapped}: {got:?}, want {whole} and {less}");
            assert_eq!(got.len(), 2, "{at}");
            assert!((got[0] - whole).abs() < 1e-6, "{at}");
            assert!((got[1] - less).abs() < 1e-6, "{at}");
            for r in rings {
                let n = r.len();
                for i in 0..n {
                    let (a, b, c) = (r[(i + n - 1) % n], r[i], r[(i + 1) % n]);
                    let (u, v) = ((b.x - a.x, b.y - a.y), (c.x - b.x, c.y - b.y));
                    let turns_back = (u.0 * v.1 - u.1 * v.0).abs()
                        <= 1e-6 * a.distance(b) * b.distance(c)
                        && u.0 * v.0 + u.1 * v.1 < 0.0;
                    assert!(!turns_back, "{at}: the outline turns back at {b:?}");
                }
            }
        }
    }
}

/// MODEL-020: a dormer that hangs past its building's side has roof only
/// along the lines (in its run) that pass over the eave outline; beside
/// the building it has none. A house of 10 x 9 m with gable ends, its
/// planes at 35 degrees from 3 m without overhang; a gable dormer from
/// x = 8.6 to 10.6 on y = 1, cheeks at 45 degrees from 4 m, its ridge on
/// x = 9.6. It stands on the south plane `z = 3 + y tan 35`, down to which
/// its cheek planes come on `y1 = 1 / tan 35` at the cheeks and
/// `y2 = 2 / tan 35` under the ridge: the pentagon `2 (y1 - 1) + (y2 - y1)`
/// of plan. What lies beyond the gable end, x > 10, `0.6 (y1 - 1)` below
/// the eaves and `0.6 x 0.6 (y2 - y1) / 2` under the valley, is beside the
/// building and gets no roof; the rest is roofed at 45 degrees and taken
/// from the house at 35. Before (9430179c) the dormer's faces covered the
/// whole pentagon, the part beside the house too.
#[test]
fn a_dormer_hanging_past_the_side_ends_where_its_other_cheek_leaves_the_outline() {
    let house = project(vec![
        edge(0.0, 0.0, 35.0, 3.0, 0.0),
        edge(10.0, 0.0, 90.0, 3.0, 0.0),
        edge(10.0, 9.0, 35.0, 3.0, 0.0),
        edge(0.0, 9.0, 90.0, 3.0, 0.0),
    ]);
    let mut with = house.clone();
    let mut d = tectora_core::edit::dormers::default_params(
        tectora_core::edit::dormers::DormerKind::Gable,
        Point2::new(8.6, 1.0),
        0.0,
        4.0,
    );
    d.width = 2.0;
    d.pitch_deg = 45.0;
    with.dormers
        .push(tectora_core::edit::dormers::build_dormer(&d));
    let t = 35f64.to_radians().tan();
    let (y1, y2) = (1.0 / t, 2.0 / t);
    let whole = 2.0 * (y1 - 1.0) + (y2 - y1);
    let beyond = 0.6 * (y1 - 1.0) + 0.18 * (y2 - y1);
    let want = (whole - beyond) * (2f64.sqrt() - 1.0 / 35f64.to_radians().cos());
    let grown = total_area(&with) - total_area(&house);
    assert!((grown - want).abs() < 1e-6, "grown by {grown}, want {want}");
}

/// MODEL-020 (GAP-MATH-001): past its host face's ridge a dormer's end on
/// its host plane carried on is no valley where it lies above the roof.
/// A gable house of 10 x 8 m, planes at 35 degrees from 3 m (t = tan 35),
/// its ridge on y = 4 at 3 + 4t; a gable dormer from x = 4 to 6 on y = 1,
/// cheeks at 45 degrees from 5 m, its ridge 6 m on x = 5. Its west plane
/// `z = x + 1` meets the south plane `z = 3 + y t` on `y = (x - 2) / t`:
/// a valley from (4, 2/t, 5) up to the house ridge at (2 + 4t, 4, 3 + 4t)
/// and, mirrored, from x = 6; beyond, up to the apex (5, 3/t, 6), the
/// line lies above the north plane `z = 3 + (8 - y) t`, by up to
/// `6 - 8t` = 0.398340 m at the apex. So: K = 2 sqrt(2 (4t - 2)^2 +
/// (4 - 2/t)^2) = 3.219141 m, verges (oblique, OS) 2 sqrt(2 (3 - 4t)^2 +
/// (3/t - 4)^2) = 0.800614 m, the finding DormerEndAboveRoof on the
/// dormer with 0.398340, DormerAboveRoof with how far its top (6) is above
/// the house's ridge `3 + 4t`, `3 - 4t` = 0.199170 m (before, 26481f63,
/// DormerAboveRoof said 0.398340, the end's height), and the area as
/// before: the house 80 / cos 35 plus
/// the dormer's plan `2 (2.5/t - 1)` at 45 degrees less the same plan at
/// 35, 98.656387 m². Before (9430179c) the whole line was K (4.019755 m),
/// with no finding.
#[test]
fn a_dormer_end_above_the_roof_past_the_ridge_is_a_verge() {
    use tectora_core::check::WarningKind;
    let mut p = project(vec![
        edge(0.0, 0.0, 35.0, 3.0, 0.0),
        edge(10.0, 0.0, 90.0, 3.0, 0.0),
        edge(10.0, 8.0, 35.0, 3.0, 0.0),
        edge(0.0, 8.0, 90.0, 3.0, 0.0),
    ]);
    let mut d = tectora_core::edit::dormers::default_params(
        tectora_core::edit::dormers::DormerKind::Gable,
        Point2::new(4.0, 1.0),
        0.0,
        5.0,
    );
    d.width = 2.0;
    d.pitch_deg = 45.0;
    p.dormers
        .push(tectora_core::edit::dormers::build_dormer(&d));
    let t = 35f64.to_radians().tan();
    let k = 2.0 * (2.0 * (4.0 * t - 2.0).powi(2) + (4.0 - 2.0 / t).powi(2)).sqrt();
    let verges = 2.0 * (2.0 * (3.0 - 4.0 * t).powi(2) + (3.0 / t - 4.0).powi(2)).sqrt();
    let high = 6.0 - 8.0 * t;
    let plan = 2.0 * (2.5 / t - 1.0);
    let cos = 35f64.to_radians().cos();
    let area = 80.0 / cos + plan * 2f64.sqrt() - plan / cos;
    let c = codes(&p);
    let got = |code: &str| c.get(code).copied().unwrap_or(0.0);
    assert!((got("K") - k).abs() < 1e-6, "{c:?}, K want {k}");
    assert!((got("OS") - verges).abs() < 1e-6, "{c:?}, OS want {verges}");
    let g = generate_project(&p).expect("the own core calculates the roof");
    let total: f64 = g.iter().flat_map(|g| &g.faces).map(|f| f.area).sum();
    assert!((total - area).abs() < 1e-6, "area {total}, want {area}");
    for (kind, want) in [
        (WarningKind::DormerEndAboveRoof, high),
        (WarningKind::DormerAboveRoof, 3.0 - 4.0 * t),
    ] {
        let found: Vec<_> = g
            .iter()
            .flat_map(|g| &g.warnings)
            .filter(|w| w.kind == kind)
            .collect();
        assert_eq!(found.len(), 1, "{kind:?}: {found:?}");
        assert_eq!(found[0].dormer, Some(0));
        assert!(
            (found[0].value - want).abs() < 1e-6,
            "{found:?}, want {want}"
        );
    }
}

/// MODEL-020: the dormer of the test above, 0.6 m of whose run lies
/// beside the house (x from 10 to 10.6), has no face there: every corner
/// of its faces (the 45-degree ones) lies on or inside the eave outline
/// x <= 10, and the roof says so with a finding on that dormer whose
/// value is that width, 0.6 m. The house without the dormer has no such
/// finding. Before (9430179c) its faces reached to x = 10.6 with no
/// finding (the review's seed 64 had a dormer face wholly outside).
#[test]
fn a_dormer_beside_its_building_has_no_roof_there_and_says_so() {
    use tectora_core::check::WarningKind;
    let house = project(vec![
        edge(0.0, 0.0, 35.0, 3.0, 0.0),
        edge(10.0, 0.0, 90.0, 3.0, 0.0),
        edge(10.0, 9.0, 35.0, 3.0, 0.0),
        edge(0.0, 9.0, 90.0, 3.0, 0.0),
    ]);
    let mut with = house.clone();
    let mut d = tectora_core::edit::dormers::default_params(
        tectora_core::edit::dormers::DormerKind::Gable,
        Point2::new(8.6, 1.0),
        0.0,
        4.0,
    );
    d.width = 2.0;
    d.pitch_deg = 45.0;
    with.dormers
        .push(tectora_core::edit::dormers::build_dormer(&d));
    let g = generate_project(&with).expect("the own core calculates the roof");
    let dormer_faces: Vec<_> = g
        .iter()
        .flat_map(|g| &g.faces)
        .filter(|f| (f.pitch_deg - 45.0).abs() < 1e-6)
        .collect();
    assert!(!dormer_faces.is_empty(), "the dormer has faces");
    for f in &dormer_faces {
        for q in &f.polygon {
            assert!(q[0] <= 10.0 + 1e-9, "a dormer face reaches {q:?}");
        }
    }
    let found: Vec<_> = g
        .iter()
        .flat_map(|g| &g.warnings)
        .filter(|w| w.kind == WarningKind::DormerBesideBuilding)
        .collect();
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].dormer, Some(0));
    assert!((found[0].value - 0.6).abs() < 1e-9, "{found:?}");
    // The dormer comes down to its roof before the ridge: nothing of it is
    // above the roof, so no height is reported (CODE-001: the width was
    // reported as a height).
    assert!(
        g.iter()
            .flat_map(|g| &g.warnings)
            .all(|w| w.kind != WarningKind::DormerAboveRoof),
        "{:?}",
        g.iter().flat_map(|g| &g.warnings).collect::<Vec<_>>()
    );
    let bare = generate_project(&house).expect("the own core calculates the roof");
    assert!(bare.iter().flat_map(|g| &g.warnings).all(|w| {
        w.kind != WarningKind::DormerAboveRoof && w.kind != WarningKind::DormerBesideBuilding
    }));
}

/// MODEL-020 (CODE-001, MATH-004): the dormer of the test above with its
/// eave at 6 m both stands 0.6 m beside the house and rises above the
/// roof, and these are findings of three kinds, one each. The house's
/// south plane is `z = 3 + t y` (t = tan 35), its north plane
/// `z = 3 + t (9 - y)`, the ridge on y = 4.5. The dormer's ridge at
/// x = 9.6 lies at 7 m (6 + 1 at 45 degrees) and meets the south plane
/// carried on past the ridge at y = 4 / t; the north plane lies there at
/// `3 + t (9 - 4 / t)`, so the dormer's end stands `8 - 9 t` = 1.698132 m
/// above it: `DormerEndAboveRoof` with that height; its top, 7 m, stands
/// above the house's ridge `3 + 4.5 t` by `4 - 4.5 t` = 0.849066 m:
/// `DormerAboveRoof` with that (before, 26481f63, it said 1.698132, the
/// end's height); `DormerBesideBuilding` with the width 0.6 m (x from 10
/// to 10.6).
#[test]
fn a_dormer_beside_its_building_and_above_the_roof_has_one_finding_of_each_kind() {
    use tectora_core::check::WarningKind;
    let mut with = project(vec![
        edge(0.0, 0.0, 35.0, 3.0, 0.0),
        edge(10.0, 0.0, 90.0, 3.0, 0.0),
        edge(10.0, 9.0, 35.0, 3.0, 0.0),
        edge(0.0, 9.0, 90.0, 3.0, 0.0),
    ]);
    let mut d = tectora_core::edit::dormers::default_params(
        tectora_core::edit::dormers::DormerKind::Gable,
        Point2::new(8.6, 1.0),
        0.0,
        6.0,
    );
    d.width = 2.0;
    d.pitch_deg = 45.0;
    with.dormers
        .push(tectora_core::edit::dormers::build_dormer(&d));
    let g = generate_project(&with).expect("the own core calculates the roof");
    let of = |kind: WarningKind| -> Vec<_> {
        g.iter()
            .flat_map(|g| &g.warnings)
            .filter(|w| w.kind == kind)
            .cloned()
            .collect()
    };
    let t = 35f64.to_radians().tan();
    let (end, above, beside) = (
        of(WarningKind::DormerEndAboveRoof),
        of(WarningKind::DormerAboveRoof),
        of(WarningKind::DormerBesideBuilding),
    );
    assert_eq!(end.len(), 1, "{end:?}");
    assert_eq!(end[0].dormer, Some(0));
    assert!((end[0].value - (8.0 - 9.0 * t)).abs() < 1e-6, "{end:?}");
    assert_eq!(above.len(), 1, "{above:?}");
    assert_eq!(above[0].dormer, Some(0));
    assert!((above[0].value - (4.0 - 4.5 * t)).abs() < 1e-6, "{above:?}");
    assert_eq!(beside.len(), 1, "{beside:?}");
    assert_eq!(beside[0].dormer, Some(0));
    assert!((beside[0].value - 0.6).abs() < 1e-9, "{beside:?}");
}

/// GEO-009, MODEL-019 (MATH-003): a chimney standing on a dormer's face is
/// listed with what it takes. A gable house of 10 x 9 m at 35 degrees from
/// 3 m; a gable dormer from x = 4 to 6 on y = 1, cheeks at 45 degrees from
/// 4 m; a chimney of 0.5 x 0.5 m from (4.2, 1.2) to (4.7, 1.7), wholly on
/// the dormer's west face `z = x` (45 degrees): it takes 0.25 / cos 45 =
/// 0.353553 m² off that face and is listed as a chimney with that, so that
/// what is listed adds up to what the faces lose. Before, the face lost it
/// and no opening listed it.
#[test]
fn a_chimney_on_a_dormer_face_is_listed_with_what_it_takes() {
    use tectora_core::roof::OpeningKind;
    let mut p = project(vec![
        edge(0.0, 0.0, 35.0, 3.0, 0.0),
        edge(10.0, 0.0, 90.0, 3.0, 0.0),
        edge(10.0, 9.0, 35.0, 3.0, 0.0),
        edge(0.0, 9.0, 90.0, 3.0, 0.0),
    ]);
    let mut d = tectora_core::edit::dormers::default_params(
        tectora_core::edit::dormers::DormerKind::Gable,
        Point2::new(4.0, 1.0),
        0.0,
        4.0,
    );
    d.width = 2.0;
    d.pitch_deg = 45.0;
    p.dormers
        .push(tectora_core::edit::dormers::build_dormer(&d));
    p.chimneys.push(Chimney {
        corners: vec![
            Point2::new(4.2, 1.2),
            Point2::new(4.7, 1.2),
            Point2::new(4.7, 1.7),
            Point2::new(4.2, 1.7),
        ],
        height: 20.0,
    });
    let g = generate_project(&p).expect("the own core calculates the roof");
    let want = 0.25 * 2f64.sqrt();
    let chimneys: f64 = g
        .iter()
        .flat_map(|g| &g.openings)
        .filter(|o| o.kind == OpeningKind::Chimney)
        .map(|o| o.area)
        .sum();
    assert!(
        (chimneys - want).abs() < 1e-6,
        "chimney {chimneys}, want {want}"
    );
    let listed: f64 = g.iter().flat_map(|g| &g.openings).map(|o| o.area).sum();
    let deducted: f64 = g.iter().flat_map(|g| &g.faces).map(|f| f.deducted).sum();
    assert!(
        (listed - deducted).abs() < 1e-6,
        "listed {listed}, deducted {deducted}"
    );
}

/// GEO-009, MODEL-025: what the dormers are listed to take adds up to what
/// the faces lose. A hip roof of 12 x 7 m at 35 degrees from 3 m; a gable
/// dormer turned to face north at (8.408, 4.91) to (6.408, 4.91), cheeks
/// at 55 degrees from 4.579 m with 0.2 m overhangs, and a hip dormer
/// facing east from (6.452, 3.038) to (6.452, 1.538), at 45 degrees from
/// 3.878 m with 0.2 m overhangs, whose roof reaches past the first's
/// cheek: where their lines run side by side closer than drawn the strip
/// between them is not built (MODEL-018). Before, that strip (0.0176 m²)
/// was deducted on the face and listed with neither dormer.
#[test]
fn what_the_dormers_take_adds_up_to_what_the_faces_lose() {
    let mut p = project(vec![
        edge(0.0, 0.0, 35.0, 3.0, 0.0),
        edge(12.0, 0.0, 35.0, 3.0, 0.0),
        edge(12.0, 7.0, 35.0, 3.0, 0.0),
        edge(0.0, 7.0, 35.0, 3.0, 0.0),
    ]);
    let wall = |x: f64, y: f64, pitch: f64, h: f64, overhang: f64, dir: Option<f64>| {
        let mut e = edge(x, y, pitch, h, overhang);
        e.direction_rad = dir;
        e
    };
    use std::f64::consts::{FRAC_PI_2, PI};
    p.dormers.push(tectora_core::Dormer {
        edges: vec![
            wall(8.408, 4.91, 55.0, 4.579, 0.2, Some(FRAC_PI_2)),
            wall(8.408, 4.91, 90.0, 4.579, 0.0, None),
            wall(6.408, 4.91, 55.0, 4.579, 0.2, Some(3.0 * FRAC_PI_2)),
        ],
        end: Point2::new(6.408, 4.91),
        host_wall: None,
    });
    p.dormers.push(tectora_core::Dormer {
        edges: vec![
            wall(6.452, 3.038, 45.0, 3.878, 0.2, Some(PI)),
            wall(6.452, 3.038, 45.0, 3.878, 0.2, None),
            wall(6.452, 1.538, 45.0, 3.878, 0.2, Some(0.0)),
        ],
        end: Point2::new(6.452, 1.538),
        host_wall: None,
    });
    let g = generate_project(&p).expect("the own core calculates the roof");
    let deducted: f64 = g.iter().flat_map(|g| &g.faces).map(|f| f.deducted).sum();
    let listed: f64 = g.iter().flat_map(|g| &g.openings).map(|o| o.area).sum();
    assert!(deducted > 9.0, "{deducted}");
    assert!(
        (deducted - listed).abs() < 1e-9,
        "deducted {deducted}, listed {listed}"
    );
}

/// MODEL-020: a dormer turned against the eave it runs back to ends on
/// that eave all along, with an upright face along it. The house of
/// `shed_on_the_south_plane` (planes at 15 degrees from 4.2 m, the north
/// eave line on y = 8.71); a shed dormer turned by 10 degrees, its front
/// from F1 = (4, 2) 2.36 m along (cos 10, sin 10) to F2, its face at 20
/// degrees from 5.3 m rising back along n = (-sin 10, cos 10). The south
/// plane is 4.977 m high under F1 and 5.087 m under F2, and it rises along
/// n by tan 15 cos 10 per metre, less than the dormer's tan 20: the dormer
/// lies above every plane of the house behind its front and runs back to
/// the north eave line, F1 + n (8.71 - 2) / cos 10 and F2 + n (8.71 - F2.y)
/// / cos 10. The plan between is its face at 20 degrees and what the house
/// loses at 15.
#[test]
fn a_dormer_turned_against_the_eave_ends_on_it_all_along() {
    let (house, _) = shed_on_the_south_plane(15.0);
    let a = 10f64.to_radians();
    let mut d = tectora_core::edit::dormers::default_params(
        tectora_core::edit::dormers::DormerKind::Shed,
        Point2::new(4.0, 2.0),
        a,
        5.3,
    );
    d.width = 2.36;
    d.front_pitch_deg = 20.0;
    let mut with = house.clone();
    with.dormers
        .push(tectora_core::edit::dormers::build_dormer(&d));
    // The front as the editor rounds it, to the millimetre.
    let f1 = (4.0, 2.0);
    let f2 = (
        ((4.0 + 2.36 * a.cos()) * 1000.0).round() / 1000.0,
        ((2.0 + 2.36 * a.sin()) * 1000.0).round() / 1000.0,
    );
    let back = |p: (f64, f64)| (p.0 - a.tan() * (8.71 - p.1), 8.71);
    let ring = [f1, f2, back(f2), back(f1)];
    let plan = (0..4)
        .map(|i| {
            let (p, q) = (ring[i], ring[(i + 1) % 4]);
            p.0 * q.1 - q.0 * p.1
        })
        .sum::<f64>()
        / 2.0;
    let cos = |deg: f64| deg.to_radians().cos();
    let want = plan * (1.0 / cos(20.0) - 1.0 / cos(15.0));
    let grown = total_area(&with) - total_area(&house);
    assert!((grown - want).abs() < 1e-6, "grown by {grown}, want {want}");
}

/// A hip house of 12 x 8.41 m, every plane at 15 degrees from 4.2 m with a
/// 0.3 m overhang: its eave outline is the rectangle from (-0.3, -0.3) to
/// (12.3, 8.71).
fn hip_house_at_15() -> tectora_core::Project {
    project(vec![
        edge(0.0, 0.0, 15.0, 4.2, 0.3),
        edge(12.0, 0.0, 15.0, 4.2, 0.3),
        edge(12.0, 8.41, 15.0, 4.2, 0.3),
        edge(0.0, 8.41, 15.0, 4.2, 0.3),
    ])
}

/// A shed dormer as drawn (not rounded by the editor): its front from
/// `f1` along `angle` for `width` m, its face at 20 degrees from 5.3 m
/// rising to the left of the front, cheeks without overhang; its last
/// cheek turned by `turn` rad from square to the front.
fn shed_dormer(f1: (f64, f64), width: f64, angle: f64, turn: f64) -> tectora_core::Dormer {
    use std::f64::consts::{FRAC_PI_2, TAU};
    let f2 = (f1.0 + width * angle.cos(), f1.1 + width * angle.sin());
    let wall = |p: (f64, f64), pitch: f64, dir: Option<f64>| {
        let mut e = edge(p.0, p.1, pitch, 5.3, 0.0);
        e.direction_rad = dir.map(|a| a.rem_euclid(TAU));
        e
    };
    tectora_core::Dormer {
        edges: vec![
            wall(f1, 90.0, Some(angle - FRAC_PI_2)),
            wall(f1, 20.0, None),
            wall(f2, 90.0, Some(angle + FRAC_PI_2 + turn)),
        ],
        end: Point2::new(f2.0, f2.1),
        host_wall: None,
    }
}

/// The plan area of a polygon given as pairs.
fn shoelace(ring: &[(f64, f64)]) -> f64 {
    let n = ring.len();
    (0..n)
        .map(|i| {
            let (p, q) = (ring[i], ring[(i + 1) % n]);
            p.0 * q.1 - q.0 * p.1
        })
        .sum::<f64>()
        / 2.0
}

/// MODEL-020 (MATH-002): what a dormer adds is continuous where the far
/// end of its front crosses the eave it runs back to. On `hip_house_at_15`
/// a shed dormer turned by -10 degrees, its front 2.36 m long from
/// F1 = (x1, 2.5) to F2 = F1 + 2.36 (cos 10, -sin 10), rising back along
/// n = (sin 10, cos 10); F2 lies `e` m inside the east eave line x = 12.3
/// (outside for `e` < 0). Every line of the dormer leaves the outline
/// through the north eave line y = 8.71 or through the east one: its roof
/// is the plan between F1, F2 (or, with F2 outside, Q where the front
/// crosses x = 12.3), the point E2 = (12.3, F2.y + (12.3 - F2.x) / tan 10)
/// where F2's line leaves through the east eave, the corner C = (12.3,
/// 8.71) and E1 = (x1 + 6.21 tan 10, 8.71) where F1's line leaves; the
/// lines beyond x = 12.3 never pass over the building and have no roof.
/// The south plane rises along n by tan 15 cos 10 per metre, less than
/// the dormer's tan 20, and the dormer's front at 5.3 m is above it
/// (4.2 + 2.8 tan 15 = 4.95 m): the dormer lies above its host plane over
/// all of that plan, and the house, every plane of it at 15 degrees, loses
/// that plan. The roof grows by plan x (1 / cos 20 - 1 / cos 15): 0.332989,
/// 0.332759, 0.332664, 0.332568, 0.332252 for `e` = 1.85, 0.65, 0.15,
/// -0.35, -2.0 mm. Before, the dormer shrank to nothing within 1 mm of the
/// eave (0.000060) and then jumped to a face 1.1 m outside it (4.06).
#[test]
fn a_dormer_whose_front_corner_crosses_the_eave_it_runs_back_to_changes_continuously() {
    let house = hip_house_at_15();
    let bare = total_area(&house);
    let (a, w) = ((-10f64).to_radians(), 2.36);
    let t10 = 10f64.to_radians().tan();
    let k = 1.0 / 20f64.to_radians().cos() - 1.0 / 15f64.to_radians().cos();
    for (e_mm, by_hand) in [
        (1.85, 0.332_989),
        (0.65, 0.332_759),
        (0.15, 0.332_664),
        (-0.35, 0.332_568),
        (-2.0, 0.332_252),
    ] {
        let f2x = 12.3 - e_mm / 1000.0;
        let f1 = (f2x - w * a.cos(), 2.5);
        let f2 = (f2x, 2.5 + w * a.sin());
        let e1 = (f1.0 + (8.71 - f1.1) * t10, 8.71);
        let c = (12.3, 8.71);
        let ring = if e_mm > 0.0 {
            vec![f1, f2, (12.3, f2.1 + (12.3 - f2.0) / t10), c, e1]
        } else {
            let q = (12.3, f1.1 + (12.3 - f1.0) * a.tan());
            vec![f1, q, c, e1]
        };
        let want = shoelace(&ring) * k;
        assert!((want - by_hand).abs() < 1e-6, "{e_mm} mm: {want}");
        let mut with = house.clone();
        with.dormers.push(shed_dormer(f1, w, a, 0.0));
        let grown = total_area(&with) - bare;
        assert!(
            (grown - want).abs() < 1e-6,
            "front end {e_mm} mm inside the eave: grown by {grown}, want {want}"
        );
    }
}

/// MODEL-020 (MATH-004): cheeks that are not parallel follow the same
/// rule as parallel ones, each line along the dormer's run ending where it
/// leaves the outline, so a cheek turned by a hair changes the roof by a
/// hair. On `hip_house_at_15` a shed dormer turned by 10 degrees, its front
/// from F1 = (4, 2) 2.36 m along (cos 10, sin 10) to F2, its first cheek
/// running back along n = (-sin 10, cos 10), its last cheek along n turned
/// by `d`. Both leave the outline through the north eave line y = 8.71 (at
/// x = 2.817 and 5.143, inside the outline), and so does every line
/// between: the roof is the plan between F1, F2, X2 = F2 + d2 (8.71 -
/// F2.y) / d2.y and X1 = F1 + n (8.71 - 2) / cos 10, above the south plane
/// all over; the house at 15 degrees loses it. Grown by the plan times
/// `1 / cos 20 - 1 / cos 15`: 0.450543 for `d` = 0, 5e-10 and 2e-9,
/// 0.450542 at 1e-6, 0.444618 at 0.01. Before, 2e-9 jumped to 0.436351 (a square gable where
/// the nearer cheek leaves the outline).
#[test]
fn cheeks_a_hair_off_parallel_end_where_each_line_leaves_the_outline() {
    let house = hip_house_at_15();
    let bare = total_area(&house);
    let a = 10f64.to_radians();
    let k = 1.0 / 20f64.to_radians().cos() - 1.0 / 15f64.to_radians().cos();
    for (d, by_hand) in [
        (0.0, 0.450_543),
        (5e-10, 0.450_543),
        (2e-9, 0.450_543),
        (1e-6, 0.450_542),
        (1e-2, 0.444_618),
    ] {
        let f1 = (4.0, 2.0);
        let f2 = (4.0 + 2.36 * a.cos(), 2.0 + 2.36 * a.sin());
        let d2 = (
            (a + std::f64::consts::FRAC_PI_2 + d).cos(),
            (a + std::f64::consts::FRAC_PI_2 + d).sin(),
        );
        let x2 = (f2.0 + d2.0 * (8.71 - f2.1) / d2.1, 8.71);
        let x1 = (4.0 - a.sin() * 6.71 / a.cos(), 8.71);
        let want = shoelace(&[f1, f2, x2, x1]) * k;
        assert!((want - by_hand).abs() < 1e-6, "{d}: {want}");
        let mut with = house.clone();
        with.dormers.push(shed_dormer(f1, 2.36, a, d));
        let grown = total_area(&with) - bare;
        assert!(
            (grown - want).abs() < 1e-6,
            "last cheek turned by {d}: grown by {grown}, want {want}"
        );
    }
}

/// The length of each side of each face of `geos` no line lies along, in
/// plan, where it is more than `1e-6` m: a face side without a line is a
/// line lost.
fn face_sides_without_a_line(geos: &[tectora_core::roof::RoofGeometry]) -> Vec<String> {
    let lines: Vec<([f64; 2], [f64; 2])> = geos
        .iter()
        .flat_map(|g| &g.lines)
        .map(|l| ([l.a[0], l.a[1]], [l.b[0], l.b[1]]))
        .collect();
    let mut out = Vec::new();
    for f in geos.iter().flat_map(|g| &g.faces) {
        let n = f.polygon.len();
        for i in 0..n {
            let (a, b) = (f.polygon[i], f.polygon[(i + 1) % n]);
            let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
            let len = dx.hypot(dy);
            if len <= 1e-6 {
                continue;
            }
            let (ux, uy) = (dx / len, dy / len);
            // The stretches of the side lines lie on, as parts of it.
            let mut on: Vec<(f64, f64)> = lines
                .iter()
                .filter(|(p, q)| {
                    [p, q]
                        .iter()
                        .all(|v| ((v[0] - a[0]) * uy - (v[1] - a[1]) * ux).abs() <= 1e-6)
                })
                .map(|(p, q)| {
                    let s = |v: &[f64; 2]| (v[0] - a[0]) * ux + (v[1] - a[1]) * uy;
                    (s(p).min(s(q)).max(0.0), s(p).max(s(q)).min(len))
                })
                .filter(|(s0, s1)| s1 > s0)
                .collect();
            on.sort_by(|x, y| x.0.total_cmp(&y.0));
            let (mut reached, mut missing) = (0.0f64, 0.0f64);
            for (s0, s1) in on {
                missing += (s0 - reached).max(0.0);
                reached = reached.max(s1);
            }
            missing += (len - reached).max(0.0);
            if missing > 1e-6 {
                out.push(format!("{missing:.6} m of {a:?}-{b:?}"));
            }
        }
    }
    out
}

/// MODEL-012 (review own-core-39 MATH-001): moving a job moves its lines
/// and changes no total. A hip house of 12 x 8 m at 40 degrees from 3 m
/// and a dormer of the review's random job 352 on its east plane, its
/// front from (11.296, 2.9) to (11.094, 1.414) at 20 degrees, its cheeks at
/// 55 degrees running back east at the angle `q` = 6.148407 rad - 2 pi
/// (`cos q` = 0.990930) to the house's eave outline x = 12 before they
/// come down to the east plane (both at 4.954 m). The last cheek's eave
/// runs level from its front corner to the outline: `(12 - 11.094) /
/// cos q` = 0.914294 m of T. The plan the dormer is kept in has a corner
/// where that line meets the outline, so the line passes through a corner
/// of it; as drawn the cut there was lost by rounding and the line was
/// dropped, moved by 1e-9 m it was kept. Now it is there in every pose,
/// every side of every face has its line, and the totals are equal.
#[test]
fn a_cheek_line_through_a_corner_of_the_kept_plan_is_kept_wherever_the_job_lies() {
    let job = |dx: f64| {
        let mut p = project(vec![
            edge(dx, 0.0, 40.0, 3.0, 0.0),
            edge(12.0 + dx, 0.0, 40.0, 3.0, 0.0),
            edge(12.0 + dx, 8.0, 40.0, 3.0, 0.0),
            edge(dx, 8.0, 40.0, 3.0, 0.0),
        ]);
        let cheek = |x: f64, y: f64, dir: f64| tectora_core::EdgeDef {
            direction_rad: Some(dir),
            ..edge(x + dx, y, 55.0, 4.954, 0.0)
        };
        p.dormers.push(tectora_core::model::Dormer {
            edges: vec![
                cheek(11.296, 2.9, 3.0068142521257197),
                edge(11.296 + dx, 2.9, 20.0, 4.954, 0.0),
                cheek(11.094, 1.414, 6.148406905715513),
            ],
            end: Point2::new(11.094 + dx, 1.414),
            host_wall: None,
        });
        p
    };
    let q = 6.148406905715513 - 2.0 * std::f64::consts::PI;
    let want = (12.0 - 11.094) / q.cos();
    let drawn = codes(&job(0.0));
    for dx in [0.0, 1e-9, 1.0] {
        let p = job(dx);
        let geos = generate_project(&p).expect("the own core calculates the roof");
        let eave = geos.iter().flat_map(|g| &g.lines).find(|l| {
            l.dacad_code() == "T"
                && [l.a, l.b]
                    .iter()
                    .any(|v| (v[0] - 11.094 - dx).abs() < 1e-9 && (v[1] - 1.414).abs() < 1e-9)
                && [l.a, l.b].iter().any(|v| (v[0] - 12.0 - dx).abs() < 1e-9)
        });
        assert!(
            eave.is_some_and(|l| (l.length() - want).abs() < 1e-6),
            "moved by {dx}: {eave:?}, want {want}"
        );
        let lost = face_sides_without_a_line(&geos);
        assert!(lost.is_empty(), "moved by {dx}: {lost:?}");
        let moved = codes(&p);
        assert_eq!(
            drawn.keys().collect::<Vec<_>>(),
            moved.keys().collect::<Vec<_>>()
        );
        for (code, len) in &drawn {
            assert!(
                (moved[code] - len).abs() < 1e-6,
                "{code}: {len} as drawn, {} moved by {dx}",
                moved[code]
            );
        }
    }
}

/// MODEL-012, MODEL-020: the host of a dormer is the roof just behind the
/// middle of its front, and a middle on the eave outline is decided by
/// geometry, not by rounding. A hip house of 12 x 8 m at 45 degrees from
/// 3 m; a gable dormer (review's random job 21401) with its front from
/// (0.5, 7.101) to (-0.5, 7.101), its roof running back south, so the
/// middle of its front lies on the west wall line x = 0. Its host is the
/// west hip plane there (the only face whose border holds that point), in
/// every pose: as drawn, moved by 1e-9 m and by 1 m it is calculated with
/// the same totals (moved by 1e-9 it was refused, "without one roof plane
/// under it"), and half its front, 0.5 m, lies beside the house.
#[test]
fn a_dormer_whose_front_middle_lies_on_the_eave_outline_has_its_host_in_every_pose() {
    use tectora_core::check::WarningKind;
    let job = |dx: f64| {
        let mut p = project(vec![
            edge(dx, 0.0, 45.0, 3.0, 0.0),
            edge(12.0 + dx, 0.0, 45.0, 3.0, 0.0),
            edge(12.0 + dx, 8.0, 45.0, 3.0, 0.0),
            edge(dx, 8.0, 45.0, 3.0, 0.0),
        ]);
        let cheek = |x: f64, dir: f64| tectora_core::EdgeDef {
            direction_rad: Some(dir),
            ..edge(x + dx, 7.101, 45.0, 4.651, 0.0)
        };
        p.dormers.push(tectora_core::model::Dormer {
            edges: vec![
                cheek(0.5, std::f64::consts::FRAC_PI_2),
                edge(0.5 + dx, 7.101, 90.0, 4.651, 0.2),
                cheek(-0.5, 3.0 * std::f64::consts::FRAC_PI_2),
            ],
            end: Point2::new(-0.5 + dx, 7.101),
            host_wall: None,
        });
        p
    };
    let drawn = codes(&job(0.0));
    for dx in [0.0, 1e-9, 1.0] {
        let geos = generate_project(&job(dx))
            .unwrap_or_else(|e| panic!("moved by {dx}: the own core refuses it: {e:?}"));
        let beside: Vec<f64> = geos
            .iter()
            .flat_map(|g| &g.warnings)
            .filter(|w| w.kind == WarningKind::DormerBesideBuilding)
            .map(|w| w.value)
            .collect();
        assert_eq!(beside.len(), 1, "moved by {dx}: {beside:?}");
        assert!((beside[0] - 0.5).abs() < 1e-9, "moved by {dx}: {beside:?}");
        let moved = codes(&job(dx));
        for code in drawn.keys().chain(moved.keys()) {
            let (a, b) = (
                drawn.get(code).copied().unwrap_or(0.0),
                moved.get(code).copied().unwrap_or(0.0),
            );
            assert!(
                (a - b).abs() < 1e-6,
                "{code}: {a} as drawn, {b} moved by {dx}"
            );
        }
    }
}

/// A job of walls `(x, y, pitch, eave, overhang)` per building and dormers
/// of walls `(x, y, pitch, eave, overhang, direction)` with their ends.
type Wall5 = (f64, f64, f64, f64, f64);
type DormerWall = (f64, f64, f64, f64, f64, Option<f64>);
fn job_of(parts: &[&[Wall5]], dormers: &[(&[DormerWall], (f64, f64))]) -> tectora_core::Project {
    let mut p = project(
        parts[0]
            .iter()
            .map(|&(x, y, q, h, o)| edge(x, y, q, h, o))
            .collect(),
    );
    for (k, walls) in parts.iter().enumerate().skip(1) {
        let mut more = p.parts[0].clone();
        more.name = format!("P{k}");
        more.edges = walls
            .iter()
            .map(|&(x, y, q, h, o)| edge(x, y, q, h, o))
            .collect();
        p.parts.push(more);
    }
    for (walls, end) in dormers {
        p.dormers.push(tectora_core::model::Dormer {
            edges: walls
                .iter()
                .map(|&(x, y, q, h, o, dir)| tectora_core::EdgeDef {
                    direction_rad: dir,
                    ..edge(x, y, q, h, o)
                })
                .collect(),
            end: Point2::new(end.0, end.1),
            host_wall: None,
        });
    }
    p
}

/// `p` moved, turned by 37 degrees about (3, -2), turned by 90 degrees
/// about the origin (`turned90`) or mirrored in x = 0
/// (every building's and dormer's walls then given the other way round,
/// so that what lay on their left still does).
fn in_pose(p: &tectora_core::Project, pose: &str) -> tectora_core::Project {
    use std::f64::consts::PI;
    let (s, c) = 37f64.to_radians().sin_cos();
    // Where a point goes, and where a direction (rad) turns.
    type Move = Box<dyn Fn(Point2) -> Point2>;
    type Turn = Box<dyn Fn(f64) -> f64>;
    let (f, turn): (Move, Turn) = match pose {
        "moved" => (
            Box::new(|v: Point2| Point2::new(v.x - 350.0, v.y + 720.0)),
            Box::new(|a| a),
        ),
        "turned" => (
            Box::new(move |v: Point2| {
                Point2::new(
                    3.0 + c * (v.x - 3.0) - s * (v.y + 2.0),
                    -2.0 + s * (v.x - 3.0) + c * (v.y + 2.0),
                )
            }),
            Box::new(|a| a + 37f64.to_radians()),
        ),
        "turned90" => (
            Box::new(|v: Point2| Point2::new(-v.y, v.x)),
            Box::new(|a| a + std::f64::consts::FRAC_PI_2),
        ),
        _ => (
            Box::new(|v: Point2| Point2::new(-v.x, v.y)),
            Box::new(|a| PI - a),
        ),
    };
    let mut q = p.clone();
    for part in &mut q.parts {
        for e in &mut part.edges {
            e.start = f(e.start);
        }
    }
    for d in &mut q.dormers {
        for e in &mut d.edges {
            e.start = f(e.start);
            e.direction_rad = e.direction_rad.map(&turn);
        }
        d.end = f(d.end);
    }
    if pose == "mirrored" {
        for part in &mut q.parts {
            let n = part.edges.len();
            let starts: Vec<Point2> = part.edges.iter().map(|e| e.start).collect();
            part.edges = (0..n)
                .rev()
                .map(|i| tectora_core::EdgeDef {
                    start: starts[(i + 1) % n],
                    ..part.edges[i].clone()
                })
                .collect();
        }
        for d in &mut q.dormers {
            let n = d.edges.len();
            let ends: Vec<Point2> = (0..n)
                .map(|i| d.edges.get(i + 1).map_or(d.end, |e| e.start))
                .collect();
            let first = d.edges[0].start;
            d.edges = (0..n)
                .rev()
                .map(|i| tectora_core::EdgeDef {
                    start: ends[i],
                    direction_rad: d.edges[i].direction_rad.map(|a| a + PI),
                    ..d.edges[i].clone()
                })
                .collect();
            d.end = first;
        }
    }
    q
}

/// MODEL-012, MODEL-020 (review own-core-39 MATH-002, its job 410): the
/// height of a dormer's end above the roof is measured against its
/// building's roof under the line, away from the dormer's own face,
/// without the other dormers, also where a face of another dormer ends
/// exactly on the line. An L house at 40 degrees from
/// 3 m (t = tan 40); five dormers. Dormer 3 (front on x = 7.531 from
/// y = 0.948 to 3.348, cheeks at 45 degrees with 0.2 m overhang, eave
/// 5.234, running west) ends on its host, the south plane `3 + t y`
/// carried on past the south-west hip `y = x`, in its north cheek's lower
/// edge: `5.234 + (3.548 - y) = 3 + t y`, y_l = 5.782 / (1 + t), level at
/// `3 + t y_l`. West of the hip it lies above the west plane `3 + t x`.
/// North of it, for x below x_c, lies dormer 2's face, cut by dormer 3 and
/// ending on the line: dormer 2's last cheek eave (level at 3.869, from
/// (1.391, 2.581) moved out 0.2 m, direction 2.6286843 rad) reaches y_l
/// at x_c. West of x_c the line lies on dormer 2's face and is no end
/// above the roof; from x_c east to the hip it stands above the west
/// plane, highest at x_c: `DormerEndAboveRoof` `t (y_l - x_c)` =
/// 1.967612 m, the upright face as built (review own-core-43 MATH-006,
/// decided: told and measured on the roof under the end; before, it was
/// measured on the house's roof without dormers, highest at x = 0,
/// t y_l = 2.638070 m, where no end stands above the roof). Its top, the
/// ridge `5.234 + 1.4` (the eave line lies 0.2 m out from the wall),
/// stands above the house's highest point, the ridge `3 + 4t` of the
/// 10 x 8 m part, by `3.634 - 4t` = 0.277601 m: `DormerAboveRoof` with
/// that. The same as drawn, moved, turned and mirrored.
#[test]
fn a_dormer_end_above_the_roof_is_as_high_in_every_pose() {
    use tectora_core::check::WarningKind;
    let w = |x, y| (x, y, 40.0, 3.0, 0.0);
    let l_house: &[Wall5] = &[
        w(0.0, 0.0),
        w(10.0, 0.0),
        w(10.0, 8.0),
        w(5.0, 8.0),
        w(5.0, 13.0),
        w(0.0, 13.0),
    ];
    use std::f64::consts::{FRAC_PI_2, PI};
    let (a0, a1) = (5.770276950932341, 2.6286842973425477);
    let p = job_of(
        &[l_house],
        &[
            (
                &[
                    (3.073, 4.075, 45.0, 3.961, 0.0, Some(FRAC_PI_2)),
                    (3.073, 4.075, 90.0, 3.961, 0.2, None),
                    (1.573, 4.075, 45.0, 3.961, 0.0, Some(3.0 * FRAC_PI_2)),
                ],
                (1.573, 4.075),
            ),
            (
                &[
                    (1.526, 0.784, 45.0, 3.669, 0.2, Some(a0)),
                    (1.526, 0.784, 90.0, 3.669, 0.2, None),
                    (2.998, 3.398, 45.0, 3.669, 0.2, Some(a1)),
                ],
                (2.998, 3.398),
            ),
            (
                &[
                    (0.9, 1.71, 45.0, 3.869, 0.2, Some(a0)),
                    (0.9, 1.71, 90.0, 3.869, 0.2, None),
                    (1.391, 2.581, 45.0, 3.869, 0.2, Some(a1)),
                ],
                (1.391, 2.581),
            ),
            (
                &[
                    (7.531, 0.948, 45.0, 5.234, 0.2, Some(0.0)),
                    (7.531, 0.948, 90.0, 5.234, 0.0, None),
                    (7.531, 3.348, 45.0, 5.234, 0.2, Some(PI)),
                ],
                (7.531, 3.348),
            ),
            (
                &[
                    (8.031, 0.948, 45.0, 5.234, 0.2, Some(0.0)),
                    (8.031, 0.948, 90.0, 5.234, 0.0, None),
                    (8.031, 3.348, 45.0, 5.234, 0.2, Some(PI)),
                ],
                (8.031, 3.348),
            ),
        ],
    );
    let t = 40f64.to_radians().tan();
    let y_l = (5.234 + 3.548 - 3.0) / (1.0 + t);
    // Dormer 2's last cheek eave: from its corner out by 0.2 m (to the
    // right of its direction), along its direction to y_l.
    let (dx, dy) = (a1.cos(), a1.sin());
    let (ex, ey) = (1.391 + 0.2 * dy, 2.581 - 0.2 * dx);
    let x_c = ex + dx * (y_l - ey) / dy;
    assert!((t * (y_l - x_c) - 1.967612).abs() < 1e-5, "{x_c}");
    let want = t * (y_l - x_c);
    let top = 3.634 - 4.0 * t;
    for pose in ["drawn", "moved", "turned", "mirrored"] {
        let q = if pose == "drawn" {
            p.clone()
        } else {
            in_pose(&p, pose)
        };
        let g = generate_project(&q).expect("the own core calculates the roof");
        let of = |kind: WarningKind| -> Vec<f64> {
            g.iter()
                .flat_map(|g| &g.warnings)
                .filter(|w| w.kind == kind && w.dormer == Some(3))
                .map(|w| w.value)
                .collect()
        };
        let high = of(WarningKind::DormerEndAboveRoof);
        assert_eq!(high.len(), 1, "{pose}: {high:?}");
        assert!(
            (high[0] - want).abs() < 1e-6,
            "{pose}: {high:?}, want {want}"
        );
        let above = of(WarningKind::DormerAboveRoof);
        assert_eq!(above.len(), 1, "{pose}: {above:?}");
        assert!(
            (above[0] - top).abs() < 1e-6,
            "{pose}: {above:?}, want {top}"
        );
    }
}

/// MODEL-012, MODEL-020 (review own-core-39 MATH-002, its job 453): a
/// dormer's end above the roof is named once for the whole stretch, not
/// piece by piece as the join parts it. A hip house of 12 x 9 m at 40
/// degrees from 3 m with 0.5 m overhang (t = tan 40); a half-hip dormer
/// facing west, its cheeks at 55 degrees with 0.2 m overhang turned by
/// 0.011 rad. It stands on the north plane `3 + t (9.5 - y)`; its south
/// cheek's lower edge meets it in a line that runs east with `dy/dx` =
/// B / (A + t), A = tan 55 cos 0.011, B = tan 55 sin 0.011, so it falls by
/// `t B / (A + t)` per metre. West of the north-west hip `y = 9 - x` the
/// roof under it is the west plane, lower: from the dormer's front to the
/// hip (x from 1.5918 to 2.4768, 0.885 m) it is above the roof and falls
/// 5.15 mm, more than `FLAT_RISE`: a verge (OS) in both poses. The join
/// gave it in two pieces as drawn (each under 5 mm, so it was booked
/// as eave) and in one mirrored.
#[test]
fn a_dormer_end_above_the_roof_is_named_as_a_whole_in_every_pose() {
    let w = |x, y| (x, y, 40.0, 3.0, 0.5);
    let p = job_of(
        &[&[w(0.0, 0.0), w(12.0, 0.0), w(12.0, 9.0), w(0.0, 9.0)]],
        &[(
            &[
                (1.573, 8.173, 55.0, 5.44, 0.2, Some(3.1526017460232625)),
                (1.573, 8.173, 90.0, 5.44, 0.0, None),
                (1.59, 6.673, 55.0, 5.44, 0.2, Some(0.01100909243346937)),
            ],
            (1.59, 6.673),
        )],
    );
    let mut p = p;
    p.dormers[0].edges[1].half_hip = Some(tectora_core::model::HalfHip {
        height: 6.04,
        pitch_deg: 60.0,
    });
    let t = 40f64.to_radians().tan();
    let (a, b) = (
        55f64.to_radians().tan() * 0.01100909243346937f64.cos(),
        55f64.to_radians().tan() * 0.01100909243346937f64.sin(),
    );
    let fall = t * b / (a + t);
    assert!(fall * 0.885 > tectora_roof::predicates::FLAT_RISE);
    for pose in ["drawn", "mirrored"] {
        let q = if pose == "drawn" {
            p.clone()
        } else {
            in_pose(&p, pose)
        };
        let g = generate_project(&q).expect("the own core calculates the roof");
        let sign = if pose == "drawn" { 1.0 } else { -1.0 };
        // The dormer's end on y about 6.52 between its front and the hip.
        let end: Vec<_> = g
            .iter()
            .flat_map(|g| &g.lines)
            .filter(|l| {
                [l.a, l.b]
                    .iter()
                    .all(|v| (v[1] - 6.52).abs() < 0.01 && (1.58..2.49).contains(&(sign * v[0])))
            })
            .collect();
        assert_eq!(end.len(), 1, "{pose}: {end:?}");
        assert_eq!(end[0].dacad_code(), "OS", "{pose}: {end:?}");
        let fell = (end[0].a[2] - end[0].b[2]).abs();
        let run = (end[0].a[0] - end[0].b[0]).abs();
        assert!((fell - fall * run).abs() < 1e-6, "{pose}: {end:?}");
        assert!((run - 0.885).abs() < 1e-3, "{pose}: {end:?}");
    }
}

/// MODEL-020 (review own-core-39 MATH-003, decided): a level dormer end
/// above the roof that its face rises from is an eave. A hip house of
/// 12 x 8 m at 45 degrees from 3 m (south plane `3 + y`, west plane
/// `3 + x`, their hip `y = x`); a gable dormer with its front on x = 4
/// from y = 1 to 3, its roof running west, cheeks at 60 degrees from
/// 3.5 m (r = tan 60 = sqrt 3), ridge `3.5 + r` on y = 2 above the south
/// plane there (5), so it never comes down and ends at the eave outline
/// x = 0. Its host is the south plane; its cheeks meet it in level lines:
/// the south cheek `3.5 + r (y - 1) = 3 + y` on y_s = (r - 0.5) / (r - 1)
/// = 1.683013, the north cheek `3.5 + r (3 - y) = 3 + y` on y_n =
/// (0.5 + 3 r) / (1 + r) = 2.084936. West of the hip (x < y) the roof is
/// the west plane, lower, so each line is above it from x = 0 to the hip,
/// y_s and y_n long, and each cheek rises from its line: eave (T). The
/// house's west eave under the dormer (y from y_s to y_n) is under its
/// solid and goes. T: 40 - (y_n - y_s) + y_s + y_n = 40 + 2 y_s =
/// 43.366025; `DormerEndAboveRoof` y_n (at x = 0, above the west plane at
/// 3), and no `DormerAboveRoof`: its top, the ridge at `3.5 + r` =
/// 5.232051, is below the house's ridge at 7 (before, 26481f63,
/// `DormerAboveRoof` said y_n, the end's height).
#[test]
fn a_level_dormer_end_above_the_roof_that_its_face_rises_from_is_an_eave() {
    use std::f64::consts::PI;
    use tectora_core::check::WarningKind;
    let w = |x, y| (x, y, 45.0, 3.0, 0.0);
    let p = job_of(
        &[&[w(0.0, 0.0), w(12.0, 0.0), w(12.0, 8.0), w(0.0, 8.0)]],
        &[(
            &[
                (4.0, 1.0, 60.0, 3.5, 0.0, Some(0.0)),
                (4.0, 1.0, 90.0, 3.5, 0.0, None),
                (4.0, 3.0, 60.0, 3.5, 0.0, Some(PI)),
            ],
            (4.0, 3.0),
        )],
    );
    let r = 3f64.sqrt();
    let (ys, yn) = ((r - 0.5) / (r - 1.0), (0.5 + 3.0 * r) / (1.0 + r));
    let g = generate_project(&p).expect("the own core calculates the roof");
    let raised = |y: f64, h: f64| {
        g.iter().flat_map(|g| &g.lines).any(|l| {
            l.dacad_code() == "T"
                && [l.a, l.b]
                    .iter()
                    .all(|v| (v[1] - y).abs() < 1e-9 && (v[2] - (3.0 + y)).abs() < 1e-9)
                && (l.length() - h).abs() < 1e-6
        })
    };
    assert!(raised(ys, ys), "south cheek: {:?}", g[0].lines);
    assert!(raised(yn, yn), "north cheek: {:?}", g[0].lines);
    let c = codes(&p);
    assert!((c["T"] - (40.0 + 2.0 * ys)).abs() < 1e-6, "{c:?}");
    assert!(!c.contains_key("P"), "{c:?}");
    let of = |kind: WarningKind| -> Vec<f64> {
        g.iter()
            .flat_map(|g| &g.warnings)
            .filter(|w| w.kind == kind)
            .map(|w| w.value)
            .collect()
    };
    let high = of(WarningKind::DormerEndAboveRoof);
    assert_eq!(high.len(), 1, "{high:?}");
    assert!((high[0] - yn).abs() < 1e-6, "{high:?}");
    assert!(
        of(WarningKind::DormerAboveRoof).is_empty(),
        "{:?}",
        g[0].warnings
    );
}

/// MODEL-020 (review own-core-43 MATH-006, decided): `DormerEndAboveRoof`
/// is told only where the end stands above the roof under it over more
/// than `DRAWN_EPS`; a shorter stretch is a stub, there in one pose and
/// gone in another (seed 62771: 0.44 mm told as 0.46 m). A house of
/// 12 x 8 m from 3 m, its south wall at 45 degrees (south plane `3 + y`),
/// its west wall at `west` degrees (w = tan west, west plane `3 + w x`,
/// their hip `y = w x`), the rest at 45; a gable dormer with its front on
/// x = 4 from y = 0.05 to 0.25, cheeks at 60 degrees (r = tan 60) from
/// 3 m, running west to the eave outline x = 0 (its ridge `3 + 0.1 r` =
/// 3.173 on y = 0.15 stays above the south plane, 3.15). Its cheeks meet
/// the south plane in level lines: `3 + r (y - 0.05) = 3 + y` on y_s =
/// 0.05 r / (r - 1) = 0.118301 and `3 + r (0.25 - y) = 3 + y` on y_n =
/// 0.25 r / (1 + r) = 0.158494. West of the hip (x < y / w) the roof under
/// each line is the west plane, lower: the line stands above it from the
/// hip to x = 0, y / w long, at most y (at x = 0, over 3) high. At 89
/// degrees those stretches are y_s / w = 2.07 mm and y_n / w = 2.77 mm,
/// shorter than drawn: no finding. At 80 degrees they are 20.9 and
/// 27.9 mm: the finding, y_n = 0.158494 m, the north line at x = 0.
#[test]
fn a_dormer_end_above_the_roof_over_less_than_drawn_is_no_finding() {
    use std::f64::consts::PI;
    use tectora_core::check::WarningKind;
    let r = 3f64.sqrt();
    let (ys, yn) = (0.05 * r / (r - 1.0), 0.25 * r / (1.0 + r));
    for (west, want) in [(89.0f64, None), (80.0, Some(yn))] {
        let w = west.to_radians().tan();
        let short = ys.min(yn) / w;
        assert_eq!(short <= tectora_roof::predicates::DRAWN_EPS, want.is_none());
        let house: &[Wall5] = &[
            (0.0, 0.0, 45.0, 3.0, 0.0),
            (12.0, 0.0, 45.0, 3.0, 0.0),
            (12.0, 8.0, 45.0, 3.0, 0.0),
            (0.0, 8.0, west, 3.0, 0.0),
        ];
        let p = job_of(
            &[house],
            &[(
                &[
                    (4.0, 0.05, 60.0, 3.0, 0.0, Some(0.0)),
                    (4.0, 0.05, 90.0, 3.0, 0.0, None),
                    (4.0, 0.25, 60.0, 3.0, 0.0, Some(PI)),
                ],
                (4.0, 0.25),
            )],
        );
        for pose in ["drawn", "moved", "turned", "turned90", "mirrored"] {
            let q = if pose == "drawn" {
                p.clone()
            } else {
                in_pose(&p, pose)
            };
            let g = generate_project(&q).expect("the own core calculates the roof");
            let high: Vec<f64> = g
                .iter()
                .flat_map(|g| &g.warnings)
                .filter(|w| w.kind == WarningKind::DormerEndAboveRoof)
                .map(|w| w.value)
                .collect();
            match want {
                None => assert!(high.is_empty(), "{west} {pose}: {high:?}"),
                Some(v) => {
                    assert_eq!(high.len(), 1, "{west} {pose}: {high:?}");
                    assert!((high[0] - v).abs() < 1e-6, "{west} {pose}: {high:?}");
                }
            }
        }
    }
}

/// MODEL-020 (harness seed 6133 of review own-core-43): where a dormer's
/// end line leaves another dormer's face exactly at a corner of that face
/// in plan, the end is measured on the roof under it on both sides of the
/// corner in every pose. A hip house of 12 x 9 m at 45 degrees from 3 m
/// (west plane `3 + x`, south plane `3 + y`). A shed dormer with its front
/// on x = 5.17 from y = 2.754 to 5.754, upright cheeks from 4.489 m running
/// west, its roof at 45 degrees with a 0.2 m overhang: eave on x = 5.37 at
/// 4.489, plane `9.859 - x`. It meets the south plane on `y = 6.859 - x`,
/// its end line, from the cheek (1.105, 5.754) to the hip (3.4295, 3.4295).
/// A second shed dormer with its front on x = 1.367 from y = 5.72 to 8.72,
/// upright cheeks from 5.38 m with 0.2 m overhangs, so its roof reaches
/// y = 5.52; the first dormer's end line leaves it there, at x = 1.339, a
/// corner of what is left of that roof. From there to the hip the roof
/// under the line is the west plane, and the line stands highest at that
/// corner: `9.859 - 1.339 - (3 + 1.339)` = 4.181 m. West of it the roof under
/// it is the second dormer's, higher (3.13 m under the line at the corner);
/// over the west plane carried on to the line's end it would be 4.649 m,
/// which the moved pose told.
#[test]
fn a_dormer_end_leaving_another_dormer_at_its_corner_is_as_high_in_every_pose() {
    use std::f64::consts::PI;
    use tectora_core::check::WarningKind;
    let house: &[Wall5] = &[
        (0.0, 0.0, 45.0, 3.0, 0.0),
        (12.0, 0.0, 45.0, 3.0, 0.0),
        (12.0, 9.0, 45.0, 3.0, 0.0),
        (0.0, 9.0, 45.0, 3.0, 0.0),
    ];
    let p = job_of(
        &[house],
        &[
            (
                &[
                    (5.17, 2.754, 90.0, 4.489, 0.0, Some(0.0)),
                    (5.17, 2.754, 45.0, 4.489, 0.2, None),
                    (5.17, 5.754, 90.0, 4.489, 0.0, Some(PI)),
                ],
                (5.17, 5.754),
            ),
            (
                &[
                    (1.367, 5.72, 90.0, 5.38, 0.2, Some(0.0)),
                    (1.367, 5.72, 20.0, 5.38, 0.0, None),
                    (1.367, 8.72, 90.0, 5.38, 0.2, Some(PI)),
                ],
                (1.367, 8.72),
            ),
        ],
    );
    let want = 9.859 - 1.339 - (3.0 + 1.339);
    for pose in ["drawn", "moved", "turned", "turned90", "mirrored"] {
        let q = if pose == "drawn" {
            p.clone()
        } else {
            in_pose(&p, pose)
        };
        let g = generate_project(&q).expect("the own core calculates the roof");
        let high: Vec<(Option<usize>, f64)> = g
            .iter()
            .flat_map(|g| &g.warnings)
            .filter(|w| w.kind == WarningKind::DormerEndAboveRoof)
            .map(|w| (w.dormer, w.value))
            .collect();
        assert_eq!(high.len(), 1, "{pose}: {high:?}");
        assert_eq!(high[0].0, Some(0), "{pose}: {high:?}");
        assert!((high[0].1 - want).abs() < 1e-6, "{pose}: {high:?}");
    }
}

/// MODEL-020 (review own-core-43 mutant O05): `DormerAboveRoof` is told
/// against the highest point of the building's roof without dormers, not
/// of what the dormers leave of it. A triangular lean-to: its eave wall
/// from (0, 0) to (8, 0) at 30 degrees from 3 m (s = tan 30, plane
/// `3 + s y`), gable walls to the top corner (4, 6) and back: its top is
/// that corner, `3 + 6 s` = 6.464102. A gable dormer with its front on
/// y = 3 from x = 3.2 to 5.2, cheeks at 45 degrees from 6 m (ridge 7 on
/// x = 4.2) running north. Its cheeks' eaves (6) stay above the plane as
/// far as the outline (it leaves them at y = 4.8 and 4.2, where the plane
/// is 5.771 and 5.425), and over the top corner its roof is 6 + 0.8 = 6.8
/// on x = 4: the dormer takes the corner, and of the building's roof
/// there is left nothing higher than 5.771. The dormer's top, 7, stands
/// above the building's top by `4 - 6 s` = 0.535898 m (and above what the
/// dormer leaves by 1.229 m, which is not the finding).
#[test]
fn a_dormer_top_is_told_against_the_building_top_it_covers() {
    use tectora_core::check::WarningKind;
    let s = 30f64.to_radians().tan();
    let p = job_of(
        &[&[
            (0.0, 0.0, 30.0, 3.0, 0.0),
            (8.0, 0.0, 90.0, 3.0, 0.0),
            (4.0, 6.0, 90.0, 3.0, 0.0),
        ]],
        &[(&gable_dormer((3.2, 3.0), (5.2, 3.0), 6.0), (5.2, 3.0))],
    );
    for pose in ["drawn", "moved", "turned", "turned90", "mirrored"] {
        let q = if pose == "drawn" {
            p.clone()
        } else {
            in_pose(&p, pose)
        };
        let g = generate_project(&q).expect("the own core calculates the roof");
        let above: Vec<(Option<usize>, f64)> = g
            .iter()
            .flat_map(|g| &g.warnings)
            .filter(|w| w.kind == WarningKind::DormerAboveRoof)
            .map(|w| (w.dormer, w.value))
            .collect();
        assert_eq!(above.len(), 1, "{pose}: {above:?}");
        assert_eq!(above[0].0, Some(0), "{pose}: {above:?}");
        assert!(
            (above[0].1 - (4.0 - 6.0 * s)).abs() < 1e-6,
            "{pose}: {above:?}"
        );
    }
}

/// MODEL-020, MODEL-018 (review own-core-43 GAP-MATH-001, decided; seed
/// 66085): a dormer whose top stands exactly `DORMER_ABOVE_TOL` above its
/// building's top stands within it: no finding, in every pose. The lean-to
/// of the test above (top `3 + 6 s`), the gable dormer's cheeks from
/// `e = 2.05 + 6 s` = 5.514102 m: its top `e + 1` is 0.05 m above the
/// building's top. A dormer a tenth of a millimetre higher is told, 0.0501.
#[test]
fn a_dormer_top_exactly_the_tolerance_above_the_roof_is_no_finding_in_every_pose() {
    use tectora_core::check::WarningKind;
    let s = 30f64.to_radians().tan();
    for (rise, want) in [(0.0, None), (0.0001, Some(0.0501))] {
        let e = 2.05 + 6.0 * s + rise;
        let p = job_of(
            &[&[
                (0.0, 0.0, 30.0, 3.0, 0.0),
                (8.0, 0.0, 90.0, 3.0, 0.0),
                (4.0, 6.0, 90.0, 3.0, 0.0),
            ]],
            &[(&gable_dormer((3.2, 3.0), (5.2, 3.0), e), (5.2, 3.0))],
        );
        for pose in ["drawn", "moved", "turned", "turned90", "mirrored"] {
            let q = if pose == "drawn" {
                p.clone()
            } else {
                in_pose(&p, pose)
            };
            let g = generate_project(&q).expect("the own core calculates the roof");
            let above: Vec<f64> = g
                .iter()
                .flat_map(|g| &g.warnings)
                .filter(|w| w.kind == WarningKind::DormerAboveRoof)
                .map(|w| w.value)
                .collect();
            match want {
                None => assert!(above.is_empty(), "{rise} {pose}: {above:?}"),
                Some(v) => {
                    assert_eq!(above.len(), 1, "{rise} {pose}: {above:?}");
                    assert!((above[0] - v).abs() < 1e-6, "{rise} {pose}: {above:?}");
                }
            }
        }
    }
}

/// MODEL-018 (review own-core-43 GAP-MATH-001, decided; seed 85529): an
/// eave exactly `DRAWN_EPS` above the roof of another building that rises
/// away from it lies on it as drawn, a gutter, and the wall step under it
/// is the same line, in every pose. An L-shaped hip house at 45 degrees
/// from 3 m, no overhangs (east plane of its wing `3 + (12 - x)`, from its
/// hip at y = 12 - x); a block of 4 x 5 m from (11.005, -1.531), hips at 45
/// degrees from 4 m, no overhang. The block's west eave on x = 11.005 at
/// 4 m lies 5 mm above the house's east plane (3.995) from the hip, y =
/// 0.995, to its corner y = 3.469: a gutter (S) of 2.474 m, and no wall
/// abutment (WH) beside it; south of the hip it is an eave (T), 2.526 m.
#[test]
fn an_eave_exactly_drawn_eps_above_a_roof_is_a_gutter_in_every_pose() {
    let p = job_of(
        &[
            &[
                (0.0, 0.0, 45.0, 3.0, 0.0),
                (12.0, 0.0, 45.0, 3.0, 0.0),
                (12.0, 9.0, 45.0, 3.0, 0.0),
                (7.0, 9.0, 45.0, 3.0, 0.0),
                (7.0, 14.0, 45.0, 3.0, 0.0),
                (0.0, 14.0, 45.0, 3.0, 0.0),
            ],
            &[
                (11.005, -1.531, 45.0, 4.0, 0.0),
                (15.005, -1.531, 45.0, 4.0, 0.0),
                (15.005, 3.469, 45.0, 4.0, 0.0),
                (11.005, 3.469, 45.0, 4.0, 0.0),
            ],
        ],
        &[],
    );
    on_segment_in_every_pose(
        &p,
        (11.005, 0.995, 4.0),
        (11.005, 3.469, 4.0),
        |pose, on| {
            assert_eq!(on.len(), 1, "{pose}: {on:?}");
            assert!((on["S"] - 2.474).abs() < 1e-6, "{pose}: {on:?}");
        },
    );
    on_segment_in_every_pose(
        &p,
        (11.005, -1.531, 4.0),
        (11.005, 0.995, 4.0),
        |pose, on| {
            assert_eq!(on.len(), 1, "{pose}: {on:?}");
            assert!((on["T"] - 2.526).abs() < 1e-6, "{pose}: {on:?}");
        },
    );
    on_segment_in_every_pose(
        &p,
        (11.005, 0.995, 3.995),
        (11.005, 3.469, 3.995),
        |pose, on| {
            assert!(on.is_empty(), "{pose}: {on:?}");
        },
    );
}

/// MODEL-018, MODEL-020, MODEL-012 (review own-core-43 MATH-002, seed
/// 2149): a wall abutment on another building's wall stays where a dormer
/// of that building ends on the same wall line: it lies on the side of the
/// dormer's solid, not in it. A hip house of 10 x 9 m at 35 degrees from
/// 3 m (t = tan 35, east plane `3 + t (10 - x)`, its east hips from
/// (10, 0) and (10, 9)); building B of 4 x 5 m from (4.634, 0.791), hips
/// at 30 degrees from 4 m, no overhang; a gable dormer on B with its front
/// on x = 6.021 running east to B's eave outline, its east wall x = 8.634,
/// where it ends in a gable. The house's east plane ends on B's east wall
/// at `3 + 1.366 t` = 3.956483, between its hips from y = 1.366 to B's
/// corner y = 5.791, and B's wall stands above it all along (B's eave 4,
/// and from y = 1.366 to 1.873 the dormer's gable end above that): one
/// level line, the plane rising towards the wall: WV 4.425 m, in every
/// pose (turned by 37 degrees it lost the 0.507 m under the dormer's end).
/// So too on B's south wall y = 0.791, where the dormer's roof begins (its
/// part south of it lies beside B and has no roof): the house's south
/// plane `3 + t y` ends on it at 3.553865 from x = 4.634 to 8.634, rising
/// towards it: WV 4 m (before, only the 1.387 m west of the dormer's
/// front), and on B's east wall from y = 0.791 to the hip at 1.366,
/// rising from 3.553865 to 3.956483: WS `0.575 sqrt(1 + t^2)` = 0.701945
/// m (before, none).
#[test]
fn a_wall_abutment_on_the_wall_a_dormer_ends_on_stays_in_every_pose() {
    use std::f64::consts::PI;
    let w = |x, y| (x, y, 35.0, 3.0, 0.0);
    let b = |x, y| (x, y, 30.0, 4.0, 0.0);
    let p = job_of(
        &[
            &[w(0.0, 0.0), w(10.0, 0.0), w(10.0, 9.0), w(0.0, 9.0)],
            &[
                b(4.634, 0.791),
                b(8.634, 0.791),
                b(8.634, 5.791),
                b(4.634, 5.791),
            ],
        ],
        &[(
            &[
                (6.021, 2.43, 45.0, 3.867, 0.2, Some(PI)),
                (6.021, 2.43, 90.0, 3.867, 0.0, None),
                (6.021, -0.57, 45.0, 3.867, 0.2, Some(0.0)),
            ],
            (6.021, -0.57),
        )],
    );
    let t = 35f64.to_radians().tan();
    let z = 3.0 + t * (10.0 - 8.634);
    for pose in ["drawn", "moved", "turned", "turned90", "mirrored"] {
        let q = if pose == "drawn" {
            p.clone()
        } else {
            in_pose(&p, pose)
        };
        let g = generate_project(&q).expect("the own core calculates the roof");
        let (a, e) = (
            posed_point((8.634, 1.366), pose),
            posed_point((8.634, 5.791), pose),
        );
        let on = near_segment(&g, [a.0, a.1, z], [e.0, e.1, z], 1e-5);
        assert_eq!(on.len(), 1, "{pose}: {on:?}");
        assert!((on["WV"] - 4.425).abs() < 1e-6, "{pose}: {on:?}");
        let zs = 3.0 + t * 0.791;
        let (a, e) = (
            posed_point((4.634, 0.791), pose),
            posed_point((8.634, 0.791), pose),
        );
        let on = near_segment(&g, [a.0, a.1, zs], [e.0, e.1, zs], 1e-5);
        assert_eq!(on.len(), 1, "{pose}: {on:?}");
        assert!((on["WV"] - 4.0).abs() < 1e-6, "{pose}: {on:?}");
        let e = posed_point((8.634, 1.366), pose);
        let s = posed_point((8.634, 0.791), pose);
        let on = near_segment(&g, [s.0, s.1, zs], [e.0, e.1, z], 1e-5);
        assert_eq!(on.len(), 1, "{pose}: {on:?}");
        assert!(
            (on["WS"] - 0.575 * (1.0 + t * t).sqrt()).abs() < 1e-6,
            "{pose}: {on:?}"
        );
    }
}

/// MODEL-020, MODEL-012 (review own-core-43 MATH-002, seed 60078): what
/// lies under the overhang a dormer stands on stays, also a line where
/// another building's roof ends on the wall under that overhang, in every
/// pose. An L house at 35 degrees from 3 m with 0.5 m overhang (t =
/// tan 35); building B of 4 x 5 m from (9.84, 0.414), hips at 35 degrees
/// from 3 m, no overhang, against the house's east wall x = 10; a gable
/// dormer on the house, turned by 16.4 degrees, running east over that
/// wall to the eave outline x = 10.5. B's west plane `3 + t (x - 9.84)`
/// ends on the house's wall at `3 + 0.16 t` = 3.112033, under the
/// house's overhang (there `3 + 0.5 t` = 3.350), between B's west hips
/// from y = 0.414 + 0.16 to 5.414 - 0.16: a level line, the plane falling
/// towards the wall: WH 4.680 m, whole, the dormer standing on the
/// overhang above it (as drawn it lost 1.986 m between the dormer's
/// cheeks, mirrored 2.502 m).
#[test]
fn a_wall_abutment_under_the_overhang_a_dormer_stands_on_stays_in_every_pose() {
    let w = |x, y| (x, y, 35.0, 3.0, 0.5);
    let b = |x, y| (x, y, 35.0, 3.0, 0.0);
    let p = job_of(
        &[
            &[
                w(0.0, 0.0),
                w(10.0, 0.0),
                w(10.0, 7.0),
                w(5.0, 7.0),
                w(5.0, 12.0),
                w(0.0, 12.0),
            ],
            &[
                b(9.84, 0.414),
                b(13.84, 0.414),
                b(13.84, 5.414),
                b(9.84, 5.414),
            ],
        ],
        &[(
            &[
                (4.71, 3.31, 55.0, 5.405, 0.2, Some(3.427994994132841)),
                (4.71, 3.31, 90.0, 5.405, 0.0, None),
                (5.388, 1.008, 55.0, 5.405, 0.2, Some(0.2864023405430478)),
            ],
            (5.388, 1.008),
        )],
    );
    let z = 3.0 + 35f64.to_radians().tan() * 0.16;
    for pose in ["drawn", "moved", "turned", "turned90", "mirrored"] {
        let q = if pose == "drawn" {
            p.clone()
        } else {
            in_pose(&p, pose)
        };
        let g = generate_project(&q).expect("the own core calculates the roof");
        let (a, e) = (
            posed_point((10.0, 0.574), pose),
            posed_point((10.0, 5.254), pose),
        );
        let on = near_segment(&g, [a.0, a.1, z], [e.0, e.1, z], 1e-5);
        assert_eq!(on.len(), 1, "{pose}: {on:?}");
        assert!((on["WH"] - 4.680).abs() < 1e-6, "{pose}: {on:?}");
    }
}

/// MODEL-018, MODEL-010, MODEL-012 (review own-core-43 MATH-001, decided):
/// two dormers whose walls touch give the roof they give a millimetre
/// apart: a gutter between their roofs over the whole length they meet,
/// overhangs included, and no wall abutment between their walls. A hip
/// house of 12 x 9 m at 25 degrees from 3 m with 0.5 m overhang (its west
/// eave outline x = -0.5); two gable dormers, fronts on x = 0.794 from
/// y = 3.999 to 6.399 and from 6.399 + g to 8.799 + g, cheeks at 55
/// degrees (r = tan 55) from 4.982 m with 0.2 m overhang on cheeks and
/// fronts, running west to the eave outline. Dormer 0's north cheek
/// `4.982 + r (6.599 - y)` and dormer 1's south cheek `4.982 + r (y -
/// 6.199 - g)` meet on y = 6.399 + g / 2 at `4.982 + r (0.2 - g / 2)`,
/// both rising away from it, from x = -0.5 to the fronts' overhang x =
/// 0.994: S 1.494 m and nothing else on that line, at g = 0 and 1 mm
/// either way, in every pose (before, at g = 0, WH 1.294 m between the
/// walls and no line over the 0.2 m of overhang).
#[test]
fn two_dormers_wall_to_wall_have_a_gutter_between_them_in_every_pose() {
    use std::f64::consts::PI;
    let r = 55f64.to_radians().tan();
    for g in [0.0, 0.001, -0.001] {
        let p = job_of(
            &[&[
                (0.0, 0.0, 25.0, 3.0, 0.5),
                (12.0, 0.0, 25.0, 3.0, 0.5),
                (12.0, 9.0, 25.0, 3.0, 0.5),
                (0.0, 9.0, 25.0, 3.0, 0.5),
            ]],
            &[
                (
                    &[
                        (0.794, 3.999, 55.0, 4.982, 0.2, Some(0.0)),
                        (0.794, 3.999, 90.0, 4.982, 0.2, None),
                        (0.794, 6.399, 55.0, 4.982, 0.2, Some(PI)),
                    ],
                    (0.794, 6.399),
                ),
                (
                    &[
                        (0.794, 6.399 + g, 55.0, 4.982, 0.2, Some(0.0)),
                        (0.794, 6.399 + g, 90.0, 4.982, 0.2, None),
                        (0.794, 8.799 + g, 55.0, 4.982, 0.2, Some(PI)),
                    ],
                    (0.794, 8.799 + g),
                ),
            ],
        );
        let (y, z) = (6.399 + g / 2.0, 4.982 + r * (0.2 - g / 2.0));
        for pose in ["drawn", "moved", "turned", "turned90", "mirrored"] {
            let q = if pose == "drawn" {
                p.clone()
            } else {
                in_pose(&p, pose)
            };
            let geo = generate_project(&q).expect("the own core calculates the roof");
            let (a, b) = (posed_point((-0.5, y), pose), posed_point((0.994, y), pose));
            let on = near_segment(&geo, [a.0, a.1, z], [b.0, b.1, z], 1e-5);
            assert_eq!(on.len(), 1, "{g} {pose}: {on:?}");
            assert!((on["S"] - 1.494).abs() < 1e-6, "{g} {pose}: {on:?}");
        }
    }
}

/// MODEL-018 (seed 4213 of the own-core harness): a side of a face is taken
/// for the line where two planes meet only on a wall line of the other
/// building, so a line where a dormer leaves the host's roof is the same in
/// every pose. A gable house of 12 x 9 m at 30 degrees from 3 m with a
/// 0.3 m overhang (south plane `3 + tan 30 (y + 0.3)`, ridge on y = 4.5 at
/// 5.771281); a hipped dormer at 45 degrees from 5.09 m with its front on
/// x = 8.656 from y = 2.983 to 4.983, running east past the house end. Its
/// front face rises east from the front, `5.09 + (x - 8.656)`, and meets
/// the south plane in a hip from the front at y = 2.09 / tan 30 - 0.3 =
/// 3.319986 up to the ridge; its north face `6.29 - (y - 3.983)` passes
/// 1.7 mm over the house ridge, so the hip's top end is a knife edge of a
/// millimetre. Whichever end the join gives it, it gives it in every pose:
/// the cut along the line where the dormer's front face meets the south
/// plane is no wall of the house, so a face side lying on it stays a side.
#[test]
fn a_hip_where_a_dormer_leaves_the_roof_over_a_ridge_is_the_same_in_every_pose() {
    use std::f64::consts::PI;
    let p = job_of(
        &[&[
            (0.0, 0.0, 30.0, 3.0, 0.3),
            (12.0, 0.0, 90.0, 3.0, 0.0),
            (12.0, 9.0, 30.0, 3.0, 0.3),
            (0.0, 9.0, 90.0, 3.0, 0.0),
        ]],
        &[(
            &[
                (8.656, 4.983, 45.0, 5.09, 0.2, Some(PI)),
                (8.656, 4.983, 45.0, 5.09, 0.0, None),
                (8.656, 2.983, 45.0, 5.09, 0.2, Some(0.0)),
            ],
            (8.656, 2.983),
        )],
    );
    let drawn = generate_project(&p).expect("the own core calculates the roof");
    let y0 = 2.09 / 30f64.to_radians().tan() - 0.3;
    let k = |g: &[tectora_core::roof::RoofGeometry]| -> Vec<f64> {
        g.iter()
            .flat_map(|g| &g.lines)
            .filter(|l| l.dacad_code() == "K")
            .map(|l| l.length())
            .collect()
    };
    let hip = k(&drawn);
    assert_eq!(hip.len(), 1, "{hip:?}");
    let a = [8.656, y0, 5.09];
    let b = [9.3373, 4.5, 5.7713];
    assert!(
        (near_segment(&drawn, a, b, 2e-3)["K"] - hip[0]).abs() < 1e-9,
        "the hip runs from the front up to the ridge"
    );
    for pose in ["moved", "turned", "turned90", "mirrored"] {
        let geo = generate_project(&in_pose(&p, pose)).expect("the own core calculates the roof");
        let posed = k(&geo);
        assert_eq!(posed.len(), 1, "{pose}: {posed:?}");
        assert!(
            (posed[0] - hip[0]).abs() < 1e-6,
            "{pose}: {} against {}",
            posed[0],
            hip[0]
        );
    }
}

/// MODEL-020 (review own-core-39 MATH-003, decided): a level dormer end
/// above the roof that is the highest edge of its face (the face falls
/// away from it) is a shed top. A gable house of
/// 10 x 8 m at 45 degrees from 3 m (south plane `3 + y`, north plane
/// `11 - y`, ridge on y = 4 at 7); a shed dormer with its front on y = 1
/// from x = 4 to 6, its roof at 20 degrees (s = tan 20) from 6.5 m running
/// north, upright cheeks. Its roof `6.5 + s (y - 1)` comes down to its
/// host, the south plane carried on past the ridge, on y_t = (3.5 - s) /
/// (1 - s) = 4.930634, beyond the ridge: there the roof is the north
/// plane, lower by `(3 + y_t) - (11 - y_t)` = 2 y_t - 8 = 1.861267 m. The
/// line is level and the dormer's roof rises to it from the front (6.5 at
/// y = 1, 3 + y_t = 7.930634 at y_t): the highest edge of its face, which
/// falls away from it: a shed top (P), 2 m. T: the two eaves 2 x 10 and the dormer's front 2 = 22;
/// the ridge loses the 2 m under the dormer: F 8. `DormerEndAboveRoof`
/// 2 y_t - 8; `DormerAboveRoof` its top `3 + y_t` less the house's ridge
/// 7, y_t - 4 = 0.930634 (before, 26481f63, it said 2 y_t - 8, the end's
/// height).
#[test]
fn a_level_dormer_end_above_the_roof_that_its_face_falls_away_from_is_a_shed_top() {
    use std::f64::consts::PI;
    use tectora_core::check::WarningKind;
    let p = job_of(
        &[&[
            (0.0, 0.0, 45.0, 3.0, 0.0),
            (10.0, 0.0, 90.0, 3.0, 0.0),
            (10.0, 8.0, 45.0, 3.0, 0.0),
            (0.0, 8.0, 90.0, 3.0, 0.0),
        ]],
        &[(
            &[
                (4.0, 1.0, 90.0, 6.5, 0.0, Some(1.5 * PI)),
                (4.0, 1.0, 20.0, 6.5, 0.0, None),
                (6.0, 1.0, 90.0, 6.5, 0.0, Some(0.5 * PI)),
            ],
            (6.0, 1.0),
        )],
    );
    let s = 20f64.to_radians().tan();
    let yt = (3.5 - s) / (1.0 - s);
    let g = generate_project(&p).expect("the own core calculates the roof");
    let top: Vec<_> = g
        .iter()
        .flat_map(|g| &g.lines)
        .filter(|l| l.dacad_code() == "P")
        .collect();
    assert_eq!(top.len(), 1, "{top:?}");
    assert!(
        [top[0].a, top[0].b]
            .iter()
            .all(|v| (v[1] - yt).abs() < 1e-9 && (v[2] - (3.0 + yt)).abs() < 1e-9),
        "{top:?}"
    );
    let c = codes(&p);
    assert!((c["P"] - 2.0).abs() < 1e-9, "{c:?}");
    assert!((c["T"] - 22.0).abs() < 1e-9, "{c:?}");
    assert!((c["F"] - 8.0).abs() < 1e-9, "{c:?}");
    let of = |kind: WarningKind| -> Vec<f64> {
        g.iter()
            .flat_map(|g| &g.warnings)
            .filter(|w| w.kind == kind)
            .map(|w| w.value)
            .collect()
    };
    let high = of(WarningKind::DormerEndAboveRoof);
    assert_eq!(high.len(), 1, "{high:?}");
    assert!((high[0] - (2.0 * yt - 8.0)).abs() < 1e-6, "{high:?}");
    let top = of(WarningKind::DormerAboveRoof);
    assert_eq!(top.len(), 1, "{top:?}");
    assert!((top[0] - (yt - 4.0)).abs() < 1e-6, "{top:?}");
}

/// MODEL-020 (review own-core-39 GAP-MATH-001, decided): a dormer takes
/// roof only from what lies directly under it as seen from above on its
/// own building's roof; a lower building's roof hidden under the upper
/// building's overhang is not under the dormer and stays. House A of
/// 10 x 8 m, its long sides at 25 degrees from 3 m with 0.5 m overhang
/// (south plane `3 + a (y + 0.5)`, a = tan 25), gables east and west;
/// building B from (3, -3) to (7, -0.1), a hip roof at 30 degrees from
/// 2 m, which runs under A's south overhang (y from -0.5 to -0.1, at 2.0
/// to 2.23 under A's 3.0 to 3.19); a shed dormer 2 m wide (x from 4 to 6)
/// with its front on y = -0.4, on A's overhang, its roof at 10 degrees
/// (b = tan 10) from 3.6 m. The dormer's roof `3.6 + b (y + 0.4)` comes
/// down to A's south plane on y_t = (0.6 + 0.4 b - 0.5 a) / (a - b)
/// = 1.508297, so its plan is 2 (y_t + 0.4) = 3.816594 m². A loses that
/// plan of its south plane, `/ cos 25` = 4.211145 m², and gains the
/// dormer's roof, `/ cos 10`; B keeps all its 11.6 m² of plan,
/// `/ cos 30` = 13.394526 m², the 0.6 m² under A's overhang and the
/// dormer included. A + B + D = 90 / cos 25 - 3.816594 / cos 25 +
/// 3.816594 / cos 10 + 11.6 / cos 30 = 112.362864 m², nothing deducted
/// from B, one opening (the dormer, 4.211145 m², with A), and the
/// footprint is the plan the dormer takes, 3.816594 m². Before, the
/// dormer took 0.6 m² of B's plan (0.692820 m²) from under the overhang.
#[test]
fn a_dormer_leaves_a_lower_buildings_roof_under_the_overhang_it_stands_on() {
    use tectora_core::edit::dormers::{DormerKind, build_dormer, default_params};
    use tectora_core::roof::OpeningKind;
    let mut p = job_of(
        &[
            &[
                (0.0, 0.0, 25.0, 3.0, 0.5),
                (10.0, 0.0, 90.0, 3.0, 0.0),
                (10.0, 8.0, 25.0, 3.0, 0.5),
                (0.0, 8.0, 90.0, 3.0, 0.0),
            ],
            &[
                (3.0, -3.0, 30.0, 2.0, 0.0),
                (7.0, -3.0, 30.0, 2.0, 0.0),
                (7.0, -0.1, 30.0, 2.0, 0.0),
                (3.0, -0.1, 30.0, 2.0, 0.0),
            ],
        ],
        &[],
    );
    let mut d = default_params(DormerKind::Shed, Point2::new(4.0, -0.4), 0.0, 3.6);
    d.width = 2.0;
    d.front_pitch_deg = 10.0;
    d.side_overhang = 0.0;
    d.overhang = 0.0;
    p.dormers.push(build_dormer(&d));
    let (a, b) = (25f64.to_radians().tan(), 10f64.to_radians().tan());
    let cos = |deg: f64| deg.to_radians().cos();
    let yt = (0.6 + 0.4 * b - 0.5 * a) / (a - b);
    let plan = 2.0 * (yt + 0.4);
    assert!((plan - 3.816594).abs() < 1e-6, "{plan}");
    let g = generate_project(&p).expect("the own core calculates the roof");
    let area: Vec<f64> = g
        .iter()
        .map(|g| g.faces.iter().map(|f| f.area).sum())
        .collect();
    let want_a = 90.0 / cos(25.0) - plan / cos(25.0) + plan / cos(10.0);
    let want_b = 11.6 / cos(30.0);
    assert!((area[0] - want_a).abs() < 1e-6, "{area:?}, A {want_a}");
    assert!((area[1] - want_b).abs() < 1e-6, "{area:?}, B {want_b}");
    let deducted_b: f64 = g[1].faces.iter().map(|f| f.deducted).sum();
    assert!(deducted_b.abs() < 1e-9, "B: {deducted_b}");
    assert!(g[1].openings.is_empty(), "{:?}", g[1].openings);
    assert_eq!(g[0].openings.len(), 1, "{:?}", g[0].openings);
    assert_eq!(g[0].openings[0].kind, OpeningKind::Dormer);
    assert!((g[0].openings[0].area - plan / cos(25.0)).abs() < 1e-6);
    let footprint: f64 = g
        .iter()
        .flat_map(|g| &g.footprints)
        .map(|f| tectora_core::geom::signed_area(f).abs())
        .sum();
    assert!((footprint - plan).abs() < 1e-6, "{footprint}");
}

/// MODEL-010, MODEL-012 (review own-core-40 MATH-004): whether the line
/// where two planes meet is level is asked of the whole line, not of each
/// piece the join parts it into, so it has one name in every pose. House A
/// of 20 x 8 m, gables east and west, its long sides at 45 degrees from
/// 3 m (north plane `11 - y`); building B north of it, 24 x 8 m from
/// (-2, 7.2), turned by phi = 0.0008 rad (u = (cos phi, sin phi), n = (-sin
/// phi, cos phi)), gables at its ends, its south plane at 45 degrees from
/// 3 m: `3 + n . (p - (-2, 7.2))`. They meet in the valley `11 - y = 3 -
/// sin phi (x + 2) + cos phi (y - 7.2)`: y(x) = (8 + 7.2 cos phi + sin phi
/// (x + 2)) / (1 + cos phi), rising by k = sin phi / (1 + cos phi) =
/// tan(phi / 2) per metre in x and falling as much in height, from A's
/// west gable x = 0 to its east gable x = 20: 20 k = 8.0 mm of fall, more
/// than `FLAT_RISE`, so a valley (K), 20 sqrt(1 + 2 k^2) long, and no
/// gutter. Before, a piece of it under 5 mm of fall was a gutter (S).
#[test]
fn a_line_where_two_planes_meet_is_level_or_not_as_a_whole_in_every_pose() {
    let phi: f64 = 0.0008;
    let (u, n) = ((phi.cos(), phi.sin()), (-phi.sin(), phi.cos()));
    let p0 = (-2.0, 7.2);
    let p1 = (p0.0 + 24.0 * u.0, p0.1 + 24.0 * u.1);
    let p2 = (p1.0 + 8.0 * n.0, p1.1 + 8.0 * n.1);
    let p3 = (p0.0 + 8.0 * n.0, p0.1 + 8.0 * n.1);
    let p = job_of(
        &[
            &[
                (0.0, 0.0, 45.0, 3.0, 0.0),
                (20.0, 0.0, 90.0, 3.0, 0.0),
                (20.0, 8.0, 45.0, 3.0, 0.0),
                (0.0, 8.0, 90.0, 3.0, 0.0),
            ],
            &[
                (p0.0, p0.1, 45.0, 3.0, 0.0),
                (p1.0, p1.1, 90.0, 3.0, 0.0),
                (p2.0, p2.1, 45.0, 3.0, 0.0),
                (p3.0, p3.1, 90.0, 3.0, 0.0),
            ],
        ],
        &[],
    );
    let k = (phi / 2.0).tan();
    assert!((k - phi.sin() / (1.0 + phi.cos())).abs() < 1e-15);
    let fall = 20.0 * k;
    assert!(fall > tectora_roof::predicates::FLAT_RISE, "{fall}");
    let y = |x: f64| (8.0 + 7.2 * phi.cos() + phi.sin() * (x + 2.0)) / (1.0 + phi.cos());
    let want = 20.0 * (1.0 + 2.0 * k * k).sqrt();
    for pose in ["drawn", "moved", "turned", "mirrored"] {
        let q = if pose == "drawn" {
            p.clone()
        } else {
            in_pose(&p, pose)
        };
        let c = codes(&q);
        assert!(!c.contains_key("S"), "{pose}: {c:?}");
        assert!(
            (c.get("K").copied().unwrap_or(0.0) - want).abs() < 1e-6,
            "{pose}: {c:?}, want K {want}"
        );
    }
    // As drawn, the valley runs from (0, y(0), 11 - y(0)) to
    // (20, y(20), 11 - y(20)).
    let g = generate_project(&p).expect("the own core calculates the roof");
    let ends: Vec<[f64; 3]> = g
        .iter()
        .flat_map(|g| &g.lines)
        .filter(|l| l.dacad_code() == "K")
        .flat_map(|l| [l.a, l.b])
        .collect();
    for x in [0.0, 20.0] {
        assert!(
            ends.iter().any(|v| (v[0] - x).abs() < 1e-9
                && (v[1] - y(x)).abs() < 1e-9
                && (v[2] - (11.0 - y(x))).abs() < 1e-9),
            "{x}: {ends:?}"
        );
    }
}

/// MODEL-010, MODEL-025 (seed 76942 of the own-core harness): pieces lie on
/// one line for naming it level only where each lies on the other's line to
/// rounding; touching within `PIECE_EPS` is not enough. A hip house of 10 x
/// 9 m at 40 degrees from 3 m with a 0.3 m overhang (west plane `3 + tan 40
/// (x + 0.3)`); two gable dormers at 35 degrees from 3.904 m, their fronts
/// turned a little off north, the second half a metre east of the first.
/// The first dormer's faces come down to the west plane in two valleys from
/// their top on it down to its eave height 3.904 m, at x = 0.904 / tan 40 -
/// 0.3 = 0.777345: each falls by more than a metre, so they are valleys (K)
/// and no gutter in every pose. Before, a pose gave both as gutters (S).
#[test]
fn valleys_meeting_at_a_dormer_top_are_valleys_in_every_pose() {
    let p = job_of(
        &[&[
            (0.0, 0.0, 40.0, 3.0, 0.3),
            (10.0, 0.0, 40.0, 3.0, 0.3),
            (10.0, 9.0, 40.0, 3.0, 0.3),
            (0.0, 9.0, 40.0, 3.0, 0.3),
        ]],
        &[
            (
                &[
                    (1.998, 4.698, 35.0, 3.904, 0.0, Some(6.138759705442897)),
                    (1.998, 4.698, 90.0, 3.904, 0.2, None),
                    (2.43, 7.667, 35.0, 3.904, 0.0, Some(2.997167051853104)),
                ],
                (2.43, 7.667),
            ),
            (
                &[
                    (2.493, 4.626, 35.0, 3.904, 0.0, Some(6.138759705442897)),
                    (2.493, 4.626, 90.0, 3.904, 0.2, None),
                    (2.925, 7.595, 35.0, 3.904, 0.0, Some(2.997167051853104)),
                ],
                (2.925, 7.595),
            ),
        ],
    );
    let x0 = 0.904 / 40f64.to_radians().tan() - 0.3;
    let mut drawn = None;
    for pose in ["drawn", "moved", "turned", "turned90", "mirrored"] {
        let q = if pose == "drawn" {
            p.clone()
        } else {
            in_pose(&p, pose)
        };
        let c = codes(&q);
        assert!(!c.contains_key("S"), "{pose}: {c:?}");
        let geo = generate_project(&q).expect("the own core calculates the roof");
        let low: Vec<_> = geo
            .iter()
            .flat_map(|g| &g.lines)
            .filter(|l| l.dacad_code() == "K")
            .filter(|l| {
                let (lo, hi) = if l.a[2] < l.b[2] {
                    (l.a, l.b)
                } else {
                    (l.b, l.a)
                };
                let x = posed_point((x0, 0.0), pose).0;
                let at = if pose == "turned90" || pose == "turned" {
                    true
                } else {
                    (lo[0] - x).abs() < 1e-6
                };
                at && (lo[2] - 3.904).abs() < 1e-9 && hi[2] - lo[2] > 1.0
            })
            .map(|l| l.length())
            .collect();
        assert_eq!(low.len(), 2, "{pose}: {low:?}");
        let total = low[0] + low[1];
        let k = *drawn.get_or_insert(total);
        assert!((total - k).abs() < 1e-6, "{pose}: {total} against {k}");
    }
}

/// MODEL-020 (review own-core-40 MATH-002): the dormer's footprint is the
/// plan it takes, also where a face of a lower building lies partly
/// hidden under the roof it stands on and partly above that roof's plane
/// carried on. House A of 10 x 8 m, its long sides at 25 degrees from 3 m
/// with 0.5 m overhang (south plane `3 + a (y + 0.5)`, a = tan 25), gables
/// east and west; building B from (3, -9) to (7, -0.1), a hip roof at 30
/// degrees (t = tan 30) from 2.6 m: its north face is the triangle from
/// (3, -0.1) and (7, -0.1) to (5, -2.1), at `2.6 + t (-0.1 - y)`. It is
/// below A's plane (hidden under A's overhang) north of y_c, where
/// `2.6 + t (-0.1 - y) = 3 + a (y + 0.5)`: y_c = -(0.4 + 0.1 t + 0.5 a) /
/// (a + t) = -0.661988, and above it south of there, where its middle
/// (5, -0.767) lies. A shed dormer 2 m wide (x from 4 to 6) with its
/// front on y = -0.4 on A's overhang, its roof at 10 degrees (b = tan 10)
/// from 3.6 m, comes down to A's plane on y_t = (0.6 + 0.4 b - 0.5 a) /
/// (a - b) = 1.508297: its plan is 2 (y_t + 0.4) = 3.816594 m², all of it
/// north of y_c, where B is hidden. So the footprint is 3.816594 m², and B
/// keeps its whole plan 4 x 8.9 = 35.6 m², `/ cos 30` = 41.107339 m²: the
/// same as drawn, moved, turned and mirrored. Before, B's whole north face
/// counted as above A's plane by its middle, and the footprint lost the
/// 2 x 0.3 = 0.6 m² of it under the dormer, 3.216594 m².
#[test]
fn a_dormer_footprint_keeps_what_a_lower_face_hides_under_the_roof_in_every_pose() {
    use tectora_core::edit::dormers::{DormerKind, build_dormer, default_params};
    let mut p = job_of(
        &[
            &[
                (0.0, 0.0, 25.0, 3.0, 0.5),
                (10.0, 0.0, 90.0, 3.0, 0.0),
                (10.0, 8.0, 25.0, 3.0, 0.5),
                (0.0, 8.0, 90.0, 3.0, 0.0),
            ],
            &[
                (3.0, -9.0, 30.0, 2.6, 0.0),
                (7.0, -9.0, 30.0, 2.6, 0.0),
                (7.0, -0.1, 30.0, 2.6, 0.0),
                (3.0, -0.1, 30.0, 2.6, 0.0),
            ],
        ],
        &[],
    );
    let mut d = default_params(DormerKind::Shed, Point2::new(4.0, -0.4), 0.0, 3.6);
    d.width = 2.0;
    d.front_pitch_deg = 10.0;
    d.side_overhang = 0.0;
    d.overhang = 0.0;
    p.dormers.push(build_dormer(&d));
    let (a, b, t) = (
        25f64.to_radians().tan(),
        10f64.to_radians().tan(),
        30f64.to_radians().tan(),
    );
    let yc = -(0.4 + 0.1 * t + 0.5 * a) / (a + t);
    assert!((yc + 0.661988).abs() < 1e-6, "{yc}");
    // The middle of B's north face is south of y_c, above A's plane.
    assert!(-(0.2 + 2.1) / 3.0 < yc);
    let yt = (0.6 + 0.4 * b - 0.5 * a) / (a - b);
    let plan = 2.0 * (yt + 0.4);
    assert!((plan - 3.816594).abs() < 1e-6, "{plan}");
    let want_b = 35.6 / 30f64.to_radians().cos();
    for pose in ["drawn", "moved", "turned", "mirrored"] {
        let q = if pose == "drawn" {
            p.clone()
        } else {
            in_pose(&p, pose)
        };
        let g = generate_project(&q).expect("the own core calculates the roof");
        let footprint: f64 = g
            .iter()
            .flat_map(|g| &g.footprints)
            .map(|f| tectora_core::geom::signed_area(f).abs())
            .sum();
        assert!((footprint - plan).abs() < 1e-6, "{pose}: {footprint}");
        let area_b: f64 = g[1].faces.iter().map(|f| f.area).sum();
        assert!(
            (area_b - want_b).abs() < 1e-6,
            "{pose}: B {area_b}, want {want_b}"
        );
    }
}

/// MODEL-020 (review own-core-40 GAP-MATH-001, decided): a dormer of which
/// no roof is built does not vanish silently: the roof carries
/// `DormerWithoutRoof` on it, its value the dormer's width along its front.
/// A gable house of 10 x 8 m at 45 degrees from 3 m (south plane `3 + y`,
/// north plane `11 - y`); a shed dormer with its front on y = 3 from x = 4
/// to 6, its roof at 20 degrees (s = tan 20) from 3.5 m running north.
/// Its host is the south plane, 6 m high at its front; its roof
/// `3.5 + s (y - 3)` never comes up to that plane carried on (`3 + y`,
/// rising faster): nothing of it lies above its host, so it has no roof.
/// The roof is the house's alone, 2 x 10 x 4 / cos 45 = 113.137085 m²,
/// with no opening and no footprint, the same as drawn, moved, turned and
/// mirrored; the finding names dormer 0 with its width, 2 m.
#[test]
fn a_dormer_with_no_roof_above_its_host_plane_says_so() {
    use std::f64::consts::PI;
    use tectora_core::check::WarningKind;
    let p = job_of(
        &[&[
            (0.0, 0.0, 45.0, 3.0, 0.0),
            (10.0, 0.0, 90.0, 3.0, 0.0),
            (10.0, 8.0, 45.0, 3.0, 0.0),
            (0.0, 8.0, 90.0, 3.0, 0.0),
        ]],
        &[(
            &[
                (4.0, 3.0, 90.0, 3.5, 0.0, Some(1.5 * PI)),
                (4.0, 3.0, 20.0, 3.5, 0.0, None),
                (6.0, 3.0, 90.0, 3.5, 0.0, Some(0.5 * PI)),
            ],
            (6.0, 3.0),
        )],
    );
    let want = 80.0 / 45f64.to_radians().cos();
    for pose in ["drawn", "moved", "turned", "mirrored"] {
        let q = if pose == "drawn" {
            p.clone()
        } else {
            in_pose(&p, pose)
        };
        let g = generate_project(&q).expect("the own core calculates the roof");
        let area: f64 = g.iter().flat_map(|g| &g.faces).map(|f| f.area).sum();
        assert!((area - want).abs() < 1e-6, "{pose}: {area}, want {want}");
        assert!(g.iter().all(|g| g.openings.is_empty()), "{pose}");
        assert!(g.iter().all(|g| g.footprints.is_empty()), "{pose}");
        let none: Vec<_> = g
            .iter()
            .flat_map(|g| &g.warnings)
            .filter(|w| w.kind == WarningKind::DormerWithoutRoof)
            .collect();
        assert_eq!(none.len(), 1, "{pose}: {none:?}");
        assert_eq!(none[0].dormer, Some(0), "{pose}");
        assert!((none[0].value - 2.0).abs() < 1e-9, "{pose}: {none:?}");
    }
}

/// MODEL-020 (review own-core-48 MATH-002 and GAP-MATH-004, decided; the
/// harness job 44982): a dormer whose roof above its host plane, taken
/// alone, is nowhere wider than `DRAWN_EPS` has no roof as drawn. An L
/// house at 45 degrees from 3 m with 0.5 m overhangs; a gable dormer with
/// its front on x = 8.255 from y = 4.912 to 5.912, cheeks at 55 degrees
/// from 5.375 m, running east on the east wing's north plane `11.5 - y`.
/// Its planes `5.375 + tan 55 (y - 4.912)` and `5.375 + tan 55 (5.912 -
/// y)` are above that plane only from y = (6.125 + 4.912 tan 55) / (1 +
/// tan 55) = 5.411557 to (5.375 + 5.912 tan 55 - 11.5) / (tan 55 - 1) =
/// 5.414508, 2.95 mm, and at most 1.07 mm high. So the roof is the house's
/// alone, area and lines as without the dormer, and the dormer is told
/// `DormerWithoutRoof`, its front's width 1 m.
#[test]
fn a_dormer_whose_roof_is_nowhere_wider_than_drawn_takes_nothing_and_says_so() {
    use tectora_core::check::WarningKind;
    let house: &[Wall5] = &[
        (0.0, 0.0, 45.0, 3.0, 0.5),
        (14.0, 0.0, 45.0, 3.0, 0.5),
        (14.0, 8.0, 45.0, 3.0, 0.5),
        (9.0, 8.0, 45.0, 3.0, 0.5),
        (9.0, 13.0, 45.0, 3.0, 0.5),
        (0.0, 13.0, 45.0, 3.0, 0.5),
    ];
    let gable: &[DormerWall] = &[
        (8.255, 5.912, 55.0, 5.375, 0.0, Some(std::f64::consts::PI)),
        (8.255, 5.912, 90.0, 5.375, 0.0, None),
        (8.255, 4.912, 55.0, 5.375, 0.0, Some(0.0)),
    ];
    let k = 55f64.to_radians().tan();
    let (lo, hi) = (
        (6.125 + 4.912 * k) / (1.0 + k),
        (5.375 + 5.912 * k - 11.5) / (k - 1.0),
    );
    assert!(
        (lo - 5.411557).abs() < 1e-6 && (hi - 5.414508).abs() < 1e-6 && hi - lo < 0.005,
        "{lo} {hi}"
    );
    let p = job_of(&[house], &[(gable, (8.255, 4.912))]);
    let bare = job_of(&[house], &[]);
    for pose in ["drawn", "moved", "turned", "turned90", "mirrored"] {
        let (q, r) = if pose == "drawn" {
            (p.clone(), bare.clone())
        } else {
            (in_pose(&p, pose), in_pose(&bare, pose))
        };
        let g = generate_project(&q).expect("the own core calculates the roof");
        let h = generate_project(&r).expect("the own core calculates the roof");
        let area = |g: &[tectora_core::roof::RoofGeometry]| -> f64 {
            g.iter().flat_map(|g| &g.faces).map(|f| f.area).sum()
        };
        assert!(
            (area(&g) - area(&h)).abs() < 1e-9,
            "{pose}: {} against {}",
            area(&g),
            area(&h)
        );
        let (a, b) = (codes(&q), codes(&r));
        assert!(
            a.len() == b.len()
                && a.iter()
                    .all(|(c, v)| b.get(c).is_some_and(|w| (v - w).abs() < 1e-9)),
            "{pose}: {a:?} against {b:?}"
        );
        let none: Vec<_> = g
            .iter()
            .flat_map(|g| &g.warnings)
            .filter(|w| w.kind == WarningKind::DormerWithoutRoof)
            .collect();
        assert_eq!(none.len(), 1, "{pose}: {none:?}");
        assert_eq!(none[0].dormer, Some(0), "{pose}");
        assert!((none[0].value - 1.0).abs() < 1e-9, "{pose}: {none:?}");
    }
}

/// MODEL-020 (review own-core-48 GAP-MATH-004, decided; the harness job
/// 29536): a dormer with no roof takes nothing, also where nothing of it
/// lies above its host. A hip house of 12 x 7 m at 45 degrees from 3 m;
/// dormer A, a gable dormer with its front on x = 7.712 from y = 4.194 to
/// 5.694, cheeks at 45 degrees from 3.33 m, running east on the north plane
/// `10 - y`: its ridge at 3.33 + 0.75 = 4.08 lies under that plane (5.056
/// on y = 4.944), so it has no roof. Dormer B, a hipped dormer with its
/// front on x = 8.712 from y = 2.894 to 4.394, every wall at 45 degrees
/// from 3.53 m, running east. B's north eave on y = 4.394 lies where A's
/// south face, under the roof, would be (3.33 + 0.2 = 3.53): it was booked
/// a gutter of 0.53 m with that face. With A the roof is the roof with B
/// alone, and A is told `DormerWithoutRoof`, 1.5 m.
#[test]
fn a_dormer_without_roof_takes_nothing_of_another_dormers_lines() {
    use tectora_core::check::WarningKind;
    let house: &[Wall5] = &[
        (0.0, 0.0, 45.0, 3.0, 0.0),
        (12.0, 0.0, 45.0, 3.0, 0.0),
        (12.0, 7.0, 45.0, 3.0, 0.0),
        (0.0, 7.0, 45.0, 3.0, 0.0),
    ];
    let a: &[DormerWall] = &[
        (7.712, 5.694, 45.0, 3.33, 0.0, Some(std::f64::consts::PI)),
        (7.712, 5.694, 90.0, 3.33, 0.0, None),
        (7.712, 4.194, 45.0, 3.33, 0.0, Some(0.0)),
    ];
    let b: &[DormerWall] = &[
        (8.712, 4.394, 45.0, 3.53, 0.0, Some(std::f64::consts::PI)),
        (8.712, 4.394, 45.0, 3.53, 0.0, None),
        (8.712, 2.894, 45.0, 3.53, 0.0, Some(0.0)),
    ];
    let (ridge, host) = (3.33 + 45f64.to_radians().tan() * 0.75, 10.0 - 4.944);
    assert!(ridge < host, "{ridge} {host}");
    let p = job_of(&[house], &[(a, (7.712, 4.194)), (b, (8.712, 2.894))]);
    let alone = job_of(&[house], &[(b, (8.712, 2.894))]);
    for pose in ["drawn", "moved", "turned", "turned90", "mirrored"] {
        let (q, r) = if pose == "drawn" {
            (p.clone(), alone.clone())
        } else {
            (in_pose(&p, pose), in_pose(&alone, pose))
        };
        let g = generate_project(&q).expect("the own core calculates the roof");
        let (x, y) = (codes(&q), codes(&r));
        assert!(
            x.len() == y.len()
                && x.iter()
                    .all(|(c, v)| y.get(c).is_some_and(|w| (v - w).abs() < 1e-9)),
            "{pose}: {x:?} against {y:?}"
        );
        let none: Vec<_> = g
            .iter()
            .flat_map(|g| &g.warnings)
            .filter(|w| w.kind == WarningKind::DormerWithoutRoof)
            .collect();
        assert_eq!(none.len(), 1, "{pose}: {none:?}");
        assert_eq!(none[0].dormer, Some(0), "{pose}");
        assert!((none[0].value - 1.5).abs() < 1e-9, "{pose}: {none:?}");
    }
}

/// MODEL-020: the job of `tectora-roof/tests/dormers.rs::a_dormer_above_the_
/// ridge_ends_on_the_plane_it_stands_on` through the own core. A gable house
/// of 12 x 10 m at 45 degrees from 0 (south plane `z = y`, north plane `z =
/// 10 - y`); a gable dormer with its front on y = 1 from x = 5 to 7, cheeks
/// at 45 degrees from 5.5 m, running north. It ends on its host plane `z =
/// y` carried on past the ridge, from (5, 5.5, 5.5) and (7, 5.5, 5.5) to
/// (6, 6.5, 6.5), sqrt 3 each, 1 m to 3 m above the north plane: verges,
/// `OS` 2 sqrt 3, and `DormerEndAboveRoof` 3 m. The upright faces under
/// them stand on the north plane along (5, 5.5, 4.5)-(6, 6.5, 3.5) and (7,
/// 5.5, 4.5)-(6, 6.5, 3.5), sqrt 3 each, and the cheeks along the south
/// plane from y = 1 to 5 (4 sqrt 2 each) and the north plane from y = 5 to
/// 5.5 (0.5 sqrt 2 each): `WS` 9 sqrt 2 + 2 sqrt 3 = 16.192024 m.
#[test]
fn a_dormer_above_the_ridge_ends_in_verges_over_upright_faces() {
    use std::f64::consts::{FRAC_PI_2, SQRT_2};
    use tectora_core::check::WarningKind;
    let house: &[Wall5] = &[
        (0.0, 0.0, 45.0, 0.0, 0.0),
        (12.0, 0.0, 90.0, 0.0, 0.0),
        (12.0, 10.0, 45.0, 0.0, 0.0),
        (0.0, 10.0, 90.0, 0.0, 0.0),
    ];
    let gable: &[DormerWall] = &[
        (5.0, 1.0, 45.0, 5.5, 0.0, Some(3.0 * FRAC_PI_2)),
        (5.0, 1.0, 90.0, 5.5, 0.0, None),
        (7.0, 1.0, 45.0, 5.5, 0.0, Some(FRAC_PI_2)),
    ];
    let p = job_of(&[house], &[(gable, (7.0, 1.0))]);
    let r3 = 3f64.sqrt();
    let ws = 9.0 * SQRT_2 + 2.0 * r3;
    assert!((ws - 16.192024).abs() < 1e-6, "{ws}");
    let c = codes(&p);
    let got = |k: &str| c.get(k).copied().unwrap_or(0.0);
    assert!(
        (got("OS") - 2.0 * r3).abs() < 1e-6 && (got("WS") - ws).abs() < 1e-6 && got("K") == 0.0,
        "{c:?}"
    );
    let g = generate_project(&p).expect("the own core calculates the roof");
    let end: Vec<_> = g
        .iter()
        .flat_map(|g| &g.warnings)
        .filter(|w| w.kind == WarningKind::DormerEndAboveRoof)
        .collect();
    assert!(
        end.len() == 1 && end[0].dormer == Some(0) && (end[0].value - 3.0).abs() < 1e-9,
        "{end:?}"
    );
}

/// MODEL-020 (decided, review own-core-48 GAP-MATH-001; the harness job
/// 288): a dormer's wall that stands within `DRAWN_EPS` inside the eave of
/// the roof below takes that stretch of eave, as a front on the eave does.
/// A gable house of 14 x 9 m at 40 degrees from 3 m with 0.3 m overhangs on
/// the eaves: its north plane `3 + tan 40 (9.3 - y)` from the eave line
/// y = 9.3. A hipped dormer with its front on x = 13.418 from y = 7.298 to
/// 9.298, cheeks at 45 degrees from 3.882 m with 0.2 m overhangs, front at
/// 15 degrees, running west: its cheek wall on y = 9.298 stands 2 mm inside
/// the eave line, so of the eave there is left only x = 13.418 to 14, `T`
/// 0.582, and the 2 mm strip has no front abutment. With the dormer 4 mm
/// farther south, its cheek 6 mm inside, the eave is whole, `T` 14, and the
/// house's plane ends on the cheek wall at 3 + 0.006 tan 40 = 3.005035 in a
/// front abutment, `WV` 13.418.
#[test]
fn a_dormer_wall_within_drawn_inside_the_eave_takes_that_stretch_of_eave_in_every_pose() {
    use std::f64::consts::PI;
    let house: &[Wall5] = &[
        (0.0, 0.0, 40.0, 3.0, 0.3),
        (14.0, 0.0, 90.0, 3.0, 0.0),
        (14.0, 9.0, 40.0, 3.0, 0.3),
        (0.0, 9.0, 90.0, 3.0, 0.0),
    ];
    let dormer = |dy: f64| -> Vec<DormerWall> {
        vec![
            (13.418, 7.298 - dy, 45.0, 3.882, 0.2, Some(0.0)),
            (13.418, 7.298 - dy, 15.0, 3.882, 0.0, None),
            (13.418, 9.298 - dy, 45.0, 3.882, 0.2, Some(PI)),
        ]
    };
    let near = dormer(0.0);
    let p = job_of(&[house], &[(&near, (13.418, 9.298))]);
    on_segment_in_every_pose(&p, (13.418, 9.3, 3.0), (14.0, 9.3, 3.0), |pose, on| {
        let t = on.get("T").copied().unwrap_or(0.0);
        assert!(
            (t - 0.582).abs() < 1e-5 && on.len() == 1,
            "{pose}: {on:?}, want T 0.582"
        );
    });
    on_segment_in_every_pose(&p, (0.0, 9.3, 3.0), (13.418, 9.3, 3.0), |pose, on| {
        assert!(on.is_empty(), "{pose}: {on:?}, want no eave");
    });
    let z = 3.0 + 0.002 * 40f64.to_radians().tan();
    on_segment_in_every_pose(&p, (0.0, 9.298, z), (13.418, 9.298, z), |pose, on| {
        assert!(on.is_empty(), "{pose}: {on:?}, want no abutment");
    });
    let apart = dormer(0.004);
    let q = job_of(&[house], &[(&apart, (13.418, 9.294))]);
    on_segment_in_every_pose(&q, (0.0, 9.3, 3.0), (14.0, 9.3, 3.0), |pose, on| {
        let t = on.get("T").copied().unwrap_or(0.0);
        assert!(
            (t - 14.0).abs() < 1e-5 && on.len() == 1,
            "{pose}: {on:?}, want T 14"
        );
    });
    let z = 3.0 + 0.006 * 40f64.to_radians().tan();
    assert!((z - 3.005035).abs() < 1e-6, "{z}");
    on_segment_in_every_pose(&q, (0.0, 9.294, z), (13.418, 9.294, z), |pose, on| {
        let wv = on.get("WV").copied().unwrap_or(0.0);
        assert!(
            (wv - 13.418).abs() < 1e-5 && on.len() == 1,
            "{pose}: {on:?}, want WV 13.418"
        );
    });
}

/// MODEL-018 (review own-core-48 MATH-007; the harness job 58822): one
/// edge of one surface is one line. An L house at 25 degrees from 3 m with
/// 0.3 m overhangs; hipped dormers A and B at 45 degrees from 4.869 m whose
/// fronts lie on one line and meet at (7.448, 2.693), so that they share the
/// cheek line from there, running north-east to the eave outline x = 10.3
/// at y = 6.7961; and C, A drawn 0.2 m along its run, in one surface with
/// A and counted there. Where C's face meets B's on that line their eaves
/// face each other: one gutter. A's cheek eave lies there too, micrometres
/// beside it, under C's face and with no face of A built beside it: it is
/// that gutter, not an eave on it. On the cheek line every stretch is
/// booked once: the lines on it add up to its length, and none is an eave
/// on the gutter.
#[test]
fn an_eave_of_a_face_not_built_on_a_gutter_of_its_surface_is_that_gutter_in_every_pose() {
    let house: &[Wall5] = &[
        (0.0, 0.0, 25.0, 3.0, 0.3),
        (10.0, 0.0, 25.0, 3.0, 0.3),
        (10.0, 7.0, 25.0, 3.0, 0.3),
        (5.0, 7.0, 25.0, 3.0, 0.3),
        (5.0, 12.0, 25.0, 3.0, 0.3),
        (0.0, 12.0, 25.0, 3.0, 0.3),
    ];
    let hipped = |f: (f64, f64), g: (f64, f64)| -> Vec<DormerWall> {
        vec![
            (f.0, f.1, 45.0, 4.869, 0.0, Some(4.104972629610265)),
            (f.0, f.1, 45.0, 4.869, 0.0, None),
            (g.0, g.1, 45.0, 4.869, 0.0, Some(0.9633799760204722)),
        ]
    };
    let c = hipped((5.099, 4.569), (7.562, 2.857));
    let a = hipped((4.985, 4.405), (7.448, 2.693));
    let b = hipped((7.448, 2.693), (9.911, 0.981));
    let p = job_of(
        &[house],
        &[
            (&c, (7.562, 2.857)),
            (&a, (7.448, 2.693)),
            (&b, (9.911, 0.981)),
        ],
    );
    let (s, e): ((f64, f64, f64), (f64, f64, f64)) = ((7.448, 2.693, 4.869), (10.3, 6.7961, 4.869));
    let len = ((e.0 - s.0).powi(2) + (e.1 - s.1).powi(2)).sqrt();
    for pose in ["drawn", "moved", "turned", "turned90", "mirrored"] {
        let q = if pose == "drawn" {
            p.clone()
        } else {
            in_pose(&p, pose)
        };
        let geo = generate_project(&q).expect("the own core calculates the roof");
        let (pa, pb) = (posed_point((s.0, s.1), pose), posed_point((e.0, e.1), pose));
        let on = near_segment(&geo, [pa.0, pa.1, s.2], [pb.0, pb.1, e.2], 1e-4);
        let sum: f64 = on.values().sum();
        let gutter = on.get("S").copied().unwrap_or(0.0);
        assert!(
            (sum - len).abs() < 1e-4 && gutter > 4.2,
            "{pose}: {on:?}, want {len} in all, booked once"
        );
    }
}

/// MODEL-018 (review own-core-48 MATH-006; the harness job 6816): a line is
/// not carried over a strip onto a face edge that has a line of its own.
/// An L house at 30 degrees from 3 m with 0.3 m overhangs; gable dormers A,
/// front F = (5.888, 8.38) to G = (6.553, 7.035), and B, its front from
/// C = (6.552, 7.036) on, both with cheeks at 55 degrees from 4.393 m at
/// the eave line of 0.2 m overhangs and fronts overhanging 0.2 m, running
/// north-east. Along A's front, u = (G - F) / w, w = |G - F| = 1.500417, B's
/// cheek lies at s = (C - F) . u = 1.499077. A's ridge, at w / 2, stands
/// 4.393 + tan 55 (w / 2 + 0.2) = 5.750038 high; A's face towards B and B's
/// face towards A meet midway between their eave lines, w + 0.2 and s -
/// 0.2, so A's front verge on its overhang's edge runs from the ridge down
/// s / 2 = 0.749538 along the front: 0.749538 / cos 55 = 1.306780 m, whole
/// in every pose.
#[test]
fn a_line_is_not_carried_onto_a_face_edge_with_its_own_line_in_every_pose() {
    let house: &[Wall5] = &[
        (0.0, 0.0, 30.0, 3.0, 0.3),
        (12.0, 0.0, 30.0, 3.0, 0.3),
        (12.0, 9.0, 30.0, 3.0, 0.3),
        (7.0, 9.0, 30.0, 3.0, 0.3),
        (7.0, 14.0, 30.0, 3.0, 0.3),
        (0.0, 14.0, 30.0, 3.0, 0.3),
    ];
    let gable = |f: (f64, f64), g: (f64, f64)| -> Vec<DormerWall> {
        vec![
            (f.0, f.1, 55.0, 4.393, 0.2, Some(3.6007377413202706)),
            (f.0, f.1, 90.0, 4.393, 0.2, None),
            (g.0, g.1, 55.0, 4.393, 0.2, Some(0.45914508773047746)),
        ]
    };
    let (f, g, c) = ((5.888, 8.38), (6.553, 7.035), (6.552, 7.036));
    let a = gable(f, g);
    let b = gable(c, (7.217, 5.691));
    let p = job_of(&[house], &[(&a, g), (&b, (7.217, 5.691))]);
    let w = ((g.0 - f.0) * (g.0 - f.0) + (g.1 - f.1) * (g.1 - f.1)).sqrt();
    let u = ((g.0 - f.0) / w, (g.1 - f.1) / w);
    let s = (c.0 - f.0) * u.0 + (c.1 - f.1) * u.1;
    let k = 55f64.to_radians().tan();
    // Outward, square to the front: away from the run.
    let n = (u.1, -u.0);
    let at = |along: f64, z: f64| {
        (
            f.0 + u.0 * along + n.0 * 0.2,
            f.1 + u.1 * along + n.1 * 0.2,
            z,
        )
    };
    let top = 4.393 + k * (w / 2.0 + 0.2);
    let len = (s / 2.0) / 55f64.to_radians().cos();
    assert!(
        (top - 5.750038).abs() < 1e-6 && (len - 1.306780).abs() < 1e-6,
        "{top} {len}"
    );
    let (ridge, meet) = (at(w / 2.0, top), at(w / 2.0 + s / 2.0, top - k * s / 2.0));
    on_segment_in_every_pose(&p, ridge, meet, |pose, on| {
        let ol = on.get("OL").copied().unwrap_or(0.0);
        assert!(
            (ol - len).abs() < 1e-5 && on.len() == 1,
            "{pose}: {on:?}, want OL {len}"
        );
    });
}

/// The length of the lines of `g` that lie level at height `z` on the
/// vertical plane `n . (x, y) = c` (m).
fn level_on(g: &[tectora_core::roof::RoofGeometry], n: (f64, f64), c: f64, z: f64) -> f64 {
    g.iter()
        .flat_map(|g| &g.lines)
        .filter(|l| {
            [l.a, l.b]
                .iter()
                .all(|v| (v[2] - z).abs() < 1e-6 && (n.0 * v[0] + n.1 * v[1] - c).abs() < 1e-6)
        })
        .map(|l| l.length())
        .sum()
}

/// The `DormerEndAboveRoof` findings of dormer 0 (`DormerAboveRoof`
/// before 26481f63, which now tells the dormer's top: MODEL-020).
fn above_roof(g: &[tectora_core::roof::RoofGeometry]) -> Vec<f64> {
    g.iter()
        .flat_map(|g| &g.warnings)
        .filter(|w| {
            w.kind == tectora_core::check::WarningKind::DormerEndAboveRoof && w.dormer == Some(0)
        })
        .map(|w| w.value)
        .collect()
}

/// A gable dormer 2 m wide with cheeks at 45 degrees from `eave` m, no
/// overhang, its front from `a` to `b` (the dormer lies on the left of
/// that), its cheeks running back square to it.
fn gable_dormer(a: (f64, f64), b: (f64, f64), eave: f64) -> Vec<DormerWall> {
    let back = (b.1 - a.1).atan2(b.0 - a.0) + std::f64::consts::FRAC_PI_2;
    let to_front = back + std::f64::consts::PI;
    vec![
        (a.0, a.1, 45.0, eave, 0.0, Some(to_front)),
        (a.0, a.1, 90.0, eave, 0.0, None),
        (b.0, b.1, 45.0, eave, 0.0, Some(back)),
    ]
}

/// MODEL-020 (review own-core-40 CODE-001): of two faces as high over the
/// point a hair behind a dormer's front middle (here on a ridge), the
/// dormer stands on the one under its front. A gable house of 10 x 8 m at
/// 45 degrees from 3 m (south plane `3 + y`, north plane `11 - y`, ridge
/// y = 4 at 7 m); a gable dormer 2 m wide (x from 4 to 6) from 7.5 m, its
/// ridge 8.5 m on x = 5, its front 1 mm north of the ridge facing north
/// and its cheeks running south, so the point 1 mm behind the front
/// middle is (5, 4) on the ridge. It stands on the north plane, carried on
/// past the ridge: its cheeks' eaves meet it on y = 3.5, its ridge on
/// y = 2.5, so its ridge runs from y = 4.001 to 2.5, 1.501 m, and its end
/// (valleys from (4, 3.5, 7.5) to (5, 2.5, 8.5)) stands above the south
/// plane by at most `8.5 - (3 + 2.5)` = 3 m. On the south plane it would
/// never come down and would run to the south eave. The same mirrored in
/// the ridge (front 1 mm south of it facing south: the south plane, ridge
/// from y = 3.999 to 5.5), so a choice that does not ask which face lies
/// under the front gets one of the two wrong whatever order the faces
/// come in.
#[test]
fn a_dormer_with_its_front_beside_a_ridge_stands_on_the_face_under_its_front() {
    let w = |x, y, q| (x, y, q, 3.0, 0.0);
    let house: &[Wall5] = &[
        w(0.0, 0.0, 45.0),
        w(10.0, 0.0, 90.0),
        w(10.0, 8.0, 45.0),
        w(0.0, 8.0, 90.0),
    ];
    for (front, a, b) in [
        ("north", (6.0, 4.001), (4.0, 4.001)),
        ("south", (4.0, 3.999), (6.0, 3.999)),
    ] {
        let d = gable_dormer(a, b, 7.5);
        let p = job_of(&[house], &[(&d, b)]);
        for pose in ["drawn", "moved", "turned", "mirrored"] {
            let q = if pose == "drawn" {
                p.clone()
            } else {
                in_pose(&p, pose)
            };
            let g = generate_project(&q)
                .unwrap_or_else(|e| panic!("{front}, {pose}: the own core refuses it: {e:?}"));
            if pose == "drawn" {
                let ridge = level_on(&g, (1.0, 0.0), 5.0, 8.5);
                assert!(
                    (ridge - 1.501).abs() < 1e-6,
                    "{front}: dormer ridge {ridge}"
                );
            }
            let high = above_roof(&g);
            assert_eq!(high.len(), 1, "{front}, {pose}: {high:?}");
            assert!((high[0] - 3.0).abs() < 1e-6, "{front}, {pose}: {high:?}");
        }
    }
}

/// MODEL-020 (review own-core-40 CODE-001): the same on a hip. A hip house
/// of 12 x 8 m at 45 degrees from 3 m (south plane `3 + y`, west plane
/// `3 + x`, their hip y = x); a gable dormer 2 m wide from 6 m (ridge 7 m)
/// with its front facing south on y = 2.499 from x = 1.5 to 3.5, running
/// north, so the point 1 mm behind its front middle is (2.5, 2.5) on the
/// hip. It stands on the south plane: its cheeks' eaves meet it on y = 3,
/// its ridge on y = 4, so its ridge (x = 2.5) runs from y = 2.499 to 4,
/// 1.501 m. Its end west of the hip, the valley from (1.5, 3, 6) to
/// (2.5, 4, 7), is `z - (3 + x)` = 1.5 m above the west plane all along,
/// the most of it. On the west plane (3 + x, lower there than its ridge
/// all the way north) it would run to the north eave. The same with the
/// dormer mirrored in the hip (front facing west on x = 2.499 from
/// y = 3.5 to 1.5, running east): the west plane, ridge on y = 2.5 from
/// x = 2.499 to 4.
#[test]
fn a_dormer_with_its_front_beside_a_hip_stands_on_the_face_under_its_front() {
    let w = |x, y| (x, y, 45.0, 3.0, 0.0);
    let house: &[Wall5] = &[w(0.0, 0.0), w(12.0, 0.0), w(12.0, 8.0), w(0.0, 8.0)];
    for (front, a, b, n, c) in [
        ("south", (1.5, 2.499), (3.5, 2.499), (1.0, 0.0), 2.5),
        ("west", (2.499, 3.5), (2.499, 1.5), (0.0, 1.0), 2.5),
    ] {
        let d = gable_dormer(a, b, 6.0);
        let p = job_of(&[house], &[(&d, b)]);
        for pose in ["drawn", "moved", "turned", "mirrored"] {
            let q = if pose == "drawn" {
                p.clone()
            } else {
                in_pose(&p, pose)
            };
            let g = generate_project(&q)
                .unwrap_or_else(|e| panic!("{front}, {pose}: the own core refuses it: {e:?}"));
            if pose == "drawn" {
                let ridge = level_on(&g, n, c, 7.0);
                assert!(
                    (ridge - 1.501).abs() < 1e-6,
                    "{front}: dormer ridge {ridge}"
                );
            }
            let high = above_roof(&g);
            assert_eq!(high.len(), 1, "{front}, {pose}: {high:?}");
            assert!((high[0] - 1.5).abs() < 1e-6, "{front}, {pose}: {high:?}");
        }
    }
}

/// MODEL-020 (review own-core-40 CODE-001): of the faces of two buildings
/// over the point behind a dormer's front middle the dormer stands on the
/// highest, in whichever order the buildings are drawn. The job of
/// `a_dormer_leaves_a_lower_buildings_roof_under_the_overhang_it_stands_on`
/// with building B (its hip roof running under A's south overhang, 2.0 to
/// 2.23 m under A's 3.0 to 3.19 m at the point (5, -0.399)) drawn before
/// A: the dormer stands on A's overhang all the same, so A has
/// `90 / cos 25 - 3.816594 / cos 25 + 3.816594 / cos 10` m² and B its
/// whole 11.6 / cos 30 m², with that derivation.
#[test]
fn a_dormer_over_two_buildings_stands_on_the_higher_in_either_order() {
    use tectora_core::edit::dormers::{DormerKind, build_dormer, default_params};
    let a_walls: &[Wall5] = &[
        (0.0, 0.0, 25.0, 3.0, 0.5),
        (10.0, 0.0, 90.0, 3.0, 0.0),
        (10.0, 8.0, 25.0, 3.0, 0.5),
        (0.0, 8.0, 90.0, 3.0, 0.0),
    ];
    let b_walls: &[Wall5] = &[
        (3.0, -3.0, 30.0, 2.0, 0.0),
        (7.0, -3.0, 30.0, 2.0, 0.0),
        (7.0, -0.1, 30.0, 2.0, 0.0),
        (3.0, -0.1, 30.0, 2.0, 0.0),
    ];
    let (a, b) = (25f64.to_radians().tan(), 10f64.to_radians().tan());
    let cos = |deg: f64| deg.to_radians().cos();
    let plan = 2.0 * ((0.6 + 0.4 * b - 0.5 * a) / (a - b) + 0.4);
    let want_a = 90.0 / cos(25.0) - plan / cos(25.0) + plan / cos(10.0);
    let want_b = 11.6 / cos(30.0);
    for (order, parts, ia, ib) in [
        ("A first", [a_walls, b_walls], 0, 1),
        ("B first", [b_walls, a_walls], 1, 0),
    ] {
        let mut p = job_of(&parts, &[]);
        let mut d = default_params(DormerKind::Shed, Point2::new(4.0, -0.4), 0.0, 3.6);
        d.width = 2.0;
        d.front_pitch_deg = 10.0;
        d.side_overhang = 0.0;
        d.overhang = 0.0;
        p.dormers.push(build_dormer(&d));
        let g = generate_project(&p)
            .unwrap_or_else(|e| panic!("{order}: the own core refuses it: {e:?}"));
        let area: Vec<f64> = g
            .iter()
            .map(|g| g.faces.iter().map(|f| f.area).sum())
            .collect();
        assert!(
            (area[ia] - want_a).abs() < 1e-6,
            "{order}: {area:?}, A {want_a}"
        );
        assert!(
            (area[ib] - want_b).abs() < 1e-6,
            "{order}: {area:?}, B {want_b}"
        );
    }
}

/// MODEL-020 (review own-core-40 CODE-003): what of a lower building lies
/// under the overhang of another building that a dormer stands on stays,
/// lines included, though it lies inside the dormer's walls and below its
/// roof. The job of
/// `a_dormer_leaves_a_lower_buildings_roof_under_the_overhang_it_stands_on`:
/// B's north eave (y = -0.1 at 2 m, x from 3 to 7) runs under A's south
/// overhang (3.19 m there) and under the dormer (x from 4 to 6, from
/// y = -0.4 back); it stays whole, so B's eaves (T) are its whole eave
/// outline, 2 (4 + 2.9) = 13.8 m. Before, the 2 m under the dormer went.
#[test]
fn a_lower_eave_under_the_overhang_a_dormer_stands_on_stays_whole() {
    use tectora_core::edit::dormers::{DormerKind, build_dormer, default_params};
    let mut p = job_of(
        &[
            &[
                (0.0, 0.0, 25.0, 3.0, 0.5),
                (10.0, 0.0, 90.0, 3.0, 0.0),
                (10.0, 8.0, 25.0, 3.0, 0.5),
                (0.0, 8.0, 90.0, 3.0, 0.0),
            ],
            &[
                (3.0, -3.0, 30.0, 2.0, 0.0),
                (7.0, -3.0, 30.0, 2.0, 0.0),
                (7.0, -0.1, 30.0, 2.0, 0.0),
                (3.0, -0.1, 30.0, 2.0, 0.0),
            ],
        ],
        &[],
    );
    let mut d = default_params(DormerKind::Shed, Point2::new(4.0, -0.4), 0.0, 3.6);
    d.width = 2.0;
    d.front_pitch_deg = 10.0;
    d.side_overhang = 0.0;
    d.overhang = 0.0;
    p.dormers.push(build_dormer(&d));
    let g = generate_project(&p).expect("the own core calculates the roof");
    let eave: f64 = g[1]
        .lines
        .iter()
        .filter(|l| l.dacad_code() == "T")
        .map(|l| l.length())
        .sum();
    assert!((eave - 13.8).abs() < 1e-6, "B's eaves {eave}");
    let north: Vec<_> = g[1]
        .lines
        .iter()
        .filter(|l| (l.a[1] + 0.1).abs() < 1e-9 && (l.b[1] + 0.1).abs() < 1e-9)
        .collect();
    assert_eq!(north.len(), 1, "{north:?}");
    assert!((north[0].length() - 4.0).abs() < 1e-9, "{north:?}");
}

/// MODEL-020 (review own-core-40, to check; own-core-41 MATH-005): a
/// dormer has at most one finding of each kind also through the
/// calculation the app runs, which checks the roof afterwards: the job of
/// `a_dormer_with_its_front_beside_a_ridge_stands_on_the_face_under_its_front`
/// (front facing north) has the one `DormerAboveRoof` of its dormer, its
/// ridge 8.5 m above the house's 7 m by 1.5 m, and the one
/// `DormerEndAboveRoof`, its end 3 m above the roof under it, and none
/// for the building as a whole. (Before, 26481f63, `DormerAboveRoof` said
/// 3 m, the end's height.)
#[test]
fn a_dormer_above_the_roof_is_told_once_through_the_calculation() {
    use tectora_core::check::WarningKind;
    let w = |x, y, q| (x, y, q, 3.0, 0.0);
    let house: &[Wall5] = &[
        w(0.0, 0.0, 45.0),
        w(10.0, 0.0, 90.0),
        w(10.0, 8.0, 45.0),
        w(0.0, 8.0, 90.0),
    ];
    let d = gable_dormer((6.0, 4.001), (4.0, 4.001), 7.5);
    let p = job_of(&[house], &[(&d, (4.0, 4.001))]);
    let g = tectora_core::calc::generate_project(&p);
    for (kind, want) in [
        (WarningKind::DormerAboveRoof, 1.5),
        (WarningKind::DormerEndAboveRoof, 3.0),
    ] {
        let high: Vec<_> = g
            .iter()
            .flat_map(|g| &g.warnings)
            .filter(|w| w.kind == kind)
            .map(|w| (w.dormer, w.value))
            .collect();
        assert_eq!(high.len(), 1, "{kind:?}: {high:?}");
        assert_eq!(high[0].0, Some(0), "{high:?}");
        assert!((high[0].1 - want).abs() < 1e-6, "{kind:?}: {high:?}");
    }
}

/// Where the point `v` of a job as drawn lies in `pose` (as `in_pose`
/// places the walls).
fn posed_point(v: (f64, f64), pose: &str) -> (f64, f64) {
    let (s, c) = 37f64.to_radians().sin_cos();
    match pose {
        "moved" => (v.0 - 350.0, v.1 + 720.0),
        "turned" => (
            3.0 + c * (v.0 - 3.0) - s * (v.1 + 2.0),
            -2.0 + s * (v.0 - 3.0) + c * (v.1 + 2.0),
        ),
        "turned90" => (-v.1, v.0),
        "mirrored" => (-v.0, v.1),
        _ => v,
    }
}

/// The lines of `g` that lie on the segment from `a` to `b` in space, by
/// DACAD code (m). Pieces shorter than 1e-6 m, below what any figure is
/// compared to (`MODEL-012`), are left out: at a corner they lie on the
/// lines on both of its sides.
fn on_segment(
    g: &[tectora_core::roof::RoofGeometry],
    a: [f64; 3],
    b: [f64; 3],
) -> BTreeMap<String, f64> {
    near_segment(g, a, b, 1e-6)
}

/// The lines of a roof on the segment `a`-`b`, in every pose.
fn on_segment_in_every_pose(
    p: &tectora_core::Project,
    a: (f64, f64, f64),
    b: (f64, f64, f64),
    check: impl Fn(&str, &BTreeMap<String, f64>),
) {
    for pose in ["drawn", "moved", "turned", "turned90", "mirrored"] {
        let q = if pose == "drawn" {
            p.clone()
        } else {
            in_pose(p, pose)
        };
        let geo = generate_project(&q).expect("the own core calculates the roof");
        let (pa, pb) = (posed_point((a.0, a.1), pose), posed_point((b.0, b.1), pose));
        let mut on = near_segment(&geo, [pa.0, pa.1, a.2], [pb.0, pb.1, b.2], 1e-5);
        if pose == "mirrored" {
            on = on
                .into_iter()
                .map(|(k, v)| {
                    let k = match k.as_str() {
                        "OL" => "OR".to_string(),
                        "OR" => "OL".to_string(),
                        _ => k,
                    };
                    (k, v)
                })
                .collect();
        }
        check(pose, &on);
    }
}

/// MODEL-018 (review own-core-43 GAP-MATH-002, decided, seed 60959): an
/// eave on the line where another roof rises away from it is no eave but
/// one gutter. A hip house of 14 x 7 m at 25 degrees from 3 m with 0.5 m
/// overhangs (eave outline x = 14.5). A gable dormer with its front on
/// x = 5.067 from y = 4.164 to 5.164, cheeks at 45 degrees from 5.432 m,
/// running east: its south face `5.432 + (y - 4.164)`. A hipped dormer
/// with its front on x = 5.567 from y = 2.864 to 4.364, every wall at 45
/// degrees from 5.632 m, running east: its north eave on y = 4.364 at
/// 5.632, where the first dormer's south face is `5.432 + 0.2` = 5.632 too.
/// Its north face rises south from that line, the other's south face rises
/// north from it: one gutter from the front corner x = 5.567 to the eave
/// outline, S 8.933 m, and no eave on it.
#[test]
fn an_eave_on_the_line_where_another_roof_rises_away_is_one_gutter_in_every_pose() {
    use std::f64::consts::PI;
    let p = job_of(
        &[&[
            (0.0, 0.0, 25.0, 3.0, 0.5),
            (14.0, 0.0, 25.0, 3.0, 0.5),
            (14.0, 7.0, 25.0, 3.0, 0.5),
            (0.0, 7.0, 25.0, 3.0, 0.5),
        ]],
        &[
            (
                &[
                    (5.067, 5.164, 45.0, 5.432, 0.0, Some(PI)),
                    (5.067, 5.164, 90.0, 5.432, 0.0, None),
                    (5.067, 4.164, 45.0, 5.432, 0.0, Some(0.0)),
                ],
                (5.067, 4.164),
            ),
            (
                &[
                    (5.567, 4.364, 45.0, 5.632, 0.0, Some(PI)),
                    (5.567, 4.364, 45.0, 5.632, 0.0, None),
                    (5.567, 2.864, 45.0, 5.632, 0.0, Some(0.0)),
                ],
                (5.567, 2.864),
            ),
        ],
    );
    let want = 14.5 - 5.567;
    on_segment_in_every_pose(
        &p,
        (5.567, 4.364, 5.632),
        (14.5, 4.364, 5.632),
        |pose, on| {
            assert_eq!(on.len(), 1, "{pose}: {on:?}");
            assert!((on["S"] - want).abs() < 1e-6, "{pose}: {on:?}");
        },
    );
}

/// MODEL-018 (review own-core-43 GAP-MATH-002, decided, seed 51749): an
/// eave with no face of its own roof left beside it is gone, and the line
/// where another roof ends on a wall there is booked alone. An L house at
/// 25 degrees from 3 m, no overhangs (its north eave y = 12). Three hipped
/// dormers, every wall at 45 degrees, running north: the first with its
/// front on y = 4.288 from x = 1.37 to 3.37 from 5.066 m (west face
/// `5.066 + (x - 1.37)`); the second on y = 5.288 from x = 1.57 to 2.57 from
/// 5.266 m (west face `5.266 + (x - 1.57)`, the same plane, its west eave on
/// x = 1.57 at 5.266); the third on y = 5.788 over the same x from 5.466 m.
/// From y = 5.788 north the third dormer, 0.2 m higher, covers the second
/// one's roof in plan whole: no roof is left beside the second one's west
/// eave. The first one's west face rises to x = 1.57 at 5.266 and ends
/// there on the third one's west wall (its eave 5.466): WV from y = 5.788
/// to 12, 6.212 m, and no eave on it.
#[test]
fn an_eave_with_no_roof_left_beside_it_is_gone_in_every_pose() {
    use std::f64::consts::FRAC_PI_2;
    let hipped = |x0: f64, x1: f64, y: f64, eave: f64| -> Vec<DormerWall> {
        vec![
            (x0, y, 45.0, eave, 0.0, Some(3.0 * FRAC_PI_2)),
            (x0, y, 45.0, eave, 0.0, None),
            (x1, y, 45.0, eave, 0.0, Some(FRAC_PI_2)),
        ]
    };
    let (d1, d2, d3) = (
        hipped(1.37, 3.37, 4.288, 5.066),
        hipped(1.57, 2.57, 5.288, 5.266),
        hipped(1.57, 2.57, 5.788, 5.466),
    );
    let p = job_of(
        &[&[
            (0.0, 0.0, 25.0, 3.0, 0.0),
            (14.0, 0.0, 25.0, 3.0, 0.0),
            (14.0, 7.0, 25.0, 3.0, 0.0),
            (9.0, 7.0, 25.0, 3.0, 0.0),
            (9.0, 12.0, 25.0, 3.0, 0.0),
            (0.0, 12.0, 25.0, 3.0, 0.0),
        ]],
        &[
            (&d1, (3.37, 4.288)),
            (&d2, (2.57, 5.288)),
            (&d3, (2.57, 5.788)),
        ],
    );
    let want = 12.0 - 5.788;
    on_segment_in_every_pose(&p, (1.57, 5.788, 5.266), (1.57, 12.0, 5.266), |pose, on| {
        assert_eq!(on.len(), 1, "{pose}: {on:?}");
        assert!((on["WV"] - want).abs() < 1e-6, "{pose}: {on:?}");
    });
}

/// MODEL-018 (review own-core-43 GAP-MATH-002, decided, after seed
/// 35779): two eaves of two roofs within `DRAWN_EPS` of each other over
/// more than `DRAWN_EPS`, facing the same way, are one eave. A hip house
/// of 12 x 9 m at 25 degrees from 3 m with 0.5 m overhangs (south plane
/// `3 + tan 25 (y + 0.5)`). A dormer with a hipped front at 25 degrees on
/// y = 2 from x = 4 to 6, cheeks at 35 degrees from 5 m running north, a
/// 0.2 m overhang at the front; a second one with an upright front 0.5 m
/// further south, on y = 1.5, and a micrometre east, from x = 4.000001 to
/// 6.000001, the same otherwise. Their west cheeks' eaves lie on x = 4
/// and 4.000001 at 5 m, and the two cheeks are one plane as drawn: one
/// eave, from the second one's front less its overhang, y = 1.3, to where
/// 5 m meets the south plane, y_e = 2 / tan 25 - 0.5 = 3.789014: 2.489014 m,
/// booked once (it was 1.989 + 2.489).
#[test]
fn two_eaves_of_two_roofs_a_micrometre_apart_are_one_eave_in_every_pose() {
    use std::f64::consts::FRAC_PI_2;
    let dormer = |x0: f64, y: f64, front: f64| -> Vec<DormerWall> {
        vec![
            (x0, y, 35.0, 5.0, 0.0, Some(3.0 * FRAC_PI_2)),
            (x0, y, front, 5.0, 0.2, None),
            (x0 + 2.0, y, 35.0, 5.0, 0.0, Some(FRAC_PI_2)),
        ]
    };
    let (d0, d1) = (dormer(4.0, 2.0, 25.0), dormer(4.000001, 1.5, 90.0));
    let p = job_of(
        &[&[
            (0.0, 0.0, 25.0, 3.0, 0.5),
            (12.0, 0.0, 25.0, 3.0, 0.5),
            (12.0, 9.0, 25.0, 3.0, 0.5),
            (0.0, 9.0, 25.0, 3.0, 0.5),
        ]],
        &[(&d0, (6.0, 2.0)), (&d1, (6.000001, 1.5))],
    );
    let y_e = 2.0 / 25f64.to_radians().tan() - 0.5;
    let want = y_e - 1.3;
    // (The second front's ends, a micrometre long, lie on it too.)
    on_segment_in_every_pose(&p, (4.0, 1.3, 5.0), (4.0, y_e, 5.0), |pose, on| {
        let others = on.iter().filter(|(k, _)| k.as_str() != "T");
        assert!(others.clone().all(|(_, v)| *v < 1e-5), "{pose}: {on:?}");
        assert!((on["T"] - want).abs() < 1e-5, "{pose}: {on:?}");
    });
}

/// MODEL-018 (review own-core-43 GAP-MATH-001 and GAP-MATH-002, decided;
/// seed 13386): two eaves exactly `DRAWN_EPS` apart are within it, so one
/// eave, in every pose ("within" is no more than the tolerance and
/// `SURFACE_EPS`, against rounding). A hip house of 10 x 9 m at 45 degrees
/// from 3 m with 0.3 m overhangs: its south eave on y = -0.3 from x = -0.3
/// to 10.3 at 3 m. A block of 4 x 5 m from (6.396, -0.295) at 30 degrees
/// from 3 m, no overhang: its south eave on y = -0.295 from x = 6.396 to
/// 10.396 at 3 m, 5 mm from the house's. The house's eave stays, 10.6 m;
/// of the block's only what goes on past it, from x = 10.3 to 10.396:
/// 0.096 m (it was 4 m in one pose, 0.096 in another).
#[test]
fn two_eaves_drawn_apart_exactly_drawn_eps_are_one_eave_in_every_pose() {
    let p = job_of(
        &[
            &[
                (0.0, 0.0, 45.0, 3.0, 0.3),
                (10.0, 0.0, 45.0, 3.0, 0.3),
                (10.0, 9.0, 45.0, 3.0, 0.3),
                (0.0, 9.0, 45.0, 3.0, 0.3),
            ],
            &[
                (6.396, -0.295, 30.0, 3.0, 0.0),
                (10.396, -0.295, 30.0, 3.0, 0.0),
                (10.396, 4.705, 30.0, 3.0, 0.0),
                (6.396, 4.705, 30.0, 3.0, 0.0),
            ],
        ],
        &[],
    );
    on_segment_in_every_pose(&p, (-0.3, -0.3, 3.0), (10.3, -0.3, 3.0), |pose, on| {
        assert_eq!(on.len(), 1, "{pose}: {on:?}");
        assert!((on["T"] - 10.6).abs() < 1e-6, "{pose}: {on:?}");
    });
    on_segment_in_every_pose(
        &p,
        (6.396, -0.295, 3.0),
        (10.396, -0.295, 3.0),
        |pose, on| {
            assert_eq!(on.len(), 1, "{pose}: {on:?}");
            assert!((on["T"] - 0.096).abs() < 1e-6, "{pose}: {on:?}");
        },
    );
}

/// MODEL-018 (review own-core-43 MATH-004, seed 52665): of a gutter and a
/// wall abutment that lie on each other, the line whose faces are built
/// beside it stays. A house at 35 degrees (t = tan 35) from 3 m, its east
/// wing ending on y = 8. A shed dormer with its front on y = 0.882 from
/// x = 9.46 to 11.46, its roof at 35 degrees from 5.565 m running north
/// (`5.565 + t (y - 0.882)`), upright cheeks; two gable dormers with their
/// fronts on y = 1.882, from x = 10.46 to 11.96 and from 10.96 to 12.46,
/// cheeks at 35 degrees from 5.565 m running north. The second one's east
/// face `5.565 + t (11.96 - x)` and the third one's west face
/// `5.565 + t (x - 10.96)` cross on x = 11.46 at 5.565 + 0.5 t = 5.915104, which is the
/// shed's east wall: the shed's roof is 6.265 and more there, so west of
/// it the second one's east face lies inside the shed and east of it under
/// the third one's west face: it is built nowhere there. The third one's
/// west face falls to the shed's wall and ends on it: WH from y = 1.882 to
/// 8, 6.118 m, and no gutter on it.
#[test]
fn a_gutter_whose_face_is_not_built_gives_way_to_the_wall_abutment_in_every_pose() {
    use std::f64::consts::FRAC_PI_2;
    let t = 35f64.to_radians().tan();
    let gable = |x0: f64, x1: f64| -> Vec<DormerWall> {
        vec![
            (x0, 1.882, 35.0, 5.565, 0.0, Some(3.0 * FRAC_PI_2)),
            (x0, 1.882, 90.0, 5.565, 0.0, None),
            (x1, 1.882, 35.0, 5.565, 0.0, Some(FRAC_PI_2)),
        ]
    };
    let shed: Vec<DormerWall> = vec![
        (9.46, 0.882, 90.0, 5.565, 0.0, Some(3.0 * FRAC_PI_2)),
        (9.46, 0.882, 35.0, 5.565, 0.0, None),
        (11.46, 0.882, 90.0, 5.565, 0.0, Some(FRAC_PI_2)),
    ];
    let (d3, d4) = (gable(10.46, 11.96), gable(10.96, 12.46));
    let p = job_of(
        &[&[
            (0.0, 0.0, 35.0, 3.0, 0.0),
            (12.0, 0.0, 35.0, 3.0, 0.0),
            (12.0, 8.0, 35.0, 3.0, 0.0),
            (7.0, 8.0, 35.0, 3.0, 0.0),
            (7.0, 13.0, 35.0, 3.0, 0.0),
            (0.0, 13.0, 35.0, 3.0, 0.0),
        ]],
        &[
            (&shed, (11.46, 0.882)),
            (&d3, (11.96, 1.882)),
            (&d4, (12.46, 1.882)),
        ],
    );
    let z = 5.565 + 0.5 * t;
    on_segment_in_every_pose(&p, (11.46, 1.882, z), (11.46, 8.0, z), |pose, on| {
        assert_eq!(on.len(), 1, "{pose}: {on:?}");
        assert!((on["WH"] - 6.118).abs() < 1e-6, "{pose}: {on:?}");
    });
}

/// MODEL-018, MODEL-020 (harness seed 50547 of review own-core-43): a
/// line that runs into another building's walls at a small angle is hidden
/// from where it crosses them, in every pose. A house of 12 x 9 m, its
/// long walls at 45 degrees from 3 m, upright gables. Two gable dormers
/// side by side with their fronts from (7.234, 1.679) to (4.838, 1.81) and
/// from (4.839, 1.81) to (2.443, 1.941), cheeks at 55 degrees from 5.431 m;
/// a third with its front on x = 8.793 from y = 1.872 to 4.872, an upright
/// front with a 0.2 m overhang, cheeks at 35 degrees from 5.443 m running
/// west. Its south cheek's eave on y = 1.872 at 5.443 runs from the
/// overhang, x = 8.993, west into the second dormer's walls, whose front
/// crosses y = 1.872 at 3.1 degrees: x_c = 4.839 - 0.062 x 2.396 / 0.131
/// = 3.705015. T 8.993 - x_c = 5.287985 m; it was 1 mm longer turned by 37
/// degrees, where a probe beside the line found the front.
#[test]
fn a_line_running_into_walls_at_a_small_angle_ends_where_it_crosses_them_in_every_pose() {
    let x_c = 4.839 - 0.062 * 2.396 / 0.131;
    let p = job_of(
        &[&[
            (0.0, 0.0, 45.0, 3.0, 0.0),
            (12.0, 0.0, 90.0, 3.0, 0.0),
            (12.0, 9.0, 45.0, 3.0, 0.0),
            (0.0, 9.0, 90.0, 3.0, 0.0),
        ]],
        &[
            (
                &[
                    (7.234, 1.679, 55.0, 5.431, 0.0, Some(1.5164)),
                    (7.234, 1.679, 90.0, 5.431, 0.0, None),
                    (4.838, 1.81, 55.0, 5.431, 0.0, Some(4.658)),
                ],
                (4.838, 1.81),
            ),
            (
                &[
                    (4.839, 1.81, 55.0, 5.431, 0.0, Some(1.5164)),
                    (4.839, 1.81, 90.0, 5.431, 0.0, None),
                    (2.443, 1.941, 55.0, 5.431, 0.0, Some(4.658)),
                ],
                (2.443, 1.941),
            ),
            (
                &[
                    (8.793, 1.872, 35.0, 5.443, 0.0, Some(0.0)),
                    (8.793, 1.872, 90.0, 5.443, 0.2, None),
                    (8.793, 4.872, 35.0, 5.443, 0.0, Some(std::f64::consts::PI)),
                ],
                (8.793, 4.872),
            ),
        ],
    );
    on_segment_in_every_pose(&p, (2.6, 1.872, 5.443), (9.2, 1.872, 5.443), |pose, on| {
        assert!((on["T"] - (8.993 - x_c)).abs() < 1e-6, "{pose}: {on:?}");
    });
}

/// MODEL-020 (review own-core-43 mutant O01): a dormer with a sliver of
/// roof above its host has a roof. A gable house of 12 x 8 m at 45
/// degrees from 3 m (south plane `3 + y`); a gable dormer with its front
/// on y = 1 from x = 4 to 6, cheeks at 45 degrees from `e`, running north.
/// Its roof `e + 1 - |x - 5|` lies above the south plane where `|x - 5| <
/// e - 2 - y`, a triangle 2 (e - 3) wide at the front and e - 3 long: at
/// e = 3.05 its plan is 0.05² = 0.0025 m², 0.003536 m² at 45 degrees
/// (times sqrt 2): no `DormerWithoutRoof`. At e = 2.99 its ridge stays
/// under the plane: `DormerWithoutRoof` with the front's width, 2 m.
#[test]
fn a_dormer_with_a_sliver_of_roof_has_a_roof() {
    use tectora_core::check::WarningKind;
    for (e, want) in [(3.05, None), (2.99, Some(2.0))] {
        let p = job_of(
            &[&[
                (0.0, 0.0, 45.0, 3.0, 0.0),
                (12.0, 0.0, 45.0, 3.0, 0.0),
                (12.0, 8.0, 45.0, 3.0, 0.0),
                (0.0, 8.0, 45.0, 3.0, 0.0),
            ]],
            &[(&gable_dormer((4.0, 1.0), (6.0, 1.0), e), (6.0, 1.0))],
        );
        let g = generate_project(&p).expect("the own core calculates the roof");
        let without: Vec<f64> = g
            .iter()
            .flat_map(|g| &g.warnings)
            .filter(|w| w.kind == WarningKind::DormerWithoutRoof)
            .map(|w| w.value)
            .collect();
        match want {
            None => assert!(without.is_empty(), "{e}: {without:?}"),
            Some(v) => assert!(
                without.len() == 1 && (without[0] - v).abs() < 1e-9,
                "{e}: {without:?}"
            ),
        }
    }
}

/// The lengths per code of the lines with both ends within `tol` of the
/// segment a-b (lines shorter than a micrometre left out, as above).
fn near_segment(
    g: &[tectora_core::roof::RoofGeometry],
    a: [f64; 3],
    b: [f64; 3],
    tol: f64,
) -> BTreeMap<String, f64> {
    let d = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
    let len = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
    let on = |v: &[f64; 3]| {
        let w = [v[0] - a[0], v[1] - a[1], v[2] - a[2]];
        let t = (w[0] * d[0] + w[1] * d[1] + w[2] * d[2]) / len;
        let off2 = w[0] * w[0] + w[1] * w[1] + w[2] * w[2] - t * t;
        off2 < tol * tol && t > -tol && t < len + tol
    };
    let mut out = BTreeMap::new();
    for l in g.iter().flat_map(|g| &g.lines) {
        if l.length() >= 1e-6 && on(&l.a) && on(&l.b) {
            *out.entry(l.dacad_code().to_string()).or_default() += l.length();
        }
    }
    out
}

/// MODEL-010, MODEL-012 (review own-core-41 MATH-001, seed 32631): a level
/// gutter stays a gutter where a valley a few millimetres long leaves its
/// end, in every pose. A gable house of 12 x 7 m at 45 degrees from 3 m,
/// four dormers (the random job as drawn). Dormer 2 (front on x = 3.733
/// from y = 4.882 to 5.882, a shed whose roof rises west from it at 15
/// degrees, t = tan 15, cheeks at 45 degrees from 5.06 m) and dormer 3
/// (front on x = 3.733 from y = 5.881 to 6.881, a gable, cheeks at 45
/// degrees from 5.06 m) both run west to the gable x = 0, high above the
/// house's north plane `10 - y`. Dormer 2's north cheek `5.06 + (5.882 -
/// y)` and dormer 3's south cheek `5.06 + (y - 5.881)` meet level on
/// y = 5.8815 at 5.0605, both rising away from it: a gutter, from x = 0 to
/// where dormer 2's front plane `5.06 + t (3.733 - x)` takes over from its
/// cheek, `t (3.733 - x) = 0.0005`, x_e = 3.733 - 0.0005 / t: 3.731134 m
/// of gutter (S) and no valley on it. From there the front plane and
/// dormer 3's cheek meet in a valley to (3.733, 5.881, 5.06): rising 0.5
/// mm over its plan run of sqrt(0.001866^2 + 0.0005^2), not level by grade,
/// sqrt(0.001866^2 + 2 * 0.0005^2) = 1.9955 mm, no longer than `DRAWN_EPS`:
/// no line of the roof as drawn (review own-core-44 GAP-MATH-004, decided;
/// before, K 1.9955 mm). The join leaves pieces of a few tenths of a
/// micrometre at that corner; through them the 2 mm valley named the
/// 3.73 m gutter a valley when mirrored.
#[test]
fn a_level_gutter_stays_level_where_a_short_valley_leaves_its_end_in_every_pose() {
    let pi = std::f64::consts::PI;
    let house: &[Wall5] = &[
        (0.0, 0.0, 45.0, 3.0, 0.0),
        (12.0, 0.0, 90.0, 3.0, 0.0),
        (12.0, 7.0, 45.0, 3.0, 0.0),
        (0.0, 7.0, 90.0, 3.0, 0.0),
    ];
    let (d1, d2) = (2.7805939218818265, 5.92218657547162);
    let d0: &[DormerWall] = &[
        (4.302, 4.218, 55.0, 3.79, 0.0, Some(d1)),
        (4.302, 4.218, 90.0, 3.79, 0.0, None),
        (3.949, 3.282, 55.0, 3.79, 0.0, Some(d2)),
    ];
    let dm1: &[DormerWall] = &[
        (3.948, 3.281, 55.0, 3.79, 0.0, Some(d1)),
        (3.948, 3.281, 90.0, 3.79, 0.0, None),
        (3.595, 2.345, 55.0, 3.79, 0.0, Some(d2)),
    ];
    let dm2: &[DormerWall] = &[
        (3.733, 4.882, 45.0, 5.06, 0.0, Some(0.0)),
        (3.733, 4.882, 15.0, 5.06, 0.0, None),
        (3.733, 5.882, 45.0, 5.06, 0.0, Some(pi)),
    ];
    let dm3: &[DormerWall] = &[
        (3.733, 5.881, 45.0, 5.06, 0.0, Some(0.0)),
        (3.733, 5.881, 90.0, 5.06, 0.0, None),
        (3.733, 6.881, 45.0, 5.06, 0.0, Some(pi)),
    ];
    let p = job_of(
        &[house],
        &[
            (d0, (3.949, 3.282)),
            (dm1, (3.595, 2.345)),
            (dm2, (3.733, 5.882)),
            (dm3, (3.733, 6.881)),
        ],
    );
    let t = 15f64.to_radians().tan();
    let xe = 3.733 - 0.0005 / t;
    assert!((xe - 3.731134).abs() < 1e-6, "{xe}");
    let run = 0.0005 / t;
    let valley = (run * run + 2.0 * 0.0005 * 0.0005).sqrt();
    assert!((valley - 0.0019955).abs() < 1e-7, "{valley}");
    for pose in ["drawn", "moved", "turned", "turned90", "mirrored"] {
        let q = if pose == "drawn" {
            p.clone()
        } else {
            in_pose(&p, pose)
        };
        let g = generate_project(&q).expect("the own core calculates the roof");
        let at = |v: (f64, f64), z: f64| {
            let (x, y) = posed_point(v, pose);
            [x, y, z]
        };
        let (w, e, f) = (
            at((0.0, 5.8815), 5.0605),
            at((xe, 5.8815), 5.0605),
            at((3.733, 5.881), 5.06),
        );
        let gutter = on_segment(&g, w, e);
        assert!(
            (gutter.get("S").copied().unwrap_or(0.0) - xe).abs() < 1e-6 && gutter.len() == 1,
            "{pose}: {gutter:?}, want S {xe}"
        );
        let short = on_segment(&g, e, f);
        assert!(
            valley <= 0.005 && short.is_empty(),
            "{pose}: {short:?}, want no line of {valley} m"
        );
    }
}

/// MODEL-020 (review own-core-41 MATH-002): `DormerWithoutRoof` means what
/// its text says, no part of the dormer, taken alone, lies above its host
/// plane; a dormer that has roof alone but is covered by another dormer
/// gets no such finding. A gable house of 12 x 7 m at 25 degrees from 3 m
/// (a = tan 25; south plane `3 + a y`, north plane `3 + a (7 - y)`).
/// Dormer 0, a shed with its front on y = 1.42 from x = 1.696 to 2.696,
/// its roof `5.411 + tan 10 (y - 1.42)`: at its front 5.411 m, its host
/// the south plane 3 + 1.42 a = 3.662 m, 1.749 m below it. Dormer 1, the
/// same 0.5 m behind it at 15 degrees, and dormer 2 (a gable dormer on the
/// north plane, from the random job seed 168) take over it in the join,
/// but dormer 0 alone lies above its host. Dormer 3, a shed with its
/// front on y = 5 from x = 7 to 5 running south, its roof
/// `3.2 + tan 20 (5 - y)` from 3.2 m, stands on the north plane,
/// `3 + 2 a + a (5 - y)` = 3.932 m at the front and rising faster
/// (a > tan 20): nothing of it lies above its host, so it has no roof and
/// the finding names it with its width, 2 m. The same as drawn, moved,
/// turned, turned by 90 degrees and mirrored.
#[test]
fn a_dormer_covered_by_another_has_roof_of_its_own_and_no_finding() {
    use std::f64::consts::PI;
    use tectora_core::check::WarningKind;
    let house: &[Wall5] = &[
        (0.0, 0.0, 25.0, 3.0, 0.0),
        (12.0, 0.0, 90.0, 3.0, 0.0),
        (12.0, 7.0, 25.0, 3.0, 0.0),
        (0.0, 7.0, 90.0, 3.0, 0.0),
    ];
    let d0: &[DormerWall] = &[
        (2.696, 1.42, 90.0, 5.411, 0.0, Some(0.5 * PI)),
        (2.696, 1.42, 10.0, 5.411, 0.0, None),
        (1.696, 1.42, 90.0, 5.411, 0.0, Some(1.5 * PI)),
    ];
    let d1: &[DormerWall] = &[
        (2.696, 1.92, 90.0, 5.411, 0.0, Some(0.5 * PI)),
        (2.696, 1.92, 15.0, 5.411, 0.0, None),
        (1.696, 1.92, 90.0, 5.411, 0.0, Some(1.5 * PI)),
    ];
    let d2: &[DormerWall] = &[
        (9.495, 5.432, 45.0, 3.264, 0.2, Some(3.988150540712417)),
        (9.495, 5.432, 20.0, 3.264, 0.0, None),
        (10.244, 4.769, 45.0, 3.264, 0.2, Some(0.846557887122624)),
    ];
    let d3: &[DormerWall] = &[
        (7.0, 5.0, 90.0, 3.2, 0.0, Some(0.5 * PI)),
        (7.0, 5.0, 20.0, 3.2, 0.0, None),
        (5.0, 5.0, 90.0, 3.2, 0.0, Some(1.5 * PI)),
    ];
    let p = job_of(
        &[house],
        &[
            (d0, (1.696, 1.42)),
            (d1, (1.696, 1.92)),
            (d2, (10.244, 4.769)),
            (d3, (5.0, 5.0)),
        ],
    );
    let a = 25f64.to_radians().tan();
    assert!((5.411 - (3.0 + 1.42 * a) - 1.749).abs() < 1e-3);
    assert!(a > 20f64.to_radians().tan() && 3.0 + 2.0 * a > 3.2);
    for pose in ["drawn", "moved", "turned", "turned90", "mirrored"] {
        let q = if pose == "drawn" {
            p.clone()
        } else {
            in_pose(&p, pose)
        };
        let g = generate_project(&q).expect("the own core calculates the roof");
        let none: Vec<_> = g
            .iter()
            .flat_map(|g| &g.warnings)
            .filter(|w| w.kind == WarningKind::DormerWithoutRoof)
            .collect();
        assert_eq!(none.len(), 1, "{pose}: {none:?}");
        assert_eq!(none[0].dormer, Some(3), "{pose}");
        assert!((none[0].value - 2.0).abs() < 1e-9, "{pose}: {none:?}");
    }
}

/// MODEL-010, MODEL-012, MODEL-018 (review own-core-41 MATH-003): a line
/// where a roof ends on another building's wall is level or not as the
/// whole line is, however the join parts it. House A of 10 x 4 m, a gable
/// roof at 45 degrees from 3 m with its eave on y = 0 (south plane
/// `3 + y`; it closes at y = 4, its north wall). Building B from (2, -2)
/// to (8, -2), (8, 1.0) and (2, 1.006), a hip roof at 45 degrees from
/// 6 m, rises above A's plane (at most 4.006 m over B). A's south plane
/// ends on B's north wall, from (8, 1.0, 4.0) to (2, 1.006, 4.006): 6 mm
/// of rise, more than `FLAT_RISE`, so a wall abutment on a slope (WS),
/// sqrt(6² + 2 · 0.006²) = 6.000006 m, and no level abutment (WH, WV) on
/// it, as drawn, moved, turned, turned by 90 degrees and mirrored. Before,
/// a piece of it under 5 mm of rise was level.
#[test]
fn a_wall_abutment_is_level_or_not_as_a_whole_in_every_pose() {
    let p = job_of(
        &[
            &[
                (0.0, 0.0, 45.0, 3.0, 0.0),
                (10.0, 0.0, 90.0, 3.0, 0.0),
                (10.0, 4.0, 45.0, 3.0, 0.0),
                (0.0, 4.0, 90.0, 3.0, 0.0),
            ],
            &[
                (2.0, -2.0, 45.0, 6.0, 0.0),
                (8.0, -2.0, 45.0, 6.0, 0.0),
                (8.0, 1.0, 45.0, 6.0, 0.0),
                (2.0, 1.006, 45.0, 6.0, 0.0),
            ],
        ],
        &[],
    );
    let want = (36.0f64 + 2.0 * 0.006 * 0.006).sqrt();
    for pose in ["drawn", "moved", "turned", "turned90", "mirrored"] {
        let q = if pose == "drawn" {
            p.clone()
        } else {
            in_pose(&p, pose)
        };
        let g = generate_project(&q).expect("the own core calculates the roof");
        let at = |v: (f64, f64), z: f64| {
            let (x, y) = posed_point(v, pose);
            [x, y, z]
        };
        let on = on_segment(&g, at((8.0, 1.0), 4.0), at((2.0, 1.006), 4.006));
        assert!(
            (on.get("WS").copied().unwrap_or(0.0) - want).abs() < 1e-6 && on.len() == 1,
            "{pose}: {on:?}, want WS {want}"
        );
    }
}

/// MODEL-018, MODEL-020 (review own-core-41 MATH-004, seed 30247): a line
/// two dormers of one building both have is booked once. A hip house of
/// 14 x 9 m at 25 degrees from 3 m; dormer 0 a gable dormer with its front
/// from (8.217, 0.621) to (8.229, 3.021) (length n = sqrt(0.012² + 2.4²)),
/// cheeks at 35 degrees from 4.334 m, running west to the house's west
/// wall x = 0 high above the house roof; dormer 1 the same dormer 0.2 m
/// further along its own axis ((8.417, 0.62), (8.429, 3.02): moved by
/// 0.2 (2.4, -0.012) / n, to the millimetre the job is drawn to). Their
/// cheeks run parallel at the angle a = 6.278254413898601 - 2 pi (the
/// walls' direction), h = |(cos a, sin a) x (0.012, 2.4)| / 2 to either
/// side of the midline through the front middle (8.223, 1.821); the
/// ridges lie on that midline at `4.334 + h tan 35`, and the faces are
/// one plane as drawn on either side. The line is ridge (F) from x = 0 to
/// the fronts, at least 8 / cos a m of it, and no gutter (S) lies within
/// `DRAWN_EPS` (5 mm) of it: before, the gutter where the second dormer's
/// face passes the first's (micrometres off the ridge, as the drawn
/// millimetres leave it) was booked beside it too, 8.423 m from x = 0 to
/// the first dormer's front. The same as drawn, moved, turned, turned by
/// 90 degrees and mirrored.
#[test]
fn a_ridge_two_dormers_of_one_building_share_is_booked_once() {
    let house: &[Wall5] = &[
        (0.0, 0.0, 25.0, 3.0, 0.0),
        (14.0, 0.0, 25.0, 3.0, 0.0),
        (14.0, 9.0, 25.0, 3.0, 0.0),
        (0.0, 9.0, 25.0, 3.0, 0.0),
    ];
    let (east, west) = (6.278254413898601, 3.136661760308808);
    let d0: &[DormerWall] = &[
        (8.217, 0.621, 35.0, 4.334, 0.0, Some(east)),
        (8.217, 0.621, 90.0, 4.334, 0.2, None),
        (8.229, 3.021, 35.0, 4.334, 0.0, Some(west)),
    ];
    let d1: &[DormerWall] = &[
        (8.417, 0.62, 35.0, 4.334, 0.0, Some(east)),
        (8.417, 0.62, 90.0, 4.334, 0.2, None),
        (8.429, 3.02, 35.0, 4.334, 0.0, Some(west)),
    ];
    let p = job_of(&[house], &[(d0, (8.229, 3.021)), (d1, (8.429, 3.02))]);
    let a = east - std::f64::consts::TAU;
    let h = (a.cos() * 2.4 - a.sin() * 0.012).abs() / 2.0;
    let z = 4.334 + h * 35f64.to_radians().tan();
    // The ridge line at x: through the front middle at the angle a.
    let at_x = |x: f64| (x, 1.821 + (x - 8.223) * a.tan());
    let want = 8.0 / a.cos();
    for pose in ["drawn", "moved", "turned", "turned90", "mirrored"] {
        let q = if pose == "drawn" {
            p.clone()
        } else {
            in_pose(&p, pose)
        };
        let g = generate_project(&q).expect("the own core calculates the roof");
        let end = |x: f64| {
            let (x, y) = posed_point(at_x(x), pose);
            [x, y, z]
        };
        // (The ridges run on to the dormers' fronts, x 8.42 and 8.62.)
        let on = on_segment(&g, end(0.0), end(9.0));
        let near = near_segment(&g, end(0.0), end(9.0), 5e-3);
        assert!(!near.contains_key("S"), "{pose}: {near:?}");
        assert!(
            on.get("F").copied().unwrap_or(0.0) >= want - 1e-6,
            "{pose}: {on:?}, want F {want}"
        );
    }
}

/// MODEL-018 (review own-core-41 GAP-MATH-002, decided; seed 46030): of a
/// left and a right verge on one line the verge of the face with the
/// larger area stays (of two as large, the lower face's), so the name
/// does not depend on the pose. A house of 14 x 8 m at 30 degrees from
/// 3 m with 0.3 m overhang (its south plane `3 + u (y + 0.3)`, u = tan 30);
/// three shed dormers at 15 degrees (s = tan 15) from 3.367 m with a front
/// overhang of 0.2 m, running east: d1 with its front on x = 2.51 from
/// y = 0.805 to 2.805, d2 on x = 2.51 from y = -1.195 to 0.805, d3 the
/// same as d2 on x = 2.31. d1's and d2's roofs are the plane
/// `3.367 + s (x - 2.31)`, d3's lies 0.2 s higher and hides d2's whole.
/// On y = 0.805 d1's south verge and d2's north verge lie on each other,
/// from where that plane leaves the house's, x_s = 2.31 + (u 1.105 -
/// 0.367) / s, to the house's eave line x = 14.3: (14.3 - x_s) / cos 15
/// = 11.37 m. d2's face has no area left, so the verge is d1's, which
/// has its face on its left looking down the fall line (north) like
/// d1's north verge on y = 2.805 has its face on its right: OR as drawn
/// and OL mirrored. Before, the kind named first (OL) stayed in both
/// poses.
#[test]
fn of_a_left_and_a_right_verge_on_one_line_the_larger_faces_stays_in_every_pose() {
    let house: &[Wall5] = &[
        (0.0, 0.0, 30.0, 3.0, 0.3),
        (14.0, 0.0, 30.0, 3.0, 0.3),
        (14.0, 8.0, 30.0, 3.0, 0.3),
        (0.0, 8.0, 30.0, 3.0, 0.3),
    ];
    let (west, east) = (std::f64::consts::PI, 0.0);
    let shed = |x: f64, y0: f64, y1: f64| -> Vec<DormerWall> {
        vec![
            (x, y1, 90.0, 3.367, 0.0, Some(west)),
            (x, y1, 15.0, 3.367, 0.2, None),
            (x, y0, 90.0, 3.367, 0.0, Some(east)),
        ]
    };
    let (d1, d2, d3) = (
        shed(2.51, 0.805, 2.805),
        shed(2.51, -1.195, 0.805),
        shed(2.31, -1.195, 0.805),
    );
    let p = job_of(
        &[house],
        &[
            (&d1, (2.51, 0.805)),
            (&d2, (2.51, -1.195)),
            (&d3, (2.31, -1.195)),
        ],
    );
    let (u, s) = (30f64.to_radians().tan(), 15f64.to_radians().tan());
    let xs = 2.31 + (u * 1.105 - 0.367) / s;
    let want = (14.3 - xs) / 15f64.to_radians().cos();
    assert!((want - 11.37).abs() < 5e-3, "{want}");
    let z = |x: f64| 3.367 + s * (x - 2.31);
    for (pose, code) in [("drawn", "OR"), ("mirrored", "OL")] {
        let q = if pose == "drawn" {
            p.clone()
        } else {
            in_pose(&p, pose)
        };
        let g = generate_project(&q).expect("the own core calculates the roof");
        let end = |x: f64| {
            let (px, py) = posed_point((x, 0.805), pose);
            [px, py, z(x)]
        };
        let on = on_segment(&g, end(xs), end(14.3));
        assert!(
            (on.get(code).copied().unwrap_or(0.0) - want).abs() < 1e-6 && on.len() == 1,
            "{pose}: {on:?}, want {code} {want}"
        );
    }
}

/// MODEL-018, MODEL-025 (end-to-end check of the own core's figures,
/// decided): in the result a roof line is whole, so a count of lines is
/// the count of straight lines, wherever the join parted them. House A of
/// 10 x 8 m at 45 degrees from 3 m (south plane `3 + y`), gables east and
/// west; (1) wing B of 4 m (x from 3 to 7) from y = -6 into A to y = 2 at
/// 45 degrees from 3 m (planes `3 + (x - 3)` and `3 + (7 - x)`), a gable at
/// its south end: two valleys, each from the wing's eave corner on A's
/// eave to where the wing's ridge (x = 5, at 5) meets A's south plane,
/// (3, 0, 3) to (5, 2, 5) and (7, 0, 3) to (5, 2, 5), 2 sqrt 3 each; the
/// join gave the west one in three pieces (count 4). (2) a gable dormer
/// 2 m wide on A, its front on y = 1 from x = 4 to 6, cheeks at 45
/// degrees from 4 m (its eave where the roof under the front is, 3 + 1):
/// its cheeks `4 + (x - 4)` and `4 + (6 - x)` meet the south plane in two
/// valleys from (4, 1, 4) and (6, 1, 4) to the dormer's ridge end
/// (5, 2, 5), sqrt 3 each: count 2. As drawn, moved, turned and mirrored;
/// the valley length is unchanged.
#[test]
fn a_roof_line_is_whole_in_the_result_in_every_pose() {
    use tectora_core::roof::LineKind;
    let a: &[Wall5] = &[
        (0.0, 0.0, 45.0, 3.0, 0.0),
        (10.0, 0.0, 90.0, 3.0, 0.0),
        (10.0, 8.0, 45.0, 3.0, 0.0),
        (0.0, 8.0, 90.0, 3.0, 0.0),
    ];
    let b: &[Wall5] = &[
        (3.0, -6.0, 90.0, 3.0, 0.0),
        (7.0, -6.0, 45.0, 3.0, 0.0),
        (7.0, 2.0, 90.0, 3.0, 0.0),
        (3.0, 2.0, 45.0, 3.0, 0.0),
    ];
    let d = gable_dormer((4.0, 1.0), (6.0, 1.0), 4.0);
    let r3 = 3f64.sqrt();
    for (job, p, want) in [
        ("wing", job_of(&[a, b], &[]), 4.0 * r3),
        ("dormer", job_of(&[a], &[(&d, (6.0, 1.0))]), 2.0 * r3),
    ] {
        for pose in ["drawn", "moved", "turned", "mirrored"] {
            let q = if pose == "drawn" {
                p.clone()
            } else {
                in_pose(&p, pose)
            };
            let g = generate_project(&q).expect("the own core calculates the roof");
            let k: Vec<f64> = g
                .iter()
                .flat_map(|g| &g.lines)
                .filter(|l| l.kind == LineKind::Valley)
                .map(|l| l.length())
                .collect();
            let total: f64 = k.iter().sum();
            assert!(
                (total - want).abs() < 1e-6,
                "{job}, {pose}: K {k:?}, want {want}"
            );
            assert_eq!(k.len(), 2, "{job}, {pose}: K {k:?}");
            let count: usize = g.iter().map(|g| g.quantities().valley_count).sum();
            assert_eq!(count, 2, "{job}, {pose}");
        }
    }
}

/// MODEL-018, MODEL-019 (seed 6330 of the random jobs): what a chimney
/// takes of a strip of roof narrower than drawn, which is not built, is
/// not listed either, so the faces lose what the openings list. A house of
/// 12 x 8 m at 35 degrees from 3 m with 0.3 m overhang, gables east and
/// west; a half-hip dormer from 5.436 m (half-hip from 6.036 m at 60
/// degrees), its front on x = 4.97 from y = 3.615 to 4.615, running east
/// to the gable above the house's ridge, where its faces leave a strip
/// about 4.7 mm wide between a break and a gutter; a chimney of 0.5 x 0.6
/// m on that strip's line and one on the west plane. Before, the strip
/// went with 2.342 cm² of chimney still listed on it: the faces lost
/// 0.921895 m², the openings listed 0.924237. The same as drawn and
/// mirrored.
#[test]
fn what_a_chimney_takes_of_a_strip_not_built_is_not_listed() {
    let house: &[Wall5] = &[
        (0.0, 0.0, 35.0, 3.0, 0.3),
        (12.0, 0.0, 90.0, 3.0, 0.0),
        (12.0, 8.0, 35.0, 3.0, 0.3),
        (0.0, 8.0, 90.0, 3.0, 0.0),
    ];
    let d: &[DormerWall] = &[
        (4.97, 4.615, 45.0, 5.436, 0.0, Some(std::f64::consts::PI)),
        (4.97, 4.615, 90.0, 5.436, 0.0, None),
        (4.97, 3.615, 45.0, 5.436, 0.0, Some(0.0)),
    ];
    let mut p = job_of(&[house], &[(d, (4.97, 3.615))]);
    p.dormers[0].edges[1].half_hip = Some(tectora_core::model::HalfHip {
        height: 6.036,
        pitch_deg: 60.0,
    });
    for (x, y) in [(4.192, 4.49), (5.386, 3.647)] {
        p.chimneys.push(Chimney {
            corners: vec![
                Point2::new(x, y),
                Point2::new(x + 0.5, y),
                Point2::new(x + 0.5, y + 0.6),
                Point2::new(x, y + 0.6),
            ],
            height: 9.0,
        });
    }
    for pose in ["drawn", "mirrored"] {
        let q = if pose == "drawn" {
            p.clone()
        } else {
            in_pose(&p, pose)
        };
        let g = generate_project(&q).expect("the own core calculates the roof");
        let lost: f64 = g.iter().flat_map(|g| &g.faces).map(|f| f.deducted).sum();
        let listed: f64 = g.iter().flat_map(|g| &g.openings).map(|o| o.area).sum();
        assert!(
            (lost - listed).abs() < 1e-9,
            "{pose}: the faces lose {lost}, the openings list {listed}"
        );
    }
}

/// MODEL-020 (random seed 63763: 1.974 m as drawn, 0.65 m less mirrored):
/// a dormer's top is taken alone, above its host, whatever other dormers
/// leave of it, so `DormerAboveRoof` does not depend on the pose. The
/// house of `a_dormer_above_the_roof_is_told_once_through_the_calculation`
/// (gable, 45 degrees from 3 m, ridge 7 m) with its dormer (front on
/// y = 4.001 from x = 6 to 4, cheeks at 45 degrees from 7.5 m, ridge 8.5)
/// and the same dormer again from 8 m (ridge 9), which covers it whole:
/// dormer 0 stands 1.5 m above the roof's top, dormer 1 2 m, as drawn,
/// moved, turned, turned by 90 degrees and mirrored. Before, dormer 0's
/// top was taken from what the other left of it, here nothing: no
/// finding.
#[test]
fn a_dormer_top_is_taken_alone_in_every_pose() {
    use tectora_core::check::WarningKind;
    let w = |x, y, q| (x, y, q, 3.0, 0.0);
    let house: &[Wall5] = &[
        w(0.0, 0.0, 45.0),
        w(10.0, 0.0, 90.0),
        w(10.0, 8.0, 45.0),
        w(0.0, 8.0, 90.0),
    ];
    let (low, high) = (
        gable_dormer((6.0, 4.001), (4.0, 4.001), 7.5),
        gable_dormer((6.0, 4.001), (4.0, 4.001), 8.0),
    );
    let p = job_of(&[house], &[(&low, (4.0, 4.001)), (&high, (4.0, 4.001))]);
    for pose in ["drawn", "moved", "turned", "turned90", "mirrored"] {
        let q = if pose == "drawn" {
            p.clone()
        } else {
            in_pose(&p, pose)
        };
        let g = generate_project(&q).expect("the own core calculates the roof");
        let mut above: Vec<(Option<usize>, f64)> = g
            .iter()
            .flat_map(|g| &g.warnings)
            .filter(|w| w.kind == WarningKind::DormerAboveRoof)
            .map(|w| (w.dormer, w.value))
            .collect();
        above.sort_by_key(|w| w.0);
        assert_eq!(above.len(), 2, "{pose}: {above:?}");
        assert_eq!((above[0].0, above[1].0), (Some(0), Some(1)), "{pose}");
        assert!((above[0].1 - 1.5).abs() < 1e-6, "{pose}: {above:?}");
        assert!((above[1].1 - 2.0).abs() < 1e-6, "{pose}: {above:?}");
    }
}

/// MODEL-010, MODEL-018, MODEL-012 (review own-core-44 MATH-002): a line
/// whose ends differ in height by exactly `FLAT_RISE` is level in every
/// pose, as every tolerance is met within itself and `SURFACE_EPS`. A hip
/// house of 12 x 8 m at 45 degrees from 3 m, no overhang (south plane
/// `3 + y`); building B with its south wall from (2, 1.005) to (8, 1),
/// every wall at 45 degrees from 5 m. The house's south plane ends on that
/// wall from (8, 1, 4) to (2, 1.005, 4.005), below B's eave: it rises 5 mm
/// over 6 m, level, and the plane rises towards the wall, so a front wall
/// abutment, WV sqrt(36 + 2 * 0.005^2) = 6.000004 m, and nothing else on
/// that line. Before, it was WV as drawn, moved, mirrored and turned by 90
/// degrees and WS turned by 37 degrees.
#[test]
fn a_wall_abutment_rising_exactly_flat_rise_is_level_in_every_pose() {
    let w = |x, y| (x, y, 45.0, 3.0, 0.0);
    let b = |x, y| (x, y, 45.0, 5.0, 0.0);
    let p = job_of(
        &[
            &[w(0.0, 0.0), w(12.0, 0.0), w(12.0, 8.0), w(0.0, 8.0)],
            &[b(2.0, 1.005), b(8.0, 1.0), b(8.0, 3.5), b(2.0, 3.5)],
        ],
        &[],
    );
    let want = (36.0f64 + 2.0 * 0.005 * 0.005).sqrt();
    on_segment_in_every_pose(&p, (8.0, 1.0, 4.0), (2.0, 1.005, 4.005), |pose, on| {
        assert_eq!(on.len(), 1, "{pose}: {on:?}");
        assert!(
            (on.get("WV").copied().unwrap_or(0.0) - want).abs() < 1e-6,
            "{pose}: {on:?}, want WV {want}"
        );
    });
}

/// Two gable dormers wall to wall on the west plane of a hip house of
/// 12 x 9 m at 25 degrees from 3 m with 0.5 m overhang (eave outline
/// x = -0.5): fronts on x = 0.794 from y = 3.999 to 6.399 and from 6.399
/// to 8.799, cheeks at 55 degrees from `eave0` and `eave1`, fronts with
/// 0.2 m overhang, cheeks with `cheek_ov`, running west.
fn dormers_wall_to_wall(eave0: f64, eave1: f64, cheek_ov: f64) -> tectora_core::Project {
    use std::f64::consts::PI;
    let dormer = |y0: f64, eave: f64| -> Vec<DormerWall> {
        vec![
            (0.794, y0, 55.0, eave, cheek_ov, Some(0.0)),
            (0.794, y0, 90.0, eave, 0.2, None),
            (0.794, y0 + 2.4, 55.0, eave, cheek_ov, Some(PI)),
        ]
    };
    let (d0, d1) = (dormer(3.999, eave0), dormer(6.399, eave1));
    job_of(
        &[&[
            (0.0, 0.0, 25.0, 3.0, 0.5),
            (12.0, 0.0, 25.0, 3.0, 0.5),
            (12.0, 9.0, 25.0, 3.0, 0.5),
            (0.0, 9.0, 25.0, 3.0, 0.5),
        ]],
        &[(&d0, (0.794, 6.399)), (&d1, (0.794, 8.799))],
    )
}

/// MODEL-018, MODEL-012 (review own-core-44 MATH-001): two dormers whose
/// walls touch and whose eave heights differ meet in a gutter over the
/// whole length their roofs meet, overhangs included, and neither eave
/// runs on under the other's overhang. The dormers of
/// `dormers_wall_to_wall` with 0.2 m cheek overhangs, dormer 0 from 4.982 m
/// and dormer 1 from 4.982 + dh (dh = 1 mm, 2 mm, -2 mm, 5 mm, 0.2 m).
/// Dormer 0's north face `4.982 + r (6.599 - y)` and dormer 1's south face
/// `4.982 + dh + r (y - 6.199)` (r = tan 55, their eave lines 0.2 m out
/// from the walls) cross on y = 6.399 - dh / (2 r) at
/// `4.982 + 0.2 r + dh / 2`, both rising away from that line, from the
/// eave outline x = -0.5 to the fronts' overhang x = 0.994: S 1.494 m.
/// Over the fronts' overhang (x = 0.794 to 0.994) each face lies under the
/// other's beyond that line, so neither cheek eave (dormer 0's on y = 6.599
/// at 4.982, dormer 1's on y = 6.199 at 4.982 + dh) is a line there.
/// Before, two overhangs met only from eaves at one height: at a
/// millimetre the gutter stopped at the fronts (S 1.294) and both eaves
/// were booked 0.2 m under the other roof.
#[test]
fn dormers_wall_to_wall_at_two_eave_heights_have_one_gutter_in_every_pose() {
    let r = 55f64.to_radians().tan();
    for dh in [0.001, 0.002, -0.002, 0.005, 0.2] {
        let p = dormers_wall_to_wall(4.982, 4.982 + dh, 0.2);
        let (y, z) = (6.399 - dh / (2.0 * r), 4.982 + 0.2 * r + dh / 2.0);
        on_segment_in_every_pose(&p, (-0.5, y, z), (0.994, y, z), |pose, on| {
            assert_eq!(on.len(), 1, "{dh} {pose}: {on:?}");
            assert!(
                (on.get("S").copied().unwrap_or(0.0) - 1.494).abs() < 1e-6,
                "{dh} {pose}: {on:?}"
            );
        });
        for (ye, ze) in [(6.599, 4.982), (6.199, 4.982 + dh)] {
            on_segment_in_every_pose(&p, (0.794, ye, ze), (0.994, ye, ze), |pose, on| {
                assert!(on.is_empty(), "{dh} {pose} eave on y = {ye}: {on:?}");
            });
        }
    }
}

/// MODEL-018 (review own-core-44 GAP-MATH-002): a dormer's eave on the wall
/// of the next dormer where that one stands above it is a rear abutment,
/// as on another building's wall. The dormers of `dormers_wall_to_wall`
/// without cheek overhangs, dormer 1 0.2 m higher (eaves 4.982 and 5.182).
/// Dormer 0's north eave lies on the common wall y = 6.399 at 4.982 from
/// the eave outline x = -0.5 to the end of the front overhang x = 0.994.
/// Over the walls (x up to 0.794) just north of it is inside dormer 1's
/// walls, whose roof stands 0.2 m above it there: WH 1.294 m. Over the
/// fronts' overhang nothing stands above it: T 0.2 m. Dormer 1's south
/// eave at 5.182 m stands above dormer 0's roof: T 1.494 m. Before, both
/// eaves were T 1.494 m.
#[test]
fn a_dormer_eave_on_the_wall_of_a_higher_dormer_is_a_rear_abutment_in_every_pose() {
    let p = dormers_wall_to_wall(4.982, 5.182, 0.0);
    on_segment_in_every_pose(
        &p,
        (-0.5, 6.399, 4.982),
        (0.794, 6.399, 4.982),
        |pose, on| {
            assert_eq!(on.len(), 1, "{pose}: {on:?}");
            assert!(
                (on.get("WH").copied().unwrap_or(0.0) - 1.294).abs() < 1e-6,
                "{pose}: {on:?}"
            );
        },
    );
    on_segment_in_every_pose(
        &p,
        (0.794, 6.399, 4.982),
        (0.994, 6.399, 4.982),
        |pose, on| {
            assert_eq!(on.len(), 1, "{pose}: {on:?}");
            assert!(
                (on.get("T").copied().unwrap_or(0.0) - 0.2).abs() < 1e-6,
                "{pose}: {on:?}"
            );
        },
    );
    on_segment_in_every_pose(
        &p,
        (-0.5, 6.399, 5.182),
        (0.994, 6.399, 5.182),
        |pose, on| {
            assert_eq!(on.len(), 1, "{pose}: {on:?}");
            assert!(
                (on.get("T").copied().unwrap_or(0.0) - 1.494).abs() < 1e-6,
                "{pose}: {on:?}"
            );
        },
    );
}

/// MODEL-018 (review own-core-44 GAP-MATH-002): a dormer's eave under the
/// upright cheek of a shed dormer beside it is a rear abutment, as under
/// the wall of a higher building. The dormers of `dormers_wall_to_wall`
/// without any overhang; dormer 1 a shed instead, its cheeks upright, its
/// roof rising west from its front at 15 degrees from 4.982 m:
/// `4.982 + tan 15 (0.794 - x)` on the common wall y = 6.399. Dormer 0's
/// north eave lies on that wall at 4.982 from x = -0.5 to the front
/// x = 0.794, and the cheek stands above it, from nothing at the front to
/// 1.294 tan 15 = 0.347 m at the eave outline: just north of the eave is
/// inside the shed's walls, under a roof more than `DRAWN_EPS` above the
/// eave over the stretch (judged at its middle, 0.173 m, as for another
/// building's wall): WH 1.294 m and no eave. Before, T 1.294 m.
#[test]
fn a_dormer_eave_under_the_upright_cheek_of_a_shed_dormer_is_a_rear_abutment_in_every_pose() {
    use std::f64::consts::PI;
    let gable: Vec<DormerWall> = vec![
        (0.794, 3.999, 55.0, 4.982, 0.0, Some(0.0)),
        (0.794, 3.999, 90.0, 4.982, 0.0, None),
        (0.794, 6.399, 55.0, 4.982, 0.0, Some(PI)),
    ];
    let shed: Vec<DormerWall> = vec![
        (0.794, 6.399, 90.0, 4.982, 0.0, Some(0.0)),
        (0.794, 6.399, 15.0, 4.982, 0.0, None),
        (0.794, 8.799, 90.0, 4.982, 0.0, Some(PI)),
    ];
    let p = job_of(
        &[&[
            (0.0, 0.0, 25.0, 3.0, 0.5),
            (12.0, 0.0, 25.0, 3.0, 0.5),
            (12.0, 9.0, 25.0, 3.0, 0.5),
            (0.0, 9.0, 25.0, 3.0, 0.5),
        ]],
        &[(&gable, (0.794, 6.399)), (&shed, (0.794, 8.799))],
    );
    on_segment_in_every_pose(
        &p,
        (-0.5, 6.399, 4.982),
        (0.794, 6.399, 4.982),
        |pose, on| {
            assert_eq!(on.len(), 1, "{pose}: {on:?}");
            assert!(
                (on.get("WH").copied().unwrap_or(0.0) - 1.294).abs() < 1e-6,
                "{pose}: {on:?}"
            );
        },
    );
}

/// MODEL-018, MODEL-025, MODEL-012 (review own-core-44 GAP-MATH-004,
/// decided; the harness job 64182): a whole line no longer than
/// `DRAWN_EPS` + `SURFACE_EPS` is no line. The L house of 10 x 8 m and
/// 5 x 13 m at 30 degrees from 3 m, no overhang (north eave of its east
/// wing on y = 8); two shed dormers side by side, fronts on y = 6.852 from
/// x = 5.441 to 7.841 and from 8.24 to 10.64, their roofs rising north
/// from 4.949 m at 15 degrees, one plane `4.949 + tan 15 (y - 6.852)`,
/// cheeks at 55 degrees with 0.2 m overhang: the facing cheek eaves on
/// x = 8.041 and 8.040, 1 mm past each other. The cheek planes
/// `4.949 + tan 55 (8.041 - x)` and `4.949 + tan 55 (x - 8.040)` cross on
/// x = 8.0405 at z = 4.949 + 0.0005 tan 55, both rising away: a gutter
/// from where that line leaves the front plane, y0 = 6.852 + 0.0005
/// tan 55 / tan 15 = 6.854665, to the eave y = 8: S 1.145335 m. South of
/// y0 both dormers are the one front plane, and each cheek eave lies under
/// the other's front plane for 5.33 mm (`0.001 tan 55 / tan 15`, from the
/// front to where that plane passes the other cheek plane, 1.43 mm above
/// the eave): each cheek's overhang lies there under the other dormer's
/// roof, so nothing is built there and no line is left shorter than 2 cm
/// (review own-core-45 CODE-001: mirrored, turned and turned by 90 degrees
/// a gutter of 5.33 mm was still booked there, longer than the rule for
/// lines shorter than drawn; the decided rule of overhangs of two dormers,
/// MODEL-018, takes it).
#[test]
fn a_line_no_longer_than_drawn_is_no_line_in_every_pose() {
    use std::f64::consts::FRAC_PI_2;
    let w = |x, y| (x, y, 30.0, 3.0, 0.0);
    let house: &[Wall5] = &[
        w(0.0, 0.0),
        w(10.0, 0.0),
        w(10.0, 8.0),
        w(5.0, 8.0),
        w(5.0, 13.0),
        w(0.0, 13.0),
    ];
    let shed = |x0: f64| -> Vec<DormerWall> {
        vec![
            (x0, 6.852, 55.0, 4.949, 0.2, Some(3.0 * FRAC_PI_2)),
            (x0, 6.852, 15.0, 4.949, 0.0, None),
            (x0 + 2.4, 6.852, 55.0, 4.949, 0.2, Some(FRAC_PI_2)),
        ]
    };
    let (d0, d1) = (shed(5.441), shed(8.24));
    let p = job_of(&[house], &[(&d0, (7.841, 6.852)), (&d1, (10.64, 6.852))]);
    let (t55, t15) = (55f64.to_radians().tan(), 15f64.to_radians().tan());
    let z = 4.949 + 0.0005 * t55;
    let y0 = 6.852 + 0.0005 * t55 / t15;
    on_segment_in_every_pose(&p, (8.0405, y0, z), (8.0405, 8.0, z), |pose, on| {
        assert_eq!(on.len(), 1, "{pose}: {on:?}");
        assert!(
            (on.get("S").copied().unwrap_or(0.0) - (8.0 - y0)).abs() < 1e-6,
            "{pose}: {on:?}"
        );
    });
    for pose in ["drawn", "moved", "turned", "turned90", "mirrored"] {
        let q = if pose == "drawn" {
            p.clone()
        } else {
            in_pose(&p, pose)
        };
        let g = generate_project(&q).expect("the own core calculates the roof");
        let short: Vec<_> = g
            .iter()
            .flat_map(|g| &g.lines)
            .filter(|l| l.length() <= 0.02)
            .map(|l| (l.dacad_code().to_string(), l.length()))
            .collect();
        assert!(short.is_empty(), "{pose}: {short:?}");
    }
}

/// MODEL-020, MODEL-018 (review own-core-44, the harness job 8486, named
/// there for mutant M07, which this roof does not decide): a line on the
/// side of a dormer's solid lies on it, not in it. A
/// gable house of 14 x 8 m at 35 degrees from 3 m, its gables on x = 0 and
/// x = 14; building B of 4 x 5 m from (13.784, -1.402), hipped at 45
/// degrees from 3 m. A dormer with a hipped front on y = 1.551 from
/// x = 12.87 to 14.37, every wall at 45 degrees from 4.748 m, running north
/// to the gable, which is its end on the eave outline. B's west plane
/// `3 + (x - 13.784)` is 3.216 on the gable wall x = 14; it lies inside
/// the house, under its south plane `3 + tan 35 y`, from
/// y = 0.216 / tan 35 = 0.308478, and its west face reaches the wall up to
/// its hip at y = 3.598 - 0.216 = 3.382. It falls to the wall: WH
/// 3.382 - 0.216 / tan 35 = 3.073522 m whole, also where the dormer's end
/// stands on the gable above it, as drawn, moved, turned, turned by 90
/// degrees and mirrored.
#[test]
fn a_wall_abutment_on_the_side_of_a_dormer_solid_stays_in_every_pose() {
    use std::f64::consts::FRAC_PI_2;
    let house: &[Wall5] = &[
        (0.0, 0.0, 35.0, 3.0, 0.0),
        (14.0, 0.0, 90.0, 3.0, 0.0),
        (14.0, 8.0, 35.0, 3.0, 0.0),
        (0.0, 8.0, 90.0, 3.0, 0.0),
    ];
    let b = |x, y| (x, y, 45.0, 3.0, 0.0);
    let block: &[Wall5] = &[
        b(13.784, -1.402),
        b(17.784, -1.402),
        b(17.784, 3.598),
        b(13.784, 3.598),
    ];
    let dormer: &[DormerWall] = &[
        (12.87, 1.551, 45.0, 4.748, 0.0, Some(3.0 * FRAC_PI_2)),
        (12.87, 1.551, 45.0, 4.748, 0.0, None),
        (14.37, 1.551, 45.0, 4.748, 0.0, Some(FRAC_PI_2)),
    ];
    let p = job_of(&[house, block], &[(dormer, (14.37, 1.551))]);
    let y0 = 0.216 / 35f64.to_radians().tan();
    on_segment_in_every_pose(&p, (14.0, y0, 3.216), (14.0, 3.382, 3.216), |pose, on| {
        assert_eq!(on.len(), 1, "{pose}: {on:?}");
        assert!(
            (on.get("WH").copied().unwrap_or(0.0) - (3.382 - y0)).abs() < 1e-6,
            "{pose}: {on:?}"
        );
    });
}

/// MODEL-018 (review own-core-44 mutant M14; the harness job 45657): an
/// eave stays where the other roof goes on from it at another pitch. A hip
/// house of 12 x 9 m at 45 degrees from 3 m with 0.3 m overhangs: its east
/// plane `3 + (12.3 - x)`, its north plane `3 + (9.3 - y)`, their hip
/// `12.3 - x = 9.3 - y`. A gable dormer with a half-hipped front on
/// y = 6.753 from x = 9.307 to 10.307, cheeks at 55 degrees from 4.993 m,
/// no overhang, running north to the eave outline. Its east cheek's eave
/// on x = 10.307 at 4.993 lies on the east plane, `3 + 1.993` there, from
/// the front to the hip at y = 7.307: the dormer's face rises west from
/// it at 55 degrees and the house's goes on down east at 45: a break with
/// the dormer's eave on it, 0.554 m of eave. North of the hip the north
/// plane lies below the eave (the house's face ends on the dormer's wall
/// under it): eave too, to the eave outline y = 9.3. T 2.547 m whole and
/// no other line on it (with the eave on the break taken away, 1.993 m).
#[test]
fn an_eave_on_a_break_stays_in_every_pose() {
    use std::f64::consts::FRAC_PI_2;
    let w = |x, y| (x, y, 45.0, 3.0, 0.3);
    let house: &[Wall5] = &[w(0.0, 0.0), w(12.0, 0.0), w(12.0, 9.0), w(0.0, 9.0)];
    let mut p = job_of(
        &[house],
        &[(
            &[
                (9.307, 6.753, 55.0, 4.993, 0.0, Some(3.0 * FRAC_PI_2)),
                (9.307, 6.753, 90.0, 4.993, 0.0, None),
                (10.307, 6.753, 55.0, 4.993, 0.0, Some(FRAC_PI_2)),
            ],
            (10.307, 6.753),
        )],
    );
    p.dormers[0].edges[1].half_hip = Some(tectora_core::model::HalfHip {
        height: 5.593,
        pitch_deg: 60.0,
    });
    on_segment_in_every_pose(
        &p,
        (10.307, 6.753, 4.993),
        (10.307, 9.3, 4.993),
        |pose, on| {
            assert_eq!(on.len(), 1, "{pose}: {on:?}");
            assert!(
                (on.get("T").copied().unwrap_or(0.0) - 2.547).abs() < 1e-6,
                "{pose}: {on:?}"
            );
        },
    );
}

/// MODEL-020, MODEL-018 (review own-core-44 mutant N04, own-core-43
/// GAP-MATH-001; the harness job 75331): a dormer end exactly `DRAWN_EPS`
/// above the roof is no end above the roof. A hip house of 14 x 7 m at 45
/// degrees from 3 m with 0.3 m overhangs: south plane `3.3 + y`, east
/// plane `17.3 - x`. A dormer with a hipped front on x = 12.031 from
/// y = 2.11 to 4.11, every wall at 45 degrees from 5.415 m, running west:
/// its south cheek `3.305 + y` is the south plane given 5 mm higher (one
/// surface as drawn), its north cheek `9.525 - y` meets the east plane in
/// a valley from (11.885, 4.11, 5.415) up to the apex (10.885, 3.11,
/// 6.415), 5.000 mm above the south plane there (6.41): K sqrt 3 =
/// 1.732051 m whole and no `DormerEndAboveRoof`, as drawn, moved, turned,
/// turned by 90 degrees and mirrored.
#[test]
fn a_dormer_end_exactly_drawn_eps_above_the_roof_is_no_end_in_every_pose() {
    use tectora_core::check::WarningKind;
    let w = |x, y| (x, y, 45.0, 3.0, 0.3);
    let house: &[Wall5] = &[w(0.0, 0.0), w(14.0, 0.0), w(14.0, 7.0), w(0.0, 7.0)];
    let dormer: &[DormerWall] = &[
        (12.031, 2.11, 45.0, 5.415, 0.0, Some(0.0)),
        (12.031, 2.11, 45.0, 5.415, 0.0, None),
        (12.031, 4.11, 45.0, 5.415, 0.0, Some(std::f64::consts::PI)),
    ];
    let p = job_of(&[house], &[(dormer, (12.031, 4.11))]);
    on_segment_in_every_pose(
        &p,
        (10.885, 3.11, 6.415),
        (11.885, 4.11, 5.415),
        |pose, on| {
            assert_eq!(on.len(), 1, "{pose}: {on:?}");
            assert!(
                (on.get("K").copied().unwrap_or(0.0) - 3f64.sqrt()).abs() < 1e-6,
                "{pose}: {on:?}"
            );
        },
    );
    for pose in ["drawn", "moved", "turned", "turned90", "mirrored"] {
        let q = if pose == "drawn" {
            p.clone()
        } else {
            in_pose(&p, pose)
        };
        let g = generate_project(&q).expect("the own core calculates the roof");
        let ends: Vec<_> = g
            .iter()
            .flat_map(|g| &g.warnings)
            .filter(|w| w.kind == WarningKind::DormerEndAboveRoof)
            .map(|w| (w.dormer, w.value))
            .collect();
        assert!(ends.is_empty(), "{pose}: {ends:?}");
    }
}

/// MODEL-025, MODEL-012 (review own-core-45 MATH-002, the harness job
/// 12886): pieces of one line that overlap are one line, so a short piece
/// is not dropped as a stub where it goes on past a longer piece of its
/// line. A gable house of 14 x 9 m at 30 degrees from 3 m, no overhang;
/// three dormers on its north plane, every cheek at 45 degrees from 4.248
/// m turned to 0.9861073 rad, fronts 1.5 m wide with 0.2 m overhang
/// (dormers 0 and 1 at 20 degrees, dormer 2 a gable). Dormer 1's first
/// cheek eave runs on in line with dormer 2's (7 µm apart), over the
/// fronts' overhang. Mirrored, the join left dormer 2's eave piece ending
/// 0.526 mm past the start of dormer 1's piece of 3.487 mm: the two
/// overlapped, stayed two lines, and the stub rule dropped the short one,
/// 2.966 mm of eave less than as drawn (where they touch and are one).
/// The eaves, their count and their total length, are the same in every
/// pose (within 1 µm, the rounding of a pose). (The roof's hips and
/// gutters still differ by 0.29 mm moved and turned 37 degrees: a piece
/// of 0.28 mm at the node where the cheeks meet is parted from its line
/// by 11 µm that `seen` hides as the middle of one surface, by pose; not
/// this rule.)
#[test]
fn pieces_of_a_line_that_overlap_are_one_line_in_every_pose() {
    let a = 0.986_107_347_670_565_3;
    let b = 4.127_700_001_260_358;
    let house: &[Wall5] = &[
        (0.0, 0.0, 30.0, 3.0, 0.0),
        (14.0, 0.0, 90.0, 3.0, 0.0),
        (14.0, 9.0, 30.0, 3.0, 0.0),
        (0.0, 9.0, 90.0, 3.0, 0.0),
    ];
    let dormer = |x0: f64, y0: f64, x1: f64, y1: f64, front: f64| -> Vec<DormerWall> {
        vec![
            (x0, y0, 45.0, 4.248, 0.0, Some(a)),
            (x0, y0, front, 4.248, 0.2, None),
            (x1, y1, 45.0, 4.248, 0.0, Some(b)),
        ]
    };
    let d0 = dormer(11.903, 6.244, 10.652, 7.072, 20.0);
    let d1 = dormer(10.653, 7.071, 9.402, 7.899, 20.0);
    let d2 = dormer(10.929, 7.488, 9.678, 8.316, 90.0);
    let p = job_of(
        &[house],
        &[
            (&d0, (10.652, 7.072)),
            (&d1, (9.402, 7.899)),
            (&d2, (9.678, 8.316)),
        ],
    );
    let of = |q: &tectora_core::Project| {
        let g = generate_project(q).expect("the own core calculates the roof");
        let mut out: BTreeMap<String, (usize, f64)> = BTreeMap::new();
        for l in g.iter().flat_map(|g| &g.lines) {
            let code = match l.dacad_code() {
                "OL" | "OR" => "O",
                c => c,
            };
            let e = out.entry(code.to_string()).or_default();
            e.0 += 1;
            e.1 += l.length();
        }
        out
    };
    let drawn = of(&p);
    for pose in ["moved", "turned", "turned90", "mirrored"] {
        let posed = of(&in_pose(&p, pose));
        for (code, (n, len)) in drawn.iter().filter(|(c, _)| *c == "T") {
            let (m, l) = posed[code];
            assert!(
                *n == m && (len - l).abs() < 1e-6,
                "{pose} {code}: {n} lines {len} as drawn, {m} lines {l}"
            );
        }
    }
}

/// MODEL-018 (review own-core-45 MATH-001 and GAP-MATH-001, decided): a
/// dormer's overhang counts only where no roof of another dormer lies
/// above it, whether or not the two overhangs cross. A gable house of
/// 12 x 10 m at 30 degrees from 3 m, no overhang (south plane
/// `3 + tan 30 y`); two gable dormers running north from fronts on y = 1,
/// cheeks at 35 degrees (t = tan 35) with 0.2 m overhang on the cheeks and
/// the front: A from x = 2 to 4 from 4.0 m (faces `4 + t (x - 1.8)` and
/// `4 + t (4.2 - x)`), B from x = 2 to 3 from 4.4 m on the same first
/// cheek (`4.4 + t (x - 1.8)` and `4.4 + t (3.2 - x)`). B's second face
/// and A's first cross on x_g = 2.5 + 0.2 / t = 2.785628. By hand:
/// - A's first cheek strip (x 1.8 to 2) lies 0.4 m under B's all along,
///   from the front overhang y = 0.8 to where A's face meets the house,
///   y = (1 + t (x - 1.8)) / tan 30: none of it is built, no eave on
///   x = 1.8 (0.932 m before), no valley at its end, no front abutment on
///   B's cheek wall x = 2 (0.975 m before);
/// - over the front overhang (y 0.8 to 1) A's strip is under B's roof up
///   to x_g: no verge of A on y = 0.8 from 1.8 to 2.5 (0.855 m before) and
///   no abutment on B's front y = 1 from 2 to 2.5 (0.610 m before); B's
///   own verges there stay, 0.7 / cos 35 = 0.854542 m from 1.8 to 2.5 and
///   (x_g - 2.5) / cos 35 = 0.348696 m from 2.5 to x_g;
/// - B's strip from x = 3 to 3.2 lies 0.3 m under A's second face
///   (`4 + t (4.2 - x)` - `4.4 + t (3.2 - x)` = t - 0.4): no island of
///   overhang beyond the gutter, no verge, eave or abutment there (each
///   0.2 m or 0.244 m before).
///
/// The same as drawn, moved, turned, turned by 90 degrees and mirrored.
#[test]
fn a_dormer_overhang_under_another_dormers_roof_is_not_built_in_every_pose() {
    use std::f64::consts::FRAC_PI_2;
    let t = 35f64.to_radians().tan();
    let c = 35f64.to_radians().cos();
    let house: &[Wall5] = &[
        (0.0, 0.0, 30.0, 3.0, 0.0),
        (12.0, 0.0, 90.0, 3.0, 0.0),
        (12.0, 10.0, 30.0, 3.0, 0.0),
        (0.0, 10.0, 90.0, 3.0, 0.0),
    ];
    let gable = |x1: f64, h: f64| -> Vec<DormerWall> {
        vec![
            (2.0, 1.0, 35.0, h, 0.2, Some(3.0 * FRAC_PI_2)),
            (2.0, 1.0, 90.0, h, 0.2, None),
            (x1, 1.0, 35.0, h, 0.2, Some(FRAC_PI_2)),
        ]
    };
    let (a, b) = (gable(4.0, 4.0), gable(3.0, 4.4));
    let p = job_of(&[house], &[(&a, (4.0, 1.0)), (&b, (3.0, 1.0))]);
    let xg = 2.5 + 0.2 / t;
    let t30 = 30f64.to_radians().tan();
    let nothing = |a: (f64, f64, f64), b: (f64, f64, f64)| {
        on_segment_in_every_pose(&p, a, b, |pose, on| {
            assert!(on.is_empty(), "{pose} {a:?}-{b:?}: {on:?}");
        });
    };
    // A's first cheek strip.
    nothing((1.8, 0.8, 4.0), (1.8, 1.0 / t30, 4.0));
    nothing(
        (2.0, 1.0, 4.0 + 0.2 * t),
        (2.0, (1.0 + 0.2 * t) / t30, 4.0 + 0.2 * t),
    );
    // A's front strip under B.
    nothing((1.8, 0.8, 4.0), (2.5, 0.8, 4.0 + 0.7 * t));
    nothing((2.0, 1.0, 4.0 + 0.2 * t), (2.5, 1.0, 4.0 + 0.7 * t));
    // B's island beyond the gutter.
    nothing((3.0, 0.8, 4.4 + 0.2 * t), (3.2, 0.8, 4.4));
    nothing((3.2, 0.8, 4.4), (3.2, 1.0, 4.4));
    nothing((3.0, 1.0, 4.4 + 0.2 * t), (3.2, 1.0, 4.4));
    // B's front verges stay.
    for (from, to, len) in [
        ((1.8, 0.8, 4.4), (2.5, 0.8, 4.4 + 0.7 * t), 0.7 / c),
        (
            (2.5, 0.8, 4.4 + 0.7 * t),
            (xg, 0.8, 4.4 + t * (3.2 - xg)),
            (xg - 2.5) / c,
        ),
    ] {
        on_segment_in_every_pose(&p, from, to, |pose, on| {
            let v: f64 = on.values().sum();
            assert!(
                on.keys().all(|k| k == "OL" || k == "OR") && (v - len).abs() < 1e-6,
                "{pose} {from:?}-{to:?}: {on:?}, want a verge of {len}"
            );
        });
    }
}

/// MODEL-018 (review own-core-45 GAP-MATH-001, decided; the harness job
/// 62473 without its third dormer and chimneys): what two dormers' roofs
/// keep of each other changes continuously with the height of their
/// eaves. An L house at 25 degrees from 3 m with 0.5 m overhang; a shed
/// dormer rising south at 25 degrees from 4.819 m (front on y = 5.377 to
/// 5.343, 1.5 m wide, upright cheeks with 0.2 m overhang) and a gable
/// dormer inside it on its cheek lines 0.3 mm apart (front 1 m farther
/// south, cheeks at 55 degrees with 0.2 m overhang) from 4.999 m, then
/// 5.001 m. The shed's verge overhang is 5.2853 m over the gable's front
/// verge, which reaches 5.2856 m from eaves at 5.000: there the two
/// overhangs start to cross. By hand, 2 mm of eave height moves each edge
/// of the gable by at most 0.002 / tan 25 = 4.3 mm in plan, which over the
/// gable's edges (under 25 m) is under 0.11 m2 and 0.1 m of any line.
/// Before, the gable's two overhang strips under the shed's (3.52 m2, 5.04
/// m of eave, 5.24 m of front abutment) counted below 5.000 m and not
/// above.
#[test]
fn overhangs_of_two_dormers_change_continuously_with_their_eave_heights() {
    let house: &[Wall5] = &[
        (0.0, 0.0, 25.0, 3.0, 0.5),
        (12.0, 0.0, 25.0, 3.0, 0.5),
        (12.0, 7.0, 25.0, 3.0, 0.5),
        (7.0, 7.0, 25.0, 3.0, 0.5),
        (7.0, 12.0, 25.0, 3.0, 0.5),
        (0.0, 12.0, 25.0, 3.0, 0.5),
    ];
    let shed: &[DormerWall] = &[
        (3.126, 5.377, 90.0, 4.819, 0.2, Some(1.5935)),
        (3.126, 5.377, 25.0, 4.819, 0.2, None),
        (1.626, 5.343, 90.0, 4.819, 0.2, Some(4.735)),
    ];
    let gable = |h: f64| -> Vec<DormerWall> {
        vec![
            (3.149, 4.377, 55.0, h, 0.2, Some(1.5935)),
            (3.149, 4.377, 90.0, h, 0.2, None),
            (1.649, 4.343, 55.0, h, 0.2, Some(4.735)),
        ]
    };
    let (low, high) = (gable(4.999), gable(5.001));
    let roof = |g: &[DormerWall]| {
        let p = job_of(&[house], &[(shed, (1.626, 5.343)), (g, (1.649, 4.343))]);
        (total_area(&p), codes(&p))
    };
    let ((a0, c0), (a1, c1)) = (roof(&low), roof(&high));
    assert!((a0 - a1).abs() < 0.11, "area {a0} at 4.999, {a1} at 5.001");
    for k in c0.keys().chain(c1.keys()) {
        let (x, y) = (
            c0.get(k).copied().unwrap_or(0.0),
            c1.get(k).copied().unwrap_or(0.0),
        );
        assert!((x - y).abs() < 0.1, "{k}: {x} at 4.999, {y} at 5.001");
    }
}

/// MODEL-018, MODEL-012 (review own-core-45 MATH-004, the harness job
/// 68743 without its chimneys): a line has roof beside it where its face
/// lies beside it, also where that face narrows to a corner on the line,
/// wherever the join cuts the line. A gable house of 12 x 9 m at 35
/// degrees from 3 m and a hip roof of 4 x 5 m at 30 degrees from 3 m
/// beside it; a gable dormer (cheeks at 55 degrees from 5.109 m with 0.2 m
/// overhang, turned to 3.9158701 rad) and 1 m behind it, 0.6 mm sideways,
/// a shed dormer with upright cheeks from 5.309 m. The gable dormer's
/// cheek strip is cut where it lies under the shed's verge strip, 0.196
/// mm inside its eave, and its face meets the eave at the far corner at
/// 10.65 degrees: the face is narrower than `BESIDE_EPS` over the eave's
/// last 0.53 mm. Turned by 90 degrees the join cut the eave 1.04 mm from
/// that corner and the roof beside its last stretch was asked at one
/// point, 0.1 mm beside its middle, where there is none: 1.035 mm of eave
/// went. The eaves, their count and total length, are the same in every
/// pose (within 1 µm).
#[test]
fn a_line_keeps_its_roof_where_its_face_narrows_to_a_corner_in_every_pose() {
    let house: &[Wall5] = &[
        (0.0, 0.0, 35.0, 3.0, 0.0),
        (12.0, 0.0, 90.0, 3.0, 0.0),
        (12.0, 9.0, 35.0, 3.0, 0.0),
        (0.0, 9.0, 90.0, 3.0, 0.0),
    ];
    let hip: &[Wall5] = &[
        (8.644, -1.865, 30.0, 3.0, 0.0),
        (12.644, -1.865, 30.0, 3.0, 0.0),
        (12.644, 3.135, 30.0, 3.0, 0.0),
        (8.644, 3.135, 30.0, 3.0, 0.0),
    ];
    let (a, b) = (3.915_870_058_240_753_5, 0.774_277_404_650_960_4);
    let gable: &[DormerWall] = &[
        (5.993, 2.046, 55.0, 5.109, 0.2, Some(a)),
        (5.993, 2.046, 15.0, 5.109, 0.2, None),
        (6.692, 1.331, 55.0, 5.109, 0.2, Some(b)),
    ];
    let shed: &[DormerWall] = &[
        (6.708, 2.745, 90.0, 5.309, 0.2, Some(a)),
        (6.708, 2.745, 15.0, 5.309, 0.2, None),
        (7.407, 2.03, 90.0, 5.309, 0.2, Some(b)),
    ];
    let p = job_of(
        &[house, hip],
        &[(gable, (6.692, 1.331)), (shed, (7.407, 2.03))],
    );
    let eaves = |q: &tectora_core::Project| {
        let g = generate_project(q).expect("the own core calculates the roof");
        let e: Vec<f64> = g
            .iter()
            .flat_map(|g| &g.lines)
            .filter(|l| l.dacad_code() == "T")
            .map(|l| l.length())
            .collect();
        (e.len(), e.iter().sum::<f64>())
    };
    let (n, len) = eaves(&p);
    for pose in ["moved", "turned", "turned90", "mirrored"] {
        let (m, l) = eaves(&in_pose(&p, pose));
        assert!(
            n == m && (len - l).abs() < 1e-6,
            "{pose}: {m} eaves {l} m, as drawn {n} eaves {len} m"
        );
    }
}

/// MODEL-018 (review own-core-45 MATH-005, decided; the harness job 65160
/// without its second building, two dormers and chimneys): a dormer's
/// overhang is hidden under another dormer's roof only where that dormer
/// has a roof, above the roof it stands on. An L house (0,0)-(12,0)-(12,8)-
/// (7,8)-(7,13)-(0,13) at 30 degrees from 3 m with 0.3 m overhang (eave
/// heights at the eave outline): its south face z = 3 + (y + 0.3) tan 30,
/// its west face z = 3 + (x + 0.3) tan 30. A shed dormer B, front on x =
/// 4.529 from y = 1.487 to 3.487 at 4.658 m, its roof rising west at 15
/// degrees, z = 4.658 + (4.529 - x) tan 15, upright cheeks with 0.2 m
/// overhang to y = 3.687; it stands on the south face. A shed dormer A,
/// front on y = 7.003 from x = 3.41 to 2.41 at 4.452 m, its roof rising
/// south at 10 degrees, z = 4.452 + (7.003 - y) tan 10, upright cheeks
/// with 0.2 m overhang: its west verge on x = 2.21. B has a roof only
/// where it lies above the south face: at x = 2.21 for y below
/// 3 + (y + 0.3) tan 30 = 4.658 + 2.319 tan 15, y = 3.647992. Beyond it,
/// under B's cheek overhang as drawn, there is no roof of B, and A's verge
/// stays there: OR from y = 7.003 down to 3.647992, (7.003 - 3.647992) /
/// cos 10 = 3.406765 m, the same in every pose. Before, A's verge was
/// hidden under B's alone roof down to y = 3.687 (OR 3.367155 m) while the
/// face beside it was kept.
#[test]
fn a_dormer_overhang_is_hidden_only_where_the_other_dormer_has_a_roof() {
    use std::f64::consts::{FRAC_PI_2, PI};
    let (t10, t15, t30) = (
        10f64.to_radians().tan(),
        15f64.to_radians().tan(),
        30f64.to_radians().tan(),
    );
    let house: &[Wall5] = &[
        (0.0, 0.0, 30.0, 3.0, 0.3),
        (12.0, 0.0, 30.0, 3.0, 0.3),
        (12.0, 8.0, 30.0, 3.0, 0.3),
        (7.0, 8.0, 30.0, 3.0, 0.3),
        (7.0, 13.0, 30.0, 3.0, 0.3),
        (0.0, 13.0, 30.0, 3.0, 0.3),
    ];
    let b: &[DormerWall] = &[
        (4.529, 1.487, 90.0, 4.658, 0.2, Some(0.0)),
        (4.529, 1.487, 15.0, 4.658, 0.0, None),
        (4.529, 3.487, 90.0, 4.658, 0.2, Some(PI)),
    ];
    let a: &[DormerWall] = &[
        (3.41, 7.003, 90.0, 4.452, 0.2, Some(FRAC_PI_2)),
        (3.41, 7.003, 10.0, 4.452, 0.0, None),
        (2.41, 7.003, 90.0, 4.452, 0.2, Some(3.0 * FRAC_PI_2)),
    ];
    let p = job_of(&[house], &[(b, (4.529, 3.487)), (a, (2.41, 7.003))]);
    let y = (4.658 + (4.529 - 2.21) * t15 - 3.0) / t30 - 0.3;
    let len = (7.003 - y) / 10f64.to_radians().cos();
    on_segment_in_every_pose(
        &p,
        (2.21, 7.003, 4.452),
        (2.21, y, 4.452 + (7.003 - y) * t10),
        |pose, on| {
            let v: f64 = on.values().sum();
            assert!(
                on.len() == 1 && (v - len).abs() < 1e-5,
                "{pose}: {on:?}, want A's verge of {len}"
            );
        },
    );
}

/// MODEL-018, MODEL-020 (review own-core-45 MATH-003; the harness job 4645
/// with its second dormer moved into line, 0.24 mm, with the first): of two
/// hipped dormers in line, the hips of the one whose front lies inside the
/// other are in the other's cheek faces, one surface: no line. A gable
/// house of 12 x 7 m at 25 degrees from 3 m with 0.3 m eave overhangs. Two
/// hipped dormers, every roof at 45 degrees from 4.03 m without overhang,
/// cheeks along e = (cos a, sin a), a = 1.5552814 rad, their bodies running
/// along -e: the first with its front from F = (1.887, 0.948) square to
/// the cheeks to W = F + 2 w (-sin a, cos a), w = 1.2001425 (W = (-0.513,
/// 0.985) to 0.1 mm, as in the job), the second the same moved by 0.5 e.
/// Their ridge ends R = (F + W) / 2 - w e. The lines on
/// the second's front: its hips from its front corners to R, each sqrt 3 w
/// long, the west one only from the gable x = 0 on: G = sqrt 3 w (1 +
/// R_x / (R_x - W_x)), with the second's R and W. The first's hips lie in
/// the second's cheeks: no more G. The cheeks' verges on the eave outline
/// y = -0.3: the east one from the east wall to the ridge line, rising w
/// over the plan run d = w / cos(a - 90 degrees) (the outline crosses the
/// cheek at that angle), one line of sqrt(d^2 + w^2).
#[test]
fn hips_of_a_dormer_in_another_dormers_cheeks_are_no_lines() {
    let a: f64 = 1.5552813889907622;
    let e = (a.cos(), a.sin());
    let house: &[Wall5] = &[
        (0.0, 0.0, 25.0, 3.0, 0.3),
        (12.0, 0.0, 90.0, 3.0, 0.0),
        (12.0, 7.0, 25.0, 3.0, 0.3),
        (0.0, 7.0, 90.0, 3.0, 0.0),
    ];
    let dormer = |f: (f64, f64), w: (f64, f64)| -> Vec<DormerWall> {
        vec![
            (f.0, f.1, 45.0, 4.03, 0.0, Some(a)),
            (f.0, f.1, 45.0, 4.03, 0.0, None),
            (w.0, w.1, 45.0, 4.03, 0.0, Some(a + std::f64::consts::PI)),
        ]
    };
    // The front square to the cheeks, 2.400285 m wide as in the job.
    let w = 2.400285 / 2.0;
    let f0 = (1.887, 0.948);
    let w0 = (f0.0 - 2.0 * w * e.1, f0.1 + 2.0 * w * e.0);
    let (f1, w1) = (
        (f0.0 + 0.5 * e.0, f0.1 + 0.5 * e.1),
        (w0.0 + 0.5 * e.0, w0.1 + 0.5 * e.1),
    );
    let (d0, d1) = (dormer(f0, w0), dormer(f1, w1));
    let p = job_of(&[house], &[(&d0, w0), (&d1, w1)]);
    let rx = (f1.0 + w1.0) / 2.0 - w * e.0;
    let g = 3f64.sqrt() * w * (1.0 + rx / (rx - w1.0));
    let d = w / (a - std::f64::consts::FRAC_PI_2).cos();
    let os = (d * d + w * w).sqrt();
    for pose in ["drawn", "moved", "turned", "turned90", "mirrored"] {
        let q = if pose == "drawn" {
            p.clone()
        } else {
            in_pose(&p, pose)
        };
        let geo = generate_project(&q).expect("the own core calculates the roof");
        let lines: Vec<_> = geo.iter().flat_map(|g| &g.lines).collect();
        let total = |code: &str| -> f64 {
            lines
                .iter()
                .filter(|l| l.dacad_code() == code)
                .map(|l| l.length())
                .sum()
        };
        assert!(
            (total("G") - g).abs() < 1e-5,
            "{pose}: G {}, want {g}",
            total("G")
        );
        let n = lines
            .iter()
            .filter(|l| l.dacad_code() == "OS" && (l.length() - os).abs() < 1e-5)
            .count();
        assert_eq!(n, 1, "{pose}: {n} verges of {os} on the eave outline");
    }
}

/// MODEL-018 (review own-core-45 GAP-MATH-002, decided; the harness job
/// 68743 with its shed moved 0.2 and 0.3 mm sideways): a strip of roof
/// narrower than `DRAWN_EPS` is no roof and carries no lines. A gable
/// house of 12 x 9 m at 35 degrees from 3 m. Dormer A: a gable dormer with
/// its front on y = 1 from x = 4 to 5, cheeks at 55 degrees from 4.6 m with
/// 0.2 m overhangs, running south to the house's eave y = 0: its east face
/// `4.6 + tan 55 (5.2 - x)` over its cheek strip x = 5 to 5.2, at most
/// 4.6 + 0.2 tan 55 = 4.8856 on the wall line. Dormer B: a shed with its
/// front on y = 2 from x = 4 + s to 5 + s, upright cheeks with 0.2 m verge
/// overhangs, its roof `4.8 + tan 15 (2 - y)` rising south from 4.8 m. Over
/// A's strips (y <= 1.2, A's front overhang) B's roof is at least 4.8 +
/// 0.8 tan 15 = 5.0144, above all of A's strips. With s = 0 B's verge
/// overhangs cover A's cheek strips whole: A has no eave on x = 5.2 and
/// x = 3.8 and no abutment on its wall lines. With B moved by s sideways,
/// |s| up to `DRAWN_EPS`, on the side B moved away from a strip of A |s|
/// wide is left between A's eave and B's verge outline, and between A's
/// wall line and B's wall: narrower than drawn, not built, so the same
/// holds: no line within 6 mm of A's eave lines (at 4.6) or its wall
/// tops (at 4.8856) from y = 0 to the front overhang, in every pose.
/// Before, a strip 0.1 mm wide kept 1.2 m of eave and 1 m of front
/// abutment and one 0.006 mm wide kept nothing.
#[test]
fn a_strip_narrower_than_drawn_left_beside_another_dormers_overhang_has_no_lines() {
    use std::f64::consts::FRAC_PI_2;
    let house: &[Wall5] = &[
        (0.0, 0.0, 35.0, 3.0, 0.0),
        (12.0, 0.0, 90.0, 3.0, 0.0),
        (12.0, 9.0, 35.0, 3.0, 0.0),
        (0.0, 9.0, 90.0, 3.0, 0.0),
    ];
    let a: &[DormerWall] = &[
        (5.0, 1.0, 55.0, 4.6, 0.2, Some(FRAC_PI_2)),
        (5.0, 1.0, 90.0, 4.6, 0.2, None),
        (4.0, 1.0, 55.0, 4.6, 0.2, Some(3.0 * FRAC_PI_2)),
    ];
    let top = 4.6 + 0.2 * 55f64.to_radians().tan();
    for s in [
        0.0, 1e-4, -1e-4, 2e-4, -2e-4, 5e-4, -5e-4, 2e-3, -2e-3, 4e-3, -4e-3,
    ] {
        let b: &[DormerWall] = &[
            (5.0 + s, 2.0, 90.0, 4.8, 0.2, Some(FRAC_PI_2)),
            (5.0 + s, 2.0, 15.0, 4.8, 0.2, None),
            (4.0 + s, 2.0, 90.0, 4.8, 0.2, Some(3.0 * FRAC_PI_2)),
        ];
        let p = job_of(&[house], &[(a, (4.0, 1.0)), (b, (4.0 + s, 2.0))]);
        for pose in ["drawn", "moved", "turned", "turned90", "mirrored"] {
            let q = if pose == "drawn" {
                p.clone()
            } else {
                in_pose(&p, pose)
            };
            let geo = generate_project(&q).expect("the own core calculates the roof");
            for (x, z) in [(5.2, 4.6), (3.8, 4.6), (5.0, top), (4.0, top)] {
                let (pa, pb) = (posed_point((x, 0.0), pose), posed_point((x, 1.2), pose));
                let on = near_segment(&geo, [pa.0, pa.1, z], [pb.0, pb.1, z], 6e-3);
                assert!(
                    on.is_empty(),
                    "s = {s}, {pose}: {on:?} on x = {x} at {z}, want no line"
                );
            }
        }
    }
}

/// MODEL-018 (review own-core-45 MATH-003 and GAP-MATH-002, decided; the
/// harness job 4645 as drawn, its second dormer 0.25 mm beside the line of
/// the first): a strip of roof narrower than `DRAWN_EPS` is no roof and
/// carries no lines. The two hipped dormers of
/// `hips_of_a_dormer_in_another_dormers_cheeks_are_no_lines`, the second
/// moved by 0.5 e and by v square to the cheeks, along n = (-sin a, cos a).
/// Their cheek faces are then v tan 45 = v apart in height, v / sqrt 2
/// square to them: one surface for |v| up to 4 mm. Beside each hip of the
/// first, its front face lies above the second's cheek face where
/// `front - cheek` = v - sqrt 2 times the distance from the hip is
/// positive: a strip |v| / sqrt 2 wide (0.18 mm and 2.8 mm), narrower than
/// drawn, not built. So the first's hips have the one cheek surface on
/// both sides and are no lines, as with v = 0: G is the second's two hips,
/// sqrt 3 w (1 + R_x / (R_x - W_x)) with the second's R and W, and the east
/// cheek has one verge on the eave outline, sqrt(d^2 + w^2) as in line to
/// within |v| sqrt 2 (on the outline the top of the one surface lies where
/// the first's east cheek meets the second's west one, which is |v| higher
/// or lower than the first's own: by the 45 degrees of both, the verge's
/// end moves by up to |v| in height and in plan). Before, the
/// first's west hip stayed with v = 0.25 mm (1.176 m) and its east one with
/// v = -0.25 mm (2.079 m).
#[test]
fn hips_of_a_dormer_drawn_beside_another_dormers_cheeks_are_no_lines() {
    let a: f64 = 1.5552813889907622;
    let e = (a.cos(), a.sin());
    let n = (-a.sin(), a.cos());
    let house: &[Wall5] = &[
        (0.0, 0.0, 25.0, 3.0, 0.3),
        (12.0, 0.0, 90.0, 3.0, 0.0),
        (12.0, 7.0, 25.0, 3.0, 0.3),
        (0.0, 7.0, 90.0, 3.0, 0.0),
    ];
    let dormer = |f: (f64, f64), w: (f64, f64)| -> Vec<DormerWall> {
        vec![
            (f.0, f.1, 45.0, 4.03, 0.0, Some(a)),
            (f.0, f.1, 45.0, 4.03, 0.0, None),
            (w.0, w.1, 45.0, 4.03, 0.0, Some(a + std::f64::consts::PI)),
        ]
    };
    let w = 2.400285 / 2.0;
    let f0 = (1.887, 0.948);
    let w0 = (f0.0 + 2.0 * w * n.0, f0.1 + 2.0 * w * n.1);
    let d = w / (a - std::f64::consts::FRAC_PI_2).cos();
    let os = (d * d + w * w).sqrt();
    for v in [2.5e-4, -2.5e-4, 4e-3, -4e-3] {
        let by = (0.5 * e.0 + v * n.0, 0.5 * e.1 + v * n.1);
        let (f1, w1) = ((f0.0 + by.0, f0.1 + by.1), (w0.0 + by.0, w0.1 + by.1));
        let (d0, d1) = (dormer(f0, w0), dormer(f1, w1));
        let p = job_of(&[house], &[(&d0, w0), (&d1, w1)]);
        let rx = (f1.0 + w1.0) / 2.0 - w * e.0;
        let g = 3f64.sqrt() * w * (1.0 + rx / (rx - w1.0));
        for pose in ["drawn", "moved", "turned", "turned90", "mirrored"] {
            let q = if pose == "drawn" {
                p.clone()
            } else {
                in_pose(&p, pose)
            };
            let geo = generate_project(&q).expect("the own core calculates the roof");
            let lines: Vec<_> = geo.iter().flat_map(|g| &g.lines).collect();
            let total: f64 = lines
                .iter()
                .filter(|l| l.dacad_code() == "G")
                .map(|l| l.length())
                .sum();
            assert!(
                (total - g).abs() < 1e-5,
                "v = {v}, {pose}: G {total}, want {g}"
            );
            let k = lines
                .iter()
                .filter(|l| {
                    l.dacad_code() == "OS"
                        && (l.length() - os).abs() <= 2f64.sqrt() * v.abs() + 1e-5
                })
                .count();
            assert_eq!(
                k, 1,
                "v = {v}, {pose}: {k} verges of {os} on the eave outline"
            );
        }
    }
}

/// MODEL-018 (review own-core-45 GAP-MATH-003, decided): a dormer's eave on
/// the wall of another building that stands above it is a rear abutment,
/// as between buildings and between dormers, where the wall shows above
/// the eave by more than `DRAWN_EPS`. A hip house of 12 x 8 m at 30
/// degrees from 3 m (south plane `3 + tan 30 y`), no overhangs. Building B
/// from (5, 0.5) to (9, 6), every wall at 45 degrees from height h, no
/// overhangs: its west plane `h + (x - 5)` stands h above the ground on
/// its wall x = 5. A gable dormer on the house's south plane with its
/// front on y = 1 from x = 3 to 5, cheeks at 45 degrees from 4.0 m, no
/// overhang, running north: its east eave lies on B's wall x = 5 from the
/// front to where it meets the south plane, 3 + tan 30 y = 4 at y = 1 /
/// tan 30 = 1.7320508. Just outside it, inside B's walls, B's roof stands
/// h - 4.0 above it: 2 m with h = 6 and 2 cm with h = 4.02, both more than
/// `DRAWN_EPS`. So the line is a rear abutment of 1 / tan 30 - 1 =
/// 0.7320508 m and no eave, in every pose. Before, a dormer's eave was
/// asked of other dormers' walls only and stayed an eave.
#[test]
fn a_dormer_eave_on_the_wall_of_a_higher_building_is_a_rear_abutment_in_every_pose() {
    use std::f64::consts::FRAC_PI_2;
    let house: &[Wall5] = &[
        (0.0, 0.0, 30.0, 3.0, 0.0),
        (12.0, 0.0, 30.0, 3.0, 0.0),
        (12.0, 8.0, 30.0, 3.0, 0.0),
        (0.0, 8.0, 30.0, 3.0, 0.0),
    ];
    let dormer: &[DormerWall] = &[
        (3.0, 1.0, 45.0, 4.0, 0.0, Some(3.0 * FRAC_PI_2)),
        (3.0, 1.0, 90.0, 4.0, 0.0, None),
        (5.0, 1.0, 45.0, 4.0, 0.0, Some(FRAC_PI_2)),
    ];
    let y = 1.0 / 30f64.to_radians().tan();
    for h in [6.0, 4.02] {
        let b: &[Wall5] = &[
            (5.0, 0.5, 45.0, h, 0.0),
            (9.0, 0.5, 45.0, h, 0.0),
            (9.0, 6.0, 45.0, h, 0.0),
            (5.0, 6.0, 45.0, h, 0.0),
        ];
        let p = job_of(&[house, b], &[(dormer, (5.0, 1.0))]);
        on_segment_in_every_pose(&p, (5.0, 1.0, 4.0), (5.0, y, 4.0), |pose, on| {
            let wh = on.get("WH").copied().unwrap_or(0.0);
            assert!(
                on.len() == 1 && (wh - (y - 1.0)).abs() < 1e-6,
                "h = {h}, {pose}: {on:?}, want WH {}",
                y - 1.0
            );
        });
    }
}

/// MODEL-018: of a dormer and another building, as of two buildings,
/// overhangs from eaves at two heights cut nothing: the dormer's overhang
/// runs on under the building's as far as that building's wall, and its
/// eave is counted there (review own-core-45, mutant A3: overhangs meeting
/// at any heights where either part is a dormer survived every oracle). The
/// house and the dormer of
/// `a_dormer_eave_on_the_wall_of_a_higher_building_is_a_rear_abutment_in_every_pose`,
/// the dormer 1.6 m wide (cheeks x = 3 and 4.6) with 0.2 m cheek overhangs;
/// building B from (5, 0.5) to (9, 6) at 45 degrees from 6 m with a 0.5 m
/// overhang, its west overhang `6 + (x - 5)` from x = 4.5 to 5, 5.5 m and
/// more. The dormer's east cheek strip, x = 4.6 to 4.8, `4.0 + (4.8 - x)`,
/// at most 4.2 m, lies under it, outside B's walls: it stays, and so does
/// its eave on x = 4.8 at 4.0 m from the front y = 1 to the south plane
/// `3 + tan 30 y` = 4.0 at y = 1 / tan 30: an eave of 1 / tan 30 - 1 =
/// 0.7320508 m in every pose.
#[test]
fn a_dormer_overhang_under_another_buildings_overhang_from_another_height_keeps_its_eave() {
    use std::f64::consts::FRAC_PI_2;
    let house: &[Wall5] = &[
        (0.0, 0.0, 30.0, 3.0, 0.0),
        (12.0, 0.0, 30.0, 3.0, 0.0),
        (12.0, 8.0, 30.0, 3.0, 0.0),
        (0.0, 8.0, 30.0, 3.0, 0.0),
    ];
    let b: &[Wall5] = &[
        (5.0, 0.5, 45.0, 6.0, 0.5),
        (9.0, 0.5, 45.0, 6.0, 0.5),
        (9.0, 6.0, 45.0, 6.0, 0.5),
        (5.0, 6.0, 45.0, 6.0, 0.5),
    ];
    let dormer: &[DormerWall] = &[
        (3.0, 1.0, 45.0, 4.0, 0.2, Some(3.0 * FRAC_PI_2)),
        (3.0, 1.0, 90.0, 4.0, 0.0, None),
        (4.6, 1.0, 45.0, 4.0, 0.2, Some(FRAC_PI_2)),
    ];
    let y = 1.0 / 30f64.to_radians().tan();
    let p = job_of(&[house, b], &[(dormer, (4.6, 1.0))]);
    on_segment_in_every_pose(&p, (4.8, 1.0, 4.0), (4.8, y, 4.0), |pose, on| {
        let t = on.get("T").copied().unwrap_or(0.0);
        assert!(
            on.len() == 1 && (t - (y - 1.0)).abs() < 1e-6,
            "{pose}: {on:?}, want T {}",
            y - 1.0
        );
    });
}

/// MODEL-018 (decided; review own-core-45 GAP-MATH-002, the harness job 62;
/// review own-core-48 GAP-MATH-003): two upright faces facing each other
/// across a slot of roof narrower than `DRAWN_EPS` carry nothing between
/// them: the slot is no roof and no roof meets either wall there, so
/// neither has an abutment; at a gap of 0 they are wall to wall. A gable
/// house of 12 x 9 m at 35 degrees from 3 m, no overhang: its south plane
/// `3 + y tan 35`. Two shed dormers with upright cheeks and no overhang,
/// fronts on y = 1 drawn westwards (so they run south, to the house's eave
/// y = 0), roofs at 15 degrees from 4.8 m, A from x = 3 to 5 and B from
/// 5 + g to 7: the house's roof between them is a slot g wide. For g = 0,
/// 0.05, 0.5, 3 and 5 mm no line lies within 6 mm of A's east cheek's foot
/// from (5, 0, 3) to (5, 1, 3 + tan 35) (the dormers' own lines are 1.1 m
/// and more above it), in every pose. At g = 6 mm the slot is roof as
/// drawn: each cheek stands on the house's plane from y = 0 to 1, an
/// abutment sloped along it, `WS` of sqrt(1 + tan^2 35) = 1 / cos 35 =
/// 1.220775 m, A's on x = 5 and B's on x = 5.006, and within 1 mm of each
/// foot that abutment is the only line. The slot narrower than drawn
/// carries no roof: the house's faces are (108 - 4) / cos 35 =
/// 126.960557 m², and at 6 mm (108 - 4 + 0.006) / cos 35. Before, an
/// abutment of 1.220775 m was kept in the slot (the strip rule took no
/// strip between two abutments).
#[test]
fn two_walls_facing_each_other_across_a_slot_narrower_than_drawn_carry_no_abutment() {
    use std::f64::consts::FRAC_PI_2;
    let house: &[Wall5] = &[
        (0.0, 0.0, 35.0, 3.0, 0.0),
        (12.0, 0.0, 90.0, 3.0, 0.0),
        (12.0, 9.0, 35.0, 3.0, 0.0),
        (0.0, 9.0, 90.0, 3.0, 0.0),
    ];
    let t35 = 35f64.to_radians().tan();
    let len = (1.0 + t35 * t35).sqrt();
    assert!((len - 1.220775).abs() < 1e-6);
    let shed = |x0: f64, x1: f64| -> Vec<DormerWall> {
        vec![
            (x1, 1.0, 90.0, 4.8, 0.0, Some(FRAC_PI_2)),
            (x1, 1.0, 15.0, 4.8, 0.0, None),
            (x0, 1.0, 90.0, 4.8, 0.0, Some(3.0 * FRAC_PI_2)),
        ]
    };
    for g in [0.0, 5e-5, 5e-4, 3e-3, 5e-3, 6e-3] {
        let (a, b) = (shed(3.0, 5.0), shed(5.0 + g, 7.0));
        let p = job_of(&[house], &[(&a, (3.0, 1.0)), (&b, (5.0 + g, 1.0))]);
        for pose in ["drawn", "moved", "turned", "turned90", "mirrored"] {
            let q = if pose == "drawn" {
                p.clone()
            } else {
                in_pose(&p, pose)
            };
            let geo = generate_project(&q).expect("the own core calculates the roof");
            let foot = |x: f64, tol: f64| {
                let (pa, pb) = (posed_point((x, 0.0), pose), posed_point((x, 1.0), pose));
                near_segment(&geo, [pa.0, pa.1, 3.0], [pb.0, pb.1, 3.0 + t35], tol)
            };
            // The house's faces: twice 12 x 4.5 m less the dormers' 4 m by
            // 1 m, all over 1 / cos 35, with the slot (g by 1 m) only where
            // it is roof as drawn.
            let house_area: f64 = geo[0]
                .faces
                .iter()
                .filter(|f| f.edge != usize::MAX)
                .map(|f| f.area)
                .sum();
            let slot = if g >= 6e-3 { g } else { 0.0 };
            let want = (108.0 - 4.0 + slot) * len;
            assert!(
                (house_area - want).abs() < 1e-6,
                "g = {g}, {pose}: house faces {house_area}, want {want}"
            );
            if g < 6e-3 {
                let on = foot(5.0, 6e-3);
                assert!(on.is_empty(), "g = {g}, {pose}: {on:?}, want no line");
            } else {
                for x in [5.0, 5.0 + g] {
                    let on = foot(x, 1e-3);
                    let ws = on.get("WS").copied().unwrap_or(0.0);
                    assert!(
                        on.len() == 1 && (ws - len).abs() < 1e-6,
                        "g = {g}, {pose}, x = {x}: {on:?}, want WS {len}"
                    );
                }
            }
        }
    }
}

/// MODEL-018, MODEL-020 (decided; the harness job 3406): a dormer's raised
/// level end and another dormer's cheek eave that face each other within
/// `DRAWN_EPS` in plan and height are one gutter. A gable house of 12 x 7
/// m at 25 degrees from 3 m (t = tan 25) with 0.5 m eave overhangs: its
/// south plane `3 + t (y + 0.5)`, its north plane `3 + t (7.5 - y)`. Two
/// gable dormers with upright fronts on x = 5.695, cheeks at 45 degrees
/// from 5.094 m, no overhangs, running west to the gable x = 0: A from
/// y = 2.5 to 4.0 and B from 4.0 to 5.5. A's north cheek `5.094 + (4 - y)`
/// meets its host, the south plane carried on past the ridge, on
/// y_e = (6.094 - 0.5 t) / (1 + t) = 3.997010 at 5.096990, 0.4635 m above
/// the north plane: a raised level end, an edge of A's roof, from the
/// front to the gable. B's south cheek eave lies on y = 4.0 at 5.094 over
/// the same 5.695 m, 2.99 mm beside it in plan and 2.99 mm below it, the
/// two faces falling toward each other: one gutter of 5.695 m, no eave
/// and nothing in the slot between them (no abutment), in every pose.
/// Before, the end was named an eave after the lines were paired: two
/// eaves of 5.695 m.
#[test]
fn a_raised_dormer_end_facing_another_dormers_eave_is_one_gutter_in_every_pose() {
    use std::f64::consts::PI;
    let t = 25f64.to_radians().tan();
    let ye = (6.094 - 0.5 * t) / (1.0 + t);
    assert!((ye - 3.997010).abs() < 1e-6);
    let house: &[Wall5] = &[
        (0.0, 0.0, 25.0, 3.0, 0.5),
        (12.0, 0.0, 90.0, 3.0, 0.0),
        (12.0, 7.0, 25.0, 3.0, 0.5),
        (0.0, 7.0, 90.0, 3.0, 0.0),
    ];
    let gable = |y0: f64, y1: f64| -> Vec<DormerWall> {
        vec![
            (5.695, y0, 45.0, 5.094, 0.0, Some(0.0)),
            (5.695, y0, 90.0, 5.094, 0.0, None),
            (5.695, y1, 45.0, 5.094, 0.0, Some(PI)),
        ]
    };
    let (a, b) = (gable(2.5, 4.0), gable(4.0, 5.5));
    let p = job_of(&[house], &[(&a, (5.695, 4.0)), (&b, (5.695, 5.5))]);
    // The middle between the two lines, and within 4 mm of it both.
    let (ym, zm) = ((ye + 4.0) / 2.0, (5.094 + 4.0 - ye + 5.094) / 2.0);
    for pose in ["drawn", "moved", "turned", "turned90", "mirrored"] {
        let q = if pose == "drawn" {
            p.clone()
        } else {
            in_pose(&p, pose)
        };
        let geo = generate_project(&q).expect("the own core calculates the roof");
        let (pa, pb) = (posed_point((0.0, ym), pose), posed_point((5.695, ym), pose));
        let on = near_segment(&geo, [pa.0, pa.1, zm], [pb.0, pb.1, zm], 4e-3);
        let s = on.get("S").copied().unwrap_or(0.0);
        assert!(
            on.len() == 1 && (s - 5.695).abs() < 1e-6,
            "{pose}: {on:?}, want S 5.695"
        );
    }
}

/// MODEL-020 (decided; the harness job 43425, review own-core-48
/// MATH-004): the roof under a raised end is the roof below it; a face that
/// lies above the end (another dormer's overhang over it) is no roof under
/// it. A hip house of 14 x 9 m at 35 degrees from 3 m, no overhang (t =
/// tan 35): west plane `3 + t x`, south plane `3 + t y`. Shed dormer A,
/// upright cheeks on y = 2.632 and 5.032, front on x = 6.677, its roof at
/// 20 degrees (s = tan 20) from 3.519 m with 0.2 m overhangs, rising west:
/// `3.519 + s (6.877 - x)`. Shed dormer B on A's roof, cheeks on y = 3.132
/// and 4.132, front on x = 6.177, from 3.919 m: `3.919 + s (6.377 - x)`,
/// 0.4 - 0.5 s = 0.218 m above A's. A ends on its host, the south plane
/// carried on: y_e(x) = (0.519 + 6.877 s - s x) / t, from the eave outline
/// x = 0 (y = 4.3159, z = 3.519 + 6.877 s = 6.022023) to the hip x = y_e,
/// x_h = (0.519 + 6.877 s) / (t + s) = 2.839773, standing above the west
/// plane all along. Under B's north overhang (y from 4.132 to 4.332) lies
/// its stretch from x = 0 to x_n = (0.519 + 6.877 s - 4.132 t) / s =
/// 0.353781, and under B's south overhang (y from 2.932 to 3.132) its
/// stretch from x_s = (0.519 + 6.877 s - 3.132 t) / s = 2.277585 to
/// (0.519 + 6.877 s - 2.932 t) / s = 2.662346, where the overhang ends
/// short of the hip; from x_s to the hip the end is one verge. Both are
/// verges of A, like the rest of the end above the roof:
/// `OS` of x_n sqrt(1 + (s/t)^2 + s^2) = 0.419 m and (x_h - x_s) sqrt(1 +
/// (s/t)^2 + s^2) = 0.666 m, and the finding is the end's height at x = 0
/// above the west plane, 3.022023 m, in every pose. Before, both stretches
/// were valleys (`K`), the overhang 0.218 m above them read as the roof
/// under them, and the finding 0.1888 m.
#[test]
fn a_raised_dormer_end_under_another_dormers_overhang_is_a_verge_in_every_pose() {
    use std::f64::consts::PI;
    use tectora_core::check::WarningKind;
    let (t, s) = (35f64.to_radians().tan(), 20f64.to_radians().tan());
    let house: &[Wall5] = &[
        (0.0, 0.0, 35.0, 3.0, 0.0),
        (14.0, 0.0, 35.0, 3.0, 0.0),
        (14.0, 9.0, 35.0, 3.0, 0.0),
        (0.0, 9.0, 35.0, 3.0, 0.0),
    ];
    let shed = |x: f64, y0: f64, y1: f64, h: f64| -> Vec<DormerWall> {
        vec![
            (x, y0, 90.0, h, 0.2, Some(0.0)),
            (x, y0, 20.0, h, 0.2, None),
            (x, y1, 90.0, h, 0.2, Some(PI)),
        ]
    };
    let (a, b) = (
        shed(6.677, 2.632, 5.032, 3.519),
        shed(6.177, 3.132, 4.132, 3.919),
    );
    let p = job_of(&[house], &[(&a, (6.677, 5.032)), (&b, (6.177, 4.132))]);
    let c = 0.519 + 6.877 * s;
    let end = |x: f64| (x, (c - s * x) / t, 3.519 + s * (6.877 - x));
    let (xn, xs, xh) = ((c - 4.132 * t) / s, (c - 3.132 * t) / s, c / (t + s));
    assert!((xn - 0.353781).abs() < 1e-6 && (xs - 2.277585).abs() < 1e-6);
    assert!((xh - 2.839773).abs() < 1e-6 && (c - 3.022023).abs() < 1e-6);
    let k = (1.0 + (s / t).powi(2) + s * s).sqrt();
    for (x0, x1) in [(0.0, xn), (xs, xh)] {
        on_segment_in_every_pose(&p, end(x0), end(x1), |pose, on| {
            let os = on.get("OS").copied().unwrap_or(0.0);
            assert!(
                on.len() == 1 && (os - (x1 - x0) * k).abs() < 1e-6,
                "{pose}: {on:?}, want OS {}",
                (x1 - x0) * k
            );
        });
    }
    for pose in ["drawn", "moved", "turned", "turned90", "mirrored"] {
        let q = if pose == "drawn" {
            p.clone()
        } else {
            in_pose(&p, pose)
        };
        let g = generate_project(&q).expect("the own core calculates the roof");
        let high: Vec<f64> = g
            .iter()
            .flat_map(|g| &g.warnings)
            .filter(|w| w.kind == WarningKind::DormerEndAboveRoof && w.dormer == Some(0))
            .map(|w| w.value)
            .collect();
        assert!(
            high.len() == 1 && (high[0] - c).abs() < 1e-6,
            "{pose}: {high:?}, want {c}"
        );
    }
}

/// MODEL-020 (decided; review own-core-48 MATH-004): where two dormers in
/// one surface share an end, the finding goes to each dormer whose own face
/// ends there. The house and dormer A of
/// `a_dormer_above_the_ridge_ends_in_verges_over_upright_faces` (south plane
/// `z = y`, north plane `z = 10 - y`; front on y = 1 from x = 5 to 7, cheeks
/// at 45 degrees from 5.5 m, running north) and dormer B, A drawn 0.5 m
/// further along its run (front on y = 1.5): their planes are one, and both
/// end on the host plane `z = y` carried on past the ridge, in the verges
/// from (5, 5.5, 5.5) and (7, 5.5, 5.5) to (6, 6.5, 6.5), booked once, 3 m
/// above the north plane at the apex. Each of A and B gets
/// `DormerEndAboveRoof` 3 m, in every pose, and the roof is A's alone:
/// `OS` 2 sqrt 3, no valley. Before, only the dormer the join booked the
/// verges with got the finding.
#[test]
fn two_dormers_sharing_a_raised_end_both_get_the_finding_in_every_pose() {
    use std::f64::consts::FRAC_PI_2;
    use tectora_core::check::WarningKind;
    let house: &[Wall5] = &[
        (0.0, 0.0, 45.0, 0.0, 0.0),
        (12.0, 0.0, 90.0, 0.0, 0.0),
        (12.0, 10.0, 45.0, 0.0, 0.0),
        (0.0, 10.0, 90.0, 0.0, 0.0),
    ];
    let gable = |y: f64| -> Vec<DormerWall> {
        vec![
            (5.0, y, 45.0, 5.5, 0.0, Some(3.0 * FRAC_PI_2)),
            (5.0, y, 90.0, 5.5, 0.0, None),
            (7.0, y, 45.0, 5.5, 0.0, Some(FRAC_PI_2)),
        ]
    };
    let (a, b) = (gable(1.0), gable(1.5));
    let p = job_of(&[house], &[(&a, (7.0, 1.0)), (&b, (7.0, 1.5))]);
    let r3 = 3f64.sqrt();
    for pose in ["drawn", "moved", "turned", "turned90", "mirrored"] {
        let q = if pose == "drawn" {
            p.clone()
        } else {
            in_pose(&p, pose)
        };
        let c = codes(&q);
        let got = |k: &str| c.get(k).copied().unwrap_or(0.0);
        assert!(
            (got("OS") - 2.0 * r3).abs() < 1e-6 && got("K") == 0.0,
            "{pose}: {c:?}"
        );
        let g = generate_project(&q).expect("the own core calculates the roof");
        let mut end: Vec<(Option<usize>, f64)> = g
            .iter()
            .flat_map(|g| &g.warnings)
            .filter(|w| w.kind == WarningKind::DormerEndAboveRoof)
            .map(|w| (w.dormer, w.value))
            .collect();
        end.sort_by_key(|x| x.0);
        assert!(
            end.len() == 2
                && end[0].0 == Some(0)
                && end[1].0 == Some(1)
                && end.iter().all(|e| (e.1 - 3.0).abs() < 1e-9),
            "{pose}: {end:?}"
        );
    }
}

/// MODEL-020 (decided; review own-core-48 GAP-MATH-002): under a dormer's
/// overhang a raised end has no upright face and no foot (an overhang is
/// surface only), and the finding is still given. The house of
/// `a_dormer_above_the_ridge_ends_in_verges_over_upright_faces` (south plane
/// `z = y`, north plane `z = 10 - y`) and its gable dormer, cheek walls on
/// x = 5 and 7 at 45 degrees from 5.5 m, now with 0.2 m cheek overhangs:
/// its planes `5.5 + (x - 4.8)` and `5.5 + (7.2 - x)`, ridge x = 6 at 6.7.
/// They end on the host plane `z = y` carried on past the ridge, from the
/// overhangs' edges (4.8, 5.5, 5.5) and (7.2, 5.5, 5.5) to (6, 6.7, 6.7):
/// verges of 1.2 sqrt 3 each. Over the overhang (x from 4.8 to 5) the end
/// stands 1.0 to 1.4 m above the north plane, but no wall stands there: no
/// foot under it. The upright face stands within the walls, its foot on
/// the north plane from (5, 5.7, 4.3) to (6, 6.7, 3.3), `WS` sqrt 3. The
/// finding: 6.7 - 3.3 = 3.4 m.
#[test]
fn a_raised_end_over_a_dormers_overhang_has_no_foot_and_keeps_the_finding() {
    use std::f64::consts::FRAC_PI_2;
    use tectora_core::check::WarningKind;
    let house: &[Wall5] = &[
        (0.0, 0.0, 45.0, 0.0, 0.0),
        (12.0, 0.0, 90.0, 0.0, 0.0),
        (12.0, 10.0, 45.0, 0.0, 0.0),
        (0.0, 10.0, 90.0, 0.0, 0.0),
    ];
    let gable: &[DormerWall] = &[
        (5.0, 1.0, 45.0, 5.5, 0.2, Some(3.0 * FRAC_PI_2)),
        (5.0, 1.0, 90.0, 5.5, 0.0, None),
        (7.0, 1.0, 45.0, 5.5, 0.2, Some(FRAC_PI_2)),
    ];
    let p = job_of(&[house], &[(gable, (7.0, 1.0))]);
    let r3 = 3f64.sqrt();
    for (sx, x) in [(-1.0, 5.0), (1.0, 7.0)] {
        // The verge, whole, from the overhang's edge to the apex.
        on_segment_in_every_pose(&p, (x + 0.2 * sx, 5.5, 5.5), (6.0, 6.7, 6.7), |pose, on| {
            let os = on.get("OS").copied().unwrap_or(0.0);
            assert!(
                on.len() == 1 && (os - 1.2 * r3).abs() < 1e-6,
                "{pose}: {on:?}, want OS {}",
                1.2 * r3
            );
        });
        // No foot under the overhang.
        on_segment_in_every_pose(&p, (x + 0.2 * sx, 5.5, 4.5), (x, 5.7, 4.3), |pose, on| {
            assert!(on.is_empty(), "{pose}: {on:?}, want no line");
        });
        // The foot within the walls.
        on_segment_in_every_pose(&p, (x, 5.7, 4.3), (6.0, 6.7, 3.3), |pose, on| {
            let ws = on.get("WS").copied().unwrap_or(0.0);
            assert!(
                on.len() == 1 && (ws - r3).abs() < 1e-6,
                "{pose}: {on:?}, want WS {r3}"
            );
        });
    }
    for pose in ["drawn", "moved", "turned", "turned90", "mirrored"] {
        let q = if pose == "drawn" {
            p.clone()
        } else {
            in_pose(&p, pose)
        };
        let g = generate_project(&q).expect("the own core calculates the roof");
        let end: Vec<f64> = g
            .iter()
            .flat_map(|g| &g.warnings)
            .filter(|w| w.kind == WarningKind::DormerEndAboveRoof)
            .map(|w| w.value)
            .collect();
        assert!(
            end.len() == 1 && (end[0] - 3.4).abs() < 1e-9,
            "{pose}: {end:?}"
        );
    }
}

/// MODEL-020 (the harness job 34089, review own-core-48 MATH-003 and
/// own-core-51 MATH-005): a face that rises more than `DRAWN_EPS` above a
/// raised end over the stretch it lies above it is no roof under it, so
/// the end is not a valley where another dormer's face passes millimetres
/// above it. An L house (10 x 8 m with a wing to y = 13 west of
/// x = 5) at 30 degrees from 3 m (t = tan 30): south plane `3 + t y`. Gable
/// dormer 1, front from F = (4.349, 2.453) to (6.348, 2.383) (w = 2.000225
/// m wide, u along it), cheeks at 55 degrees (s = tan 55) from 4.958 m,
/// running north; dormer 2 is dormer 1 drawn 0.5 m back along its run and
/// 0.5 mm aside, one surface with it. Dormer 1's west plane `4.958 + s d`
/// (d the distance from its west cheek along u) ends on its host, the
/// south plane carried on past the ridge, from where it comes off dormer
/// 3's north cheek face `4.738 + s (6.883 - y)`, (5.426516, 5.768114,
/// 6.330222), to its ridge d = w / 2, (5.469214, 5.865259, 6.386309). There
/// it stands above the roof: dormer 4's south cheek face `5.138 + s (y -
/// 4.983)` passes 0 to 11.7 mm above part of it and is no roof under it. No
/// valley lies within 2 mm of that stretch, in every pose. Before, 5.5 to
/// 7.8 mm of it were valleys, by the pose.
///
/// The finding is measured on the roof as built (decided, review
/// own-core-51 MATH-002). Dormer 1's east plane, rising at 55 degrees
/// from its east cheek wall (through (6.348, 2.383) along a1), ends on the
/// host from the apex down to its eave; inside dormer 3's walls
/// (x from 5.574) dormer 3's roof stands over it up to its front, and
/// beyond that front its end stands above the north plane `3 + t (8 - y)`
/// by `t (2 y - 8)`, greatest where it comes out of that front: on x =
/// 5.574 at (5.574, 5.582623, 6.223129), t (2 x 5.582623 - 8) = 1.827457.
/// From the apex to where it comes off dormer 3's north cheek face, the end
/// stands at most the apex's 6.386309 - (4.738 + s (6.883 - 5.865259)) =
/// 0.194824 above that face. So dormers 1 and 2 (one surface, sharing the
/// end) both get `DormerEndAboveRoof` 1.827457, in every pose. Before,
/// the end read the house's plane where dormer 2 is not built (a strip of
/// 0.435 mm) and inside dormers 3 and 4: 2.152572.
#[test]
fn a_raised_end_under_another_dormers_face_millimetres_above_is_no_valley_in_every_pose() {
    let house: &[Wall5] = &[
        (0.0, 0.0, 30.0, 3.0, 0.0),
        (10.0, 0.0, 30.0, 3.0, 0.0),
        (10.0, 8.0, 30.0, 3.0, 0.0),
        (5.0, 8.0, 30.0, 3.0, 0.0),
        (5.0, 13.0, 30.0, 3.0, 0.0),
        (0.0, 13.0, 30.0, 3.0, 0.0),
    ];
    let (a0, a1) = (4.677274429177403, 1.5356817755876095);
    let gable = |f: (f64, f64), g: (f64, f64), h: f64, o: f64, d: (f64, f64)| -> Vec<DormerWall> {
        vec![
            (f.0, f.1, 55.0, h, o, Some(d.0)),
            (f.0, f.1, 90.0, h, o, None),
            (g.0, g.1, 55.0, h, o, Some(d.1)),
        ]
    };
    let pi = std::f64::consts::PI;
    let d0 = gable((2.346, 2.523), (4.345, 2.453), 4.958, 0.0, (a0, a1));
    let d1 = gable((4.349, 2.453), (6.348, 2.383), 4.958, 0.0, (a0, a1));
    let d2 = gable((4.331, 1.953), (6.33, 1.883), 4.958, 0.0, (a0, a1));
    let d3 = gable((5.574, 4.683), (5.574, 6.683), 4.738, 0.2, (0.0, pi));
    let d4 = gable((5.274, 5.183), (5.274, 6.683), 5.138, 0.2, (0.0, pi));
    let p = job_of(
        &[house],
        &[
            (&d0, (4.345, 2.453)),
            (&d1, (6.348, 2.383)),
            (&d2, (6.33, 1.883)),
            (&d3, (5.574, 6.683)),
            (&d4, (5.274, 6.683)),
        ],
    );
    // The end by hand: on the west plane at d, on the host z = 3 + t y.
    let (t, s) = (30f64.to_radians().tan(), 55f64.to_radians().tan());
    let (f, g): ((f64, f64), (f64, f64)) = ((4.349, 2.453), (6.348, 2.383));
    let w = ((g.0 - f.0) * (g.0 - f.0) + (g.1 - f.1) * (g.1 - f.1)).sqrt();
    let u = ((g.0 - f.0) / w, (g.1 - f.1) / w);
    let end = |d: f64| {
        let z = 4.958 + s * d;
        let y = (z - 3.0) / t;
        let k = (y - f.1 - d * u.1) / u.0;
        (f.0 + d * u.0 - k * u.1, y, z)
    };
    // Where it comes off dormer 3's north cheek face.
    let off = |d: f64| end(d).2 - (4.738 + s * (6.883 - end(d).1));
    let (mut lo, mut hi) = (0.0, w / 2.0);
    for _ in 0..100 {
        let m = (lo + hi) / 2.0;
        if off(lo) * off(m) <= 0.0 {
            hi = m;
        } else {
            lo = m;
        }
    }
    let (a, b) = (end(lo), end(w / 2.0));
    assert!((a.0 - 5.426516).abs() < 1e-6 && (a.1 - 5.768114).abs() < 1e-6);
    assert!((b.0 - 5.469214).abs() < 1e-6 && (b.2 - 6.386309).abs() < 1e-6);
    // Where dormer 1's east plane ends on the host at x = 5.574: that plane
    // rises at s from its east cheek wall, through G along a1, so on the
    // host 3 + t y = 4.958 + s ((5.574 - G.x) n.x + (y - G.y) n.y), n the
    // wall's left square (pointing into the dormer).
    let n = (-a1.sin(), a1.cos());
    let cy = (4.958 + s * ((5.574 - g.0) * n.0 - g.1 * n.1) - 3.0) / (t - s * n.1);
    let c = (5.574, cy, 3.0 + t * cy);
    let high = t * (2.0 * c.1 - 8.0);
    assert!((c.1 - 5.582623).abs() < 1e-6 && (c.2 - 6.223129).abs() < 1e-6);
    assert!((high - 1.827457).abs() < 1e-6);
    let apex = b.2 - (4.738 + s * (6.883 - b.1));
    assert!((apex - 0.194824).abs() < 1e-6);
    use tectora_core::check::WarningKind;
    for pose in ["drawn", "moved", "turned", "turned90", "mirrored"] {
        let q = if pose == "drawn" {
            p.clone()
        } else {
            in_pose(&p, pose)
        };
        let geo = generate_project(&q).expect("the own core calculates the roof");
        let (pa, pb) = (posed_point((a.0, a.1), pose), posed_point((b.0, b.1), pose));
        let on = near_segment(&geo, [pa.0, pa.1, a.2], [pb.0, pb.1, b.2], 2e-3);
        assert!(
            !on.contains_key("K") && on.contains_key("OS"),
            "{pose}: {on:?}"
        );
        let mut end: Vec<(Option<usize>, f64)> = geo
            .iter()
            .flat_map(|g| &g.warnings)
            .filter(|w| {
                w.kind == WarningKind::DormerEndAboveRoof && matches!(w.dormer, Some(1 | 2))
            })
            .map(|w| (w.dormer, w.value))
            .collect();
        end.sort_by_key(|x| x.0);
        assert!(
            end.len() == 2 && end.iter().all(|e| (e.1 - high).abs() < 1e-6),
            "{pose}: {end:?}, want dormers 1 and 2 at {high}"
        );
    }
}

/// MODEL-018 (review own-core-46 MATH-001; the harness job 14649): a line
/// of a face that is built is booked; a face of another dormer that is one
/// surface as drawn with it does not hide it. A hip house of 14 x 7 m at
/// 45 degrees from 3 m, no overhangs: its north plane `3 + (7 - y)`. Two
/// gable dormers, cheeks at 55 degrees from 4.622 m with 0.2 m overhangs,
/// their fronts from F = (11.357, 5.167) to (11.865, 7.513) and from
/// (11.846, 5.061) to (12.354, 7.407): the second is the first moved
/// 0.500357 m along the run and 0.018 mm sideways, so their south cheek
/// faces are 0.026 mm apart in height, one surface as drawn. The first's
/// south cheek eave runs 0.2 m outside its cheek wall, along u = (cos t,
/// sin t), t = 2.9281615 rad (square to the front), level at 4.622 m: its
/// face lies above the north plane from y = 7 - 1.622 = 5.378 on, to the
/// house's eave y = 7, so the eave is 1.622 / sin t = 7.6577 m long, from
/// (9.4392, 5.378) to (1.9553, 7). Before, the second's face 0.026 mm
/// above it hid it in every pose and the face beside it was whole. So
/// too with no overhangs, the eave then on the cheek wall's foot, which
/// the second's wall stands on: the second's solid hid it.
#[test]
fn an_eave_under_another_dormers_face_in_one_surface_with_its_own_stays_in_every_pose() {
    let (t, ft): (f64, f64) = (2.9281614620751406, 6.069754115664933);
    let house: &[Wall5] = &[
        (0.0, 0.0, 45.0, 3.0, 0.0),
        (14.0, 0.0, 45.0, 3.0, 0.0),
        (14.0, 7.0, 45.0, 3.0, 0.0),
        (0.0, 7.0, 45.0, 3.0, 0.0),
    ];
    let (f0, g0, f1, g1) = (
        (11.357, 5.167),
        (11.865, 7.513),
        (11.846, 5.061),
        (12.354, 7.407),
    );
    for ov in [0.2, 0.0] {
        let dormer = |f: (f64, f64), g: (f64, f64)| -> Vec<DormerWall> {
            vec![
                (f.0, f.1, 55.0, 4.622, ov, Some(ft)),
                (f.0, f.1, 90.0, 4.622, 0.0, None),
                (g.0, g.1, 55.0, 4.622, ov, Some(t)),
            ]
        };
        let (d0, d1) = (dormer(f0, g0), dormer(f1, g1));
        let p = job_of(&[house], &[(&d0, g0), (&d1, g1)]);
        // The eave line: the south cheek wall through F moved `ov` away
        // from the front's other end.
        let n = ((g0.0 - f0.0), (g0.1 - f0.1));
        let k = ov / (n.0 * n.0 + n.1 * n.1).sqrt();
        let o = (f0.0 - n.0 * k, f0.1 - n.1 * k);
        let u = (t.cos(), t.sin());
        let at = |y: f64| (o.0 + u.0 * (y - o.1) / u.1, y);
        let (a, b) = (at(5.378), at(7.0));
        let len = 1.622 / t.sin();
        on_segment_in_every_pose(&p, (a.0, a.1, 4.622), (b.0, b.1, 4.622), |pose, on| {
            let e = on.get("T").copied().unwrap_or(0.0);
            assert!(
                (e - len).abs() < 1e-5,
                "ov = {ov}, {pose}: {on:?}, want T {len}"
            );
        });
    }
}

/// MODEL-020 (review own-core-46 GAP-MATH-003, decided; the harness job
/// 87665): a dormer standing on a ridge as drawn takes as its host the
/// plane its front faces down, in every pose, and one whose front faces
/// down neither is refused. A gable house of 10 x 8 m, eaves on y = 0 and
/// y = 8 at 25 degrees from 3 m: its planes fall along -y and +y from the
/// ridge y = 4. A gable dormer whose front runs from (5.644, 2.5) to
/// (5.644, 5.5) runs west into the roof: its front faces +x, square to
/// both falls (0 along it for each), and the probe 1 mm behind the front's
/// middle (5.643, 4.0) lies on the ridge. Before, it took the north plane
/// as drawn and the south one turned.
#[test]
fn a_dormer_on_a_ridge_whose_front_faces_down_neither_plane_is_refused_in_every_pose() {
    use std::f64::consts::PI;
    let house: &[Wall5] = &[
        (0.0, 0.0, 25.0, 3.0, 0.5),
        (10.0, 0.0, 90.0, 3.0, 0.0),
        (10.0, 8.0, 25.0, 3.0, 0.5),
        (0.0, 8.0, 90.0, 3.0, 0.0),
    ];
    let dormer: &[DormerWall] = &[
        (5.644, 2.5, 45.0, 4.097, 0.0, Some(0.0)),
        (5.644, 2.5, 90.0, 4.097, 0.0, None),
        (5.644, 5.5, 45.0, 4.097, 0.0, Some(PI)),
    ];
    let p = job_of(&[house], &[(dormer, (5.644, 5.5))]);
    for pose in ["drawn", "moved", "turned", "turned90", "mirrored"] {
        let q = if pose == "drawn" {
            p.clone()
        } else {
            in_pose(&p, pose)
        };
        let r = tectora_core::own::generate_project(&q);
        assert!(
            matches!(&r, Err(e) if e.to_string().contains("on a ridge")),
            "{pose}: {:?}",
            r.as_ref().map(|g| g.len())
        );
    }
}

/// MODEL-018 (the harness job 15316, reduced): a line where a face meets
/// a wall has roof on one side only and is not in the middle of one
/// surface across a gap: it is booked the same in every pose. A hip house
/// of 10 x 8 m at 30 degrees from 3 m with 0.3 m overhang, its eave
/// outline at x = 10.3. Dormer A, cheeks at 55 degrees from 3.745 m with
/// 0.2 m overhangs, its front on x = 7.042 from y = 0.734 to 3.734,
/// running east to the outline: its south cheek face, from its eave on
/// y = 0.534, stands at 3.745 + 0.5 tan 55 = 4.459074 on y = 1.034. Shed
/// dormer B with upright cheeks, its front on x = 8.042 from y = 1.034 to
/// 2.034, its roof `3.945 + (x - 8.042) tan 15`: its south cheek stands on
/// A's cheek face where its roof is above it, from
/// x_s = 8.042 + (4.459074 - 3.945) / tan 15 = 9.960550 to the outline,
/// a level abutment 0.339450 m long. One pose lost 2.7 cm of it when the
/// gap test was asked of abutments too.
#[test]
fn an_abutment_beside_another_dormers_overhang_is_the_same_in_every_pose() {
    use std::f64::consts::PI;
    let w = |x, y| (x, y, 30.0, 3.0, 0.3);
    let house: &[Wall5] = &[w(0.0, 0.0), w(10.0, 0.0), w(10.0, 8.0), w(0.0, 8.0)];
    let a: &[DormerWall] = &[
        (7.042, 3.734, 55.0, 3.745, 0.2, Some(PI)),
        (7.042, 3.734, 90.0, 3.745, 0.0, None),
        (7.042, 0.734, 55.0, 3.745, 0.2, Some(0.0)),
    ];
    let b: &[DormerWall] = &[
        (8.042, 2.034, 90.0, 3.945, 0.2, Some(PI)),
        (8.042, 2.034, 15.0, 3.945, 0.0, None),
        (8.042, 1.034, 90.0, 3.945, 0.2, Some(0.0)),
    ];
    let p = job_of(&[house], &[(a, (7.042, 0.734)), (b, (8.042, 1.034))]);
    let z = 3.745 + 0.5 * 55f64.to_radians().tan();
    let xs = 8.042 + (z - 3.945) / 15f64.to_radians().tan();
    assert!((xs - 9.960550).abs() < 1e-6, "{xs}");
    let len = 10.3 - xs;
    on_segment_in_every_pose(&p, (xs, 1.034, z), (10.3, 1.034, z), |pose, on| {
        let wv = on.get("WV").copied().unwrap_or(0.0);
        assert!((wv - len).abs() < 1e-5, "{pose}: {on:?}, want WV {len}");
    });
}

/// MODEL-018 (decided; the harness job 89580): taking out a strip narrower
/// than drawn leaves no face edge without a line. A gable house of 10 x 9 m
/// at 30 degrees from 3 m, verges on x = 0 and x = 10: its north plane
/// `3 + (9 - y) / sqrt(3)`. A gable dormer with cheeks at 45 degrees from
/// 5.293 m, front from F = (8.062, 4.823) to (8.021, 6.823), its south
/// cheek along u = (cos t, sin t), t = 0.0205027 rad, its face
/// `5.293 + (P - F) . (-sin t, cos t)`; a second one drawn 0.2 m along u
/// and 0.1 mm sideways (front from (8.262, 4.827)), its south cheek face
/// 0.1 mm higher. The first one's valley with the house is where
/// `y (cos t + 1/sqrt 3) = 3 + 9/sqrt 3 - 5.293 + x sin t - 8.062 sin t +
/// 4.823 cos t`: from (0, 4.7933962, 5.4286838) at the verge to its front
/// wall, (8.0604589, 4.8981743, 5.3681901), 8.0613669 m. The second one's
/// face beside it was left as a strip 0.064 mm wide and taken; before, the
/// first one's valley lay under the second's solid and had no line.
#[test]
fn a_valley_beside_a_strip_taken_of_a_dormer_drawn_along_another_stays() {
    let house: &[Wall5] = &[
        (0.0, 0.0, 30.0, 3.0, 0.0),
        (10.0, 0.0, 90.0, 3.0, 0.0),
        (10.0, 9.0, 30.0, 3.0, 0.0),
        (0.0, 9.0, 90.0, 3.0, 0.0),
    ];
    let t = 0.020502719578424422_f64;
    let back = 3.1620953731682175_f64;
    let dormer = |f: (f64, f64), g: (f64, f64)| -> Vec<DormerWall> {
        vec![
            (f.0, f.1, 45.0, 5.293, 0.0, Some(t)),
            (f.0, f.1, 90.0, 5.293, 0.0, None),
            (g.0, g.1, 45.0, 5.293, 0.0, Some(back)),
        ]
    };
    let (f0, g0, f1, g1) = (
        (8.062, 4.823),
        (8.021, 6.823),
        (8.262, 4.827),
        (8.221, 6.827),
    );
    let (d0, d1) = (dormer(f0, g0), dormer(f1, g1));
    let p = job_of(&[house], &[(&d0, g0), (&d1, g1)]);
    let (s, c) = t.sin_cos();
    let r3 = 3f64.sqrt();
    let y_at = |x: f64| (3.0 + 9.0 / r3 - 5.293 + s * (x - 8.062) + 4.823 * c) / (c + 1.0 / r3);
    let z_at = |y: f64| 3.0 + (9.0 - y) / r3;
    // The front wall F + k (G - F) meets the valley where y = y_at(x).
    let k = {
        let f = |k: f64| 4.823 + 2.0 * k - y_at(8.062 - 0.041 * k);
        let (mut lo, mut hi) = (0.0, 1.0);
        for _ in 0..100 {
            let m = 0.5 * (lo + hi);
            if f(lo) * f(m) > 0.0 { lo = m } else { hi = m }
        }
        lo
    };
    let (xa, y0) = (8.062 - 0.041 * k, y_at(0.0));
    let ya = y_at(xa);
    let a = (0.0, y0, z_at(y0));
    let b = (xa, ya, z_at(ya));
    let len = ((b.0 - a.0).powi(2) + (b.1 - a.1).powi(2) + (b.2 - a.2).powi(2)).sqrt();
    assert!((len - 8.0613669).abs() < 1e-6, "{len}");
    on_segment_in_every_pose(&p, a, b, |pose, on| {
        let v = on.get("K").copied().unwrap_or(0.0);
        assert!((v - len).abs() < 1e-5, "{pose}: {on:?}, want K {len}");
    });
}

/// MODEL-020 (decided, review own-core-45 GAP-MATH-004, own-core-47 6a):
/// the foot of the upright face under a dormer end above the roof is a
/// wall abutment. A gable house of 10 x 8 m at 45 degrees from 3 m: its
/// south plane `3 + y`, its north plane `11 - y`, the ridge y = 4 at 7 m.
/// A shed dormer with upright cheeks on x = 4 and 6, its front on y = 2
/// with its eave at 6.5 m, its roof `6.5 + (y - 2) tan 20` rising north,
/// stands on the south plane and ends on it, carried on past the ridge,
/// where `6.5 + (y - 2) tan 20 = 3 + y`: y_e = (3.5 - 2 tan 20) / (1 - tan
/// 20) = 4.358380, at 7.358380, 0.716760 m above the north plane (11 - y_e
/// = 6.641620). The upright face under that end stands on the north plane
/// from x = 4 to 6, level, the north plane falling away from it: a front
/// abutment `WV` of 2 m, and no other line on its foot.
#[test]
fn the_foot_of_a_dormer_end_above_the_roof_is_a_wall_abutment_in_every_pose() {
    use std::f64::consts::FRAC_PI_2;
    let house: &[Wall5] = &[
        (0.0, 0.0, 45.0, 3.0, 0.0),
        (10.0, 0.0, 90.0, 3.0, 0.0),
        (10.0, 8.0, 45.0, 3.0, 0.0),
        (0.0, 8.0, 90.0, 3.0, 0.0),
    ];
    let shed: &[DormerWall] = &[
        (4.0, 2.0, 90.0, 6.5, 0.0, Some(3.0 * FRAC_PI_2)),
        (4.0, 2.0, 20.0, 6.5, 0.0, None),
        (6.0, 2.0, 90.0, 6.5, 0.0, Some(FRAC_PI_2)),
    ];
    let p = job_of(&[house], &[(shed, (6.0, 2.0))]);
    let t = 20f64.to_radians().tan();
    let y = (3.5 - 2.0 * t) / (1.0 - t);
    let z = 11.0 - y;
    assert!(
        (y - 4.358380).abs() < 1e-6 && (3.0 + y - z - 0.716760).abs() < 1e-6,
        "{y}"
    );
    on_segment_in_every_pose(&p, (4.0, y, z), (6.0, y, z), |pose, on| {
        let wv = on.get("WV").copied().unwrap_or(0.0);
        assert!(
            (wv - 2.0).abs() < 1e-5 && on.len() == 1,
            "{pose}: {on:?}, want WV 2"
        );
    });
}

/// MODEL-020 (review own-core-48 MATH-001): whether a raised dormer end
/// stands more than `DRAWN_EPS` above the roof below is asked of the end
/// over that face as a whole, and its foot runs from where the end comes
/// off the roof. A hip house of 12 x 9 m at 30 degrees from 3 m (south
/// plane `3 + t y`, west plane `3 + t x`, t = tan 30, hip x = y); a gable
/// dormer with its front on y = 1 from x = 1.5 to 4.5, cheeks at 28.5
/// degrees from 3.91 m (s = tan 28.5), running north. Its west face `3.91 +
/// s (x - 1.5)` ends on the south plane on `y = (0.91 + s (x - 1.5)) / t`,
/// which stands `h = 0.91 - 1.5 s - (t - s) x` above the west plane: 0 at
/// the hip, x0 = (0.91 - 1.5 s) / (t - s) = 2.778533, and 4.397 cm at the
/// cheek (1.5, 0.91 / t). The foot between lies on the west plane, from
/// (x0, x0, 3 + t x0) to (1.5, 0.91 / t, 3 + 1.5 t): `WS` 1.903999832 m. Asked
/// piece by piece it lost 14.2 cm where the pieces parted the end less than
/// `DRAWN_EPS` above the plane (mirrored, turned by 90 degrees).
#[test]
fn the_foot_of_a_dormer_end_is_asked_of_the_end_as_a_whole_in_every_pose() {
    use std::f64::consts::FRAC_PI_2;
    let house: &[Wall5] = &[
        (0.0, 0.0, 30.0, 3.0, 0.0),
        (12.0, 0.0, 30.0, 3.0, 0.0),
        (12.0, 9.0, 30.0, 3.0, 0.0),
        (0.0, 9.0, 30.0, 3.0, 0.0),
    ];
    let gable: &[DormerWall] = &[
        (1.5, 1.0, 28.5, 3.91, 0.0, Some(3.0 * FRAC_PI_2)),
        (1.5, 1.0, 90.0, 3.91, 0.0, None),
        (4.5, 1.0, 28.5, 3.91, 0.0, Some(FRAC_PI_2)),
    ];
    let p = job_of(&[house], &[(gable, (4.5, 1.0))]);
    let (t, s) = (30f64.to_radians().tan(), 28.5f64.to_radians().tan());
    let x0 = (0.91 - 1.5 * s) / (t - s);
    let yc = 0.91 / t;
    let (a, b) = ((x0, x0, 3.0 + t * x0), (1.5, yc, 3.0 + 1.5 * t));
    let len = ((a.0 - b.0).powi(2) + (a.1 - b.1).powi(2) + (a.2 - b.2).powi(2)).sqrt();
    assert!(
        (x0 - 2.778533).abs() < 1e-6 && (len - 1.903999832).abs() < 1e-8,
        "{x0} {len}"
    );
    on_segment_in_every_pose(&p, a, b, |pose, on| {
        let ws = on.get("WS").copied().unwrap_or(0.0);
        assert!(
            (ws - len).abs() < 1e-5 && on.len() == 1,
            "{pose}: {on:?}, want WS {len}"
        );
    });
}

/// MODEL-018 (decided; the harness job 89580): lines within `DRAWN_EPS`
/// are one line where it is asked whether a line is level. The house and
/// dormers of the test above, with fronts overhanging 0.2 m: the first
/// dormer's face ends on the line F0 + 0.2 u + k (G0 - F0), u = (cos t,
/// sin t), the second's on F1 + 0.2 u + k (G1 - F1), and the second's
/// south cheek face is the first's 0.1 mm higher, `5.293 + (P - F1) . (-sin
/// t, cos t)`. Its valley with the house, `y (cos t + 1/sqrt 3) = 3 + 9 /
/// sqrt 3 - 5.293 + (x - x1) sin t + y1 cos t` for F1 = (x1, y1), lies 0.1
/// mm beside the first one's. The first one's face is counted to its end
/// line, the second's beyond it, so the valley is the first one's from the
/// verge x = 0 to that end line, 8.2614 m, and the second one's from there
/// to its own end line, 0.2001 m, which alone rises 1.5 mm; as a whole it
/// falls 6.35 cm: a valley (`K`) on both stretches, no gutter.
#[test]
fn a_valley_of_two_dormers_in_one_surface_is_named_as_a_whole_in_every_pose() {
    let house: &[Wall5] = &[
        (0.0, 0.0, 30.0, 3.0, 0.0),
        (10.0, 0.0, 90.0, 3.0, 0.0),
        (10.0, 9.0, 30.0, 3.0, 0.0),
        (0.0, 9.0, 90.0, 3.0, 0.0),
    ];
    let t = 0.020502719578424422_f64;
    let back = 3.1620953731682175_f64;
    let dormer = |f: (f64, f64), g: (f64, f64)| -> Vec<DormerWall> {
        vec![
            (f.0, f.1, 45.0, 5.293, 0.0, Some(t)),
            (f.0, f.1, 90.0, 5.293, 0.2, None),
            (g.0, g.1, 45.0, 5.293, 0.0, Some(back)),
        ]
    };
    let (f0, g0, f1, g1) = (
        (8.062, 4.823),
        (8.021, 6.823),
        (8.262, 4.827),
        (8.221, 6.827),
    );
    let (d0, d1) = (dormer(f0, g0), dormer(f1, g1));
    let p = job_of(&[house], &[(&d0, g0), (&d1, g1)]);
    let (s, c) = t.sin_cos();
    let r3 = 3f64.sqrt();
    let y_at =
        |f: (f64, f64), x: f64| (3.0 + 9.0 / r3 - 5.293 + s * (x - f.0) + f.1 * c) / (c + 1.0 / r3);
    let z_at = |y: f64| 3.0 + (9.0 - y) / r3;
    // Where the valley of the dormer with front `f` meets the end line of
    // the dormer with front `e` to `g`: F + 0.2 u + k (G - F).
    let meet = |f: (f64, f64), e: (f64, f64), g: (f64, f64)| {
        let at = |k: f64| {
            (
                e.0 + 0.2 * c + k * (g.0 - e.0),
                e.1 + 0.2 * s + k * (g.1 - e.1),
            )
        };
        let h = |k: f64| at(k).1 - y_at(f, at(k).0);
        let (mut lo, mut hi) = (-1.0, 1.0);
        for _ in 0..200 {
            let m = 0.5 * (lo + hi);
            if h(lo) * h(m) > 0.0 { lo = m } else { hi = m }
        }
        let (x, y) = at(lo);
        (x, y, z_at(y))
    };
    let a = (0.0, y_at(f0, 0.0), z_at(y_at(f0, 0.0)));
    let b = meet(f0, f0, g0);
    let b2 = meet(f1, f0, g0);
    let e = meet(f1, f1, g1);
    let d = |p: (f64, f64, f64), q: (f64, f64, f64)| {
        ((q.0 - p.0).powi(2) + (q.1 - p.1).powi(2) + (q.2 - p.2).powi(2)).sqrt()
    };
    let (l1, l2) = (d(a, b), d(b2, e));
    assert!(
        (l1 - 8.2614).abs() < 1e-4 && (l2 - 0.2001).abs() < 1e-4,
        "{l1} {l2}"
    );
    assert!(
        (b.2 - e.2).abs() < 0.005 && (a.2 - e.2).abs() > 0.06,
        "{a:?} {e:?}"
    );
    on_segment_in_every_pose(&p, a, b, |pose, on| {
        let k = on.get("K").copied().unwrap_or(0.0);
        assert!((k - l1).abs() < 1e-5, "{pose}: {on:?}, want K {l1}");
    });
    on_segment_in_every_pose(&p, b2, e, |pose, on| {
        let k = on.get("K").copied().unwrap_or(0.0);
        assert!(
            (k - l2).abs() < 1e-5 && on.get("S").is_none(),
            "{pose}: {on:?}, want K {l2}"
        );
    });
}

/// MODEL-018 (decided; the harness job 67): the line on a side of a strip
/// taken out goes to the face beyond the strip's other side. A gable house
/// of 10 x 7 m at 25 degrees from 3 m. A shed dormer C with upright cheeks
/// on x = 4.234 and 5.234, its front on y = 2.093 with a 0.2 m overhang, its
/// roof `5.165 + (2.293 - y) tan 15` falling to its eave y = 2.293. A gable
/// dormer A with cheeks at 45 degrees from 5.165 m, its east cheek wall on
/// x = 4.235: its face `5.165 + (4.235 - x)`, its front on y = 2.093 with
/// a 0.2 m overhang; and B, A drawn 0.2 m along its run (front y = 2.293),
/// in the same plane. C's wall takes A's face to x <= 4.234 up to y =
/// 2.093; beyond it C's overhang lies above A's front overhang between x =
/// 4.234 and 4.235 until it comes down to 5.166, at y1 = 2.293 - 0.001 /
/// tan 15 = 2.2892679. There B's roof, within its walls, is a strip 1 mm
/// wide between A's face and B's eave x = 4.235, narrower than drawn: taken.
/// A's face then ends level at 5.166 on x = 4.234 from y = 2.093 to y1,
/// falling to it: an eave of y1 - 2.093 = 0.1962679 m, and none on x =
/// 4.235 beside it.
#[test]
fn an_eave_on_a_strip_taken_goes_to_the_face_beyond_it_in_every_pose() {
    use std::f64::consts::FRAC_PI_2;
    let house: &[Wall5] = &[
        (0.0, 0.0, 25.0, 3.0, 0.0),
        (10.0, 0.0, 90.0, 3.0, 0.0),
        (10.0, 7.0, 25.0, 3.0, 0.0),
        (0.0, 7.0, 90.0, 3.0, 0.0),
    ];
    let (up, down) = (Some(FRAC_PI_2), Some(3.0 * FRAC_PI_2));
    let shed: &[DormerWall] = &[
        (5.234, 2.093, 90.0, 5.165, 0.0, up),
        (5.234, 2.093, 15.0, 5.165, 0.2, None),
        (4.234, 2.093, 90.0, 5.165, 0.0, down),
    ];
    let gable = |y: f64| -> Vec<DormerWall> {
        vec![
            (4.235, y, 45.0, 5.165, 0.0, up),
            (4.235, y, 90.0, 5.165, 0.2, None),
            (3.235, y, 45.0, 5.165, 0.0, down),
        ]
    };
    let (a, b) = (gable(2.093), gable(2.293));
    let p = job_of(
        &[house],
        &[
            (shed, (4.234, 2.093)),
            (&a, (3.235, 2.093)),
            (&b, (3.235, 2.293)),
        ],
    );
    let y1 = 2.293 - 0.001 / 15f64.to_radians().tan();
    let len = y1 - 2.093;
    assert!((len - 0.1962679).abs() < 1e-7, "{len}");
    on_segment_in_every_pose(&p, (4.234, 2.093, 5.166), (4.234, y1, 5.166), |pose, on| {
        let t = on.get("T").copied().unwrap_or(0.0);
        assert!((t - len).abs() < 1e-5, "{pose}: {on:?}, want T {len}");
    });
    on_segment_in_every_pose(&p, (4.235, 2.093, 5.165), (4.235, y1, 5.165), |pose, on| {
        assert!(on.get("T").is_none(), "{pose}: {on:?}, want no T beside");
    });
}

/// MODEL-018 (review own-core-47 MATH-002; the harness job 65765): the
/// one-surface-across-a-gap test changes its answer only where a cut is
/// made, and a face narrowing to a corner of more than a degree is no gap.
/// A hip house of 10 x 9 m at 30 degrees from 3 m: its south plane
/// `3 + y tan 30`, its west plane `3 + x tan 30`. Five dormers with cheeks
/// at 45 degrees, 0.2 m cheek overhangs; the third and the fourth have
/// fronts on y = 3.832 at 4.85 m with shed faces at 10 degrees falling to
/// them, `4.85 + (3.832 - y) tan 10`, over x = 3.484 to 4.984 and 1.985 to
/// 3.485. The fourth's shed face meets the west plane in a line from the
/// hip x = y, where `4.85 + (3.832 - y) tan 10 = 3 + y tan 30`, to the
/// corner where the third's west cheek face `4.85 + (x - 3.284)` meets
/// both: `x = (3 - 4.85 + 3.284) / (1 - tan 30)`, `y = 3.832 - (x -
/// 3.284) / tan 10`. Beside it the third's cheek face is a triangle that
/// narrows to that corner at 6.98 degrees: it is built and the line is
/// whole, 0.14489 m of `OS`, whatever cuts it: mirrored, a chimney's side
/// on y = 3.25 cut it and it lost 3.8 cm.
#[test]
fn a_verge_beside_a_face_narrowing_to_a_corner_is_whole_in_every_pose() {
    // The job, or (m = -1) it mirrored in x = 0 with each outline walked
    // from the same first corner, as the harness mirrors it.
    let job = |m: f64| {
        let h = |x: f64, y: f64| (m * x, y, 30.0, 3.0, 0.0);
        let house: Vec<Wall5> = if m > 0.0 {
            vec![h(0.0, 0.0), h(10.0, 0.0), h(10.0, 9.0), h(0.0, 9.0)]
        } else {
            vec![h(0.0, 0.0), h(0.0, 9.0), h(10.0, 9.0), h(10.0, 0.0)]
        };
        let (up, down) = (
            std::f64::consts::FRAC_PI_2,
            3.0 * std::f64::consts::FRAC_PI_2,
        );
        let ends = [
            ((5.684, 4.432), (3.684, 4.432), 4.65, 10.0),
            ((5.184, 4.132), (3.184, 4.132), 4.65, 10.0),
            ((4.984, 3.832), (3.484, 3.832), 4.85, 10.0),
            ((3.485, 3.832), (1.985, 3.832), 4.85, 10.0),
            ((2.985, 3.332), (1.985, 3.332), 4.85, 15.0),
        ];
        let walls: Vec<(Vec<DormerWall>, (f64, f64))> = ends
            .iter()
            .map(|&(f, g, e, q)| {
                let (f, g) = if m > 0.0 {
                    (f, g)
                } else {
                    ((-g.0, g.1), (-f.0, f.1))
                };
                let w = vec![
                    (f.0, f.1, 45.0, e, 0.2, Some(up)),
                    (f.0, f.1, q, e, 0.0, None),
                    (g.0, g.1, 45.0, e, 0.2, Some(down)),
                ];
                (w, g)
            })
            .collect();
        let dormers: Vec<(&[DormerWall], (f64, f64))> =
            walls.iter().map(|(w, g)| (w.as_slice(), *g)).collect();
        let mut p = job_of(&[&house], &dormers);
        // A chimney south-west of the corner: its north side, y = 3.25,
        // cut the line in one pose.
        p.chimneys.push(Chimney {
            corners: [(2.182, 2.65), (2.682, 2.65), (2.682, 3.25), (2.182, 3.25)]
                .iter()
                .map(|&(x, y)| Point2::new(m * x, y))
                .collect(),
            height: 9.0,
        });
        p
    };
    let (t10, t30) = (10f64.to_radians().tan(), 30f64.to_radians().tan());
    let yh = (4.85 + 3.832 * t10 - 3.0) / (t10 + t30);
    let a = (yh, yh, 3.0 + yh * t30);
    let xc = (3.0 - 4.85 + 3.284) / (1.0 - t30);
    let b = (xc, 3.832 - (xc - 3.284) / t10, 3.0 + xc * t30);
    let len = ((b.0 - a.0).powi(2) + (b.1 - a.1).powi(2) + (b.2 - a.2).powi(2)).sqrt();
    assert!((len - 0.14489).abs() < 1e-5, "{len}");
    on_segment_in_every_pose(&job(1.0), a, b, |pose, on| {
        let v = on.get("OS").copied().unwrap_or(0.0);
        assert!((v - len).abs() < 1e-5, "{pose}: {on:?}, want OS {len}");
    });
    let geo = generate_project(&job(-1.0)).expect("the own core calculates the roof");
    let on = near_segment(&geo, [-a.0, a.1, a.2], [-b.0, b.1, b.2], 1e-5);
    let v = on.get("OS").copied().unwrap_or(0.0);
    assert!((v - len).abs() < 1e-5, "mirrored: {on:?}, want OS {len}");
}

/// MODEL-020, MODEL-012 (review own-core-48 MATH-003; the harness job
/// 217): the height of a raised dormer end is measured on the roof as
/// built under it, wherever the join cut the faces there. A gable house
/// of 12 x 8 m at 25 degrees from 3 m with 0.3 m overhangs (t = tan 25):
/// south plane `3 + t (y + 0.3)`, north plane `3 + t (8.3 - y)`. Dormer 0
/// is a hip dormer whose cheeks run in the direction a = 2.6876058 rad
/// through P1 = (5.439, 5.864) and P2 = (4.123, 3.168), at 45 degrees from
/// 4.052 m with 0.2 m cheek overhangs: w = |u x (P2 - P1)| = 3.000045 m
/// apart, its ridge on the middle line at 4.052 + w / 2 + 0.2 =
/// 5.752023. It stands on the north plane, carried on past the ridge: the
/// ridge meets it at y_a = 8.3 - (5.752023 - 3) / t = 2.398268, x_a =
/// 9.120776. Dormer 1 is dormer 0 moved 0.5 m along its run, its ridge on
/// the same line: one surface with it, ending in the same apex. Under the
/// apex lies dormer 2's east cheek face (a gable dormer from y = 1.334,
/// cheek walls x = 7.815 and 9.315, 55 degrees from 4.142 m):
/// 4.142 + tan 55 (9.315 - x_a) = 4.419380, above the house's south
/// plane there (4.258223). The end stands highest at the apex:
/// `DormerEndAboveRoof` 5.752023 - 4.419380 = 1.332643 m in every pose.
/// Mirrored it was 1.493799, measured on the house's plane under dormer
/// 2: the join had cut dormer 2's face along the end, its corners a
/// fraction of a millimetre off the end's line, and the stretch over it
/// had no break.
#[test]
fn a_dormer_end_above_another_dormers_face_is_measured_on_it_in_every_pose() {
    use std::f64::consts::FRAC_PI_2;
    let house: &[Wall5] = &[
        (0.0, 0.0, 25.0, 3.0, 0.3),
        (12.0, 0.0, 90.0, 3.0, 0.0),
        (12.0, 8.0, 25.0, 3.0, 0.3),
        (0.0, 8.0, 90.0, 3.0, 0.0),
    ];
    let a = 2.6876057983815977;
    let hip = |p1: (f64, f64), p2: (f64, f64)| -> Vec<DormerWall> {
        vec![
            (p1.0, p1.1, 45.0, 4.052, 0.2, Some(a)),
            (p1.0, p1.1, 45.0, 4.052, 0.0, None),
            (p2.0, p2.1, 45.0, 4.052, 0.2, Some(a + std::f64::consts::PI)),
        ]
    };
    let (d0, d1) = (
        hip((5.439, 5.864), (4.123, 3.168)),
        hip((4.99, 6.083), (3.674, 3.387)),
    );
    let d2: &[DormerWall] = &[
        (7.815, 1.334, 55.0, 4.142, 0.0, Some(3.0 * FRAC_PI_2)),
        (7.815, 1.334, 25.0, 4.142, 0.0, None),
        (9.315, 1.334, 55.0, 4.142, 0.0, Some(FRAC_PI_2)),
    ];
    let p = job_of(
        &[house],
        &[
            (&d0, (4.123, 3.168)),
            (&d1, (3.674, 3.387)),
            (d2, (9.315, 1.334)),
        ],
    );
    let (u, d) = ((a.cos(), a.sin()), (4.123 - 5.439, 3.168 - 5.864));
    let w = (u.0 * d.1 - u.1 * d.0).abs();
    let (t, zr) = (25f64.to_radians().tan(), 4.052 + w / 2.0 + 0.2);
    let ya = 8.3 - (zr - 3.0) / t;
    let xa = (5.439 + 4.123) / 2.0 + (ya - (5.864 + 3.168) / 2.0) / u.1 * u.0;
    let want = zr - (4.142 + 55f64.to_radians().tan() * (9.315 - xa));
    assert!(
        (w - 3.000045).abs() < 1e-6
            && (xa - 9.120776).abs() < 1e-6
            && (ya - 2.398268).abs() < 1e-6
            && (want - 1.332643).abs() < 1e-6,
        "{w} {xa} {ya} {want}"
    );
    for pose in ["drawn", "moved", "turned", "turned90", "mirrored"] {
        let q = if pose == "drawn" {
            p.clone()
        } else {
            in_pose(&p, pose)
        };
        let geo = generate_project(&q).expect("the own core calculates the roof");
        let h = above_roof(&geo);
        assert!(
            h.len() == 1 && (h[0] - want).abs() < 1e-6,
            "{pose}: {h:?}, want {want}"
        );
    }
}

/// The house and the two dormers of the harness job 41753 that meet at a
/// raised end: a house of 14 x 7 m, its long walls at 35 degrees from 3 m
/// (t = tan 35), gables x = 0 and 14, no overhangs: south plane `3 + t y`,
/// north plane `3 + t (7 - y)`, ridge y = 3.5. Dormer A, a gable dormer
/// with its front on x = 2.343 from y = 1.76 to 3.76, cheeks at 45 degrees
/// from 5.325 m, running east to the gable. Dormer B, a gable dormer on the
/// north plane with its front on y = 3.579 from x = 7.572 to 10.572,
/// cheeks at 45 degrees from 4.519 m, running north.
fn raised_end_on_a_dormer_front() -> tectora_core::Project {
    use std::f64::consts::{FRAC_PI_2, PI};
    let house: &[Wall5] = &[
        (0.0, 0.0, 35.0, 3.0, 0.0),
        (14.0, 0.0, 90.0, 3.0, 0.0),
        (14.0, 7.0, 35.0, 3.0, 0.0),
        (0.0, 7.0, 90.0, 3.0, 0.0),
    ];
    let a: &[DormerWall] = &[
        (2.343, 3.76, 45.0, 5.325, 0.0, Some(PI)),
        (2.343, 3.76, 90.0, 5.325, 0.0, None),
        (2.343, 1.76, 45.0, 5.325, 0.0, Some(0.0)),
    ];
    let b: &[DormerWall] = &[
        (7.572, 3.579, 45.0, 4.519, 0.0, Some(3.0 * FRAC_PI_2)),
        (7.572, 3.579, 90.0, 4.519, 0.0, None),
        (10.572, 3.579, 45.0, 4.519, 0.0, Some(FRAC_PI_2)),
    ];
    job_of(&[house], &[(a, (2.343, 1.76)), (b, (10.572, 3.579))])
}

/// MODEL-018, MODEL-020 (decided, review own-core-51 MATH-001; the harness
/// job 41753): a raised level dormer end on the wall of another dormer that
/// stands above it by more than `DRAWN_EPS` is a rear abutment over that
/// stretch, an eave on the rest. In `raised_end_on_a_dormer_front`, A's
/// north cheek `5.325 + (3.76 - y)` ends on its host, the south plane
/// carried on past the ridge, on y_e = 6.085 / (1 + t) = 3.578975 at z_e =
/// 9.085 - y_e = 5.506025, 0.1106 m above the north plane there (3 + t (7 -
/// y_e) = 5.395428): a raised level end, the lowest edge of A's face (it
/// rises south from it), from the front x = 2.343 to the gable x = 14. B's
/// front wall stands 0.025 mm north of it, its top `4.519 + (x - 7.572)`
/// to the apex 6.019 at x = 9.072 and `4.519 + (10.572 - x)` beyond: more
/// than 5 mm above the end from x1 = 7.572 + (z_e + 0.005 - 4.519) =
/// 8.564025 to x2 = 10.572 - (z_e + 0.005 - 4.519) = 9.579975 (a wall
/// lower than `DRAWN_EPS` above the end is no wall). So `WH` 1.015950 from
/// x1 to x2 and `T` 6.221025 and 4.420025 on both sides, in every pose.
/// Before, the whole end was an eave of 11.657 m.
#[test]
fn a_raised_dormer_end_on_the_wall_of_a_higher_dormer_is_a_rear_abutment_in_every_pose() {
    let t = 35f64.to_radians().tan();
    let ye = 6.085 / (1.0 + t);
    let ze = 9.085 - ye;
    assert!((ye - 3.578975).abs() < 1e-6 && (ze - 5.506025).abs() < 1e-6);
    let (x1, x2) = (7.572 + (ze + 0.005 - 4.519), 10.572 - (ze + 0.005 - 4.519));
    assert!((x1 - 8.564025).abs() < 1e-6 && (x2 - 9.579975).abs() < 1e-6);
    let p = raised_end_on_a_dormer_front();
    for (from, to, code) in [(2.343, x1, "T"), (x1, x2, "WH"), (x2, 14.0, "T")] {
        on_segment_in_every_pose(&p, (from, ye, ze), (to, ye, ze), |pose, on| {
            let got = on.get(code).copied().unwrap_or(0.0);
            assert!(
                on.len() == 1 && (got - (to - from)).abs() < 1e-6,
                "{pose}: {on:?}, want {code} {}",
                to - from
            );
        });
    }
}

/// MODEL-018, MODEL-020 (decided, review own-core-51 GAP-MATH-002): a verge
/// of another dormer against the upright face under a raised end, where
/// that face stands above it by more than `DRAWN_EPS`, is a sloped wall
/// abutment on that face. In `raised_end_on_a_dormer_front`, A's upright
/// face stands on y_e = 3.578975 from the north plane up to its end at z_e
/// = 5.506025 (see the test above). B's front verges on y = 3.579, 0.025
/// mm from that face, rise at 45 degrees from the north plane, 3 + 3.421 t
/// = 5.395410 at x0 = 7.572 + (5.395410 - 4.519) = 8.448410 (and at
/// 10.572 - (5.395410 - 4.519) = 9.695590), to the apex (9.072, 6.019). The face
/// stands more than 5 mm above the west verge up to z_e - 0.005 =
/// 5.501025, x3 = x0 + (z_e - 0.005 - 5.395410) = 8.554025: `WS` (x3 - x0)
/// sqrt 2 = 0.149362 there and the verge `OR` (9.072 - x3) sqrt 2 =
/// 0.732527 beyond it, and the east one alike, in every pose. Before, both
/// verges were whole, 0.881889 each.
#[test]
fn a_verge_against_the_upright_face_under_a_raised_dormer_end_is_a_wall_abutment_in_every_pose() {
    let t = 35f64.to_radians().tan();
    let ze = 9.085 - 6.085 / (1.0 + t);
    let zf = 3.0 + 3.421 * t;
    let x0 = 7.572 + (zf - 4.519);
    let x3 = x0 + (ze - 0.005 - zf);
    let r2 = 2f64.sqrt();
    assert!((zf - 5.395410).abs() < 1e-6 && (x0 - 8.448410).abs() < 1e-6);
    assert!((x3 - 8.554025).abs() < 1e-6);
    assert!(((x3 - x0) * r2 - 0.149362).abs() < 1e-6);
    assert!(((9.072 - x3) * r2 - 0.732527).abs() < 1e-6);
    let p = raised_end_on_a_dormer_front();
    // The west verge, and the east one mirrored about x = 9.072.
    for s in [1.0, -1.0] {
        let x = |v: f64| 9.072 + s * (v - 9.072);
        let foot = (x(x0), 3.579, zf);
        let cut = (x(x3), 3.579, ze - 0.005);
        let apex = (9.072, 3.579, 6.019);
        on_segment_in_every_pose(&p, foot, cut, |pose, on| {
            let ws = on.get("WS").copied().unwrap_or(0.0);
            assert!(
                on.len() == 1 && (ws - (x3 - x0) * r2).abs() < 1e-6,
                "{pose}: {on:?}, want WS {}",
                (x3 - x0) * r2
            );
        });
        let verge = if s > 0.0 { "OR" } else { "OL" };
        on_segment_in_every_pose(&p, cut, apex, |pose, on| {
            let got = on.get(verge).copied().unwrap_or(0.0);
            assert!(
                on.len() == 1 && (got - (9.072 - x3) * r2).abs() < 1e-6,
                "{pose}: {on:?}, want {verge} {}",
                (9.072 - x3) * r2
            );
        });
    }
}

/// MODEL-018, MODEL-020 (decided, review own-core-51 MATH-001; the harness
/// job 40770): the rear abutment of a raised end on a higher dormer's wall
/// runs as far as the end stands above the roof, wherever that wall's own
/// host lies. A hip house of 12 x 9 m at 30 degrees from 3 m with 0.5 m
/// overhangs (t = tan 30): south plane `3 + t (y + 0.5)`, east plane `3 + t
/// (12.5 - x)`, their hip `y + 0.5 = 12.5 - x`. Dormer A, a gable dormer
/// with its front on y = 5.946 from x = 8.958 to 11.358, cheeks at 55
/// degrees (s = tan 55) from 4.014 m, running south: its west cheek
/// `4.014 + s (x - 8.958)` ends level on its host, the east plane carried on, on
/// x_e = (12.5 t - 1.014 + 8.958 s) / (s + t) = 9.472074 at z_e = 4.748174:
/// above the south plane south of the hip, y < y_h = 12 - x_e = 2.527925.
/// Dormer B, a gable dormer with its front on x = 9.47 (2.07 mm west of the
/// end) from y = 1.388 to 3.388, cheeks at 45 degrees from 5.186 m,
/// running west: its front wall's top, at least 5.186 m, stands more than
/// 5 mm above the end all along. So `WH` from y = 1.388 to y_h, 1.139925 m,
/// and `T` from the eave outline y = -0.5 to 1.388, in every pose. Before,
/// the abutment stopped at B's ridge y = 2.388 (B's host, read at the
/// middle of its wall's top edge, stood above the end) and left 0.14 m of
/// eave on the wall.
#[test]
fn a_raised_end_on_a_higher_dormers_wall_is_an_abutment_as_far_as_it_stands_above_the_roof() {
    use std::f64::consts::{FRAC_PI_2, PI};
    let (t, s) = (30f64.to_radians().tan(), 55f64.to_radians().tan());
    let house: &[Wall5] = &[
        (0.0, 0.0, 30.0, 3.0, 0.5),
        (12.0, 0.0, 30.0, 3.0, 0.5),
        (12.0, 9.0, 30.0, 3.0, 0.5),
        (0.0, 9.0, 30.0, 3.0, 0.5),
    ];
    let a: &[DormerWall] = &[
        (11.358, 5.946, 55.0, 4.014, 0.0, Some(FRAC_PI_2)),
        (11.358, 5.946, 90.0, 4.014, 0.0, None),
        (8.958, 5.946, 55.0, 4.014, 0.0, Some(3.0 * FRAC_PI_2)),
    ];
    let b: &[DormerWall] = &[
        (9.47, 1.388, 45.0, 5.186, 0.0, Some(0.0)),
        (9.47, 1.388, 90.0, 5.186, 0.0, None),
        (9.47, 3.388, 45.0, 5.186, 0.0, Some(PI)),
    ];
    let p = job_of(&[house], &[(a, (8.958, 5.946)), (b, (9.47, 3.388))]);
    let xe = (12.5 * t - 1.014 + 8.958 * s) / (s + t);
    let ze = 4.014 + s * (xe - 8.958);
    let yh = 12.0 - xe;
    assert!((xe - 9.472074).abs() < 1e-6 && (ze - 4.748174).abs() < 1e-6);
    assert!((yh - 2.527925).abs() < 1e-6);
    for (from, to, code) in [(-0.5, 1.388, "T"), (1.388, yh, "WH")] {
        on_segment_in_every_pose(&p, (xe, from, ze), (xe, to, ze), |pose, on| {
            let got = on.get(code).copied().unwrap_or(0.0);
            assert!(
                on.len() == 1 && (got - (to - from)).abs() < 1e-6,
                "{pose}: {on:?}, want {code} {}",
                to - from
            );
        });
    }
}

/// The findings `DormerEndAboveRoof` of `g`, by dormer.
fn end_findings(g: &[tectora_core::roof::RoofGeometry]) -> Vec<(Option<usize>, f64)> {
    use tectora_core::check::WarningKind;
    let mut end: Vec<(Option<usize>, f64)> = g
        .iter()
        .flat_map(|g| &g.warnings)
        .filter(|w| w.kind == WarningKind::DormerEndAboveRoof)
        .map(|w| (w.dormer, w.value))
        .collect();
    end.sort_by_key(|x| x.0);
    end
}

/// MODEL-020 (decided, review own-core-51 MATH-003; the harness job 8115):
/// the finding goes to a dormer for the part its own end, the dormer taken
/// alone above its own host, shares with the raised stretches, not to a
/// dormer whose roof merely reaches them. A hip house of 10 x 8 m at 35
/// degrees from 3 m (t = tan 35): west plane `3 + t x`, north plane `3 + t
/// (8 - y)`, east eave x = 10. Two dormers with hipped fronts, all walls at
/// 45 degrees from 4.956 m, a 0.2 m front overhang, cheeks on y = 4.93 and
/// 5.93, running east: A with its front on x = 2.804, B on x = 2.304. Their
/// cheek faces are one surface: `4.956 + (y - 4.93)` and `4.956 + (5.93 -
/// y)`. A stands on the north plane (its front is nearer the north eave than
/// the west one): its south cheek ends on it, carried on, level on y_e =
/// (2.974 + 8 t) / (1 + t) = 5.043890 at z_e = 5.069890, raised above the
/// roof from where the end leaves the east plane to the eave x = 10, where
/// it stands z_e - 3 = 2.069890 above it: A's finding. B stands on the west
/// plane: taken alone its cheeks end on it, up to its apex on the ridge y =
/// 5.43 at x = 2.456 / t = 3.507531, 3.5 m short of A's raised stretch; as
/// built they run on as A's faces (one surface), so B's end is no end and
/// B gets no finding, in every pose. Before, B got A's 2.069890: its roof
/// planes, carried on, reached both ends of that stretch.
#[test]
fn a_dormer_whose_own_end_is_not_the_raised_stretch_gets_no_finding_in_every_pose() {
    use std::f64::consts::PI;
    let t = 35f64.to_radians().tan();
    let house: &[Wall5] = &[
        (0.0, 0.0, 35.0, 3.0, 0.0),
        (10.0, 0.0, 35.0, 3.0, 0.0),
        (10.0, 8.0, 35.0, 3.0, 0.0),
        (0.0, 8.0, 35.0, 3.0, 0.0),
    ];
    let hipped = |x: f64| -> Vec<DormerWall> {
        vec![
            (x, 5.93, 45.0, 4.956, 0.0, Some(PI)),
            (x, 5.93, 45.0, 4.956, 0.2, None),
            (x, 4.93, 45.0, 4.956, 0.0, Some(0.0)),
        ]
    };
    let (a, b) = (hipped(2.804), hipped(2.304));
    let p = job_of(&[house], &[(&a, (2.804, 4.93)), (&b, (2.304, 4.93))]);
    let ye = (2.974 + 8.0 * t) / (1.0 + t);
    let ze = 4.956 + (ye - 4.93);
    assert!((ye - 5.043890).abs() < 1e-6 && (ze - 5.069890).abs() < 1e-6);
    assert!((2.456 / t - 3.507531).abs() < 1e-6);
    for pose in ["drawn", "moved", "turned", "turned90", "mirrored"] {
        let q = if pose == "drawn" {
            p.clone()
        } else {
            in_pose(&p, pose)
        };
        let g = generate_project(&q).expect("the own core calculates the roof");
        let end = end_findings(&g);
        assert!(
            end.len() == 1 && end[0].0 == Some(0) && (end[0].1 - (ze - 3.0)).abs() < 1e-6,
            "{pose}: {end:?}, want only A at {}",
            ze - 3.0
        );
    }
}

/// MODEL-020 (decided, review own-core-51 MATH-003; the harness job 67751):
/// a dormer without roof (`DormerWithoutRoof`) never gets
/// `DormerEndAboveRoof`. An L house (14 x 7 m with a wing to y = 12 west
/// of x = 9) at 40 degrees from 3 m with 0.5 m overhangs (t = tan 40): the
/// wing's east plane `3 + t (9.5 - x)`, its north eave outline y = 12.5.
/// Gable dormer A, front on y = 4.563 from x = 3.841 to 5.841, cheeks at
/// 55 degrees (s = tan 55) from 5.468 m with 0.2 m overhangs, running
/// north: its west plane `5.468 + s (x - 3.641)` ends on the wing's east
/// plane, carried on past its ridge, on x = (3 + 9.5 t - 5.468 + 3.641 s)
/// / (s + t) = 4.720848 at 7.010184, level, to the wing's eave outline,
/// where it stands 4.010184 above the roof: A's finding. Dormer B, A drawn
/// 0.5 m south (front on y = 4.063) with a half-hip on its front from
/// 6.068 m at 60 degrees, is one the core names without roof
/// (`DormerWithoutRoof` 2.0, its front's width) and gets no
/// `DormerEndAboveRoof`, in every pose. Before, B got A's 4.010184 as
/// well.
#[test]
fn a_dormer_without_roof_gets_no_end_finding_in_every_pose() {
    use std::f64::consts::FRAC_PI_2;
    use tectora_core::check::WarningKind;
    let (t, s) = (40f64.to_radians().tan(), 55f64.to_radians().tan());
    let house: &[Wall5] = &[
        (0.0, 0.0, 40.0, 3.0, 0.5),
        (14.0, 0.0, 40.0, 3.0, 0.5),
        (14.0, 7.0, 40.0, 3.0, 0.5),
        (9.0, 7.0, 40.0, 3.0, 0.5),
        (9.0, 12.0, 40.0, 3.0, 0.5),
        (0.0, 12.0, 40.0, 3.0, 0.5),
    ];
    let gable = |y: f64| -> Vec<DormerWall> {
        vec![
            (3.841, y, 55.0, 5.468, 0.2, Some(3.0 * FRAC_PI_2)),
            (3.841, y, 90.0, 5.468, 0.2, None),
            (5.841, y, 55.0, 5.468, 0.2, Some(FRAC_PI_2)),
        ]
    };
    let (a, b) = (gable(4.563), gable(4.063));
    let mut p = job_of(&[house], &[(&a, (5.841, 4.563)), (&b, (5.841, 4.063))]);
    p.dormers[1].edges[1].half_hip = Some(tectora_core::model::HalfHip {
        height: 6.068,
        pitch_deg: 60.0,
    });
    let x = (3.0 + 9.5 * t - 5.468 + 3.641 * s) / (s + t);
    let z = 5.468 + s * (x - 3.641);
    assert!((x - 4.720848).abs() < 1e-6 && (z - 7.010184).abs() < 1e-6);
    for pose in ["drawn", "moved", "turned", "turned90", "mirrored"] {
        let q = if pose == "drawn" {
            p.clone()
        } else {
            in_pose(&p, pose)
        };
        let g = generate_project(&q).expect("the own core calculates the roof");
        let without: Vec<Option<usize>> = g
            .iter()
            .flat_map(|g| &g.warnings)
            .filter(|w| w.kind == WarningKind::DormerWithoutRoof)
            .map(|w| w.dormer)
            .collect();
        assert_eq!(without, vec![Some(1)], "{pose}");
        let end = end_findings(&g);
        assert!(
            end.len() == 1 && end[0].0 == Some(0) && (end[0].1 - (z - 3.0)).abs() < 1e-6,
            "{pose}: {end:?}, want only A at {}",
            z - 3.0
        );
    }
}

/// MODEL-020, MODEL-012 (decided, review own-core-51 MATH-005; the harness
/// job 43305): a raised end is parted where it passes through the plane of
/// a face beside it, and a face no more than `DRAWN_EPS` above a stretch
/// over the whole of it is the roof the end lies on. A hip house of 10 x 8
/// m at 25 degrees from 3 m (t = tan 25): east plane `3 + t (10 - x)`.
/// Dormer A, cheeks on y = 3.868 and 5.368, front on x = 7.087, every wall
/// at 45 degrees from 4.211 m with 0.2 m overhangs, running west: its north
/// cheek `4.211 + (5.568 - y)` ends on its host, the east plane carried
/// on, from its ridge y = 4.618 (x = 10 - 2.161 / t = 5.365721, z = 5.161)
/// to its north wall y = 5.368 (x = 10 - 1.411 / t = 6.974101, z = 4.411),
/// standing above the roof. Dormer B, cheeks on y = 4.368 and 5.368, front
/// on x = 6.787 at 15 degrees (u = tan 15) from 4.411 m with a 0.2 m
/// overhang: its front plane `4.411 + u (6.987 - x)` meets the end at x_c =
/// (1.411 + 6.987 u - 10 t) / (u - t) = 6.956676 and lies above it from
/// there, by at most 3.456 mm at the wall: there the end lies on B's
/// overhang, a valley `K` of 0.020873 m; from the ridge to x_c it is a
/// verge `OS` of 1.905753 m, in every pose. Dormer C (a shed dormer on y
/// 3.368 to 4.868, front x = 7.087 at 20 degrees from 4.211 m) is the rest
/// of the job. Before, the stretch was a verge as drawn and a valley
/// mirrored: its height was read at its middle, under a face whose plane it
/// crossed.
#[test]
fn a_raised_end_under_a_face_millimetres_above_lies_on_it_in_every_pose() {
    let (t, u) = (25f64.to_radians().tan(), 15f64.to_radians().tan());
    let house: &[Wall5] = &[
        (0.0, 0.0, 25.0, 3.0, 0.0),
        (10.0, 0.0, 25.0, 3.0, 0.0),
        (10.0, 8.0, 25.0, 3.0, 0.0),
        (0.0, 8.0, 25.0, 3.0, 0.0),
    ];
    let dormer = |x: f64, y0: f64, y1: f64, h: f64, front: f64| -> Vec<DormerWall> {
        vec![
            (x, y0, 45.0, h, 0.2, Some(0.0)),
            (x, y0, front, h, 0.2, None),
            (x, y1, 45.0, h, 0.2, Some(std::f64::consts::PI)),
        ]
    };
    let c = dormer(7.087, 3.368, 4.868, 4.211, 20.0);
    let a = dormer(7.087, 3.868, 5.368, 4.211, 45.0);
    let b = dormer(6.787, 4.368, 5.368, 4.411, 15.0);
    let p = job_of(
        &[house],
        &[
            (&c, (7.087, 4.868)),
            (&a, (7.087, 5.368)),
            (&b, (6.787, 5.368)),
        ],
    );
    let end = |x: f64| {
        let z = 3.0 + t * (10.0 - x);
        (x, 9.779 - z, z)
    };
    let (xa, xe) = (10.0 - 2.161 / t, 10.0 - 1.411 / t);
    let xc = (1.411 + 6.987 * u - 10.0 * t) / (u - t);
    assert!((xa - 5.365721).abs() < 1e-6 && (xe - 6.974101).abs() < 1e-6);
    assert!((xc - 6.956676).abs() < 1e-6);
    assert!((4.411 + u * (6.987 - xe) - 4.411 - 0.003456).abs() < 1e-6);
    let len = |x0: f64, x1: f64| {
        let (p, q) = (end(x0), end(x1));
        ((q.0 - p.0).powi(2) + (q.1 - p.1).powi(2) + (q.2 - p.2).powi(2)).sqrt()
    };
    assert!((len(xc, xe) - 0.020873).abs() < 1e-6 && (len(xa, xc) - 1.905753).abs() < 1e-6);
    for (x0, x1, code) in [(xa, xc, "OS"), (xc, xe, "K")] {
        on_segment_in_every_pose(&p, end(x0), end(x1), |pose, on| {
            let got = on.get(code).copied().unwrap_or(0.0);
            assert!(
                on.len() == 1 && (got - len(x0, x1)).abs() < 1e-6,
                "{pose}: {on:?}, want {code} {}",
                len(x0, x1)
            );
        });
    }
}

/// MODEL-020, MODEL-018, MODEL-012 (decided, review own-core-51 MATH-006;
/// the harness job 5329): where the face between a dormer's ridge and its
/// end is not built, the end stays the dormer's end for the finding and
/// the ridge is the highest edge of the one face it has, a shed top `P`.
/// A hip house of 12 x 7 m at 35 degrees (t = tan 35) from 3 m with
/// 0.5 m overhangs: south plane `3 + t (y + 0.5)`, east plane
/// `3 + t (12.5 - x)`. A gable dormer with cheeks on y = 0.364 and 2.764
/// at 35 degrees from 3.469 m at their 0.2 m overhangs, front x = 6.053
/// with a half-hip from 4.069 m, running east: its south cheek
/// `3.469 + t (y - 0.164)` lies 4.06 mm above the south plane, its ridge
/// y = 1.564 at 3.469 + 1.4 t = 4.449291; its north cheek
/// `3.469 + t (2.964 - y)` meets the south plane at y_e = (0.469 + 2.464
/// t) / 2t = 1.566901 (z = 4.447259): 2.9 mm wide in plan, not built. East
/// of the hip, x > 12.5 - (y_e + 0.5) = 10.433099, that end stands above
/// the east plane, up to 4.447259 - 3 = 1.447259 at the eave: the finding,
/// over a foot `WS` of (2.066901, 1.447259) = 2.523220; the ridge from the
/// hip x = 10.436 to 12.5 is `P` 2.064. Before, the ridge was `F` and
/// there was no finding.
#[test]
fn a_dormer_end_past_a_face_that_is_not_built_is_its_end_in_every_pose() {
    use tectora_core::check::WarningKind;
    let t = 35f64.to_radians().tan();
    let house: &[Wall5] = &[
        (0.0, 0.0, 35.0, 3.0, 0.5),
        (12.0, 0.0, 35.0, 3.0, 0.5),
        (12.0, 7.0, 35.0, 3.0, 0.5),
        (0.0, 7.0, 35.0, 3.0, 0.5),
    ];
    let dormer: &[DormerWall] = &[
        (6.053, 2.764, 35.0, 3.469, 0.2, Some(std::f64::consts::PI)),
        (6.053, 2.764, 90.0, 3.469, 0.0, None),
        (6.053, 0.364, 35.0, 3.469, 0.2, Some(0.0)),
    ];
    let mut p = job_of(&[house], &[(dormer, (6.053, 0.364))]);
    p.dormers[0].edges[1].half_hip = Some(tectora_core::model::HalfHip {
        height: 4.069,
        pitch_deg: 60.0,
    });
    let ridge = 3.469 + 1.4 * t;
    let ye = (0.469 + 2.464 * t) / (2.0 * t);
    let ze = 3.0 + t * (ye + 0.5);
    let xh = 12.5 - (ye + 0.5);
    assert!((ridge - 4.449291).abs() < 1e-6 && (ye - 1.566901).abs() < 1e-6);
    assert!((ze - 4.447259).abs() < 1e-6 && (xh - 10.433099).abs() < 1e-6);
    let foot = (12.5 - xh).hypot(ze - 3.0);
    assert!((foot - 2.523220).abs() < 1e-6);
    for pose in ["drawn", "moved", "turned", "turned90", "mirrored"] {
        let q = if pose == "drawn" {
            p.clone()
        } else {
            in_pose(&p, pose)
        };
        let g = generate_project(&q).expect("the own core calculates the roof");
        let end = end_findings(&g);
        assert!(
            end.len() == 1 && end[0].0 == Some(0) && (end[0].1 - (ze - 3.0)).abs() < 1e-6,
            "{pose}: {end:?}, want only the dormer at {}",
            ze - 3.0
        );
        assert!(
            g.iter()
                .flat_map(|g| &g.warnings)
                .all(|w| w.kind != WarningKind::DormerWithoutRoof),
            "{pose}"
        );
    }
    on_segment_in_every_pose(
        &p,
        (10.436, 1.564, ridge),
        (12.5, 1.564, ridge),
        |pose, on| {
            let got = on.get("P").copied().unwrap_or(0.0);
            assert!(
                on.len() == 1 && (got - 2.064).abs() < 1e-6,
                "{pose}: {on:?}, want P 2.064"
            );
        },
    );
    on_segment_in_every_pose(&p, (xh, ye, ze), (12.5, ye, 3.0), |pose, on| {
        let got = on.get("WS").copied().unwrap_or(0.0);
        assert!(
            on.len() == 1 && (got - foot).abs() < 1e-6,
            "{pose}: {on:?}, want WS {foot}"
        );
    });
}

/// MODEL-020, MODEL-012 (decided, review own-core-51 MATH-003; the harness
/// job 5654): a raised end shares another dormer's end as a whole line,
/// however the join parts it. A hip house of 10 x 8 m at 45 degrees from
/// 3 m: north plane `3 + (8 - y)`, west plane `3 + x`, their hip x = 8 -
/// y. Dormer A, cheeks on y = 5.577 and 7.577 at 45 degrees from 3.617 m,
/// front x = 3.177 with a half-hip from 4.217 m, running west: its south
/// cheek `3.617 + (y - 5.577)` ends on the north plane at y = 6.48 (z =
/// 4.52), past the hip x = 1.52 above the west plane. Dormer B, a shed
/// dormer with upright cheeks on y = 5.777 and 7.277 and a front x = 2.677
/// at 15 degrees (u = tan 15) from 4.017 m, running west: its roof `4.017 +
/// u (2.677 - x)` is A's end's height at x_c = 2.677 - 0.503 / u =
/// 0.799778 and covers it west of there; it meets the north plane in a
/// line rising to 4.017 + 2.677 u = 4.734299 at x = 0. A's finding is its
/// end's height over the west plane at x_c, 1.52 - x_c = 0.720222; B's is
/// its end's at the gable x = 0, 4.734299 - 3 = 1.734299, in every pose.
/// Before, turned, the last centimetre of B's end at the corner, within
/// `DRAWN_EPS` of A's end, was taken as shared with it: A 0.732121.
#[test]
fn a_raised_end_meeting_another_at_a_corner_shares_nothing_in_every_pose() {
    let u = 15f64.to_radians().tan();
    let house: &[Wall5] = &[
        (0.0, 0.0, 45.0, 3.0, 0.0),
        (10.0, 0.0, 45.0, 3.0, 0.0),
        (10.0, 8.0, 45.0, 3.0, 0.0),
        (0.0, 8.0, 45.0, 3.0, 0.0),
    ];
    let a: &[DormerWall] = &[
        (3.177, 5.577, 45.0, 3.617, 0.0, Some(0.0)),
        (3.177, 5.577, 90.0, 3.617, 0.0, None),
        (3.177, 7.577, 45.0, 3.617, 0.0, Some(std::f64::consts::PI)),
    ];
    let b: &[DormerWall] = &[
        (2.677, 5.777, 90.0, 4.017, 0.0, Some(0.0)),
        (2.677, 5.777, 15.0, 4.017, 0.0, None),
        (2.677, 7.277, 90.0, 4.017, 0.0, Some(std::f64::consts::PI)),
    ];
    let mut p = job_of(&[house], &[(a, (3.177, 7.577)), (b, (2.677, 7.277))]);
    p.dormers[0].edges[1].half_hip = Some(tectora_core::model::HalfHip {
        height: 4.217,
        pitch_deg: 60.0,
    });
    let xc = 2.677 - 0.503 / u;
    let zb = 4.017 + 2.677 * u;
    assert!((xc - 0.799778).abs() < 1e-6 && (zb - 4.734299).abs() < 1e-6);
    for pose in ["drawn", "moved", "turned", "turned90", "mirrored"] {
        let q = if pose == "drawn" {
            p.clone()
        } else {
            in_pose(&p, pose)
        };
        let g = generate_project(&q).expect("the own core calculates the roof");
        let end = end_findings(&g);
        assert!(
            end.len() == 2
                && end[0].0 == Some(0)
                && (end[0].1 - (1.52 - xc)).abs() < 1e-6
                && end[1].0 == Some(1)
                && (end[1].1 - (zb - 3.0)).abs() < 1e-6,
            "{pose}: {end:?}, want A {} and B {}",
            1.52 - xc,
            zb - 3.0
        );
    }
}

/// MODEL-018, MODEL-020, MODEL-012 (decided, review own-core-51 MATH-004
/// and GAP-MATH-001): a dormer's end and another dormer's eave facing it
/// are one gutter where they lie within `DRAWN_EPS` of each other in plan
/// and in height, as a slot is asked, whether the end is named a gutter
/// or an eave before they are paired. A house of 12 x 7 m with gables east
/// and west, 25 degrees (t = tan 25) from 3 m with 0.5 m overhangs: south
/// plane `3 + t (y + 0.5)`. Dormer A, cheeks on y = 2.5 and 4.0 at 45
/// degrees from 5.094 m, front x = 5.695, running west to the gable: its
/// north cheek `5.094 + (4 - y)` ends on the south plane at y_e = (6.094 -
/// 0.5 t) / (1 + t) = 3.997010 (z = 5.096990). Dormer B, its south cheek's
/// eave on y_b at 5.094 m, the same: 0.09 mm (y_b = 3.9971) or 4.99 mm
/// (y_b = 4.002) beyond A's end in plan and 2.99 mm below it. Both are
/// one gutter `S` along A's end, 5.695 m, and B's eave is no eave there,
/// in every pose. Before, 3.9971 booked the gutter and B's eave `T` 5.695
/// beside it, and 4.002 two eaves (5.82 mm apart in space).
#[test]
fn an_end_and_an_eave_within_drawn_in_plan_and_height_are_one_gutter_in_every_pose() {
    let t = 25f64.to_radians().tan();
    let house: &[Wall5] = &[
        (0.0, 0.0, 25.0, 3.0, 0.5),
        (12.0, 0.0, 90.0, 3.0, 0.0),
        (12.0, 7.0, 25.0, 3.0, 0.5),
        (0.0, 7.0, 90.0, 3.0, 0.0),
    ];
    let dormer = |y0: f64| -> Vec<DormerWall> {
        vec![
            (5.695, y0, 45.0, 5.094, 0.0, Some(0.0)),
            (5.695, y0, 90.0, 5.094, 0.0, None),
            (
                5.695,
                y0 + 1.5,
                45.0,
                5.094,
                0.0,
                Some(std::f64::consts::PI),
            ),
        ]
    };
    let ye = (6.094 - 0.5 * t) / (1.0 + t);
    let ze = 5.094 + (4.0 - ye);
    assert!((ye - 3.997010).abs() < 1e-6 && (ze - 5.096990).abs() < 1e-6);
    for yb in [3.9971, 4.002] {
        let (a, b) = (dormer(2.5), dormer(yb));
        let p = job_of(&[house], &[(&a, (5.695, 4.0)), (&b, (5.695, yb + 1.5))]);
        on_segment_in_every_pose(&p, (0.0, ye, ze), (5.695, ye, ze), |pose, on| {
            let got = on.get("S").copied().unwrap_or(0.0);
            assert!(
                on.len() == 1 && (got - 5.695).abs() < 1e-6,
                "{yb} {pose}: {on:?}, want S 5.695"
            );
        });
        on_segment_in_every_pose(&p, (0.0, yb, 5.094), (5.695, yb, 5.094), |pose, on| {
            assert!(
                on.is_empty(),
                "{yb} {pose}: {on:?}, want nothing on B's eave"
            );
        });
    }
}

/// MODEL-018, MODEL-020, MODEL-012 (review own-core-51 CODE-001): the
/// upright face under a raised dormer end and another dormer's upright
/// wall facing it across a slot of roof narrower than `DRAWN_EPS` carry
/// nothing between them, as two walls do. The house and dormer A of
/// `a_dormer_end_past_a_face_that_is_not_built_is_its_end_in_every_pose`:
/// A's end y_e = 1.566901 at 4.447259 stands above the east plane `3 +
/// t (12.5 - x)` east of x_h = 10.433099 over an upright face. Shed dormer
/// C on the east plane, upright cheeks on y_0 = y_e + g and y_0 + 1, front
/// x = 11.5 at 15 degrees from 3.9 m, running east to the eave: its roof
/// lies below A's end. For g = 0, 0.05, 0.5, 3 and 5 mm the slot between
/// A's face and C's south cheek is no roof: A's foot `WS` runs from x_h
/// to C's front only, (11.5 - x_h) / cos 35 = 1.302445 m, and no line lies
/// on A's foot or on C's cheek's foot from x = 11.5 to 12.5, in every pose.
/// At g = 6 mm the slot is roof as drawn: A's foot whole, (2.066901,
/// 1.447259) = 2.523220 m, and C's cheek's foot from (11.5, y_0, 3 + t) to
/// (12.5, y_0, 3), 1 / cos 35 = 1.220775 m, both `WS`.
#[test]
fn a_raised_ends_upright_face_and_a_wall_across_a_slot_carry_no_abutment_in_every_pose() {
    use std::f64::consts::PI;
    let t = 35f64.to_radians().tan();
    let house: &[Wall5] = &[
        (0.0, 0.0, 35.0, 3.0, 0.5),
        (12.0, 0.0, 35.0, 3.0, 0.5),
        (12.0, 7.0, 35.0, 3.0, 0.5),
        (0.0, 7.0, 35.0, 3.0, 0.5),
    ];
    let a: &[DormerWall] = &[
        (6.053, 2.764, 35.0, 3.469, 0.2, Some(PI)),
        (6.053, 2.764, 90.0, 3.469, 0.0, None),
        (6.053, 0.364, 35.0, 3.469, 0.2, Some(0.0)),
    ];
    let ye = (0.469 + 2.464 * t) / (2.0 * t);
    let ze = 3.0 + t * (ye + 0.5);
    let xh = 12.5 - (ye + 0.5);
    let sec = (1.0 + t * t).sqrt();
    assert!(((11.5 - xh) * sec - 1.302445).abs() < 1e-6 && (sec - 1.220775).abs() < 1e-6);
    let whole = (12.5 - xh).hypot(ze - 3.0);
    for g in [0.0, 5e-5, 5e-4, 3e-3, 5e-3, 6e-3] {
        let y0 = ye + g;
        let c: Vec<DormerWall> = vec![
            (11.5, y0 + 1.0, 90.0, 3.9, 0.0, Some(PI)),
            (11.5, y0 + 1.0, 15.0, 3.9, 0.0, None),
            (11.5, y0, 90.0, 3.9, 0.0, Some(0.0)),
        ];
        let mut p = job_of(&[house], &[(a, (6.053, 0.364)), (&c, (11.5, y0))]);
        p.dormers[0].edges[1].half_hip = Some(tectora_core::model::HalfHip {
            height: 4.069,
            pitch_deg: 60.0,
        });
        let at = |x: f64, y: f64| (x, y, 3.0 + t * (12.5 - x));
        if g < 6e-3 {
            on_segment_in_every_pose(&p, at(xh, ye), at(11.5, ye), |pose, on| {
                let ws = on.get("WS").copied().unwrap_or(0.0);
                assert!(
                    on.len() == 1 && (ws - (11.5 - xh) * sec).abs() < 1e-6,
                    "g = {g}, {pose}: {on:?}, want WS {}",
                    (11.5 - xh) * sec
                );
            });
            for y in [ye, y0] {
                on_segment_in_every_pose(&p, at(11.5, y), at(12.5, y), |pose, on| {
                    assert!(
                        on.is_empty(),
                        "g = {g}, y = {y}, {pose}: {on:?}, want no line"
                    );
                });
            }
        } else {
            for (x0, y, want) in [(xh, ye, whole), (11.5, y0, sec)] {
                on_segment_in_every_pose(&p, at(x0, y), at(12.5, y), |pose, on| {
                    let ws = on.get("WS").copied().unwrap_or(0.0);
                    assert!(
                        on.len() == 1 && (ws - want).abs() < 1e-6,
                        "g = {g}, y = {y}, {pose}: {on:?}, want WS {want}"
                    );
                });
            }
        }
    }
}

/// MODEL-020, MODEL-018, MODEL-012 (review own-core-53 MATH-001): a face
/// is under a dormer's end where it lies beside the end, not wherever the
/// projection of its whole piece reaches along it. A hip house of 12 x 9 m
/// at 35 degrees (t = tan 35) from 3 m without overhangs: south plane `3 +
/// t y`, north plane `3 + t (9 - y)`, the ridge y = 4.5 to (7.5, 4.5), the
/// south-east hip on y = 12 - x, the north-east one on y = x - 3. A shed
/// dormer, front x = 5.9 from y = 3.916 to 4.916 at 35 degrees from
/// h = 3 + 2.897 t, running east, upright cheeks with 0.2 m overhangs: its face
/// `h + t (x - 5.9)` meets the south plane on y = x - 3.003, 2.1 mm east of
/// the north-east hip. Its end runs from (6.719, 3.716) on the south plane;
/// past the south-east hip (7.5015, 4.4985) the east face beside it is a
/// strip 2.1 mm wide, narrower than `DRAWN_EPS` and not built (MODEL-018),
/// and beyond it lies the north face, above the end by (9 - 2 y) t up to
/// 2.1 mm to y = 4.5 and under it from there, by up to 0.8627 m at y =
/// 5.116: a raised end from (7.503, 4.5) to (8.119, 5.116). Per metre of y
/// the end runs sqrt(2 + t^2) = 1.578065: `K` (4.5 - 3.716) x 1.578065 =
/// 1.237203, `OS` (5.116 - 4.5) x 1.578065 = 0.972088, in every pose.
/// Before, the north face, which rises 1.098 m above the end at its start
/// where it does not lie beside it, was read as no roof: `K` 1.893679 to
/// the cheek at y = 4.916.
#[test]
fn a_raised_end_beside_a_hip_is_measured_on_the_face_beside_it_in_every_pose() {
    use std::f64::consts::PI;
    let t = 35f64.to_radians().tan();
    let house: &[Wall5] = &[
        (0.0, 0.0, 35.0, 3.0, 0.0),
        (12.0, 0.0, 35.0, 3.0, 0.0),
        (12.0, 9.0, 35.0, 3.0, 0.0),
        (0.0, 9.0, 35.0, 3.0, 0.0),
    ];
    let h = 3.0 + 2.897 * t;
    let d: &[DormerWall] = &[
        (5.9, 4.916, 90.0, h, 0.2, Some(PI)),
        (5.9, 4.916, 35.0, h, 0.0, None),
        (5.9, 3.916, 90.0, h, 0.2, Some(0.0)),
    ];
    let p = job_of(&[house], &[(d, (5.9, 3.916))]);
    let per = (2.0 + t * t).sqrt();
    let (k, os) = ((4.5 - 3.716) * per, (5.116 - 4.5) * per);
    assert!((k - 1.237203).abs() < 1e-6 && (os - 0.972088).abs() < 1e-6);
    let at = |y: f64| (y + 3.003, y, 3.0 + t * y);
    on_segment_in_every_pose(&p, at(3.716), at(4.5), |pose, on| {
        let got = on.get("K").copied().unwrap_or(0.0);
        assert!(
            on.len() == 1 && (got - k).abs() < 1e-6,
            "{pose}: {on:?}, want K {k}"
        );
    });
    on_segment_in_every_pose(&p, at(4.5), at(5.116), |pose, on| {
        let got = on.get("OS").copied().unwrap_or(0.0);
        assert!(
            on.len() == 1 && (got - os).abs() < 1e-6,
            "{pose}: {on:?}, want OS {os}"
        );
    });
}

/// MODEL-018, MODEL-020, MODEL-012 (review own-core-53 MATH-002, the
/// harness job 56791): a gutter never has an eave on top of it, whatever
/// the order the dormers were drawn in. A hip house of 14 x 8 m at 35
/// degrees from 3 m without overhangs (ridge 5.80 m). Dormer C, front x =
/// 9.5 from y = 3.1 to 5.5, cheeks at 45 degrees from 5.698 m running west:
/// its north cheek face `5.698 + (5.5 - y)`, 6.098 at y = 5.1. Dormers A
/// (front x = 9 from y = 3.6 to 5.1) and B (from y = 5.101 to 6.6), cheeks
/// at 45 degrees from 6.098 m running west to the house's outline x = 0:
/// A's north cheek eave lies on C's face, B's south cheek eave 1 mm north
/// of it and 1 mm above C's face, both level at 6.098, facing each other.
/// They are one gutter `S` of 9 m and no eave lies on them, with the
/// dormers listed C, A, B or C, B, A, in every pose. Before, C, A, B booked
/// B's cheek eave as a gutter (C's face under it rises away from it) and A's as an
/// eave `T` 9 m beside it.
#[test]
fn a_gutter_of_two_dormer_ends_has_no_eave_on_it_whatever_their_order_in_every_pose() {
    use std::f64::consts::PI;
    let house: &[Wall5] = &[
        (0.0, 0.0, 35.0, 3.0, 0.0),
        (14.0, 0.0, 35.0, 3.0, 0.0),
        (14.0, 8.0, 35.0, 3.0, 0.0),
        (0.0, 8.0, 35.0, 3.0, 0.0),
    ];
    let gable = |x: f64, y0: f64, y1: f64, h: f64| -> Vec<DormerWall> {
        vec![
            (x, y0, 45.0, h, 0.0, Some(0.0)),
            (x, y0, 90.0, h, 0.0, None),
            (x, y1, 45.0, h, 0.0, Some(PI)),
        ]
    };
    let (c, a, b) = (
        gable(9.5, 3.1, 5.5, 5.698),
        gable(9.0, 3.6, 5.1, 6.098),
        gable(9.0, 5.101, 6.6, 6.098),
    );
    for (name, first, second) in [("C, A, B", &a, &b), ("C, B, A", &b, &a)] {
        let ends = |d: &Vec<DormerWall>| (d[2].0, d[2].1);
        let p = job_of(
            &[house],
            &[
                (&c, (9.5, 5.5)),
                (first, ends(first)),
                (second, ends(second)),
            ],
        );
        for pose in ["drawn", "moved", "turned", "turned90", "mirrored"] {
            let q = if pose == "drawn" {
                p.clone()
            } else {
                in_pose(&p, pose)
            };
            let geo = generate_project(&q).expect("the own core calculates the roof");
            let (pa, pb) = (
                posed_point((0.0, 5.1005), pose),
                posed_point((9.0, 5.1005), pose),
            );
            let on = near_segment(&geo, [pa.0, pa.1, 6.098], [pb.0, pb.1, 6.098], 1.5e-3);
            let s = on.get("S").copied().unwrap_or(0.0);
            assert!(
                on.len() == 1 && (s - 9.0).abs() < 1e-6,
                "{name}, {pose}: {on:?}, want S 9"
            );
        }
    }
}

/// MODEL-018, MODEL-012: a hipped house of 12 by 8 m (35 degrees, eaves at
/// 3 m, overhang 0.5 m) and a hipped wing with a Z for its outline (25
/// degrees, eaves at 3.5 m, overhang 0.5 m), two of whose walls lie on one
/// line, set at an angle through it. The roof has the same lines and the same
/// area from whichever corner the wing's outline starts, both ways round. By
/// hand, of the wing in centimetres: its roof at its wall is `3.5 + 0.5 tan 25`
/// = 3.7332 m high, 0.7332 above the house's eave, so the abutment there runs
/// `0.7332 / tan 35` = 1.0471 m in y and `1.0471 * 5.63 / 7.03` = 0.8386 in x,
/// `sqrt(1.0471^2 + 0.8386^2 + 0.7332^2)` = 1.529 m. It was missing where the
/// outline started at one of the corners: `WS` 5.18 for 6.71, 4.58 for 8.49 and,
/// in millimetres, 8.83 for 12.16.
#[test]
fn a_wing_with_two_walls_in_one_line_has_one_roof_from_every_start_corner() {
    let house = [(0.0, 0.0), (12.0, 0.0), (12.0, 8.0), (0.0, 8.0)];
    type Wing = (&'static str, f64, [(f64, f64); 8]);
    let wings: [Wing; 3] = [
        (
            "in centimetres",
            6.71,
            [
                (9.0, -1.0),
                (16.51, 8.36),
                (11.82, 12.12),
                (14.33, 15.24),
                (9.64, 18.99),
                (5.27, 13.53),
                (9.95, 9.78),
                (4.32, 2.75),
            ],
        ),
        (
            "as turned by 20 degrees",
            8.49,
            [
                (2.0, 1.0),
                (13.276311449430901, 5.104241719908025),
                (11.224190589476889, 10.742397444623474),
                (14.982961072620522, 12.11047801792615),
                (12.93084021266651, 17.7486337426416),
                (6.3529918671651515, 15.35449273936192),
                (8.405112727119164, 9.71633701464647),
                (-0.05212085995401239, 6.638155724715451),
            ],
        ),
        (
            "in millimetres",
            12.16,
            [
                (3.0, -1.0),
                (12.193, 6.713),
                (8.336, 11.31),
                (11.4, 13.881),
                (7.543, 18.477),
                (2.181, 13.978),
                (6.038, 9.381),
                (-0.857, 3.596),
            ],
        ),
    ];
    let mut wrong = Vec::new();
    for (name, ws, wing) in wings {
        let mut first: Option<(BTreeMap<String, f64>, f64)> = None;
        for back in [false, true] {
            for start in 0..wing.len() {
                let mut pts = wing;
                if back {
                    pts.reverse();
                }
                pts.rotate_left(start);
                let mut p = uniform(&house, 35.0, 3.0, 0.5);
                p.parts.extend(uniform(&pts, 25.0, 3.5, 0.5).parts);
                let area: f64 = generate_project(&p)
                    .expect("the own core calculates the roof")
                    .iter()
                    .flat_map(|g| &g.faces)
                    .map(|f| f.area)
                    .sum();
                let got = codes(&p);
                let abutment = got.get("WS").copied().unwrap_or(0.0);
                let (lines, whole) = first.get_or_insert_with(|| (got.clone(), area));
                let same = got.len() == lines.len()
                    && (lines.iter()).all(|(c, l)| {
                        got.get(c)
                            .is_some_and(|g| (g - l).abs() <= 1e-6 * l.max(1.0))
                    })
                    && (area - *whole).abs() <= 1e-6 * *whole;
                if !same || (abutment - ws).abs() > 0.005 {
                    wrong.push(format!(
                        "{name}, from corner {start}, back {back}: WS {abutment:.4}, want {ws}; area {area:.4}, {got:.4?}"
                    ));
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
