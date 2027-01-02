//! `INP-007`: where the front of a dormer stands. Without a direction one
//! that starts off the roof looks straight out of the nearest eave wall; no
//! edit puts a front corner under the roof, as across a valley. The roofs have
//! 40 degrees, eaves at 3 m and no overhang.

use tectora_core::calc::generate_project;
use tectora_core::commands::{check_dormer, check_dormer_edit};
use tectora_core::edit::dormers::{
    DormerKind, DormerParams, HostSlope, build_dormer, default_angle, default_params, host_roof,
    host_slope_in, reshaped, section,
};
use tectora_core::edit::plain_edge;
use tectora_core::geom::Point2;
use tectora_core::model::{PitchBreak, Project, RoofPart};
use tectora_core::notices::input_notices;

/// A building with the corners `at`, turned by `turn` degrees, each wall with
/// its pitch.
fn building(at: &[(f64, f64, f64)], turn: f64) -> RoofPart {
    let (sin, cos) = turn.to_radians().sin_cos();
    let mm = |v: f64| (v * 1000.0).round() / 1000.0;
    let walls = at.iter().map(|&(x, y, pitch)| {
        let q = Point2::new(mm(x * cos - y * sin), mm(x * sin + y * cos));
        plain_edge(q, pitch, 3.0, 0.0)
    });
    RoofPart::new("House", walls.collect())
}

fn job(parts: Vec<RoofPart>) -> Project {
    let mut p = Project::new("House");
    p.parts = parts;
    p
}

/// 12 x 8 m, its short walls of `ends` degrees: 90 a gable roof, 40 a hip one.
fn house(ends: f64) -> RoofPart {
    building(
        &[
            (0., 0., 40.),
            (12., 0., ends),
            (12., 8., 40.),
            (0., 8., ends),
        ],
        0.0,
    )
}

/// The house and a wing 5 m wide in front of it: its valley runs from (3, 0)
/// to (5.5, 2.5).
fn with_wing() -> Project {
    let wing = [(3., -5., 90.), (8., -5., 40.), (8., 4., 90.), (3., 4., 40.)];
    job(vec![house(90.0), building(&wing, 0.0)])
}

/// An L with a valley from its inner corner (6, 6) to (3, 3).
fn angled() -> Project {
    let at = [
        (0., 0.),
        (12., 0.),
        (12., 6.),
        (6., 6.),
        (6., 12.),
        (0., 12.),
    ];
    job(vec![building(&at.map(|(x, y)| (x, y, 40.0)), 0.0)])
}

/// A dormer 2 m wide whose front wall is `wall` m high at its middle.
fn dormer(p: &Project, kind: DormerKind, at: (f64, f64), deg: f64, wall: f64) -> DormerParams {
    let mut d = default_params(kind, Point2::new(at.0, at.1), deg.to_radians(), 0.0);
    let host = host_slope_in(&host_roof(p), &d).expect("on the roof");
    d.eave_height = ((host.height + wall) * 1000.0).round() / 1000.0;
    d
}

fn with(p: &Project, d: &DormerParams) -> Project {
    let mut p = p.clone();
    p.dormers = vec![build_dormer(d)];
    p
}

/// DORM-02: the front from x = 2.9 to 4.9 at 1 m from the eave has its middle
/// on the house, at 3.839 m, and 0.9 m of it on the wing, whose roof is
/// 3 + 1.9 tan 40° = 4.594 m high over the corner.
#[test]
fn a_dormer_with_a_front_corner_under_the_roof_is_refused() {
    for kind in [DormerKind::Gable, DormerKind::Shed, DormerKind::Hip] {
        let p = with_wing();
        let d = dormer(&p, kind, (2.9, 1.0), 0.0, 0.1);
        let e = check_dormer(&with(&p, &d), 0).unwrap_err();
        assert_eq!(e.code, "dormer_below_roof", "{kind:?}");
        assert!(e.detail.contains("4.594"), "{kind:?}: {}", e.detail);
        // Clear of the valley it stands.
        let d = dormer(&p, kind, (0.9, 1.0), 0.0, 0.1);
        check_dormer(&with(&p, &d), 0).unwrap();
        // The other corner, over the valley of one building: 3 + 1.5 tan 40°.
        let p = angled();
        let d = dormer(&p, kind, (6.5, 5.0), 180.0, 0.1);
        let e = check_dormer(&with(&p, &d), 0).unwrap_err();
        assert_eq!(e.code, "dormer_below_roof", "{kind:?}");
        assert!(e.detail.contains("4.259"), "{kind:?}: {}", e.detail);
    }
}

/// On one face both corners are as high over the roof as the middle, and past
/// a hip or beside a gable the roof falls or ends: nothing is refused there.
#[test]
fn a_front_on_a_plain_face_or_across_a_hip_is_taken() {
    for kind in [DormerKind::Gable, DormerKind::Shed, DormerKind::Hip] {
        for wall in [0.0, 0.1, 1.0] {
            let gable = job(vec![house(90.0)]);
            for x in [0.0, 5.0, 10.0] {
                let d = dormer(&gable, kind, (x, 1.0), 0.0, wall);
                check_dormer(&with(&gable, &d), 0).unwrap();
            }
            // The hip runs from (0, 0) to (4, 4).
            let hip = job(vec![house(40.0)]);
            let d = dormer(&hip, kind, (1.5, 2.0), 0.0, wall);
            check_dormer(&with(&hip, &d), 0).unwrap();
        }
    }
}

