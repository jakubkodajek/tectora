use tectora_roof::Roof;

use crate::calc::generate_project;
use crate::check::{RoofWarning, WarningKind};
use crate::geom::{Point2, signed_area};
use crate::model::DEFAULT_MATERIAL;
use crate::model::{EdgeDef, RoofPart};
use crate::result::{LineKind, RoofLine};

use super::lines::whole_roof_lines;
use super::outlines::outlines_of;
use super::walls::{layer_left_out, left_out};
use tectora_roof::dormer_ends::against_faces;

/// MODEL-025: pieces of one line whose ends the join leaves under a
/// micrometre apart are one line. The pieces are those of a left verge
/// a 5000-case property run found: a piece 1.4 mm long from
/// (2.649, 6, 6.030347) and one 0.33 m long from (2.648, 6, 6.029347),
/// both falling 0.99931 m per metre in x; the first ends 0.49 µm from
/// where the second starts (Δx = Δz = 3.4e-7). By hand the line is
/// one, from (2.649, 6, 6.030347) to (2.416339, 6, 5.797845), 0.328920
/// m long (√(0.232661² + 0.232502²)). Before, ends were one only within
/// `POINT_EPS`, so the verge stayed two lines.
#[test]
fn pieces_of_a_line_a_micrometre_apart_are_one_line() {
    let verge = |a: [f64; 3], b: [f64; 3]| RoofLine {
        kind: LineKind::Verge,
        a,
        b,
        side: Some(crate::result::VergeSide::Left),
    };
    let lines = vec![
        verge(
            [2.649, 6.0, 6.030346896951439],
            [2.6479996555115672, 6.0, 6.029347241677382],
        ),
        verge(
            [2.6480000000000006, 6.0, 6.02934689695144],
            [2.4163387537239864, 6.0, 5.797845259952961],
        ),
    ];
    let whole = whole_roof_lines(lines);
    assert_eq!(whole.len(), 1, "{whole:?}");
    let l = &whole[0];
    let (lo, hi) = if l.a[0] < l.b[0] {
        (l.a, l.b)
    } else {
        (l.b, l.a)
    };
    assert!((hi[0] - 2.649).abs() < 1e-9 && (lo[0] - 2.4163387537239864).abs() < 1e-9);
    assert!((l.length() - 0.232661f64.hypot(0.232502)).abs() < 1e-5);
}

/// MODEL-025: a piece shorter than a micrometre lies on every line
/// through its end, so it joins one line and never two lines that
/// meet at an angle. Eaves (0,0,0)–(1,0,0) and (1,0,0)–(1,1,0) meet at
/// a right angle; a piece 0.71 µm long from (1,0,0) to
/// (1 + 5e-7, 5e-7, 0) lies within 5e-7 of both. By hand: two lines,
/// the piece taken by one of them; neither runs from (0,0,0) to
/// (1,1,0) and they are 2 m long in all to within a micrometre (the
/// piece joined to the first eave makes it 1.0000005 m).
/// Before (a seeded job, 2026-12-19) such a piece joined two pieces
/// of an eave at an angle into one line 0.40 m short.
#[test]
fn a_piece_shorter_than_a_micrometre_joins_no_two_lines_at_an_angle() {
    let eave = |a: [f64; 3], b: [f64; 3]| RoofLine::new(LineKind::Eave, a, b);
    let lines = vec![
        eave([0.0, 0.0, 0.0], [1.0, 0.0, 0.0]),
        eave([1.0, 0.0, 0.0], [1.0, 1.0, 0.0]),
        eave([1.0, 0.0, 0.0], [1.0 + 5e-7, 5e-7, 0.0]),
    ];
    let whole = whole_roof_lines(lines);
    assert_eq!(whole.len(), 2, "{whole:?}");
    let total: f64 = whole.iter().map(RoofLine::length).sum();
    assert!((total - 2.0).abs() < 1e-6, "{whole:?}");
    for l in &whole {
        let at = |p: [f64; 3], q: [f64; 3]| (p[0] - q[0]).hypot(p[1] - q[1]) < 1e-6;
        let (o, c) = ([0.0, 0.0, 0.0], [1.0, 1.0, 0.0]);
        assert!(
            !(at(l.a, o) && at(l.b, c) || at(l.a, c) && at(l.b, o)),
            "{whole:?}"
        );
    }
}

/// MODEL-025: a set of pieces is measured along its longest piece. Eaves
/// (1,0,0)-(1,5e-7,0), a piece 0.5 µm long square to the line, then
/// (0,0,0)-(1,0,0) and (1,0,0)-(2,0,0): by hand one line from (0,0,0) to
/// (2,0,0), 2 m (the short piece lies within 0.5 µm of it). Measured
/// along the first piece every end of the two others lies at 0 on it,
/// and the line was MODEL-018, MODEL-012 (follow-up; the harness job
/// 28353, a verge of 6.3 mm crossing a raised end near its upright face
/// was `WS` in one pose and a verge in another): a verge is against the
/// upright face under a raised end only where it runs along it. The face
/// under the end (0, 0, 6)-(1, 0, 6) stands down to z = 5. A verge from
/// (0.498, -0.002, 5.5) to (0.502, 0.002, 5.504), 6.9 mm long and within
/// 2 mm of the face at both ends but crossing it at 45 degrees in plan,
/// stays a verge; the same verge along the face, from (0.4, 0.001, 5.5)
/// to (0.6, 0.001, 5.6), 1 mm from it and 0.4 to 0.5 m below its top, is
/// a wall abutment over all of its 0.2236 m.
#[test]
fn a_verge_crossing_a_raised_ends_face_is_not_against_it() {
    use tectora_roof::LineKind as K;
    let line = |kind: K, a: [f64; 3], b: [f64; 3]| tectora_roof::Line {
        kind,
        a,
        b,
        walls: [None, None],
    };
    let end = line(K::Eave, [0.0, 0.0, 6.0], [1.0, 0.0, 6.0]);
    let face = vec![
        [0.0, 0.0, 6.0],
        [1.0, 0.0, 6.0],
        [1.0, 0.0, 5.0],
        [0.0, 0.0, 5.0],
    ];
    let faces = [(1, end, face)];
    let across = line(K::VergeLeft, [0.498, -0.002, 5.5], [0.502, 0.002, 5.504]);
    let got = against_faces(vec![(2, across.clone(), false)], &faces);
    assert!(got.len() == 1 && got[0].1 == across, "{got:?}");
    let along = line(K::VergeLeft, [0.4, 0.001, 5.5], [0.6, 0.001, 5.6]);
    let got = against_faces(vec![(2, along.clone(), false)], &faces);
    assert!(
        got.len() == 1
            && got[0].1.kind == K::WallValley
            && (got[0].1.length() - along.length()).abs() < 1e-9,
        "{got:?}"
    );
}

