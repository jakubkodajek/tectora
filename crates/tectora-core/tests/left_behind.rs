//! `INP-007`, what an edit leaves behind: a dormer on a roof made flat, a
//! tower and hand-drawn items without their building, the walls of an outline
//! given anew and the objects of a deleted dormer.
//!
//! The house is the one of `special_roofs.rs`: 10 x 8 m, eaves over the walls
//! 0 and 2, gables over 1 and 3, 0.5 m of overhang.

use tectora_core::check::{RoofWarning, WarningKind as K, job_warnings};
use tectora_core::commands;
use tectora_core::edit::check_written;
use tectora_core::edit::dormers::{DormerKind, build_dormer, default_params};
use tectora_core::edit::outline::keep_walls;
use tectora_core::edit::plain_edge;
use tectora_core::edit::transform::removed_with_dormers;
use tectora_core::geom::Point2;
use tectora_core::model::{Chimney, ManualFace, ManualLine, Project, RoofPart, RoofWindow};
use tectora_core::quantities::{RoofCoverage, roof_totals};
use tectora_core::tower::Tower;

fn building(x: f64, y: f64, w: f64, d: f64, eave: f64, overhang: f64) -> RoofPart {
    let e = |x, y, pitch| plain_edge(Point2::new(x, y), pitch, eave, overhang);
    RoofPart::new(
        "House",
        vec![
            e(x, y, 35.0),
            e(x + w, y, 90.0),
            e(x + w, y + d, 35.0),
            e(x, y + d, 90.0),
        ],
    )
}

fn house() -> Project {
    let mut p = Project::new("House");
    p.parts.push(building(0.0, 0.0, 10.0, 8.0, 3.0, 0.5));
    p
}

fn flat(mut p: Project) -> Project {
    p.flat_roof = true;
    p
}

fn block(x: f64, y: f64, w: f64, d: f64, height: f64) -> Chimney {
    let at = |x, y| Point2::new(x, y);
    Chimney {
        corners: vec![at(x, y), at(x + w, y), at(x + w, y + d), at(x, y + d)],
        height,
    }
}

fn dormer(p: &mut Project, x: f64) {
    let d = default_params(DormerKind::Gable, Point2::new(x, 1.0), 0.0, 5.0);
    p.dormers.push(build_dormer(&d));
}

fn line(a: [f64; 3], b: [f64; 3], code: &str) -> ManualLine {
    ManualLine {
        a,
        b,
        code: code.into(),
        length: None,
        label: String::new(),
    }
}

fn face(x: f64, y: f64, w: f64, d: f64, pitch_deg: f64) -> ManualFace {
    ManualFace {
        points: block(x, y, w, d, 0.0).corners,
        pitch_deg,
        label: String::new(),
    }
}

/// Every warning of the job with its building.
fn warned(p: &Project) -> Vec<(usize, RoofWarning)> {
    let geos = tectora_core::calc::generate_project(p);
    (geos.iter().enumerate())
        .flat_map(|(i, g)| g.warnings.iter().map(move |w| (i, w.clone())))
        .collect()
}

fn kinds(p: &Project) -> Vec<K> {
    warned(p).iter().map(|(_, w)| w.kind).collect()
}

/// The one warning of the job.
fn only(p: &Project) -> RoofWarning {
    let all = warned(p);
    assert_eq!(all.len(), 1, "{all:?}");
    all[0].1.clone()
}

fn near(got: f64, want: f64) {
    assert!((got - want).abs() < 0.006, "{got} for {want}");
}

/// The refusal of the change on each of the two routes of the core.
fn refused(before: &Project, after: &Project) -> String {
    let e = check_written(Some(before), after).expect_err("refused");
    assert_eq!(e.code, "not_buildable");
    let save = commands::check_write(Some(before), after).expect_err("the save refuses it too");
    assert_eq!((save.code, &save.detail), (e.code, &e.detail));
    e.detail
}

/// The house without overhangs, moved `x` m along.
fn hall(x: f64) -> RoofPart {
    building(x, 0.0, 10.0, 8.0, 3.0, 0.0)
}