/// Turned on one face, its uphill corner goes under that same face: no valley,
/// and taken as before (1 sin 15° tan 40° = 0.217 m over a wall of 0.1 m).
#[test]
fn a_front_turned_on_one_face_is_taken() {
    let p = job(vec![house(90.0)]);
    for deg in [-15.0, 15.0] {
        let d = dormer(&p, DormerKind::Gable, (5.0, 1.5), deg, 0.1);
        check_dormer(&with(&p, &d), 0).unwrap();
    }
}

/// Starts 1 mm apart whose corner stands beside the edge where two faces of one
/// convex roof meet: no roof lies higher over it than the face the middle stands
/// on, so none is refused, whichever face is a centimetre behind the corner.
fn all_taken(p: &Project, like: &DormerParams, starts: impl Iterator<Item = (f64, f64)>) {
    let geos = host_roof(p);
    let mut bad = Vec::new();
    for (x, y) in starts {
        let mut d = like.clone();
        d.start = Point2::new(x, y);
        d.eave_height += host_slope_in(&geos, &d).unwrap().height;
        d.eave_height = (d.eave_height * 1000.0).round() / 1000.0;
        if let Err(e) = check_dormer(&with(p, &d), 0) {
            bad.push((x, y, e.code, e.detail));
        }
    }
    assert!(bad.is_empty(), "{}: {:?}", bad.len(), bad.first());
}

/// DORM-02, regression: 60 degrees up to 5 m, then 25. The front is turned by 3
/// degrees on the steep face; its end corner lies there too, 9 mm from the break.
#[test]
fn a_turned_front_beside_a_pitch_break_is_taken() {
    let at = [(0., 0., 60.), (12., 0., 90.), (12., 8., 60.), (0., 8., 90.)];
    let mut house = building(&at, 0.0);
    for (i, e) in house.edges.iter_mut().enumerate() {
        e.overhang = 0.5;
        if i % 2 == 0 {
            e.breaks.push(PitchBreak {
                height: 5.0,
                pitch_deg: 25.0,
            });
        }
    }
    let p = job(vec![house]);
    let angle = f64::to_radians(183.01);
    for wall in [0.0, 0.1] {
        let mut d = default_params(DormerKind::Gable, Point2::new(0.0, 0.0), angle, wall);
        d.width = 1.44;
        all_taken(
            &p,
            &d,
            (0..31).map(|k| (5.977, 7.415 + 0.001 * f64::from(k))),
        );
    }
}

/// DORM-02, regression: a hip between 60 and 30 degrees, at x = 3 in the line
/// of the front; the left corner stands on the steep face, nothing is buried.
#[test]
fn a_front_corner_beside_an_unequal_hip_is_taken() {
    let at = [(0., 0., 60.), (12., 0., 30.), (12., 8., 60.), (0., 8., 30.)];
    let p = job(vec![building(&at, 0.0)]);
    for kind in [DormerKind::Gable, DormerKind::Shed] {
        for wall in [0.0, 0.005] {
            let d = default_params(kind, Point2::new(0.0, 0.0), 0.0, wall);
            all_taken(&p, &d, (0..41).map(|k| (2.99 + 0.001 * f64::from(k), 1.0)));
        }
    }
}

/// CODE-001: 25 degrees, and 50 from 3.8 m up, on one wall. The uphill corner of
/// a front turned by 20 degrees lies under the steep stretch: that is the
/// dormer's own face turned, as on a plain one, so it is taken and not told.
#[test]
fn a_front_turned_over_a_concave_pitch_break_is_taken() {
    let at = [(0., 0., 25.), (10., 0., 90.), (10., 8., 25.), (0., 8., 90.)];
    let mut house = building(&at, 0.0);
    for i in [0, 2] {
        house.edges[i].breaks.push(PitchBreak {
            height: 3.8,
            pitch_deg: 50.0,
        });
    }
    let p = job(vec![house]);
    for (deg, wall) in [(20.0, 0.3), (20.0, 0.1), (-20.0, 0.1), (40.0, 0.3)] {
        let there = with(&p, &dormer(&p, DormerKind::Gable, (4.0, 1.3), deg, wall));
        check_dormer(&there, 0).unwrap_or_else(|e| panic!("{deg} {wall}: {}", e.detail));
        let told = input_notices(&there, &generate_project(&there));
        assert!(
            told.iter().all(|n| n.kind != "dormer_below_roof"),
            "{deg} {wall}"
        );
    }
}

/// A corner exactly on the wall of a higher building without an overhang, or a
/// rounding past it, stands beside that roof, not under it.
#[test]
fn a_front_that_ends_at_a_higher_building_is_taken() {
    let mut tall = building(
        &[
            (12., 0., 90.),
            (20., 0., 40.),
            (20., 8., 90.),
            (12., 8., 40.),
        ],
        0.0,
    );
    tall.edges.iter_mut().for_each(|e| e.eave_height = 6.0);
    let p = job(vec![house(90.0), tall]);
    for x in [9.999, 10.0, 10.001] {
        let d = dormer(&p, DormerKind::Gable, (x, 1.0), 0.0, 1.0);
        check_dormer(&with(&p, &d), 0).unwrap_or_else(|e| panic!("{x}: {}", e.detail));
    }
}