/// that piece, 0.5 µm.
#[test]
fn a_line_is_measured_along_its_longest_piece() {
    let eave = |a: [f64; 3], b: [f64; 3]| RoofLine::new(LineKind::Eave, a, b);
    let lines = vec![
        eave([1.0, 0.0, 0.0], [1.0, 5e-7, 0.0]),
        eave([0.0, 0.0, 0.0], [1.0, 0.0, 0.0]),
        eave([1.0, 0.0, 0.0], [2.0, 0.0, 0.0]),
    ];
    let whole = whole_roof_lines(lines);
    assert_eq!(whole.len(), 1, "{whole:?}");
    assert!((whole[0].length() - 2.0).abs() < 1e-9, "{whole:?}");
}

/// MODEL-025 (seed 560): pieces of one line whose ends the join leaves
/// micrometres apart are one line, within `PIECE_EPS`. Eaves
/// (0,0,0)-(1,0,0) and (1.000002, 0.000002, 0)-(2, 0.000002, 0), their
/// ends 2.8 µm apart and the second 2 µm off the first one's line: by
/// hand one line from (0,0,0) to (2, 2e-6, 0), 2 m to a micrometre. Ends
/// 1.26 µm apart were two lines in some poses.
#[test]
fn pieces_of_a_line_micrometres_apart_are_one_line() {
    let eave = |a: [f64; 3], b: [f64; 3]| RoofLine::new(LineKind::Eave, a, b);
    let lines = vec![
        eave([0.0, 0.0, 0.0], [1.0, 0.0, 0.0]),
        eave([1.000002, 0.000002, 0.0], [2.0, 0.000002, 0.0]),
    ];
    let whole = whole_roof_lines(lines);
    assert_eq!(whole.len(), 1, "{whole:?}");
    assert!((whole[0].length() - 2.0).abs() < 1e-6, "{whole:?}");
}

/// MODEL-025 (mutant O07): a piece that lies over another rather
/// than going on from its end is not joined to it. Eaves
/// (0,0,0)-(1,0,0) and (0,0,0)-(0.5,0,0): two lines, 1 m and 0.5 m
/// (the second is a double the join left, not a piece of the first),
/// not one line of 1 m.
#[test]
fn a_piece_lying_over_another_is_not_joined_to_it() {
    let eave = |a: [f64; 3], b: [f64; 3]| RoofLine::new(LineKind::Eave, a, b);
    let lines = vec![
        eave([0.0, 0.0, 0.0], [1.0, 0.0, 0.0]),
        eave([0.0, 0.0, 0.0], [0.5, 0.0, 0.0]),
    ];
    let whole = whole_roof_lines(lines);
    assert_eq!(whole.len(), 2, "{whole:?}");
    let total: f64 = whole.iter().map(RoofLine::length).sum();
    assert!((total - 1.5).abs() < 1e-12, "{whole:?}");
}

/// MODEL-025 (the harness job 12886): a piece that overlaps another
/// and goes on past its end is one line with it, from the one's far
/// end to the other's. Eaves (0,0,0)-(1,0,0) and
/// (0.9995,0.000007,0)-(1.003,0.000007,0), 7 µm beside its line and
/// overlapping it by 0.5 mm: one line from x = 0 to 1.003, 1.003 m
/// long (by hand: the union of [0, 1] and [0.9995, 1.003]); not a
/// line of 1 m and one of 3.5 mm, which the stub rule would then
/// drop. The same with the pieces the other way round and in the
/// other order.
#[test]
fn a_piece_overlapping_another_past_its_end_is_one_line_with_it() {
    let eave = |a: [f64; 3], b: [f64; 3]| RoofLine::new(LineKind::Eave, a, b);
    let long = ([0.0, 0.0, 0.0], [1.0, 0.0, 0.0]);
    let short = ([0.9995, 0.000_007, 0.0], [1.003, 0.000_007, 0.0]);
    for lines in [
        vec![eave(long.0, long.1), eave(short.0, short.1)],
        vec![eave(short.1, short.0), eave(long.1, long.0)],
    ] {
        let whole = whole_roof_lines(lines);
        assert_eq!(whole.len(), 1, "{whole:?}");
        assert!((whole[0].length() - 1.003).abs() < 1e-9, "{whole:?}");
    }
}