/// SEQ-03: a porch face 7 m off a house shortened, or alone after its house
/// was deleted.
#[test]
fn hand_drawn_items_without_a_building_are_told_once() {
    let mut p = house();
    // 3.5 x 2 m, 4.03 m across, beside the wall: at the house.
    p.manual_faces.push(face(10.5, 2.0, 3.5, 2.0, 20.0));
    assert_eq!(kinds(&p), []);
    // 4 m off the eaves it still may be a porch's, 5 m off it is not.
    p.manual_faces[0] = face(14.5, 2.0, 3.5, 2.0, 20.0);
    assert_eq!(kinds(&p), []);
    p.manual_faces[0] = face(15.5, 2.0, 3.5, 2.0, 20.0);
    p.manual_lines
        .push(line([15.5, 2.0, 3.0], [19.0, 2.0, 3.0], "T"));
    // One of a code that counts nowhere is a note in the plan.
    p.manual_lines
        .insert(0, line([25.5, 2.0, 3.0], [26.0, 2.0, 3.0], "M"));
    let w = only(&p);
    assert_eq!(
        (w.kind, w.value, w.face, w.line),
        (K::ManualWithoutBuilding, 2.0, Some(0), Some(1))
    );
    assert!(!w.kind.is_notice());
    // A job of hand-drawn items alone may be meant (`calc_cli.rs`).
    p.parts.clear();
    assert_eq!(job_warnings(&p, &[]), []);
    // One fact is told once: over 1 km away a face has its notice.
    let mut far = house();
    far.manual_faces.push(face(5000.0, 0.0, 3.0, 3.0, 20.0));
    assert_eq!(kinds(&far), [K::UnusualFaceSize]);
}

/// SEQ-04: the tower stays where it was when the house gets shorter, and the
/// job says so.
#[test]
fn a_tower_left_by_its_building_is_told() {
    let mut p = house();
    p.towers
        .push(Tower::pyramid(Point2::new(10.0, 4.0), 3.0, 7.5, 2.0));
    assert_eq!(kinds(&p), []);
    p.parts[0] = building(0.0, 0.0, 5.0, 8.0, 3.0, 0.5);
    let w = only(&p);
    assert_eq!(
        (w.kind, w.towers.as_slice()),
        (K::TowerWithoutBuilding, &[0][..])
    );
    near(w.value, 3.5);
    assert!(!w.kind.is_notice());
    assert_eq!(p.towers.len(), 1);
    // At the wall, under the eaves, and round the whole house it is at it.
    for (x, width) in [(6.5, 3.0), (7.0, 3.0), (2.5, 30.0)] {
        p.towers[0] = Tower::pyramid(Point2::new(x, 4.0), width, 17.5, 2.0);
        assert!(!kinds(&p).contains(&K::TowerWithoutBuilding), "{x}");
    }
    // Far off, or in a job of its own, it stands free (`MODEL-019`).
    let free = |x: f64| Tower::pyramid(Point2::new(x, 4.0), 3.0, 7.5, 2.0);
    p.towers[0] = free(26.4);
    assert_eq!(kinds(&p), [K::TowerWithoutBuilding]);
    p.towers[0] = free(26.6);
    assert_eq!(kinds(&p), []);
    p.parts.clear();
    assert_eq!(job_warnings(&p, &[]), []);
}

/// An item at a building the calculation leaves out is not without one.
#[test]
fn a_building_with_a_problem_still_has_what_stands_at_it() {
    let mut p = house();
    let mut bad = building(40.0, 0.0, 10.0, 8.0, 3.0, 0.5);
    bad.edges[0].pitch_deg = 0.0;
    p.parts.push(bad);
    p.towers
        .push(Tower::pyramid(Point2::new(45.0, 4.0), 2.0, 7.5, 2.0));
    p.manual_faces.push(face(51.0, 2.0, 3.0, 2.0, 20.0));
    let told = kinds(&p);
    assert!(!told.contains(&K::TowerWithoutBuilding), "{told:?}");
    assert!(!told.contains(&K::ManualWithoutBuilding), "{told:?}");
}