/// DORM-02, regression: the corner is at 4.839 m and a house 3 m higher beside
/// it has its overhang over it, 1.4 m up. That house does not stand there, so
/// its roof is no valley: nothing is refused nor told, added, edited or moved.
#[test]
fn a_front_corner_under_a_neighbours_overhang_is_taken() {
    for (ends, sides) in [(40.0, 90.0), (90.0, 40.0)] {
        for overhang in [0.5, 1.0] {
            let at = [
                (12., 0., sides),
                (20., 0., ends),
                (20., 8., sides),
                (12., 8., ends),
            ];
            let mut tall = building(&at, 0.0);
            for e in &mut tall.edges {
                (e.eave_height, e.overhang) = (6.0, overhang);
            }
            let p = job(vec![house(90.0), tall]);
            let d = dormer(&p, DormerKind::Gable, (9.8, 1.0), 0.0, 1.0);
            let there = with(&p, &d);
            check_dormer(&there, 0).unwrap_or_else(|e| panic!("{}", e.detail));
            let notices = input_notices(&there, &generate_project(&there));
            assert!(notices.iter().all(|n| n.kind != "dormer_below_roof"));
            let mut before = d.clone();
            before.start.x = 5.0;
            check_dormer_edit(Some(&with(&p, &before)), &there, 0)
                .unwrap_or_else(|e| panic!("moved: {}", e.detail));
        }
    }
}

/// Refused as new, and told once where it is stored.
fn refused_and_told(p: &Project, d: &DormerParams, by: f64, at: &str) {
    let there = with(p, d);
    let e = check_dormer(&there, 0).expect_err(at);
    assert_eq!(e.code, "dormer_below_roof", "{at}");
    assert!(
        e.detail.contains("under another roof"),
        "{at}: {}",
        e.detail
    );
    let told: Vec<f64> = (input_notices(&there, &generate_project(&there)).iter())
        .filter(|n| n.kind == "dormer_below_roof")
        .map(|n| n.value)
        .collect();
    assert!(
        matches!(told[..], [v] if (v - by).abs() < 3e-3),
        "{at}: {told:?}"
    );
}

/// With an overhang of 0.5 m each: 40 degrees over the front, and a wing of 60
/// whose wall stands at x = 3 and its eave at 2.5. The valley comes out of that
/// strip, so the corner at x = 2.99 lies under the wing's roof though not within
/// its walls: 0.49 tan 60° = 0.849 m over the eaves, for 0.6 tan 40° = 0.503 at
/// y = 0.1, and 0.3 tan 40° = 0.252 where the front stands out over the eave.
/// Drawn as one outline or as two buildings it is the same roof.
#[test]
fn a_front_corner_under_a_wings_overhang_past_the_valley_is_refused() {
    let over = |mut b: RoofPart| {
        b.edges.iter_mut().for_each(|e| e.overhang = 0.5);
        b
    };
    let one = [
        (0., 0., 40.),
        (3., 0., 60.),
        (3., -5., 90.),
        (8., -5., 60.),
        (8., 0., 40.),
        (12., 0., 90.),
        (12., 8., 40.),
        (0., 8., 90.),
    ];
    let wing = [(3., -5., 90.), (8., -5., 60.), (8., 4., 90.), (3., 4., 60.)];
    let one = job(vec![over(building(&one, 0.0))]);
    let two = job(vec![over(house(90.0)), over(building(&wing, 0.0))]);
    for (p, drawn) in [(&one, "one outline"), (&two, "two buildings")] {
        for (y, by) in [(0.1, 0.345), (-0.2, 0.597)] {
            let d = dormer(p, DormerKind::Gable, (0.99, y), 0.0, 0.0);
            refused_and_told(p, &d, by, &format!("{drawn}, y = {y}"));
            // Before the valley it stands.
            let d = dormer(p, DormerKind::Gable, (0.4, y), 0.0, 0.0);
            check_dormer(&with(p, &d), 0).unwrap_or_else(|e| panic!("{drawn} {y}: {}", e.detail));
        }
    }
}

/// The middle of the front stands on the valley line itself, where the faces of
/// both walls lie, and the front square to it: each corner is on a face of its
/// own, 0.7 tan 40° = 0.587 m over the middle.
#[test]
fn a_front_with_its_middle_on_the_valley_line_is_refused() {
    let p = angled();
    let mut d = default_params(
        DormerKind::Gable,
        Point2::new(5.7, 4.3),
        f64::to_radians(135.0),
        0.0,
    );
    d.width = 1.4 * f64::sqrt(2.0);
    let host = host_slope_in(&host_roof(&p), &d).unwrap();
    d.eave_height = (host.height * 1000.0).round() / 1000.0;
    refused_and_told(&p, &d, 0.587, "on the line");
}