/// MODEL-025: a plan with many holes is cut into outlines without any, however
/// many there are. A strip 201 × 1 m with 100 holes 1 × 0.5 m in a row (one in
/// every other metre) has 201 − 100 · 0.5 = 151 m² of plan: its outlines cover
/// that and no more, in at least 101 pieces (one between each two holes).
/// Before, a plan was cut no more than 64 deep and an outline with holes left
/// was taken whole, holes filled.
#[test]
fn a_plan_with_a_hundred_holes_is_cut_into_outlines_without_holes() {
    let ring = |pts: Vec<(f64, f64)>| geo::LineString::from(pts);
    let holes: Vec<geo::LineString<f64>> = (0..100)
        .map(|k| {
            let x = 2.0 * k as f64 + 0.5;
            ring(vec![(x, 0.25), (x, 0.75), (x + 1.0, 0.75), (x + 1.0, 0.25)])
        })
        .collect();
    let plan = geo::Polygon::new(
        ring(vec![(0.0, 0.0), (201.0, 0.0), (201.0, 1.0), (0.0, 1.0)]),
        holes,
    );
    // Its corners, as the footprints give them to put corners back on.
    let corners: Vec<Point2> = std::iter::once(plan.exterior())
        .chain(plan.interiors())
        .flat_map(|r| r.0.iter().map(|c| Point2::new(c.x, c.y)))
        .collect();
    let outlines = outlines_of(&geo::MultiPolygon::new(vec![plan]), &corners);
    let area: f64 = outlines.iter().map(|r| signed_area(r).abs()).sum();
    // To the grid the plan overlay rounds its cuts to (AREA_EPS of it).
    let tol = tectora_roof::predicates::AREA_EPS * 151.0;
    assert!((area - 151.0).abs() <= tol, "{area}");
    assert!(outlines.len() >= 101, "{}", outlines.len());
}

/// MODEL-025: a hole without area (three corners on one line, or off
/// it by rounding: a slit where two buildings' lines meet) is no
/// hole: the plan is the square 4 × 4 = 16 m² it was, less at most
/// the slit's 2e-9 m², and is not refused. Before, the cut through
/// the slit left it in one half and the plan was refused by name.
#[test]
fn a_hole_without_area_is_no_hole_of_the_footprint() {
    let ring = |pts: Vec<(f64, f64)>| geo::LineString::from(pts);
    for slit in [
        vec![(1.0, 1.0), (3.0, 3.0), (2.5, 2.5)],
        vec![(1.0, 2.0), (3.0, 2.0), (1.5, 2.0)],
        // On y = x - 0.998 to 1e-8, on either side of it.
        vec![(1.8225, 0.8245), (2.2472, 1.2492), (2.187, 1.18900001)],
        vec![(1.8225, 0.8245), (2.2472, 1.2492), (2.187, 1.18899999)],
        vec![(1.8225, 0.8245), (2.187, 1.18900001), (2.2472, 1.2492)],
    ] {
        let plan = geo::Polygon::new(
            ring(vec![(0.0, 0.0), (4.0, 0.0), (4.0, 4.0), (0.0, 4.0)]),
            vec![ring(slit.clone())],
        );
        let corners: Vec<Point2> = std::iter::once(plan.exterior())
            .chain(plan.interiors())
            .flat_map(|r| r.0.iter().map(|c| Point2::new(c.x, c.y)))
            .collect();
        let outlines = outlines_of(&geo::MultiPolygon::new(vec![plan]), &corners);
        let area: f64 = outlines.iter().map(|r| signed_area(r).abs()).sum();
        assert!((area - 16.0).abs() <= 1e-9, "{slit:?}: {area}");
    }
}

fn part(overhangs: &[f64]) -> RoofPart {
    RoofPart {
        height: None,
        drawn_to: 0.0,
        name: "A".into(),
        edges: overhangs
            .iter()
            .enumerate()
            .map(|(i, &overhang)| EdgeDef {
                start: Point2::new(i as f64, (i * i) as f64),
                pitch_deg: 30.0,
                eave_height: 3.0,
                overhang,
                half_hip: None,
                breaks: Vec::new(),
                priority: 0,
                direction_rad: None,
                clad: false,
                roof_continues: false,
                source: None,
                material: DEFAULT_MATERIAL,
            })
            .collect(),
    }
}

/// MODEL-024: a lead wall in `without_overhang` names every wall of
/// its group, as edges of the part, turned for a part drawn the other
/// way round; a wall of the group given no overhang is not named.
#[test]
fn left_out_names_every_wall_of_the_group_of_a_lead() {
    // Kernel walls 1, 2 and 4 are one wall to the kernel, lead 1.
    let roof = Roof {
        lead: vec![0, 1, 1, 3, 1, 5],
        without_overhang: vec![1],
        ..Roof::default()
    };
    let p = part(&[0.5, 0.5, 0.3, 0.5, 0.0, 0.5]);
    let w = left_out(&p, false, &roof).expect("walls are named");
    assert_eq!(w.kind, WarningKind::OverhangLeftOut);
    assert_eq!(w.edges, vec![1, 2]);
    assert_eq!(w.value, 0.5);
    // Turned round, kernel wall k is edge 5 - k: walls 1, 2, 4 are
    // edges 4, 3, 1; edge 1 has no overhang here.
    let p = part(&[0.5, 0.0, 0.5, 0.25, 0.4, 0.5]);
    let w = left_out(&p, true, &roof).expect("walls are named");
    assert_eq!(w.edges, vec![3, 4]);
    assert_eq!(w.value, 0.4);
    // Nothing left out, or only walls without an overhang: no notice.
    assert!(left_out(&p, true, &Roof::default()).is_none());
    let p = part(&[0.5, 0.0, 0.0, 0.5, 0.0, 0.5]);
    assert!(left_out(&p, false, &roof).is_none());
    // A wall without its plane under another roof is not one without a roof
    // over its overhang: a warning of its own, for the area lacks it.
    let both = Roof {
        lead: (0..6).collect(),
        without_overhang: vec![0],
        layer_left_out: vec![3],
        ..Roof::default()
    };
    let named = |w: Option<RoofWarning>| w.map(|w| (w.edges, w.value, w.kind));
    assert!(!WarningKind::LayerLeftOut.is_notice());
    assert_eq!(
        named(left_out(&p, false, &both)),
        Some((vec![0], 0.5, WarningKind::OverhangLeftOut))
    );
    assert_eq!(
        named(layer_left_out(&p, false, &both)),
        Some((vec![3], 0.5, WarningKind::LayerLeftOut))
    );
    // A lead out of range names nothing and does not panic.
    let stray = Roof {
        without_overhang: vec![9],
        ..Roof::default()
    };
    assert!(left_out(&p, false, &stray).is_none());
}

