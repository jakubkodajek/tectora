//! What `calc` counts as on the roof (`DEP-006`): an object stands on a
//! calculated face, or it is off the roof. With no building, and over one
//! the calculation has no roof for, there is no face to stand on.

use tectora_core::calc::generate_project;
use tectora_core::edit::dormers::{DormerKind, build_dormer, default_params};
use tectora_core::edit::probe::chimney_from_rect;
use tectora_core::examples::{StandardRoof, standard_roof};
use tectora_core::geom::Point2;
use tectora_core::model::RoofWindow;
use tectora_core::quantities::{KindCount, ObjectCounts, object_counts};
use tectora_core::{Project, RoofPart};

/// The 10 x 8 m gable house, 40 degrees, 0.5 m overhang, its corner at `x`.
fn house(x: f64) -> RoofPart {
    let mut part = standard_roof(StandardRoof::Gable, 10.0, 8.0, 40.0, 3.0, 0.5);
    for e in &mut part.edges {
        e.start.x += x;
    }
    part
}

/// The house with two corners swapped: its walls cross, so it is a problem of
/// the job and not calculated.
fn crossed(x: f64) -> RoofPart {
    let mut part = house(x);
    part.edges.swap(1, 2);
    part
}

/// The house with four gables: the core refuses it (`no_roof_plane`).
fn refused(x: f64) -> RoofPart {
    let mut part = house(x);
    for e in &mut part.edges {
        e.pitch_deg = 90.0;
    }
    part
}

/// A dormer, a chimney, a window and an opening where the house at `x` has
/// its south slope.
fn place(p: &mut Project, x: f64) {
    let front = Point2::new(x + 1.5, 1.0);
    let gable = default_params(DormerKind::Gable, front, 0.0, 4.5);
    p.dormers.push(build_dormer(&gable));
    p.chimneys
        .push(chimney_from_rect(x + 5.0, 2.0, 0.5, 0.5, 0.0, 9.0));
    p.windows.push(RoofWindow {
        x: x + 6.5,
        y: 1.5,
        width: 0.8,
        height: 1.2,
    });
    p.roof_openings
        .push(chimney_from_rect(x + 8.0, 2.0, 0.5, 0.5, 0.0, 0.0));
}

fn job(parts: Vec<RoofPart>, objects_at: &[f64]) -> Project {
    let mut p = Project::new("objects");
    p.parts = parts;
    for &x in objects_at {
        place(&mut p, x);
    }
    p
}

fn counts(p: &Project) -> ObjectCounts {
    object_counts(p, &generate_project(p))
}

fn kinds(c: &ObjectCounts) -> [&KindCount; 4] {
    [&c.dormers, &c.chimneys, &c.windows, &c.roof_openings]
}

/// Every kind has `total` objects, those of `off` off the roof, none left out.
fn assert_off(p: &Project, total: usize, off: &[usize], what: &str) {
    for k in kinds(&counts(p)) {
        let want = KindCount {
            total,
            on_roof: total - off.len(),
            off_roof: off.to_vec(),
            left_out: Vec::new(),
        };
        assert_eq!(*k, want, "{what}");
    }
}

#[test]
fn no_object_is_on_the_roof_of_a_job_without_a_building() {
    assert_off(&job(vec![], &[0.0]), 1, &[0], "no building");
}

#[test]
fn no_object_is_on_the_roof_of_a_building_that_has_none() {
    assert_off(&job(vec![crossed(0.0)], &[0.0]), 1, &[0], "crossed");
    assert_off(&job(vec![refused(0.0)], &[0.0]), 1, &[0], "refused");
    let both = vec![crossed(0.0), refused(30.0)];
    assert_off(&job(both, &[0.0, 30.0]), 2, &[0, 1], "both");
}

/// Beside a building with a roof the objects of the other one are off it, by
/// their own numbers, in either order.
#[test]
fn objects_over_a_building_without_a_roof_are_off_it_beside_a_sound_one() {
    for (what, bad) in [
        ("crossed", crossed as fn(f64) -> RoofPart),
        ("refused", refused),
    ] {
        let p = job(vec![house(0.0), bad(30.0)], &[0.0, 30.0]);
        assert_off(&p, 2, &[1], what);
        let p = job(vec![bad(30.0), house(0.0)], &[30.0, 0.0]);
        assert_off(&p, 2, &[0], what);
    }
}

#[test]
fn objects_on_a_calculated_roof_are_on_it() {
    assert_off(&job(vec![house(0.0)], &[0.0]), 1, &[], "house");
    let two = vec![house(0.0), house(30.0)];
    assert_off(&job(two, &[0.0, 30.0]), 2, &[], "two houses");
}

/// An object with a problem of its own is named by it, not as off the roof,
/// and a flat roof has no dormers.
#[test]
fn what_is_left_out_for_its_own_problem_stays_left_out_without_a_roof() {
    for parts in [vec![], vec![crossed(0.0)]] {
        let mut p = job(parts, &[0.0, 0.0]);
        p.windows[0].width = 0.0;
        p.chimneys[1].corners.swap(1, 2);
        let c = counts(&p);
        let of = |k: &KindCount| (k.on_roof, k.off_roof.clone(), k.left_out.clone());
        assert_eq!(of(&c.windows), (0, vec![1], vec![0]));
        assert_eq!(of(&c.chimneys), (0, vec![0], vec![1]));
        p.flat_roof = true;
        let c = counts(&p);
        assert_eq!(of(&c.dormers), (0, vec![], vec![0, 1]));
        assert_eq!(of(&c.windows), (0, vec![1], vec![0]));
    }
}
