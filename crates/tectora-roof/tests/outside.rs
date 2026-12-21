//! The roof outside the walls against its definition (`MODEL-017`, the
//! overhang oracle in `support/outside.rs`): on a grid over each roof, the
//! surfaces the kernel builds outside the walls are those the definition
//! names, plane by plane.
mod common;
#[path = "support/outside.rs"]
mod outside;

use common::*;
use tectora_roof::Profile;

/// A plate: 45 degrees and every eave at `6 - overhang`, so every plane is
/// at 6 on its wall line.
fn plate(over: &[f64]) -> Vec<(Profile, f64)> {
    over.iter().map(|&o| (eave(45.0, 6.0 - o), o)).collect()
}

/// Asserts that the kernel's roof outside the walls is the definition's at
/// every grid point (0.1 m); `behind` is always true on these roofs, whose
/// every wall carries its plane just inside its wall line.
fn agrees(name: &str, pts: &[(f64, f64)], defs: &[(Profile, f64)]) {
    let input = walls(pts, defs);
    let r = tectora_roof::roof(&input).unwrap_or_else(|e| panic!("{name}: {e:?}"));
    let diff = outside::differences(&input, &r, &|_, _| true, 0.1, 2e-5);
    assert!(
        diff.is_empty(),
        "{name}: {} grid points differ outside the walls, first {:?}",
        diff.len(),
        &diff[..diff.len().min(4)]
    );
}

/// A rectangle with four different overhangs: each wall's plane over its
/// own strip, the lower of two planes round each corner.
#[test]
fn a_rectangle_with_four_overhangs_agrees_with_the_definition() {
    let defs = plate(&[0.5, 1.0, 0.3, 0.8]);
    agrees("rect", &rect(8.0, 6.0), &defs);
    // The definition itself: the strips are the eave outline `9.8 x 6.8`
    // less the walls `8 x 6`, 18.64 m² of plan, nothing twice (to the grid
    // of 0.02 m: the cells cut by the 61.2 m of wall and eave lines, half a
    // cell each on average, `61.2 · 0.02 / 2 = 0.61` at most, far less as
    // the cuts fall at random).
    let (once, twice) = outside::plan(&walls(&rect(8.0, 6.0), &defs), &|_, _| true, 0.02);
    assert!((once - 18.64).abs() < 0.61, "plan {once}");
    assert!(twice == 0.0, "twice {twice}");
}

/// An L-shaped plate: at the inside corner each strip ends at its own wall's
/// end, and the planes meet in the valley from the corner of the eave lines.
#[test]
fn an_l_shaped_plate_agrees_with_the_definition() {
    let pts = [
        (0.0, 0.0),
        (8.0, 0.0),
        (8.0, 4.0),
        (4.0, 4.0),
        (4.0, 7.0),
        (0.0, 7.0),
    ];
    agrees("L", &pts, &plate(&[0.5, 0.5, 0.5, 0.5, 0.5, 0.5]));
    agrees("L mixed", &pts, &plate(&[0.4, 0.8, 0.3, 0.6, 1.0, 0.5]));
}

/// A bay on the south wall of a plate: the bay's strips and the house's,
/// with overhangs that do not reach across the bay.
#[test]
fn a_plate_with_a_bay_agrees_with_the_definition() {
    let pts = [
        (0.0, 0.0),
        (3.0, 0.0),
        (3.0, -1.5),
        (6.0, -1.5),
        (6.0, 0.0),
        (10.0, 0.0),
        (10.0, 8.0),
        (0.0, 8.0),
    ];
    agrees(
        "bay",
        &pts,
        &plate(&[0.5, 0.5, 0.5, 0.5, 0.5, 0.5, 0.5, 0.5]),
    );
}

/// Mixed pitches on a rectangle with one eave height: the planes are not
/// level on the wall corners, so the lower one wraps in front of its
/// neighbour up to the hip.
#[test]
fn a_rectangle_with_two_pitches_agrees_with_the_definition() {
    let defs = [
        (eave(30.0, 3.0), 0.6),
        (eave(45.0, 3.0), 0.6),
        (eave(30.0, 3.0), 0.6),
        (eave(45.0, 3.0), 0.6),
    ];
    agrees("two pitches", &rect(9.0, 7.0), &defs);
}