/// MODEL-019: a roof without chimneys and openings is, bit for bit, what
/// the join gives with nothing to cut out: a gable house of 12 x 8 m with
/// one dormer, with two, with a lower wing, and with nothing but a window.
#[test]
fn a_roof_with_nothing_cut_out_is_the_roof_with_its_dormers() {
    use crate::model::{Dormer, Project, RoofWindow};
    let edge = |x: f64, y: f64, pitch_deg: f64, eave_height: f64, overhang: f64| EdgeDef {
        start: Point2::new(x, y),
        pitch_deg,
        eave_height,
        overhang,
        half_hip: None,
        breaks: Vec::new(),
        priority: 0,
        direction_rad: None,
        clad: false,
        roof_continues: false,
        source: None,
        material: DEFAULT_MATERIAL,
    };
    let house = |x: f64, y: f64, w: f64, h: f64, z: f64| {
        RoofPart::new(
            "H",
            vec![
                edge(x, y, 35.0, z, 0.5),
                edge(x + w, y, 90.0, z, 0.5),
                edge(x + w, y + h, 35.0, z, 0.5),
                edge(x, y + h, 90.0, z, 0.5),
            ],
        )
    };
    // Its eaves 0.3 m above the roof at its front.
    let dormer = |x: f64, y: f64| {
        let z = 3.0 + (y + 0.5) * 35f64.to_radians().tan() + 0.3;
        Dormer {
            edges: vec![
                edge(x, y + 1.2, 45.0, z, 0.0),
                edge(x, y, 90.0, z, 0.0),
                edge(x + 0.8, y, 45.0, z, 0.0),
            ],
            end: Point2::new(x + 0.8, y + 1.2),
            host_wall: None,
        }
    };
    let mut jobs = Vec::new();
    for (dormers, wing) in [(1, false), (2, false), (0, true), (2, true), (0, false)] {
        let mut p = Project::new("job");
        p.parts.push(house(0.0, 0.0, 12.0, 8.0, 3.0));
        if wing {
            p.parts.push(house(10.0, 2.0, 6.0, 4.0, 2.5));
        }
        for k in 0..dormers {
            p.dormers.push(dormer(2.0 + 2.5 * k as f64, 1.0));
        }
        if dormers == 0 {
            p.windows.push(RoofWindow {
                x: 3.0,
                y: 1.0,
                width: 0.8,
                height: 1.2,
            });
        }
        jobs.push(p);
    }
    for (k, p) in jobs.iter().enumerate() {
        let run = |again: bool| {
            super::joined::JOIN_AGAIN.with(|j| j.set(again));
            let out = super::generate_project(p);
            super::joined::JOIN_AGAIN.with(|j| j.set(false));
            out
        };
        let (reused, joined) = (run(false), run(true));
        assert!(
            reused
                .as_ref()
                .is_ok_and(|g| g.iter().all(|g| !g.faces.is_empty())),
            "job {k}: {reused:?}"
        );
        assert_eq!(format!("{reused:?}"), format!("{joined:?}"), "job {k}");
    }
}

/// Two rooms of 5 x 5 m that meet at the corner (5, 5), as one outline: at
/// 35 degrees with eaves 3 m high and 0.5 m of overhang. `at` is where the
/// outline comes to that corner the second time.
fn bow(at: Point2) -> Vec<Point2> {
    [
        (0., 0.),
        (5., 0.),
        (5., 5.),
        (10., 5.),
        (10., 10.),
        (5., 10.),
    ]
    .into_iter()
    .map(|(x, y)| Point2::new(x, y))
    .chain([at, Point2::new(0., 5.)])
    .collect()
}

fn job_of(outlines: &[Vec<Point2>]) -> crate::model::Project {
    let mut p = crate::examples::find("gable").unwrap().project();
    p.parts = (outlines.iter())
        .map(|pts| {
            let edges = pts
                .iter()
                .map(|&q| crate::edit::plain_edge(q, 35.0, 3.0, 0.5));
            RoofPart::new("A", edges.collect())
        })
        .collect();
    p
}

/// `pts` in one of its eight poses, drawn on counter-clockwise.
fn posed(pts: &[Point2], pose: usize) -> Vec<Point2> {
    let mut out: Vec<Point2> = (pts.iter())
        .map(|&p| {
            let p = if pose >= 4 { Point2::new(-p.x, p.y) } else { p };
            (0..pose % 4).fold(p, |p, _| Point2::new(-p.y, p.x))
        })
        .collect();
    if pose >= 4 {
        out.reverse();
    }
    out
}