/// A crossing wing of 40 degrees with its eave at 3.6 m: up to y = 0.215 that eave
/// hangs in the air over the house's roof, from there on the two meet in a valley.
/// At y = 0.5 the corner lies 0.49 tan 40° + 0.6 - 1 tan 40° = 0.172 m under it.
#[test]
fn a_wing_with_a_higher_eave_counts_from_where_its_valley_starts() {
    let wing = [(3., -5., 90.), (8., -5., 40.), (8., 4., 90.), (3., 4., 40.)];
    let mut parts = vec![house(90.0), building(&wing, 0.0)];
    for (b, eave) in parts.iter_mut().zip([3.0, 3.6]) {
        for e in &mut b.edges {
            (e.eave_height, e.overhang) = (eave, 0.5);
        }
    }
    let p = job(parts);
    let d = dormer(&p, DormerKind::Gable, (0.99, 0.1), 0.0, 0.0);
    check_dormer(&with(&p, &d), 0).unwrap_or_else(|e| panic!("{}", e.detail));
    let d = dormer(&p, DormerKind::Gable, (0.99, 0.5), 0.0, 0.0);
    refused_and_told(&p, &d, 0.172, "y = 0.5");
}

/// The same over the inner corner (6, 6) of an L, the front 0.2 m out over the
/// eave of its wall.
#[test]
fn a_front_out_over_the_eave_of_an_l_is_refused_past_the_valley() {
    let at = [
        (0., 0., 40.),
        (12., 0., 40.),
        (12., 6., 40.),
        (6., 6., 60.),
        (6., 12., 40.),
        (0., 12., 40.),
    ];
    let mut l = building(&at, 0.0);
    l.edges.iter_mut().for_each(|e| e.overhang = 0.5);
    let p = job(vec![l]);
    let d = dormer(&p, DormerKind::Gable, (8.01, 6.2), 180.0, 0.0);
    refused_and_told(&p, &d, 0.597, "L");
}

/// A building with an overhang of 0.5 m whose walls (corner, pitch, eave height)
/// have eaves of their own, turned by `turn` degrees.
fn uneven(at: &[(f64, f64, f64, f64)], turn: f64) -> Project {
    let plain: Vec<_> = at.iter().map(|&(x, y, pitch, _)| (x, y, pitch)).collect();
    let mut b = building(&plain, turn);
    for (e, &(.., eave)) in b.edges.iter_mut().zip(at) {
        (e.eave_height, e.overhang) = (eave, 0.5);
    }
    job(vec![b])
}

/// A gable dormer 2 m wide without a front wall, started at `at` and turned
/// with its building.
fn turned_with(p: &Project, at: (f64, f64), deg: f64, turn: f64) -> DormerParams {
    let (sin, cos) = turn.to_radians().sin_cos();
    let (x, y) = at;
    let at = (x * cos - y * sin, x * sin + y * cos);
    dormer(p, DormerKind::Gable, at, deg + turn, 0.0)
}

/// N-1: the house and its wing in ONE outline, the wing's eave higher. The
/// calculation keeps the strip of the house's face under the wing's overhang
/// there too, and the wing's roof comes down onto it: a valley. At y = 0.5 with 60
/// degrees from 3.3 m: 0.3 + 0.49 tan 60° - 1 tan 40° = 0.310 m. Where the
/// wing's eave still hangs in the air over the house the front is taken.
#[test]
fn a_wing_of_the_same_outline_with_a_higher_eave_is_judged() {
    let house = |pitch: f64, eave: f64, turn: f64| {
        let at = [
            (0., 0., 40., 3.),
            (3., 0., pitch, eave),
            (3., -5., 90., 3.),
            (8., -5., pitch, eave),
            (8., 0., 40., 3.),
            (12., 0., 90., 3.),
            (12., 8., 40., 3.),
            (0., 8., 90., 3.),
        ];
        uneven(&at, turn)
    };
    for turn in [0.0, 33.0] {
        for (pitch, eave, y, by) in [
            (60.0, 3.3, 0.5, 0.310),
            (40.0, 3.6, 0.5, 0.172),
            (40.0, 3.6, 0.25, 0.382),
        ] {
            let p = house(pitch, eave, turn);
            let d = turned_with(&p, (0.99, y), 0.0, turn);
            refused_and_told(&p, &d, by, &format!("{pitch} {eave} {y}, turned {turn}"));
        }
        let p = house(40.0, 3.6, turn);
        let d = turned_with(&p, (0.99, 0.1), 0.0, turn);
        check_dormer(&with(&p, &d), 0).unwrap_or_else(|e| panic!("{turn}: {}", e.detail));
    }
}

/// N-1: an L whose arm has its eave at 3.5 m: 0.5 + 0.49 tan 40° - 0.75 tan 40° =
/// 0.282 m.
#[test]
fn an_l_with_an_arm_of_a_higher_eave_is_judged() {
    let at = [
        (0., 0., 40., 3.),
        (12., 0., 90., 3.),
        (12., 6., 40., 3.),
        (6., 6., 40., 3.5),
        (6., 12., 90., 3.),
        (0., 12., 40., 3.5),
    ];
    for turn in [0.0, 33.0] {
        let p = uneven(&at, turn);
        let d = turned_with(&p, (8.01, 5.75), 180.0, turn);
        refused_and_told(&p, &d, 0.282, &format!("turned {turn}"));
    }
}

