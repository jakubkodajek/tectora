//! `INP-007`, what an edit leaves behind: a dormer on a roof made flat, a
//! tower and hand-drawn items without their building, the walls of an outline
//! given anew and the objects of a deleted dormer.
//!
//! The house is the one of `special_roofs.rs`: 10 x 8 m, eaves over the walls
//! 0 and 2, gables over 1 and 3, 0.5 m of overhang.

use tectora_core::check::{RoofWarning, WarningKind as K, job_warnings, lines_off_roof};
use tectora_core::commands::{self, RestoredObjects};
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
        material: 1,
    }
}

fn face(x: f64, y: f64, w: f64, d: f64, pitch_deg: f64) -> ManualFace {
    ManualFace {
        points: block(x, y, w, d, 0.0).corners,
        pitch_deg,
        label: String::new(),
        material: 1,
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
    // A job of hand-drawn items alone may be meant (`calc_cli.rs`): only the
    // notice that a hand-drawn face is no modelled roof (`PROD-011`).
    p.parts.clear();
    let alone = serde_json::to_value(job_warnings(&p, &[])).unwrap();
    assert_eq!(
        alone,
        serde_json::json!([{ "kind": "manual_only", "value": 1.0, "face": 0 }])
    );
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

/// How far off the roof the hand-drawn line lies after the edit from `was` to
/// `p`, m; the job itself says nothing of it.
fn off_roof(was: &Project, p: &Project) -> Option<f64> {
    let roof = tectora_core::calc::generate_project;
    let off = lines_off_roof(was, &roof(was), p, &roof(p));
    assert!(off.len() <= 1 && off.iter().all(|l| l.line == 0), "{off:?}");
    off.first().map(|l| l.value)
}

fn tan(deg: f64) -> f64 {
    deg.to_radians().tan()
}

/// The house with a valley drawn up its lower slope, from the wall to 3 m in.
fn with_a_valley() -> Project {
    let mut p = house();
    let z = |y: f64| 3.0 + (y + 0.5) * tan(35.0);
    p.manual_lines
        .push(line([2.0, 0.0, z(0.0)], [5.0, 3.0, z(3.0)], "K"));
    p
}

/// GEO-012: a line that lay on the roof and no longer does after an edit of
/// its walls is told once, and no figure changes for it.
#[test]
fn a_line_the_roof_moved_away_from_is_told() {
    let was = with_a_valley();
    let off_roof = |p: &Project| off_roof(&was, p);
    assert_eq!(off_roof(&was), None);
    let with = |change: &dyn Fn(&mut RoofPart)| {
        let mut p = was.clone();
        change(&mut p.parts[0]);
        assert_eq!(check_written(Some(&was), &p), Ok(()));
        p
    };
    // The pitch: the farther end counts.
    let flatter = with(&|b| {
        for e in [0, 2] {
            b.edges[e].pitch_deg = 20.0;
        }
    });
    near(off_roof(&flatter).unwrap(), 3.5 * (tan(35.0) - tan(20.0)));
    assert_eq!(flatter.manual_lines, was.manual_lines);
    // The eave, either side of 5 cm.
    let raised = |by: f64| {
        with(&move |b| {
            for e in &mut b.edges {
                e.eave_height += by;
            }
        })
    };
    assert_eq!(off_roof(&raised(0.05)), None);
    near(off_roof(&raised(0.06)).unwrap(), 0.06);
    near(off_roof(&raised(-1.0)).unwrap(), 1.0);
    // The outline: the wall moved 1 m out, so the slope lies higher.
    let wider = with(&|b| {
        for e in [0, 1] {
            b.edges[e].start.y -= 1.0;
        }
    });
    near(off_roof(&wider).unwrap(), tan(35.0));
    // Only the end that is still over the roof is looked at.
    let shorter = with(&|b| {
        for e in [1, 2] {
            b.edges[e].start.x = 3.0;
        }
    });
    assert_eq!(off_roof(&shorter), None);
    // A roof made flat.
    let level = flat(was.clone());
    near(off_roof(&level).unwrap(), 3.5 * tan(35.0));
}

/// Each skip of the notice.
#[test]
fn a_line_that_did_not_lie_on_the_roof_is_not_told() {
    let told = |change: &dyn Fn(&mut Project)| {
        let mut was = with_a_valley();
        change(&mut was);
        let mut p = was.clone();
        for e in &mut p.parts[0].edges {
            e.eave_height += 1.0;
        }
        off_roof(&was, &p)
    };
    near(told(&|_| {}).unwrap(), 1.0);
    // An auxiliary line counts nothing, a typed length whatever the ends.
    assert_eq!(told(&|p| p.manual_lines[0].code = "M".into()), None);
    assert_eq!(told(&|p| p.manual_lines[0].length = Some(4.0)), None);
    // Drawn over the roof, or in plan alone.
    assert_eq!(
        told(&|p| {
            let l = &mut p.manual_lines[0];
            (l.a[2], l.b[2]) = (9.0, 9.0);
        }),
        None
    );
    assert_eq!(
        told(&|p| {
            let l = &mut p.manual_lines[0];
            (l.a[2], l.b[2]) = (0.0, 0.0);
        }),
        None
    );
    // Beside the roof.
    assert_eq!(
        told(&|p| {
            let l = &mut p.manual_lines[0];
            (l.a[0], l.b[0]) = (12.0, 15.0);
        }),
        None
    );
    // One that lies on the raised roof, where another building carries it.
    let was = with_a_valley();
    let mut p = was.clone();
    p.manual_lines[0].label = "renamed".into();
    p.parts.push(building(30.0, 0.0, 10.0, 8.0, 3.0, 0.5));
    assert_eq!(off_roof(&was, &p), None);
    // Drawn anew with the edit.
    let mut p = was.clone();
    p.parts[0].edges[0].pitch_deg = 20.0;
    p.manual_lines[0].b[2] = 4.0;
    assert_eq!(off_roof(&was, &p), None);
}

/// A line drawn along any line of a calculated roof lies on it: ridges, hips,
/// valleys, the feet and tops of dormers and the step between two roofs.
#[test]
fn a_line_along_any_line_of_the_roof_lies_on_it() {
    let mut jobs: Vec<Project> = (tectora_core::examples::EXAMPLES.iter())
        .map(|e| e.project())
        .collect();
    let mut step = house();
    step.parts.push(building(10.0, 1.0, 5.0, 5.0, 3.6, 0.0));
    jobs.push(step);
    let mut looked = 0;
    for job in jobs {
        let geos = tectora_core::calc::generate_project(&job);
        for l in geos.iter().flat_map(|g| &g.lines) {
            for q in [l.a, l.b] {
                let off = tectora_core::edit::probe::height_off_roof(&geos, q);
                assert!(off.is_none_or(|v| v < 0.01), "{}: {q:?} {off:?}", job.name);
                looked += usize::from(off.is_some());
            }
        }
    }
    assert!(looked > 100, "{looked}");
}

/// The editor asks for the same.
#[test]
fn the_editor_is_told_of_the_lines() {
    use tectora_core::commands::{GeometryRequest, item_geometry};
    let before = Box::new(with_a_valley());
    let mut project = before.clone();
    for e in &mut project.parts[0].edges {
        e.eave_height += 1.0;
    }
    let r = item_geometry(&GeometryRequest::LinesOffRoof { before, project }).unwrap();
    assert_eq!(r["lines"][0]["line"], 0);
    near(r["lines"][0]["value"].as_f64().unwrap(), 1.0);
}

/// The last building goes: what is left without one is named; a job of
/// hand-drawn faces alone says nothing.
#[test]
fn deleting_the_last_building_says_what_stays() {
    use tectora_core::commands::{GeometryRequest, item_geometry};
    let mut p = with_a_valley();
    p.manual_faces.push(face(12.0, 0.0, 3.0, 2.0, 20.0));
    p.towers
        .push(Tower::pyramid(Point2::new(5.0, 4.0), 2.0, 7.0, 2.0));
    p.towers
        .push(Tower::pyramid(Point2::new(13.0, 4.0), 2.0, 7.0, 2.0));
    let stays = |p: &Project| {
        let project = Box::new(p.clone());
        let r = item_geometry(&GeometryRequest::TowersRemovedBy { project, part: 0 });
        r.unwrap()["stays"].clone()
    };
    assert_eq!(
        stays(&p),
        serde_json::json!({ "manual_lines": 1, "manual_faces": 1, "towers": 1 })
    );
    let mut two = p.clone();
    two.parts.push(building(30.0, 0.0, 10.0, 8.0, 3.0, 0.5));
    assert!(stays(&two).is_null());
    assert!(stays(&house()).is_null());
    p.parts.clear();
    assert!(!kinds_alone(&p).contains(&K::ManualWithoutBuilding));
}

/// The warnings of a job without a building.
fn kinds_alone(p: &Project) -> Vec<K> {
    let geos = tectora_core::calc::generate_project(p);
    job_warnings(p, &geos).iter().map(|w| w.kind).collect()
}

/// `p` turned about the origin by `deg`.
fn turned(p: Point2, deg: f64) -> Point2 {
    let (sin, cos) = deg.to_radians().sin_cos();
    Point2::new(p.x * cos - p.y * sin, p.x * sin + p.y * cos)
}

/// SEQ-03: how far an item lies from the eaves is measured from the eaves, so
/// the way the house stands on the plan changes nothing.
#[test]
fn a_turned_house_leaves_what_the_upright_one_leaves() {
    // An L of two legs 6 m wide: its notch is no building.
    let corner = |(x, y)| plain_edge(Point2::new(x, y), 35.0, 3.0, 0.5);
    let l = [
        (0.0, 0.0),
        (20.0, 0.0),
        (20.0, 6.0),
        (6.0, 6.0),
        (6.0, 20.0),
        (0.0, 20.0),
    ];
    let l = RoofPart::new("L", l.into_iter().map(corner).collect());
    let short = building(0.0, 0.0, 5.0, 8.0, 3.0, 0.5);
    let cases = [
        // The porch of a house shortened, and one still at it.
        (short.clone(), face(12.5, 2.0, 3.5, 2.0, 20.0), true),
        (short.clone(), face(9.4, 2.0, 3.5, 2.0, 20.0), false),
        (short, face(9.7, 2.0, 3.5, 2.0, 20.0), true),
        (l.clone(), face(15.0, 15.0, 2.0, 2.0, 20.0), true),
        (l, face(8.0, 8.0, 2.0, 2.0, 20.0), false),
    ];
    for (i, (part, f, alone)) in cases.into_iter().enumerate() {
        for deg in (0..360).step_by(15) {
            let mut p = Project::new("Turned");
            let (mut part, mut f) = (part.clone(), f.clone());
            for e in &mut part.edges {
                e.start = turned(e.start, f64::from(deg));
            }
            for q in &mut f.points {
                *q = turned(*q, f64::from(deg));
            }
            // A line along a side of it, which is as long as the side alone.
            let (a, b) = (f.points[0], f.points[2]);
            let side = line([a.x, a.y, 2.0], [b.x, b.y, 2.0], "T");
            p.parts.push(part);
            p.manual_faces.push(f);
            p.manual_lines.push(side);
            let told = kinds(&p).contains(&K::ManualWithoutBuilding);
            assert_eq!(told, alone, "case {i} at {deg}");
        }
    }
}

/// NEW2-SPECIAL-02: the roof of a dormer goes with it, and the line drawn on
/// it stays in the air; so when an edit of the dormer moves its roof.
#[test]
fn a_line_on_a_dormer_that_goes_is_told() {
    let mut was = house();
    dormer(&mut was, 4.0);
    let geos = tectora_core::calc::generate_project(&was);
    let ridge = (geos.iter().flat_map(|g| &g.lines))
        .find(|l| l.dacad_code() == "F" && (l.a[0] - l.b[0]).abs() < 1e-6)
        .unwrap();
    was.manual_lines.push(line(ridge.a, ridge.b, "F"));
    assert_eq!(off_roof(&was, &was), None);
    let mut gone = was.clone();
    gone.dormers.clear();
    assert!(off_roof(&was, &gone).unwrap() > 0.5);
    let mut raised = was.clone();
    for e in &mut raised.dormers[0].edges {
        e.eave_height += 0.2;
    }
    near(off_roof(&was, &raised).unwrap(), 0.2);
    // A face has no height of its own: over the house the job itself tells it.
    let mut faced = gone.clone();
    faced.manual_faces.push(face(4.5, 1.5, 0.5, 0.5, 45.0));
    assert!(kinds(&faced).contains(&K::ManualFaceOverRoof));
    // One on the house, beside the dormer, lies where it lay.
    let mut beside = with_a_valley();
    dormer(&mut beside, 7.0);
    let mut gone = beside.clone();
    gone.dormers.clear();
    assert_eq!(off_roof(&beside, &gone), None);
}

/// NEW2-SPECIAL-03: whichever corner the new outline starts at and whichever
/// way round it goes, each wall takes the roof of the wall it was.
#[test]
fn an_enlarged_outline_keeps_its_roofs_from_every_first_corner() {
    // Four walls of four roofs, so that a mix-up shows.
    let mut old = building(0.0, 0.0, 12.0, 8.0, 3.0, 0.5);
    for (i, e) in old.edges.iter_mut().enumerate() {
        e.overhang = 0.1 * (i + 1) as f64;
    }
    let of = |new: &RoofPart, a: (f64, f64), b: (f64, f64)| {
        let o = new.outline();
        let at = |p: Point2, q: (f64, f64)| p.distance(Point2::new(q.0, q.1)) < 1e-6;
        let i = (0..o.len()).find(|&i| at(o[i], a) && at(o[(i + 1) % o.len()], b));
        (new.edges[i.unwrap()].overhang * 10.0).round() as u32
    };
    // The outline counter-clockwise, and the old wall (from 1) of each wall;
    // 9 is a new one.
    type Case = (&'static [(f64, f64)], &'static [u32]);
    let cases: [Case; 7] = [
        // Larger over one corner, over none, smaller, and moved.
        (
            &[(0.0, 0.0), (14.0, 0.0), (14.0, 10.0), (0.0, 10.0)],
            &[1, 2, 3, 4],
        ),
        (
            &[(-1.0, -1.0), (13.0, -1.0), (13.0, 9.0), (-1.0, 9.0)],
            &[1, 2, 3, 4],
        ),
        (
            &[(-1.0, 0.0), (13.0, 0.0), (13.0, 8.0), (-1.0, 8.0)],
            &[1, 2, 3, 4],
        ),
        (
            &[(2.0, 2.0), (9.0, 2.0), (9.0, 7.0), (2.0, 7.0)],
            &[1, 2, 3, 4],
        ),
        (
            &[(30.0, 5.0), (42.0, 5.0), (42.0, 13.0), (30.0, 13.0)],
            &[1, 2, 3, 4],
        ),
        // A wing added at the back, and a wall cut in two unequal pieces.
        (
            &[
                (0.0, 0.0),
                (12.0, 0.0),
                (12.0, 12.0),
                (7.0, 12.0),
                (7.0, 8.0),
                (0.0, 8.0),
            ],
            &[1, 2, 9, 9, 3, 4],
        ),
        (
            &[
                (0.0, 0.0),
                (12.0, 0.0),
                (12.0, 3.0),
                (12.0, 8.0),
                (0.0, 8.0),
            ],
            &[1, 9, 2, 3, 4],
        ),
    ];
    for (points, want) in cases {
        let n = points.len();
        for first in 0..n {
            for back in [false, true] {
                let mut given: Vec<_> = (0..n).map(|i| points[(first + i) % n]).collect();
                if back {
                    given.reverse();
                }
                let fresh = plain_edge(Point2::new(0.0, 0.0), 12.0, 3.0, 0.9);
                let mut new = RoofPart::new("House", Vec::new());
                for (i, &(x, y)) in given.iter().enumerate() {
                    let mut e = old.edges.get(i).unwrap_or(&fresh).clone();
                    e.start = Point2::new(x, y);
                    new.edges.push(e);
                }
                new.normalize_ccw();
                keep_walls(&old, &mut new, &fresh);
                let got: Vec<u32> = (0..n)
                    .map(|i| of(&new, points[i], points[(i + 1) % n]))
                    .collect();
                assert_eq!(got, want, "{given:?}");
            }
        }
    }
}

/// CODE-001: Undo of a deleted hand-drawn item is saved, also of a stored one
/// with a length or a pitch no write gives, and so is every save after it.
#[test]
fn undo_brings_back_a_stored_hand_drawn_item() {
    let mut p = house();
    p.manual_lines.push(ManualLine {
        length: Some(-5.0),
        ..line([0.0, 20.0, 3.0], [4.0, 20.0, 3.0], "F")
    });
    p.manual_faces.push(face(20.0, 0.0, 3.0, 3.0, 95.0));
    let bare = house();
    commands::check_write(Some(&p), &bare).expect("deleting them");
    // As the editor sends it: JSON, the building of that state with it.
    let sent = |p: &Project| -> RestoredObjects {
        serde_json::from_value(serde_json::json!({
            "manual_lines": p.manual_lines, "manual_faces": p.manual_faces, "parts": p.parts,
        }))
        .unwrap()
    };
    commands::check_write_restoring(Some(&bare), &p, &sent(&p)).expect("Undo");
    let mut later = p.clone();
    later.name = "Other".into();
    commands::check_write_restoring(Some(&bare), &later, &sent(&p)).expect("the save after it");
    commands::check_write(Some(&p), &later).expect("and the next");
    // It excuses the item put back, no other one.
    for (of, code) in [(0, "line_length"), (1, "face_pitch")] {
        let mut more = p.clone();
        match of {
            0 => more.manual_lines.push(ManualLine {
                length: Some(-6.0),
                ..line([0.0, 30.0, 3.0], [4.0, 30.0, 3.0], "F")
            }),
            _ => more.manual_faces.push(face(40.0, 0.0, 3.0, 3.0, 120.0)),
        }
        let e = commands::check_write_restoring(Some(&bare), &more, &sent(&p)).unwrap_err();
        assert!(e.detail.starts_with(code), "{e:?}");
    }
    let e = commands::check_write_restoring(Some(&bare), &p, &RestoredObjects::default());
    assert_eq!(e.unwrap_err().code, "not_buildable");
}

/// HUNT-004 of the review 2026-12-27: Undo of deleted buildings is saved when
/// the job held a roof window larger than its face (`INP-007`), on a flat roof
/// too, and whether the last building or one of several was deleted. The
/// window stays an excuse for itself only.
#[test]
fn undo_brings_back_buildings_with_a_window_larger_than_its_face() {
    let sent = |p: &Project| RestoredObjects {
        windows: p.windows.clone(),
        parts: p.parts.clone(),
        ..Default::default()
    };
    let big = |x: f64| RoofWindow {
        x,
        y: 0.5,
        width: 12.0,
        height: 9.0,
    };
    for flat in [false, true] {
        let mut stored = house();
        stored.flat_roof = flat;
        let mut second = stored.parts[0].clone();
        for e in &mut second.edges {
            e.start.x += 40.0;
        }
        stored.parts.push(second);
        stored.windows = vec![big(1.0), big(41.0)];
        // Each alone, both, and the first with the second left.
        for gone in [vec![0], vec![1], vec![0, 1]] {
            let mut bare = stored.clone();
            for &k in gone.iter().rev() {
                bare.parts.remove(k);
                bare.windows.remove(k);
            }
            commands::check_write(Some(&stored), &bare).expect("deleting them");
            commands::check_write_restoring(Some(&bare), &stored, &sent(&stored))
                .unwrap_or_else(|e| panic!("flat {flat}, Undo of {gone:?}: {e:?}"));
            // Another one beside them is a new one, of the same size or not.
            for w in [
                big(2.0),
                RoofWindow {
                    width: 12.5,
                    ..big(1.0)
                },
            ] {
                let mut more = stored.clone();
                more.windows.push(w);
                let e = commands::check_write_restoring(Some(&bare), &more, &sent(&stored))
                    .unwrap_err();
                assert!(e.detail.contains("roof window 2"), "{gone:?}: {e:?}");
            }
        }
        // Without its building the window put back has no excuse.
        let bare = Project {
            parts: Vec::new(),
            windows: Vec::new(),
            ..stored.clone()
        };
        let only = RestoredObjects {
            windows: stored.windows.clone(),
            ..Default::default()
        };
        let e = commands::check_write_restoring(Some(&bare), &stored, &only).unwrap_err();
        assert!(e.detail.contains("roof window 0"), "{e:?}");
    }
}

/// A rectangular building of `pitch` degrees with its eave at `eave` m.
fn roof_box([x0, y0, x1, y1]: [f64; 4], pitch: f64, eave: f64) -> RoofPart {
    let at = [(x0, y0), (x1, y0), (x1, y1), (x0, y1)];
    let edges = at.map(|(x, y)| plain_edge(Point2::new(x, y), pitch, eave, 0.5));
    RoofPart::new("House", edges.to_vec())
}

/// Issue #113: two buildings in each other, and a roof window too large only
/// for what the higher one leaves of its face.
fn joined_with_a_large_window() -> Project {
    let mut p = Project::new("House");
    p.parts = vec![
        roof_box([0.0, 0.0, 12.0, 8.0], 35.0, 3.0),
        roof_box([2.5, 0.0, 12.0, 8.0], 40.0, 6.0),
    ];
    p.windows = vec![RoofWindow {
        x: 0.2,
        y: 0.2,
        width: 1.7,
        height: 7.5,
    }];
    p
}

/// What the editor sends after it went back over `states`: all they held, each
/// thing once.
fn gone_back_over(states: &[&Project]) -> RestoredObjects {
    let mut all = RestoredObjects::default();
    for s in states {
        for p in &s.parts {
            if !all.parts.contains(p) {
                all.parts.push(p.clone());
            }
        }
        let had = all.windows.clone();
        all.windows
            .extend(s.windows.iter().filter(|w| !had.contains(w)).cloned());
    }
    all
}

/// ERR-NEW-02 (issue #113, `INP-007`): Undo of a deleted building is saved
/// when a window was too large only on the roof of both buildings, whichever
/// was deleted and also when Undo went on over another version of it.
#[test]
fn undo_brings_back_a_window_too_large_only_on_the_joined_roof() {
    let stored = joined_with_a_large_window();
    let e = commands::check_write(None, &stored).unwrap_err();
    assert!(e.detail.contains("roof window 0 (12.75 m2)"), "{e:?}");
    for gone in [0, 1] {
        let mut bare = stored.clone();
        bare.parts.remove(gone);
        commands::check_write(Some(&stored), &bare).expect("deleting it");
        let sent = gone_back_over(&[&stored]);
        commands::check_write_restoring(Some(&bare), &stored, &sent)
            .unwrap_or_else(|e| panic!("Undo of {gone}: {e:?}"));
        // Only the building and its own window sent: the others remained.
        let only = RestoredObjects {
            parts: vec![stored.parts[gone].clone()],
            ..Default::default()
        };
        commands::check_write_restoring(Some(&bare), &stored, &only)
            .unwrap_or_else(|e| panic!("only {gone}: {e:?}"));
        // Over a second version of the building, a hair beside the first.
        let mut moved = stored.clone();
        for e in &mut moved.parts[gone].edges {
            e.start.x += 0.3;
        }
        let sent = gone_back_over(&[&moved, &stored]);
        commands::check_write_restoring(Some(&bare), &stored, &sent)
            .unwrap_or_else(|e| panic!("Undo of {gone} over two versions: {e:?}"));
        // The window excuses itself only.
        let mut more = stored.clone();
        more.windows.push(RoofWindow {
            x: 0.25,
            ..stored.windows[0].clone()
        });
        let e = commands::check_write_restoring(Some(&bare), &more, &sent).unwrap_err();
        assert!(e.detail.contains("roof window 1"), "{gone}: {e:?}");
    }
}

/// The other side of it: only buildings the job had excuse the window. One
/// changed after Undo takes more of its face than any state did.
#[test]
fn a_building_changed_after_undo_excuses_no_window() {
    let stored = joined_with_a_large_window();
    let mut bare = stored.clone();
    bare.parts.remove(1);
    let mut after = stored.clone();
    after.parts[1] = roof_box([2.2, 0.0, 12.0, 8.0], 40.0, 6.0);
    let sent = gone_back_over(&[&stored]);
    let e = commands::check_write_restoring(Some(&bare), &after, &sent).unwrap_err();
    assert_eq!(e.code, "out_of_range");
    assert!(e.detail.contains("roof window 0"), "{e:?}");
}