/// MODEL-002: an outline that touches itself at one corner is two rooms. By
/// hand: the eave outlines are two squares of 6 x 6 m that share one of
/// 1 x 1 m, so the roof is 71 / cos 35 = 86.675 m2 and its eaves are
/// 2 * 24 - 4 = 44 m long. In the shared square the planes meet in a valley
/// across it, from corner to corner by way of (5, 5), where the two hips that
/// come there end: six hips of 3 √2 m and two of 2.5 √2 m in plan, and √2 m
/// of valley, all falling with tan 35 / √2.
#[test]
fn an_outline_that_touches_itself_at_one_corner_is_two_rooms_in_every_pose() {
    let slope = 35f64.to_radians().tan() / 2f64.sqrt();
    let pitched = |plan: f64| plan * 1f64.hypot(slope);
    for pose in 0..8 {
        for clockwise in [false, true] {
            for first in [0, 2, 3, 6] {
                let mut pts = posed(&bow(Point2::new(5., 5.)), pose);
                if clockwise {
                    pts.reverse();
                }
                pts.rotate_left(first);
                let geos = super::generate_project(&job_of(&[pts])).unwrap();
                let [g] = &geos[..] else {
                    panic!("one building: {}", geos.len());
                };
                let area: f64 = g.faces.iter().map(|f| f.area).sum();
                assert!(
                    (area - 71.0 / 35f64.to_radians().cos()).abs() < 1e-6,
                    "{area}"
                );
                let long = |kind: LineKind| -> f64 {
                    let of = g.lines.iter().filter(|l| l.kind == kind);
                    of.map(RoofLine::length).sum()
                };
                for (kind, by_hand) in [
                    (LineKind::Eave, 44.0),
                    (LineKind::Hip, pitched(23.0 * 2f64.sqrt())),
                    (LineKind::Valley, pitched(2f64.sqrt())),
                ] {
                    assert!(
                        (long(kind) - by_hand).abs() < 1e-6,
                        "{kind:?} {}",
                        long(kind)
                    );
                }
                // One face to a wall, in their order (GEO-011).
                let mut walls: Vec<usize> = g.faces.iter().map(|f| f.edge).collect();
                if clockwise {
                    walls.reverse();
                }
                assert_eq!(walls, (0..8).collect::<Vec<_>>(), "pose {pose}");
                assert!(g.joined_with.is_empty() && g.warnings.is_empty(), "{g:?}");
            }
        }
    }
}

/// The same roof by the calculation pipeline, as the app asks for it.
#[test]
fn the_figures_of_two_rooms_that_meet_at_a_corner_are_those_by_hand() {
    let p = job_of(&[bow(Point2::new(5., 5.))]);
    assert!(p.validate().is_ok(), "{:?}", p.validate());
    let q = { crate::quantities::roof_totals(&p) };
    assert!((q.roof_area - 71.0 / 35f64.to_radians().cos()).abs() < 1e-6);
    assert!((q.eave_length - 44.0).abs() < 1e-6, "{}", q.eave_length);
}

/// MODEL-002: the two corners are one within `DRAWN_EPS` (5 mm). By hand: a
/// corner 3.6 mm off moves no eave by more than that, so the roof stays within
/// 48 m of eaves times 3.6 mm over cos 35, 0.22 m2, of the one that meets.
/// Rooms drawn over each other there by more than `CROSSING_EPS` have walls
/// that cross, which is no valid job
/// (`rooms_drawn_over_each_other_are_a_job_up_to_a_millimetre`).
#[test]
fn an_outline_that_touches_itself_within_drawn_eps_is_two_rooms() {
    let by_hand = 71.0 / 35f64.to_radians().cos();
    let valley = |g: &crate::result::RoofGeometry| -> f64 {
        let of = g.lines.iter().filter(|l| l.kind == LineKind::Valley);
        of.map(RoofLine::length).sum()
    };
    for pose in 0..8 {
        let job = |x: f64, y: f64| job_of(&[posed(&bow(Point2::new(5.0 + x, 5.0 + y)), pose)]);
        for (x, y) in [
            (-0.003, 0.002),
            (-0.001, 0.004),
            (0.0, 0.003),
            (-0.0001, 0.0001),
        ] {
            let geos = super::generate_project(&job(x, y))
                .unwrap_or_else(|e| panic!("pose {pose} {x} {y}: {e}"));
            let area: f64 = geos[0].faces.iter().map(|f| f.area).sum();
            assert!((area - by_hand).abs() < 0.22, "pose {pose} {x} {y}: {area}");
            assert!(
                (valley(&geos[0]) - 1.578).abs() < 0.02,
                "pose {pose} {x} {y}"
            );
        }
        for (x, y) in [(0.003, -0.002), (0.02, -0.02)] {
            assert!(job(x, y).validate().is_err(), "pose {pose} {x} {y}");
        }
    }
}

/// MODEL-002: walls cross where the ends of each lie more than
/// `CROSSING_EPS` (1 mm) on either side of the other's line. The second room's
/// corner drawn over the first by `d` in x and in y lies `d` past the first's
/// two walls there, and their corner `d` past its own two: with 0.9 mm a job
/// and the roof of the rooms that meet, 71 / cos 35 less what 48 m of eaves
/// moved by 1.3 mm take at the most, with 1.1 mm walls that cross.
#[test]
fn rooms_drawn_over_each_other_are_a_job_up_to_a_millimetre() {
    assert_eq!(crate::model::CROSSING_EPS, 1e-3);
    let by_hand = 71.0 / 35f64.to_radians().cos();
    for pose in 0..8 {
        let over = |d: f64| job_of(&[posed(&bow(Point2::new(5.0 + d, 5.0 - d)), pose)]);
        let geos = super::generate_project(&over(0.0009)).unwrap();
        let area: f64 = geos[0].faces.iter().map(|f| f.area).sum();
        assert!((area - by_hand).abs() < 0.076, "pose {pose}: {area}");
        assert!(geos[0].warnings.is_empty(), "{:?}", geos[0].warnings);
        let crossed = over(0.0011);
        assert!(crossed.problems().iter().any(|p| p.code == "walls_cross"));
        assert!(crossed.validate().is_err(), "pose {pose}");
    }
}