/// A hip house from x = 12 whose eave is at 6 m, with an overhang of 0.5 m.
fn taller_from(x: f64) -> RoofPart {
    let at = [(x, 0., 40.), (20., 0., 40.), (20., 8., 40.), (x, 8., 40.)];
    let mut b = building(&at, 0.0);
    for e in &mut b.edges {
        (e.eave_height, e.overhang) = (6.0, 0.5);
    }
    b
}

fn taken_and_not_told(before: Option<&Project>, there: &Project, at: &str) {
    check_dormer_edit(before, there, 0).unwrap_or_else(|e| panic!("{at}: {}", e.detail));
    let told = input_notices(there, &generate_project(there));
    assert!(told.iter().all(|n| n.kind != "dormer_below_roof"), "{at}");
}

/// N-2: the corner is past the hip, off the dormer's own face, and the taller
/// house beside it has its overhang 1.24 m over the dormer's eave.
#[test]
fn a_corner_past_a_hip_under_a_neighbours_overhang_is_taken() {
    let p = job(vec![house(40.0), taller_from(12.0)]);
    let geos = host_roof(&p);
    for width in [1.9, 2.0] {
        let mut d = default_params(DormerKind::Gable, Point2::new(9.6, 1.0), 0.0, 4.84);
        d.width = width;
        d.angle = default_angle((&p.parts, &geos), &d);
        assert_eq!(d.angle, 0.0);
        let there = with(&p, &d);
        taken_and_not_told(None, &there, &format!("{width}"));
        d.start.x += 0.1;
        taken_and_not_told(Some(&there), &with(&p, &d), &format!("{width}, moved"));
    }
}

/// N-2: a corner up to 2 cm past its own verge, which is allowed (`INP-006`), has
/// only the taller house's overhang over it.
#[test]
fn a_corner_past_its_verge_under_a_neighbours_overhang_is_taken() {
    let p = job(vec![house(90.0), taller_from(12.1)]);
    for past in [0.0, 0.005, 0.01, 0.015, 0.019] {
        let d = dormer(&p, DormerKind::Gable, (10.0 + past, 1.0), 0.0, 1.0);
        taken_and_not_told(None, &with(&p, &d), &format!("{past}"));
    }
}

/// P-1: the wing's eave hangs in the air over the house, but not over the dormer:
/// its front wall goes up through the wing's roof. At y = 0.1 the wall stands on
/// 3 + 0.6 tan 40° = 3.503 m, and 0.49 m inside the wing's eave the wing's roof is
/// at 3.6 + 0.49 tan 60° = 4.449 m. In one outline and as two buildings.
#[test]
fn a_front_wall_up_through_a_wings_overhang_is_refused() {
    let one = |pitch: f64, eave: f64| {
        vec![
            (0., 0., 40., 3.),
            (3., 0., pitch, eave),
            (3., -5., 90., 3.),
            (8., -5., pitch, eave),
            (8., 0., 40., 3.),
            (12., 0., 90., 3.),
            (12., 8., 40., 3.),
            (0., 8., 90., 3.),
        ]
    };
    let house = [
        (0., 0., 40., 3.),
        (12., 0., 90., 3.),
        (12., 8., 40., 3.),
        (0., 8., 90., 3.),
    ];
    let wing = |pitch: f64, eave: f64| {
        [
            (3., -5., 90., eave),
            (8., -5., pitch, eave),
            (8., 4., 90., eave),
            (3., 4., pitch, eave),
        ]
    };
    for (pitch, eave, wall, by) in [
        (60.0, 3.6, 0.3, 0.646),
        (40.0, 3.6, 0.3, 0.208),
        (60.0, 3.6, 0.1, 0.846),
        (40.0, 4.0, 0.5, 0.408),
    ] {
        for turn in [0.0_f64, 33.0] {
            let (sin, cos) = turn.to_radians().sin_cos();
            let start = (0.99 * cos - 0.1 * sin, 0.99 * sin + 0.1 * cos);
            let mut two = uneven(&house, turn);
            two.parts
                .extend(uneven(&wing(pitch, eave), turn).parts.into_iter().take(1));
            for (drawn, p) in [
                ("one outline", uneven(&one(pitch, eave), turn)),
                ("two buildings", two),
            ] {
                let d = dormer(&p, DormerKind::Gable, start, turn, wall);
                let at = format!("{drawn}, {pitch} {eave} {wall}, turned {turn}");
                refused_and_told(&p, &d, by, &at);
            }
        }
    }
}

/// N-3: a front along the edge of a taller house's overhang, which covers it to
/// its middle and further, 2 m over the dormer's eave.
#[test]
fn a_front_all_along_under_an_overhang_high_above_it_is_taken() {
    let p = job(vec![house(40.0), taller_from(12.0)]);
    for x in [11.49, 11.5, 11.505, 11.509] {
        let mut d = dormer(&p, DormerKind::Gable, (x, 3.0), 90.0, 0.0);
        d.width = 1.5;
        let host = host_slope_in(&host_roof(&p), &d).unwrap();
        d.eave_height = ((host.height + 0.5) * 1000.0).round() / 1000.0;
        taken_and_not_told(None, &with(&p, &d), &format!("{x}"));
    }
}