/// SEQ-07: a stored line of -500 m and faces of 89.99 and 120 degrees open,
/// count nothing and make the job partial.
#[test]
fn a_stored_value_no_hand_drawn_item_has_is_a_problem() {
    let sound = house();
    let bare = roof_totals(&sound);
    let mut p = sound.clone();
    p.manual_lines.push(ManualLine {
        length: Some(-500.0),
        ..line([0.0, 20.0, 3.0], [4.0, 20.0, 3.0], "F")
    });
    p.manual_faces.push(face(0.0, 8.5, 10.0, 10.0, 89.99));
    p.manual_faces.push(face(10.5, 0.0, 10.0, 10.0, 120.0));
    let codes: Vec<_> = (p.problems().iter())
        .map(|q| (serde_json::to_value(q.item).unwrap(), q.index, q.code))
        .collect();
    assert_eq!(
        codes,
        [
            ("manual_line".into(), 0, "line_length"),
            ("manual_face".into(), 0, "face_pitch"),
            ("manual_face".into(), 1, "face_pitch"),
        ]
    );
    let now = roof_totals(&p);
    assert_eq!(now.roof_area, bare.roof_area);
    assert_eq!(now.ridge_length, bare.ridge_length);
    assert_eq!(RoofCoverage::of(&sound, 0), RoofCoverage::Complete);
    assert_eq!(RoofCoverage::of(&p, 0), RoofCoverage::Partial);
    // It is read, moved and edited beside, and no write adds one.
    let back = Project::from_json(&p.to_json().unwrap()).unwrap();
    assert_eq!(back, p);
    let mut moved = p.clone();
    moved.manual_lines[0].a[0] += 1.0;
    moved.manual_lines[0].b[0] += 1.0;
    moved.manual_faces[0]
        .points
        .iter_mut()
        .for_each(|q| q.x += 1.0);
    moved.name = "Other".into();
    assert_eq!(check_written(Some(&p), &moved), Ok(()));
    assert_eq!(check_written(Some(&p), &sound), Ok(()));
    let e = refused(&sound, &p);
    assert!(e.starts_with("line_length: hand-drawn line 0: "), "{e}");
    let mut worse = sound.clone();
    worse.manual_faces.push(face(20.0, 0.0, 3.0, 3.0, 120.0));
    let e = refused(&sound, &worse);
    assert!(e.starts_with("face_pitch: hand-drawn face 0: "), "{e}");
}

/// A job with dormers made flat keeps them, says so
/// and leaves them out.
#[test]
fn a_dormer_on_a_roof_made_flat_is_kept_and_told() {
    let mut p = house();
    dormer(&mut p, 1.0);
    dormer(&mut p, 6.0);
    let made = flat(p.clone());
    assert_eq!(check_written(Some(&p), &made), Ok(()));
    let w: Vec<_> = warned(&made).into_iter().map(|(_, w)| w).collect();
    let told: Vec<_> = w.iter().map(|w| (w.kind, w.dormer)).collect();
    assert_eq!(
        told,
        [(K::FlatRoofDormer, Some(0)), (K::FlatRoofDormer, Some(1))]
    );
    assert_eq!(roof_totals(&made).roof_area, 99.0);
    // Deleted one by one, and pitched again they are roofs again.
    let mut one = made.clone();
    one.dormers.remove(0);
    assert_eq!(check_written(Some(&made), &one), Ok(()));
    assert_eq!(check_written(Some(&made), &p), Ok(()));
}