/// MODEL-002: eaves of the two rooms no more than `DRAWN_EPS` apart are level:
/// the roof of the one outline, 71 / cos 35 with 44 m of eaves and the valley
/// of the test above. At 2 cm they are eaves apart and each overhang runs under
/// or over the other as far as that room's wall (MODEL-018): of the shared
/// square the rooms' own quarters of 0.5 x 0.5 m are roofed once and the other
/// two twice, 71.5 m2 of plan, and the higher overhang comes through the lower
/// roof over a triangle at (5, 5) of 2 cm / tan 35 = 2.86 cm on two sides.
#[test]
fn rooms_whose_eaves_are_level_as_drawn_meet_in_one_valley() {
    let (cos, tan) = (35f64.to_radians().cos(), 35f64.to_radians().tan());
    let slope = tan / 2f64.sqrt();
    let level = [71.0 / cos, 44.0, 2f64.sqrt() * 1f64.hypot(slope)];
    for pose in 0..8 {
        for (first, second) in [(3.0, 3.0), (3.0, 3.004), (3.004, 3.0), (3.0, 3.02)] {
            let mut p = job_of(&[posed(&bow(Point2::new(5., 5.)), pose)]);
            for e in &mut p.parts[0].edges {
                let mid = e.start.x.abs().max(e.start.y.abs()) > 5.0;
                e.eave_height = if mid { second } else { first };
            }
            // The wall that starts at the shared corner belongs to the room
            // of the corner after it.
            let n = p.parts[0].edges.len();
            for i in 0..n {
                let at = p.parts[0].edges[i].start;
                if at.x.abs() == 5.0 && at.y.abs() == 5.0 {
                    p.parts[0].edges[i].eave_height = p.parts[0].edges[(i + 1) % n].eave_height;
                }
            }
            let geos = super::generate_project(&p).unwrap();
            let long = |kind: LineKind| -> f64 {
                let of = geos[0].lines.iter().filter(|l| l.kind == kind);
                of.map(RoofLine::length).sum()
            };
            let area: f64 = geos[0].faces.iter().map(|f| f.area).sum();
            let name = format!("pose {pose}, eaves {first} and {second}: {area}");
            if second > 3.01 {
                let through = (0.02 / tan).powi(2) / 2.0;
                assert!((area - (71.5 + through) / cos).abs() < 1e-3, "{name}");
                // What the two rooms' overhangs share is no fault of the roof,
                // as it is none of two buildings'.
                let said = generate_project(&p);
                assert!(
                    said[0].warnings.is_empty(),
                    "{name}: {:?}",
                    said[0].warnings
                );
                continue;
            }
            let got = [area, long(LineKind::Eave), long(LineKind::Valley)];
            for (got, by_hand) in got.iter().zip(level) {
                assert!((got - by_hand).abs() < 1e-6, "{name}: {got} for {by_hand}");
            }
            assert!(
                geos[0].warnings.is_empty(),
                "{name}: {:?}",
                geos[0].warnings
            );
        }
    }
}

/// MODEL-002: the eaves at the shared corner are level with the lowest of them.
/// With one room's two walls there 4 mm apart and the other room 5 mm above the
/// lower one all are on that: 71 / cos 35 as by hand above, whatever the digits of
/// the heights say of the 5 mm (8.005 - 8 is more than 0.005 as binary numbers;
/// math review own-core-90, MATH-004). With the other room 8 mm above it is not
/// level with the lower wall, though 4 mm above the other one: it stays apart at
/// both, and the overhangs run through each other over two squares of 0.5 x 0.5 m
/// beside the corner, 71.5 / cos 35 (math review own-core-93, MATH-005: at the wall
/// 4 mm below it had met the other room, 86.98 m²).
#[test]
fn eaves_of_two_rooms_are_level_with_the_lowest_at_the_corner() {
    for pose in 0..8 {
        for (low, up, level) in [(3.0, 0.005, true), (8.0, 0.005, true), (3.0, 0.008, false)] {
            let mut p = job_of(&[posed(&bow(Point2::new(5., 5.)), pose)]);
            let edges = &mut p.parts[0].edges;
            let n = edges.len();
            let shared = |at: Point2| at.x.abs() == 5.0 && at.y.abs() == 5.0;
            let far = |at: Point2| at.x.abs().max(at.y.abs()) > 5.0;
            let starts: Vec<Point2> = edges.iter().map(|e| e.start).collect();
            for i in 0..n {
                let (a, b) = (starts[i], starts[(i + 1) % n]);
                edges[i].eave_height = match () {
                    () if far(a) || far(b) => low + up,
                    () if shared(a) => low + 0.004,
                    () => low,
                };
            }
            let geos = generate_project(&p);
            let area: f64 = geos[0].faces.iter().map(|f| f.area).sum();
            let by_hand = if level { 71.0 } else { 71.5 } / 35f64.to_radians().cos();
            let near = if level { 1e-6 } else { 0.01 };
            let name = format!("pose {pose}, {low} and {up} more: {area}");
            assert!((area - by_hand).abs() < near, "{name}");
            // The overhangs that run through each other as drawn are no fault.
            let over = |w: &&RoofWarning| w.kind == WarningKind::OverlappingFaces;
            let told = geos[0].warnings.iter().filter(over).count();
            assert_eq!(told, 0, "{name}");
        }
    }
}