/// The house with its front wall curved inwards from x = 2 to 10: 12 walls on a
/// circle of 5 m round (6, -3), 8.855 degrees between two, their corners stored
/// to millimetres. One of them is at (6, 2).
fn curved() -> Project {
    let mm = |v: f64| (v * 1000.0).round() / 1000.0;
    let mut at = vec![(0., 8., 40.), (0., 0., 40.), (2., 0., 40.)];
    at.extend((1..12).map(|k| {
        let a = (143.13 - (143.13 - 36.87) * f64::from(k) / 12.0).to_radians();
        (mm(6.0 + 5.0 * a.cos()), mm(-3.0 + 5.0 * a.sin()), 40.)
    }));
    at.extend([(10., 0., 40.), (12., 0., 40.), (12., 8., 40.)]);
    job(vec![building(&at, 0.0)])
}

/// R2A-06: straight across the seam of two facets the corners of a front `w` wide
/// lie w / 2 sin 4.43° tan 40° under them: 1.6 cm for 0.5 m, 3.9 cm for 1.2 m.
#[test]
fn a_front_across_the_seam_of_a_curved_wall_is_taken() {
    let p = curved();
    for w in [0.5, 0.8, 1.2] {
        for (k, kind) in [(6.0, DormerKind::Pointed), (4.0, DormerKind::Gable)] {
            let a = f64::to_radians(143.13 - (143.13 - 36.87) * k / 12.0);
            let (r, along) = (6.2, a - std::f64::consts::FRAC_PI_2);
            let start = Point2::new(
                6.0 + r * a.cos() - w / 2.0 * along.cos(),
                -3.0 + r * a.sin() - w / 2.0 * along.sin(),
            );
            let mut d = default_params(kind, start, along, 0.0);
            d.width = w;
            let host = host_slope_in(&host_roof(&p), &d).unwrap();
            d.eave_height = (host.height * 1000.0).round() / 1000.0;
            let there = with(&p, &d);
            check_dormer(&there, 0).unwrap_or_else(|e| panic!("{w} {k}: {}", e.detail));
            let told = input_notices(&there, &generate_project(&there));
            assert!(
                told.iter().all(|n| n.kind != "dormer_below_roof"),
                "{w} {k}"
            );
        }
    }
}

/// R2A-06: 2 m wide and along one of the facets, one corner lies 25 cm under the
/// roof of the wall: refused on a curve as anywhere.
#[test]
fn a_front_deep_under_a_curved_wall_is_refused() {
    let p = curved();
    let mut d = default_params(DormerKind::Pointed, Point2::new(5.0, 3.0), 0.0, 0.0);
    let geos = host_roof(&p);
    d.angle = default_angle((&p.parts, &geos), &d);
    let host = host_slope_in(&geos, &d).unwrap();
    d.eave_height = (host.height * 1000.0).round() / 1000.0;
    refused_and_told(&p, &d, 0.252, "2 m");
}

/// N-2, the other side: two houses of 40 degrees with one eave, 0.5 m of overhang
/// each, meet in an L, their eaves at (6.5, 6.5). A front on the one that passes
/// that point a few millimetres outside leaves both roofs there for a moment: the
/// roof of the other comes down all the same. Its corner at y = 6.05 lies 0.45 m
/// behind that one's eave, the middle 0.7 m and more behind its own.
#[test]
fn a_front_that_cuts_the_corner_of_two_eaves_is_under_the_other_roof() {
    let house = |x: f64, y: f64| {
        let at = [(0., 0., 40.), (x, 0., 40.), (x, y, 40.), (0., y, 40.)];
        let mut house = building(&at, 0.0);
        for e in &mut house.edges {
            e.overhang = 0.5;
        }
        house
    };
    let p = job(vec![house(12.0, 6.0), house(6.0, 12.0)]);
    for turned in [15.0_f64, 25.0, 40.0] {
        // Up to 2 cm of it may stand beside the roof.
        for outside in [-0.005, 0.001, 0.005, 0.006, 0.008, 0.01, 0.013] {
            let angle = (90.0 + turned).to_radians();
            let back = (6.5 - 6.05) / angle.sin();
            let start = Point2::new(6.5 + outside - back * angle.cos(), 6.05);
            let mut d = default_params(DormerKind::Gable, start, angle, 0.0);
            d.width = 2.4;
            let host = host_slope_in(&host_roof(&p), &d).unwrap();
            d.eave_height = (host.height * 1000.0).round() / 1000.0;
            let at = format!("{turned} {outside}");
            let e = check_dormer(&with(&p, &d), 0).expect_err(&at);
            assert_eq!(e.code, "dormer_below_roof", "{at}");
            assert!(e.detail.contains("another roof"), "{at}: {}", e.detail);
        }
    }
}