/// SEQ-16: the same corners from another one, or the other way round.
#[test]
fn an_outline_given_from_another_corner_keeps_its_walls() {
    let old = hall(0.0);
    let pitch_of = |part: &RoofPart, a: (f64, f64), b: (f64, f64)| {
        let o = part.outline();
        let at = |p: Point2, q: (f64, f64)| p.distance(Point2::new(q.0, q.1)) < 1e-6;
        (0..o.len())
            .find(|&i| {
                let (s, e) = (o[i], o[(i + 1) % o.len()]);
                (at(s, a) && at(e, b)) || (at(s, b) && at(e, a))
            })
            .map(|i| part.edges[i].pitch_deg)
            .unwrap()
    };
    let given = |points: &[(f64, f64)], fresh: f64| {
        let mut new = RoofPart::new("House", Vec::new());
        // By number, as the tool reads them.
        for (i, &(x, y)) in points.iter().enumerate() {
            let mut e = (old.edges.get(i).cloned())
                .unwrap_or_else(|| plain_edge(Point2::new(x, y), fresh, 3.0, 0.0));
            e.start = Point2::new(x, y);
            new.edges.push(e);
        }
        new.normalize_ccw();
        keep_walls(
            &old,
            &mut new,
            &plain_edge(Point2::new(0.0, 0.0), fresh, 3.0, 0.0),
        );
        new
    };
    let (a, b, c, d) = ((0.0, 0.0), (10.0, 0.0), (10.0, 8.0), (0.0, 8.0));
    for order in [
        [a, b, c, d],
        [b, c, d, a],
        [a, d, c, b],
        [b, a, d, c],
        [d, c, b, a],
    ] {
        let n = given(&order, 12.0);
        assert_eq!(
            [
                pitch_of(&n, a, b),
                pitch_of(&n, b, c),
                pitch_of(&n, c, d),
                pitch_of(&n, d, a)
            ],
            [35.0, 90.0, 35.0, 90.0],
            "{order:?}"
        );
    }
    // One corner moved, from another start.
    let e = (12.0, 9.0);
    let n = given(&[d, a, b, e], 12.0);
    assert_eq!(
        [
            pitch_of(&n, a, b),
            pitch_of(&n, b, e),
            pitch_of(&n, e, d),
            pitch_of(&n, d, a)
        ],
        [35.0, 90.0, 35.0, 90.0]
    );
    // One corner more: the wall it stands on is split, the others keep theirs.
    let f = (10.0, 4.0);
    let n = given(&[d, a, b, f, c], 12.0);
    assert_eq!(
        [
            pitch_of(&n, a, b),
            pitch_of(&n, b, f),
            pitch_of(&n, f, c),
            pitch_of(&n, c, d),
            pitch_of(&n, d, a)
        ],
        [35.0, 90.0, 12.0, 35.0, 90.0]
    );
    // Every corner another: by number, as before.
    let n = given(&[(20.0, 0.0), (26.0, 0.0), (26.0, 5.0), (20.0, 5.0)], 12.0);
    let pitches: Vec<f64> = n.edges.iter().map(|e| e.pitch_deg).collect();
    assert_eq!(pitches, [35.0, 90.0, 35.0, 90.0]);
}

/// A house of 12 x 10 m with a wide dormer and, on the dormer's own roof, a
/// window and a chimney; another window lies on the house.
fn with_a_dormer_that_holds_things() -> Project {
    let mut p = Project::new("House");
    p.parts.push(building(0.0, 0.0, 12.0, 10.0, 3.0, 0.5));
    let mut d = default_params(DormerKind::Gable, Point2::new(4.0, 0.5), 0.0, 4.5);
    d.width = 4.0;
    p.dormers.push(build_dormer(&d));
    p.windows.push(RoofWindow {
        x: 1.0,
        y: 2.0,
        width: 0.5,
        height: 0.5,
    });
    p.windows.push(RoofWindow {
        x: 4.6,
        y: 1.2,
        width: 0.5,
        height: 0.5,
    });
    p.chimneys.push(block(6.6, 1.0, 0.4, 0.4, 8.0));
    p
}

/// SEQ-17: they belong to the dormer (`INP-005`) and go with it.
#[test]
fn what_lies_on_a_dormer_goes_with_it() {
    let p = with_a_dormer_that_holds_things();
    let gone = removed_with_dormers(&p, &[0]).unwrap();
    assert_eq!(
        (gone.windows.as_slice(), gone.chimneys.as_slice()),
        (&[1][..], &[0][..])
    );
    assert!(gone.dormers.is_empty() && gone.roof_openings.is_empty());
    let said = commands::removed_with_dormer(&p, 0).unwrap();
    assert_eq!(said["removed"]["windows"], serde_json::json!([1]));
    let e = commands::removed_with_dormer(&p, 3).unwrap_err();
    assert_eq!(e.code, "refused");
    // On a flat roof the dormer has no roof of its own.
    let level = flat(p.clone());
    assert_eq!(
        removed_with_dormers(&level, &[0]).unwrap(),
        Default::default()
    );
}