/// MODEL-018, MODEL-008: three gable houses in a row, 12 m wide, 8, 6 and 6 m deep
/// and 1.2 m apart, 40 degrees, 1 m of overhang, eaves at 3.0, 3.004 and 3.008. The
/// last one is not level with the lowest, though 4 mm above the one beside it: the
/// first two meet in a gutter over the strip of 0.8 m their overhangs share, and
/// the last two run under each other there. 14 x (10 + 8 + 8 - 0.8) / cos 40; with
/// all three at one height two such strips are gone, with the last at 3.02 one (math
/// review own-core-93, MATH-005: each two of them had been asked by themselves).
#[test]
fn eaves_of_buildings_in_a_row_are_level_with_the_lowest_of_them() {
    let row = |at: [f64; 3], pose: usize| {
        let deep = [(0.0, 8.0), (9.2, 15.2), (16.4, 22.4)];
        let houses = deep.map(|(y0, y1)| {
            let c = [(0.0, y0), (12.0, y0), (12.0, y1), (0.0, y1)];
            posed(&c.map(|(x, y)| Point2::new(x, y)), pose)
        });
        let mut p = job_of(&houses);
        for (part, z) in p.parts.iter_mut().zip(at) {
            let n = part.edges.len();
            for i in 0..n {
                let long = part.edges[i].start.distance(part.edges[(i + 1) % n].start);
                part.edges[i].eave_height = z;
                part.edges[i].overhang = 1.0;
                part.edges[i].pitch_deg = if long > 11.0 { 40.0 } else { 90.0 };
            }
        }
        let geos = generate_project(&p);
        geos.iter()
            .flat_map(|g| &g.faces)
            .map(|f| f.area)
            .sum::<f64>()
    };
    for pose in 0..8 {
        for (at, gutters) in [
            ([3.0, 3.0, 3.0], 2.0),
            ([3.0, 3.004, 3.005], 2.0),
            ([3.0, 3.004, 3.008], 1.0),
            ([3.008, 3.004, 3.0], 1.0),
            ([3.0, 3.004, 3.02], 1.0),
        ] {
            let by_hand = 14.0 * (26.0 - 0.8 * gutters) / 40f64.to_radians().cos();
            let area = row(at, pose);
            assert!(
                (area - by_hand).abs() < 1e-6,
                "pose {pose}, {at:?}: {area} for {by_hand}"
            );
        }
    }
}

/// MODEL-018, GEO-010: two overhangs from level eaves that cross meet in one
/// valley, also as far as the steeper one comes in over the walls of the other
/// (math review own-core-90, MATH-008). The rooms of the tests above with 50 or 70
/// degrees on the second one's walls and an overhang `o`: by hand every point of
/// the two eave outlines has one roof, `2 (5 + 2 o)² - (2 o)²` m² of plan. The
/// second room's overhang lay over the first room's roof as well, by 0.0268 m² at
/// 50 degrees and 0.5 m, 0.996 at 70 and 1.5, and nothing said so. The valley
/// runs from each corner `(5 + o, 5 - o)` of the shared square straight to
/// `(s, s)`, where `(5 + o - s) tan 35 = (s - 5 + o) tan b`.
#[test]
fn a_steeper_rooms_overhang_from_a_level_eave_meets_the_other_roof_once() {
    for (pitch, o) in [(50.0, 0.5), (70.0, 0.5), (70.0, 1.5)] {
        for pose in 0..8 {
            for up in [0.0, 0.004] {
                let mut p = job_of(&[posed(&bow(Point2::new(5., 5.)), pose)]);
                let edges = &mut p.parts[0].edges;
                let n = edges.len();
                let far = |at: Point2| at.x.abs().max(at.y.abs()) > 5.0;
                let starts: Vec<Point2> = edges.iter().map(|e| e.start).collect();
                for i in 0..n {
                    edges[i].overhang = o;
                    if far(starts[i]) || far(starts[(i + 1) % n]) {
                        edges[i].eave_height += up;
                        edges[i].pitch_deg = pitch;
                    }
                }
                let geos = generate_project(&p);
                let name = format!("{pitch} degrees, {o} m, pose {pose}, {up}");
                assert!(geos[0].error.is_none(), "{name}: {:?}", geos[0].error);
                let plan = |f: &crate::result::RoofFace| f.area * f.pitch_deg.to_radians().cos();
                let got: f64 = geos[0].faces.iter().map(plan).sum();
                let by_hand = 2.0 * (5.0 + 2.0 * o).powi(2) - (2.0 * o).powi(2);
                assert!((got - by_hand).abs() < 1e-6, "{name}: {got} for {by_hand}");
                // Two eaves of the shared square are lost to each room.
                let long = |kind: LineKind| -> f64 {
                    let of = geos[0].lines.iter().filter(|l| l.kind == kind);
                    of.map(RoofLine::length).sum()
                };
                let eaves = 8.0 * (5.0 + 2.0 * o) - 8.0 * o;
                let got = long(LineKind::Eave);
                assert!((got - eaves).abs() < 1e-6, "{name}: {got} for {eaves}");
                let (a, b) = (35f64.to_radians().tan(), f64::to_radians(pitch).tan());
                let s = 5.0 - o + 2.0 * o * a / (a + b);
                // From the corner (5 + o, 5 - o) of the eaves to (s, s), twice.
                let valley = 2.0 * (5.0 + o - s).hypot(s - 5.0 + o).hypot((5.0 + o - s) * a);
                let got = long(LineKind::Valley);
                assert!((got - valley).abs() < 1e-6, "{name}: {got} for {valley}");
            }
        }
    }
}