/// The house of [`curved`] with its arc in 17 walls of 0.545 m, 6.25 degrees
/// between two.
fn finely_curved() -> Project {
    let mm = |v: f64| (v * 1000.0).round() / 1000.0;
    let mut at = vec![(0., 8., 40.), (0., 0., 40.), (2., 0., 40.)];
    at.extend((1..17).map(|k| {
        let a = (143.13 - (143.13 - 36.87) * f64::from(k) / 17.0).to_radians();
        (mm(6.0 + 5.0 * a.cos()), mm(-3.0 + 5.0 * a.sin()), 40.)
    }));
    at.extend([(10., 0., 40.), (12., 0., 40.), (12., 8., 40.)]);
    job(vec![building(&at, 0.0)])
}

/// A gable dormer `w` wide, 0.3 m behind the seam in the middle of that arc and
/// straight across it, its eave on the roof.
fn across_a_fine_seam(p: &Project, w: f64) -> DormerParams {
    let a = f64::to_radians(143.13 - (143.13 - 36.87) * 8.0 / 17.0);
    let (r, along) = (5.3, a - std::f64::consts::FRAC_PI_2);
    let start = Point2::new(
        6.0 + r * a.cos() - w / 2.0 * along.cos(),
        -3.0 + r * a.sin() - w / 2.0 * along.sin(),
    );
    let mut d = default_params(DormerKind::Gable, start, along, 0.0);
    d.width = w;
    let host = host_slope_in(&host_roof(p), &d).unwrap();
    d.eave_height = (host.height * 1000.0).round() / 1000.0;
    d
}

/// L-2: on facets of 0.545 m a front of 1.2 m ends 3.0 cm under the second facet
/// from its middle on, one of 1.4 m 4.3 cm: no more of a valley than the first.
#[test]
fn a_front_that_reaches_the_second_facet_of_a_curved_wall_is_taken() {
    let p = finely_curved();
    for w in [1.2, 1.4] {
        let there = with(&p, &across_a_fine_seam(&p, w));
        taken_and_not_told(None, &there, &format!("{w}"));
    }
}

/// L-2: one that lies deeper than 5 cm there is refused as before: 2.2 m wide,
/// (0.578 sin 3.1° + 0.522 sin 9.4°) tan 40° = 9.8 cm.
#[test]
fn a_front_deep_under_the_second_facet_of_a_curved_wall_is_refused() {
    let p = finely_curved();
    refused_and_told(&p, &across_a_fine_seam(&p, 2.2), 0.098, "2.2 m");
}

/// R2A-06: an inner corner of two straight walls that turns as little is a valley:
/// 0.6 sin 4.43° tan 40° = 3.9 cm under the other wall's roof is refused.
#[test]
fn a_front_across_a_blunt_inner_corner_is_refused() {
    let at = [
        (0., 0., 40.),
        (6., 0.465, 40.),
        (12., 0., 40.),
        (12., 8., 40.),
        (0., 8., 40.),
    ];
    let p = job(vec![building(&at, 0.0)]);
    let mut d = default_params(DormerKind::Gable, Point2::new(5.4, 1.5), 0.0, 0.0);
    d.width = 1.2;
    let host = host_slope_in(&host_roof(&p), &d).unwrap();
    d.eave_height = (host.height * 1000.0).round() / 1000.0;
    refused_and_told(&p, &d, 0.039, "two walls");
}

/// A stored dormer across a valley stays, is told and may be edited, only not
/// further under the roof.
#[test]
fn a_stored_dormer_with_a_corner_under_the_roof_stays_editable() {
    let p = with_wing();
    let d = dormer(&p, DormerKind::Gable, (2.9, 1.0), 0.0, 0.1);
    let stored = with(&p, &d);
    let told: Vec<f64> = (input_notices(&stored, &generate_project(&stored)).iter())
        .filter(|n| n.kind == "dormer_below_roof")
        .map(|n| n.value)
        .collect();
    assert!(
        matches!(told[..], [by] if (by - 0.655).abs() < 2e-3),
        "{told:?}"
    );
    let edit = |change: fn(&mut DormerParams)| {
        let mut d = d.clone();
        change(&mut d);
        check_dormer_edit(Some(&stored), &with(&p, &d), 0).map_err(|e| e.code)
    };
    assert_eq!(edit(|d| d.material = 2), Ok(()));
    assert_eq!(edit(|d| d.eave_height += 0.2), Ok(()));
    assert_eq!(edit(|d| d.start.x -= 0.2), Ok(()));
    assert_eq!(edit(|d| d.width = 2.15), Err("dormer_below_roof"));
    assert_eq!(edit(|d| d.eave_height -= 0.05), Err("dormer_below_roof"));
}

