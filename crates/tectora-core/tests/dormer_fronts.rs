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