/// GEO-010, MODEL-002: faces of two rooms that pass through each other are told
/// but where their eaves are apart (math review own-core-90, MATH-008). The faces
/// are those of the two rooms with eaves 2 cm apart and 1.5 m of overhang, whose
/// overhangs run through each other as drawn; said to be the roof of rooms with
/// eaves 4 mm apart, which have one roof over a point, they are a fault.
#[test]
fn faces_of_two_rooms_through_each_other_are_told_where_their_eaves_are_level() {
    let rooms = |up: f64| {
        let mut p = job_of(&[bow(Point2::new(5., 5.))]);
        let edges = &mut p.parts[0].edges;
        let far = |at: Point2| at.x.max(at.y) > 5.0;
        let n = edges.len();
        let starts: Vec<Point2> = edges.iter().map(|e| e.start).collect();
        for i in 0..n {
            edges[i].overhang = 1.5;
            if far(starts[i]) || far(starts[(i + 1) % n]) {
                edges[i].eave_height += up;
            }
        }
        p
    };
    let geos = generate_project(&rooms(0.02));
    let told = |up: f64| {
        let said = crate::check::check(&rooms(up).parts, &geos);
        let over = |w: &&RoofWarning| w.kind == WarningKind::OverlappingFaces;
        said[0].iter().filter(over).count()
    };
    assert_eq!([0.02, 0.006, 0.004, 0.0].map(told), [0, 0, 1, 1]);
}

/// MODEL-002: walls that run along each other, a corner that touches the
/// middle of a wall and rooms that meet at two corners stay refused.
#[test]
fn an_outline_that_touches_itself_elsewhere_stays_refused() {
    let along = [
        (0., 0.),
        (5., 0.),
        (5., 5.),
        (10., 5.),
        (10., 10.),
        (5., 10.),
        (5., 4.),
        (0., 4.),
    ];
    let on_a_wall = [
        (0., 0.),
        (12., 0.),
        (12., 8.),
        (8., 8.),
        (6., 0.),
        (4., 8.),
        (0., 8.),
    ];
    let two_corners = [
        (0., 0.),
        (5., 0.),
        (5., 5.),
        (10., 5.),
        (10., 10.),
        (5., 10.),
        (5., 5.),
        (2., 7.),
        (0., 5.),
        (-3., 5.),
        (-3., 9.),
        (-6., 9.),
        (-6., 4.),
        (0., 5.),
    ];
    for (name, pts) in [
        ("along", &along[..]),
        ("on a wall", &on_a_wall),
        ("two corners", &two_corners),
    ] {
        let pts: Vec<Point2> = pts.iter().map(|&(x, y)| Point2::new(x, y)).collect();
        for pose in 0..8 {
            let got = super::generate_project(&job_of(&[posed(&pts, pose)]));
            assert!(got.is_err(), "{name}, pose {pose}");
        }
    }
}

/// The roof of two rooms is one building's: its windows stand in the order of
/// the job on the faces they lie on, and the building beside it is named by its
/// number in the job.
#[test]
fn two_rooms_are_one_building_to_its_windows_and_neighbours() {
    let beside = [(9., 6.), (14., 6.), (14., 9.), (9., 9.)];
    let beside: Vec<Point2> = beside.iter().map(|&(x, y)| Point2::new(x, y)).collect();
    let mut p = job_of(&[bow(Point2::new(5., 5.)), beside]);
    // On the roofs over the walls 4 (in line x = 10 is wall 3), 0 and 5.
    for (x, y) in [(7.5, 9.8), (2.5, 0.2), (5.2, 7.5)] {
        p.windows.push(crate::model::RoofWindow {
            x,
            y,
            width: 0.4,
            height: 0.5,
        });
    }
    let geos = super::generate_project(&p).unwrap();
    let g = &geos[0];
    let under: Vec<usize> = g.window_cuts.iter().map(|w| g.faces[w.face].edge).collect();
    assert_eq!(under, [4, 0, 5]);
    for w in &g.window_cuts {
        assert!((g.faces[w.face].deducted - 0.2).abs() < 1e-9);
    }
    assert_eq!(
        (&g.joined_with[..], &geos[1].joined_with[..]),
        (&[1][..], &[0][..])
    );
}

/// INP-007: in a building of two rooms the window past its face is named, not
/// one of its size in the other room, whichever stands first. One of 0.4 x 0.5 m lies
/// wholly on the plane of wall 0; the other lies in the other room under its
/// peak (7.5, 7.5), partly past the hips.
#[test]
fn a_window_past_its_face_is_named_in_a_building_of_two_rooms() {
    let (past, whole) = ((7.3, 7.2), (2.3, 0.2));
    for (places, named) in [([past, whole], 0), ([whole, past], 1)] {
        let mut p = job_of(&[bow(Point2::new(5., 5.))]);
        p.windows = (places.iter())
            .map(|&(x, y)| crate::model::RoofWindow {
                x,
                y,
                width: 0.4,
                height: 0.5,
            })
            .collect();
        let geos = crate::calc::generate_project(&p);
        let told: Vec<_> = (geos[0].warnings.iter())
            .filter(|w| w.kind == WarningKind::WindowPastFace)
            .map(|w| w.item)
            .collect();
        assert_eq!(told, [Some(named)], "{places:?}");
    }
}

/// GEO-005: what a face of the second room is short of for a window is told
/// of that face. Two windows of 6 x 5 m lie over all of wall 0's plane, a
/// triangle of `3 · 3 / cos 35` = 10.987 m²: the first takes it, the second
/// finds nothing, and the windows are larger by 60 m² less the plane.
#[test]
fn a_window_too_large_for_the_second_room_is_told_of_its_own_face() {
    let mut p = job_of(&[bow(Point2::new(5., 5.))]);
    p.windows = vec![
        crate::model::RoofWindow {
            x: -0.5,
            y: -0.5,
            width: 6.0,
            height: 5.0,
        };
        2
    ];
    let geos = crate::calc::generate_project(&p);
    let told: Vec<_> = (geos[0].warnings.iter())
        .filter(|w| w.kind == WarningKind::CutExceedsFace)
        .collect();
    assert_eq!(told.len(), 1, "{told:?}");
    assert_eq!(told[0].edges, [0]);
    let over = 60.0 - 9.0 / 35f64.to_radians().cos();
    assert!((told[0].value - over).abs() < 1e-6, "{told:?}, not {over}");
}