/// DORM-01: a start in front of the eave, or beside a gable, takes the
/// direction of the nearest eave wall, never a turn that brings the front onto
/// the roof.
#[test]
fn a_dormer_that_starts_off_the_roof_looks_out_of_the_nearest_eave_wall() {
    let at = [(0., 0., 40.), (12., 0., 90.), (12., 8., 40.), (0., 8., 90.)];
    for turn in [0.0_f64, 33.0, 137.0] {
        let p = job(vec![building(&at, turn)]);
        let geos = host_roof(&p);
        let (sin, cos) = turn.to_radians().sin_cos();
        for (x, y, deg) in [
            (5.0, -0.02, 0.0),
            (5.0, -0.1, 0.0),
            (5.0, -0.5, 0.0),
            (5.0, -0.9, 0.0),
            (5.0, -3.0, 0.0),
            (7.0, 8.5, 180.0),
            (-0.5, 1.0, 0.0),
            (12.3, 7.0, 180.0),
        ] {
            let start = Point2::new(x * cos - y * sin, x * sin + y * cos);
            let d = default_params(DormerKind::Gable, start, 0.0, 4.0);
            let got = default_angle((&p.parts, &geos), &d);
            let off = got - f64::to_radians(turn + deg);
            assert!(
                off.sin().abs() < 1e-3 && off.cos() > 0.0,
                "{turn} {x} {y}: {got}"
            );
        }
    }
}

/// R2A-01: the start lies on the roof, the middle of the straight front beside
/// it, past the verge, the corner of a hip roof or of an L. The direction stays
/// the straight one, and the dormer is refused as with that direction given.
#[test]
fn a_front_whose_middle_lies_beside_the_roof_is_not_turned() {
    for turn in [0.0_f64, 33.0] {
        let gable = [(0., 0., 40.), (12., 0., 90.), (12., 8., 40.), (0., 8., 90.)];
        let hip = gable.map(|(x, y, _)| (x, y, 40.0));
        let (sin, cos) = turn.to_radians().sin_cos();
        for (at, (x, y), deg) in [
            (gable, (11.0, 2.0), 0.0),
            (gable, (0.3, 6.2), 180.0),
            (hip, (0.5, 0.6), -90.0),
            (hip, (11.4, 0.5), 0.0),
        ] {
            let p = job(vec![building(&at, turn)]);
            let start = Point2::new(x * cos - y * sin, x * sin + y * cos);
            let mut d = default_params(DormerKind::Gable, start, 0.0, 6.0);
            d.width = 2.2;
            let got = default_angle((&p.parts, &host_roof(&p)), &d);
            let off = got - f64::to_radians(turn + deg);
            assert!(
                off.sin().abs() < 1e-3 && off.cos() > 0.0,
                "{turn} {x} {y}: {}",
                got.to_degrees()
            );
            d.angle = got;
            check_dormer(&with(&p, &d), 0).unwrap_err();
        }
    }
}

/// DORM-06: another number of segments sets another cheek pitch; the front
/// wall stays and the eave follows, as with a kind or a pitch.
#[test]
fn another_number_of_segments_keeps_the_front_wall() {
    let p = job(vec![house(90.0)]);
    let geos = host_roof(&p);
    let mut was = dormer(&p, DormerKind::Round, (5.0, 1.0), 0.0, 1.0);
    was.side_overhang = 0.5;
    let host: HostSlope = host_slope_in(&geos, &was).unwrap();
    let wall = |d: &DormerParams| section(d, host).wall_height;
    for segments in [2, 3, 8] {
        let asked = DormerParams {
            segments,
            ..was.clone()
        };
        assert!((wall(&asked) - wall(&was)).abs() > 2e-3, "{segments}");
        let now = reshaped((&p, &geos), &was, &asked, false);
        assert_eq!(now.segments, segments);
        assert!((wall(&now) - wall(&was)).abs() < 1e-3, "{segments}");
    }
}

/// MODEL-R1-02: on walls of 30 degrees with a break to 50 at exactly the eave
/// height the roof is that of plain walls of 50 (`MODEL-006`), and so are a
/// dormer's figures on it and the answer to it.
#[test]
fn a_dormer_on_a_wall_with_a_break_at_the_eave_is_as_on_the_steeper_wall() {
    for overhang in [0.0, 0.5] {
        let house = |pitch: f64| {
            let at = [
                (0., 0., pitch),
                (10., 0., 90.),
                (10., 8., pitch),
                (0., 8., 90.),
            ];
            let mut house = building(&at, 0.0);
            for e in &mut house.edges {
                e.overhang = overhang;
            }
            job(vec![house])
        };
        let (mut broken, plain) = (house(30.0), house(50.0));
        for e in [0, 2] {
            let e = &mut broken.parts[0].edges[e];
            e.breaks = vec![tectora_core::model::PitchBreak {
                height: e.eave_height,
                pitch_deg: 50.0,
            }];
        }
        for kind in [DormerKind::Gable, DormerKind::Shed, DormerKind::Hip] {
            // Taken, too low when turned, too low and too high.
            for (angle, eave) in [(0.0, 4.5), (0.3, 4.0), (0.0, 3.2), (0.0, 12.0)] {
                let mut d = default_params(kind, Point2::new(3.0, 1.0), angle, eave);
                d.width = 1.5;
                let seen = |p: &Project| {
                    let host = host_slope_in(&host_roof(p), &d).unwrap();
                    let answer = check_dormer(&with(p, &d), 0);
                    (
                        tectora_core::edit::dormers::section(&d, host),
                        answer.map_err(|e| (e.code, e.detail)),
                    )
                };
                let at = format!("{kind:?} {angle} {eave}, overhang {overhang}");
                assert_eq!(seen(&broken), seen(&plain), "{at}");
            }
        }
    }
}
