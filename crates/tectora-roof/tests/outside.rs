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

/// The definition's area and plan roofed twice of a plate: at 45 degrees
/// every face's area is its plan times √2, and the faces' plan is the walls'
/// plan plus the plan outside them, counted once for each surface over it
/// (on a grid of 0.01 m).
fn definition_figures(pts: &[(f64, f64)], defs: &[(Profile, f64)]) -> (f64, f64) {
    let n = pts.len();
    let inside: f64 = (0..n)
        .map(|i| {
            let (a, b) = (pts[i], pts[(i + 1) % n]);
            a.0 * b.1 - b.0 * a.1
        })
        .sum::<f64>()
        / 2.0;
    let (once, twice) = outside::plan(&walls(pts, defs), &|_, _| true, 0.01);
    ((inside + once + twice) * 2f64.sqrt(), twice)
}

/// Asserts the definition's figures against the figures by hand, to the
/// grid: 0.1 m² of area, 0.01 m² of plan roofed twice. The grid's count of
/// the plan outside the walls runs up to 0.05 m² high on these roofs (cells
/// cut by some 80 m of wall and eave lines, the offsets keeping one side),
/// so it cannot tell 0.49 from 0.5 m²; but the pieces rule 2 joins by a
/// path in plan are 2.0, 0.49 and 0.42 m², so a definition that left one out
/// would miss by 0.59 m² of area at least.
fn definition_gives(
    name: &str,
    pts: &[(f64, f64)],
    defs: &[(Profile, f64)],
    area: f64,
    twice: f64,
) {
    let (a, t) = definition_figures(pts, defs);
    assert!((a - area).abs() < 0.1, "{name}: area {a}, by hand {area}");
    assert!(
        (t - twice).abs() < 0.01,
        "{name}: twice {t}, by hand {twice}"
    );
}

/// Generated plate 4/1/5132. Walls 9, 10 and 11 (`(4,9)-(4,8)`, `(4,8)-(3,8)`,
/// `(3,8)-(0,8)`, eave 3, overhang 3) and the rest at 6 less their overhang.
/// Every fall line of wall 10 with `x` in `[3, 4]` crosses the triangle `(4,8)
/// (3,9) (4,9)`, where wall 9's plane `x + 2` lies above wall 10's `14 - y`
/// with the same eave, so rule 1 fails there; but `[3, 4] x [9, 11]` (2.0 m²
/// of plan) is one plane with wall 11's strip, walls 10 and 11 being one run,
/// and the path along the run joins it. By hand: the kernel's 118.970716,
/// which agrees with the definition at every grid point but this piece, plus
/// `2.0·√2`: 121.799143 (section 1); roofed twice 0.375 as before.
#[test]
fn a_strip_cut_off_from_its_fall_lines_is_joined_along_its_run() {
    let pts = [
        (0.0, 0.0),
        (0.5, 0.0),
        (0.5, -0.5),
        (1.0, -0.5),
        (1.0, 0.0),
        (8.0, 0.0),
        (8.0, 8.0),
        (6.0, 8.0),
        (6.0, 9.0),
        (4.0, 9.0),
        (4.0, 8.0),
        (3.0, 8.0),
        (0.0, 8.0),
    ];
    let over = [
        0.0, 0.75, 0.0, 1.0, 0.5, 0.25, 0.0, 1.5, 0.0, 3.0, 3.0, 3.0, 0.0,
    ];
    definition_gives("4/1/5132", &pts, &plate(&over), 121.799143, 0.375);
}

/// Generated plate 0/9/3340. Walls 0 and 1 (`(0,0)-(2,0)`, eave 4.5,
/// overhang 1.5) are one run. Wall 1's plane `6 + y` lies under wall 2's
/// `4 + x` (same eave) on the triangle `(2,0) (1,-1) (2,-1)` and in the
/// Corner zone of walls 2 and 3 on `[1, 2] x [-1.01, -1]` (wall 3's
/// overhang 0.01; wall 2's plane is the lower there but for a triangle of
/// 0.00005 m²), which cuts every fall line of wall 1 with `x` in `[1, 2]`.
/// The piece beyond, about `[1, 2] x [-1.5, -1.01]`, is joined through
/// wall 0's strip, where rule 1 holds. The definition's exact polygons
/// give 132.223311 and roofed twice 0.015000 (decided 2026-12-21, overhang
/// R7), the kernel's figures; the earlier hand figure 132.218590 / 0.01495
/// took the piece as 0.49 m² and missed the Corner zone of 0.01. The
/// oracle's grid of 0.01 m reads 132.29 / 0.0149, within its 0.1 / 0.01.
#[test]
fn a_piece_behind_a_corner_triangle_is_joined_through_the_wall_beside_it() {
    let pts = [
        (0.0, 0.0),
        (1.0, 0.0),
        (2.0, 0.0),
        (2.0, -1.0),
        (5.0, -1.0),
        (5.0, 0.0),
        (8.0, 0.0),
        (8.0, 8.0),
        (7.5, 8.0),
        (7.5, 8.5),
        (6.5, 8.5),
        (6.5, 8.0),
        (0.0, 8.0),
        (0.0, 6.0),
    ];
    let over = [
        1.5, 1.5, 1.5, 0.01, 1.5, 0.01, 0.8, 0.01, 0.0, 0.0, 0.0, 1.5, 1.5, 0.0,
    ];
    definition_gives("0/9/3340", &pts, &plate(&over), 132.223311, 0.015000);
}

/// Generated plate 1/9/263. Walls 5 and 6 (`(10,5)-(10,8)`, eave 4.5,
/// overhang 1.5, plane `16 - x`) are one run. Wall 4's plane `11 - y`, the
/// same eave, lies above wall 5's from `x = 5 + y` over wall 4's strip and
/// its corner piece round `(10.75, 5)` up to `x = 11.05`, so no fall line of
/// wall 5 reaches the piece beyond, about `[11.05, 11.5] x [5, 6]`; the path
/// through wall 6's strip joins it. Its edge `x = 11.05` from `y = 5` to 5.3
/// borders the triangle `(10.75,5) (11.05,5) (11.05,5.3)` where wall 3's
/// plane `16.75 - x` is the lower of walls 3 and 4 (the hip `y = x - 5.75`);
/// wall 3's eave 5.7 is higher, so rule 1 holds for wall 5 under it, and the
/// triangle, 0.045 m², is joined along that edge: roofed twice. By hand:
/// step 1's roof, 149.263170 / 0.52 (section 1, which agrees with the
/// definition at every grid point but the triangle), plus the triangle:
/// `149.263170 + 0.045·√2` = 149.326810, twice 0.565.
#[test]
fn a_piece_behind_a_neighbours_plane_is_joined_along_its_run() {
    let pts = [
        (0.0, 0.0),
        (10.0, 0.0),
        (10.0, 2.0),
        (10.75, 2.0),
        (10.75, 5.0),
        (10.0, 5.0),
        (10.0, 6.0),
        (10.0, 8.0),
        (8.0, 8.0),
        (0.0, 8.0),
        (0.0, 7.75),
        (0.0, 7.5),
        (-0.5, 7.5),
        (-0.5, 6.5),
        (0.0, 6.5),
    ];
    let over = [
        0.0, 1.5, 0.8, 0.3, 1.5, 1.5, 1.5, 0.5, 1.5, 0.0, 0.5, 0.0, 0.0, 0.0, 0.0,
    ];
    definition_gives("1/9/263", &pts, &plate(&over), 149.326810, 0.565);
}

/// The roof built from the definition (`roof_with(.., Path::Undecided)`:
/// also where the direct construction refuses it as one the definition
/// leaves undecided, `MODEL-017`), for a roof the direct construction
/// takes (`outside_pieces` is `Some`).
fn direct(name: &str, pts: &[(f64, f64)], defs: &[(Profile, f64)]) -> tectora_roof::Roof {
    let input = walls(pts, defs);
    let scope =
        tectora_roof::testing::outside_pieces(&input).unwrap_or_else(|e| panic!("{name}: {e:?}"));
    assert!(scope.is_some(), "{name}: not in the direct scope");
    tectora_roof::testing::roof_with(&input, tectora_roof::testing::Path::Undecided)
        .unwrap_or_else(|e| panic!("{name}: {e:?}"))
}

/// Asserts the direct roof's area and plan roofed twice against the
/// figures decided by hand (`MODEL-017`), to `tol`.
fn direct_gives(name: &str, pts: &[(f64, f64)], over: &[f64], area: f64, twice: f64, tol: f64) {
    let r = direct(name, pts, &plate(over));
    assert!(
        (r.area() - area).abs() <= tol,
        "{name}: area {:.6}, by hand {area}",
        r.area()
    );
    assert!(
        (r.under_overhangs - twice).abs() <= tol,
        "{name}: twice {:.6}, by hand {twice}",
        r.under_overhangs
    );
}

/// Generated plate 1/1/2970 (decided figure of `MODEL-017`): 116.608979,
/// 0.13 roofed twice.
#[test]
fn plate_2970_from_the_definition_has_the_decided_figures() {
    let pts = [
        (0.0, 0.0),
        (6.0, 0.0),
        (6.0, 0.25),
        (6.0, 0.5),
        (7.0, 0.5),
        (7.0, 1.0),
        (6.0, 1.0),
        (6.0, 2.0),
        (6.0, 8.0),
        (0.0, 8.0),
    ];
    let over = [0.8, 1.5, 0.5, 0.3, 0.0, 0.0, 0.5, 0.3, 1.5, 1.5];
    direct_gives("1/1/2970", &pts, &over, 116.608980, 0.13, 1e-5);
}

/// Generated plate 1/3/5799: 99.413914, 0.23125 roofed twice.
#[test]
fn plate_5799_from_the_definition_has_the_decided_figures() {
    let pts = [
        (0.0, 0.0),
        (10.0, 0.0),
        (10.0, 0.25),
        (10.0, 0.5),
        (11.0, 0.5),
        (11.0, 1.5),
        (10.0, 1.5),
        (10.0, 6.0),
        (0.0, 6.0),
    ];
    let over = [0.5, 1.5, 0.5, 0.5, 0.3, 0.0, 0.5, 0.0, 0.01];
    direct_gives("1/3/5799", &pts, &over, 99.413914, 0.23125, 1e-5);
}

/// Generated plate 4/3/1771: 185.642047, 0.71875 roofed twice; the bay's
/// west plane also lies over wall 0's on `(0, -1) (0.5, -1) (0.5, -0.5)`,
/// and w4's piece under w6 touches the free part only in a point.
#[test]
fn plate_1771_from_the_definition_has_the_decided_figures() {
    let pts = [
        (0.0, 0.0),
        (0.5, 0.0),
        (1.0, 0.0),
        (1.0, -0.5),
        (2.0, -0.5),
        (2.0, 0.0),
        (3.0, 0.0),
        (10.0, 0.0),
        (10.0, 2.0),
        (10.0, 8.0),
        (0.0, 8.0),
    ];
    let over = [3.0, 0.25, 1.5, 0.5, 2.25, 3.0, 1.5, 1.5, 2.0, 1.0, 0.4];
    direct_gives("4/3/1771", &pts, &over, 185.642047, 0.71875, 1e-5);
}

/// Generated plate 4/3/1779: 111.1148, 2.37 roofed twice.
#[test]
fn plate_1779_from_the_definition_has_the_decided_figures() {
    let pts = [
        (0.0, 0.0),
        (6.0, 0.0),
        (6.0, 3.0),
        (6.0, 8.0),
        (5.5, 8.0),
        (5.5, 8.25),
        (3.5, 8.25),
        (3.5, 8.0),
        (2.5, 8.0),
        (0.0, 8.0),
    ];
    let over = [0.25, 1.5, 0.0, 0.4, 2.0, 2.0, 1.5, 3.0, 2.25, 0.4];
    direct_gives("4/3/1779", &pts, &over, 111.1148, 2.37, 5e-5);
}

/// Generated plate 4/9/4533: 144.016437, 1.96 roofed twice; the step on
/// the south side leaves wall 5's own strip `[2.5, 3.3] x [-0.5, -0.4]`
/// roofed.
#[test]
fn plate_4533_from_the_definition_has_the_decided_figures() {
    let pts = [
        (0.0, 0.0),
        (0.5, 0.0),
        (0.5, -0.4),
        (1.5, -0.4),
        (1.5, 0.0),
        (2.5, 0.0),
        (8.0, 0.0),
        (8.0, 0.5),
        (9.0, 0.5),
        (9.0, 3.5),
        (8.0, 3.5),
        (8.0, 8.0),
        (7.5, 8.0),
        (7.5, 9.0),
        (4.5, 9.0),
        (4.5, 8.0),
        (3.5, 8.0),
        (0.0, 8.0),
        (0.0, 7.5),
        (1.0, 7.5),
        (1.0, 4.5),
        (0.0, 4.5),
    ];
    let over = [
        0.0, 0.75, 0.0, 2.25, 0.0, 0.5, 3.0, 0.0, 0.25, 1.0, 0.4, 0.5, 0.5, 2.25, 1.5, 0.4, 1.0,
        2.0, 0.0, 0.4, 1.0, 0.25,
    ];
    direct_gives("4/9/4533", &pts, &over, 144.016437, 1.96, 1e-5);
}

/// Generated plate 4/3/2227 with its west bay 2.251 wide (`x` from
/// -2.251 to 0): 186.2869.
#[test]
fn plate_2227_with_a_wider_bay_from_the_definition_has_the_decided_area() {
    let pts = [
        (0.0, 0.0),
        (1.0, 0.0),
        (8.0, 0.0),
        (8.0, 3.0),
        (8.0, 6.0),
        (7.5, 6.0),
        (7.5, 8.25),
        (5.5, 8.25),
        (5.5, 6.0),
        (0.0, 6.0),
        (0.0, 4.0),
        (-2.251, 4.0),
        (-2.251, 1.0),
        (0.0, 1.0),
    ];
    let over = [
        1.5, 1.5, 2.0, 1.5, 0.0, 0.5, 1.5, 3.0, 1.5, 2.25, 3.0, 1.0, 0.0, 2.25,
    ];
    let r = direct("4/3/2227", &pts, &plate(&over));
    assert!((r.area() - 186.2869).abs() <= 5e-5, "area {:.6}", r.area());
}

/// Generated plate 4/1/5132 (the strip joined along its run): 121.799143,
/// 0.375 roofed twice.
#[test]
fn plate_5132_from_the_definition_has_the_decided_figures() {
    let pts = [
        (0.0, 0.0),
        (0.5, 0.0),
        (0.5, -0.5),
        (1.0, -0.5),
        (1.0, 0.0),
        (8.0, 0.0),
        (8.0, 8.0),
        (6.0, 8.0),
        (6.0, 9.0),
        (4.0, 9.0),
        (4.0, 8.0),
        (3.0, 8.0),
        (0.0, 8.0),
    ];
    let over = [
        0.0, 0.75, 0.0, 1.0, 0.5, 0.25, 0.0, 1.5, 0.0, 3.0, 3.0, 3.0, 0.0,
    ];
    direct_gives("4/1/5132", &pts, &over, 121.799143, 0.375, 1e-5);
}

/// Generated plate 1/9/263 (the piece joined along its run and the corner
/// triangle joined along its edge): 149.326810, 0.565 roofed twice.
#[test]
fn plate_263_from_the_definition_has_the_decided_figures() {
    let pts = [
        (0.0, 0.0),
        (10.0, 0.0),
        (10.0, 2.0),
        (10.75, 2.0),
        (10.75, 5.0),
        (10.0, 5.0),
        (10.0, 6.0),
        (10.0, 8.0),
        (8.0, 8.0),
        (0.0, 8.0),
        (0.0, 7.75),
        (0.0, 7.5),
        (-0.5, 7.5),
        (-0.5, 6.5),
        (0.0, 6.5),
    ];
    let over = [
        0.0, 1.5, 0.8, 0.3, 1.5, 1.5, 1.5, 0.5, 1.5, 0.0, 0.5, 0.0, 0.0, 0.0, 0.0,
    ];
    direct_gives("1/9/263", &pts, &over, 149.326810, 0.565, 1e-5);
}

/// The run passed round an inside corner (`overhangs.rs`,
/// `a_run_passed_round_an_inside_corner_comes_in_alike_from_every_start`)
/// from the definition, from every start: 53.092053, 0.041750 roofed
/// twice (the bay's west strip `[-1, 0.5] x [-0.5, 0]`, under it the wall
/// of 0.5 on `(0.25,0) (0.5,0) (0.25,-0.25)`, the wall of 0.01 on 0.0025
/// and the house's west plane in the corner zone on 0.008).
#[test]
fn a_run_passed_round_an_inside_corner_from_the_definition_from_every_start() {
    let pts = [
        (0.0, 0.0),
        (0.25, 0.0),
        (0.5, 0.0),
        (0.5, -0.5),
        (1.5, -0.5),
        (1.5, 0.0),
        (6.0, 0.0),
        (6.0, 4.0),
        (0.0, 4.0),
    ];
    let o = [0.01, 0.5, 1.5, 0.3, 0.5, 0.5, 0.5, 0.5, 0.8];
    let n = pts.len();
    for start in 0..n {
        let p: Vec<_> = (0..n).map(|i| pts[(i + start) % n]).collect();
        let v: Vec<_> = (0..n).map(|i| o[(i + start) % n]).collect();
        direct_gives(&format!("from {start}"), &p, &v, 53.092053, 0.041750, 1e-5);
    }
}

/// `MODEL-017`, scope: a roof with a gable, with one
/// eave height, with a recess its overhangs close, or with an inside
/// corner whose eaves are within `DRAWN_EPS` and whose planes are not
/// level there is not built from the definition.
#[test]
fn the_direct_construction_takes_only_the_roofs_of_its_scope() {
    let scope = |pts: &[(f64, f64)], defs: &[(Profile, f64)]| {
        tectora_roof::testing::outside_pieces(&walls(pts, defs))
            .unwrap()
            .is_some()
    };
    let r = rect(8.0, 6.0);
    assert!(scope(&r, &plate(&[0.5, 1.0, 0.3, 0.8])), "a plate");
    assert!(!scope(&r, &plate(&[0.5, 0.5, 0.5, 0.5])), "one eave");
    let g = [
        (eave(45.0, 3.0), 0.5),
        (common::gable(), 0.0),
        (eave(45.0, 3.5), 0.5),
        (common::gable(), 0.0),
    ];
    assert!(scope(&r, &g), "gables between two outside corners");
    // A half-hip: a gable that turns into a plane at 6, an eave wall
    // whose eave is that height (G3).
    let mut hh = walls(&r, &g);
    hh[1].profile = eave(80.0, 6.0);
    assert!(
        tectora_roof::testing::outside_pieces(&hh)
            .unwrap()
            .is_some(),
        "a half-hip"
    );
    let two = [
        (eave(45.0, 3.0), 0.5),
        (common::gable(), 0.0),
        (common::gable(), 0.0),
        (eave(45.0, 3.5), 0.5),
    ];
    assert!(!scope(&r, &two), "two gables at a corner");
    // A notch `[3, 5] x [0, 1]` whose sides' overhangs close it.
    let notch = [
        (0.0, 0.0),
        (3.0, 0.0),
        (3.0, 1.0),
        (5.0, 1.0),
        (5.0, 0.0),
        (8.0, 0.0),
        (8.0, 6.0),
        (0.0, 6.0),
    ];
    assert!(
        !scope(&notch, &plate(&[0.5, 1.0, 0.5, 1.0, 0.5, 0.5, 0.3, 0.5])),
        "closed notch"
    );
    assert!(
        scope(&notch, &plate(&[0.5, 0.5, 0.3, 0.5, 0.5, 0.5, 0.3, 0.5])),
        "open notch"
    );
    // An L whose inside corner has eaves 3 and 3.004 at 30 and 45 degrees.
    let l = [
        (0.0, 0.0),
        (8.0, 0.0),
        (8.0, 4.0),
        (4.0, 4.0),
        (4.0, 7.0),
        (0.0, 7.0),
    ];
    let mixed = |p: f64| {
        vec![
            (eave(45.0, 3.0), 0.5),
            (eave(45.0, 3.5), 0.5),
            (eave(30.0, 3.0), 0.5),
            (eave(p, 3.004), 0.5),
            (eave(45.0, 3.5), 0.5),
            (eave(45.0, 3.0), 0.5),
        ]
    };
    assert!(!scope(&l, &mixed(45.0)), "inside corner, eaves 4 mm apart");
}

/// Line lengths of a roof per kind, a verge's side left out because a
/// mirror swaps it.
fn line_totals(r: &tectora_roof::Roof) -> Vec<(String, f64)> {
    let mut t: std::collections::BTreeMap<String, f64> = Default::default();
    for l in &r.lines {
        let k = match l.kind {
            tectora_roof::LineKind::VergeLeft | tectora_roof::LineKind::VergeRight => {
                "Verge".to_string()
            }
            k => format!("{k:?}"),
        };
        *t.entry(k).or_default() += l.length();
    }
    t.into_iter().collect()
}

/// Generated plate 0/7/0 and its mirror image give the same lines from
/// the definition: a seam between two faces of one plane in space is no
/// line, whichever wall each face belongs to (`MODEL-017`).
#[test]
fn a_mirrored_plate_from_the_definition_has_the_same_lines() {
    let pts = [
        (0.0, 0.0),
        (6.0, 0.0),
        (6.0, 6.0),
        (4.0, 6.0),
        (0.0, 6.0),
        (0.0, 4.0),
        (-3.0, 4.0),
        (-3.0, 3.5),
        (0.0, 3.5),
        (0.0, 2.5),
    ];
    let over = [0.01, 0.5, 0.0, 0.01, 0.5, 0.5, 0.5, 0.0, 0.3, 1.5];
    let n = pts.len();
    let m_pts: Vec<(f64, f64)> = (0..n)
        .map(|i| (-pts[n - 1 - i].0, pts[n - 1 - i].1))
        .collect();
    let m_over: Vec<f64> = (0..n).map(|i| over[(2 * n - 2 - i) % n]).collect();
    let a = line_totals(&direct("0/7/0", &pts, &plate(&over)));
    let b = line_totals(&direct("0/7/0 mirrored", &m_pts, &plate(&m_over)));
    let kinds = |t: &[(String, f64)]| t.iter().map(|x| x.0.clone()).collect::<Vec<_>>();
    assert_eq!(kinds(&a), kinds(&b), "line kinds");
    for (x, y) in a.iter().zip(&b) {
        assert!(
            (x.1 - y.1).abs() <= 1e-6,
            "{}: {:.6} mirrored {:.6}",
            x.0,
            x.1,
            y.1
        );
    }
}

/// A rectangle whose short walls have the higher eaves: from the
/// definition each long wall's plane goes on past the corner, so the roof
/// has a verge only at its edge, 0.5 m by 45 degrees at each of the four
/// corners, and no line on a wall line (`MODEL-017`, `MODEL-010`).
#[test]
fn a_rectangle_with_higher_short_walls_from_the_definition_has_verges_only_at_its_edge() {
    let r = rect(10.0, 8.0);
    let defs = [
        (eave(45.0, 3.0), 0.5),
        (eave(45.0, 3.5), 0.5),
        (eave(45.0, 3.0), 0.5),
        (eave(45.0, 3.5), 0.5),
    ];
    let roof = direct("higher short walls", &r, &defs);
    let verges: f64 = roof
        .lines
        .iter()
        .filter(|l| {
            matches!(
                l.kind,
                tectora_roof::LineKind::VergeLeft
                    | tectora_roof::LineKind::VergeRight
                    | tectora_roof::LineKind::VergeOblique
            )
        })
        .map(|l| l.length())
        .sum();
    assert!(
        (verges - 2.0 * 2f64.sqrt()).abs() <= 1e-6,
        "verges {verges:.6}"
    );
    let on = |x: f64, y: f64| {
        x.abs() < 1e-6 || (x - 10.0).abs() < 1e-6 || y.abs() < 1e-6 || (y - 8.0).abs() < 1e-6
    };
    for l in &roof.lines {
        let same_line = (l.a[0] - l.b[0]).abs() < 1e-6
            && (l.a[0].abs() < 1e-6 || (l.a[0] - 10.0).abs() < 1e-6)
            || (l.a[1] - l.b[1]).abs() < 1e-6
                && (l.a[1].abs() < 1e-6 || (l.a[1] - 8.0).abs() < 1e-6);
        assert!(
            !(on(l.a[0], l.a[1]) && on(l.b[0], l.b[1]) && same_line),
            "a line on a wall line: {l:?}"
        );
    }
}

/// An L whose wall at the inside corner has no overhang and stands
/// higher than its neighbour's eave: from the definition the neighbour's
/// overhang runs into that wall's upright face along its wall line, a
/// wall valley 0.8 m long in plan (`MODEL-017`, `MODEL-010`).
#[test]
fn an_overhang_into_a_higher_wall_without_overhang_from_the_definition_has_its_wall_valley() {
    let pts = [
        (0.0, 0.0),
        (11.0, 0.0),
        (11.0, 8.0),
        (7.5, 8.0),
        (7.5, 12.5),
        (0.0, 12.5),
    ];
    let defs = [
        (eave(20.0, 3.7), 0.8),
        (eave(20.0, 3.7), 0.8),
        (eave(20.0, 2.75), 0.8),
        (eave(20.0, 3.7), 0.0),
        (eave(20.0, 3.7), 0.8),
        (eave(20.0, 3.7), 0.8),
    ];
    let roof = direct("L with a higher wall without overhang", &pts, &defs);
    let want = (0.64 + (0.8 * 20f64.to_radians().tan()).powi(2)).sqrt();
    let on: f64 = roof
        .lines
        .iter()
        .filter(|l| {
            l.kind == tectora_roof::LineKind::WallValley
                && (l.a[0] - 7.5).abs() < 1e-6
                && (l.b[0] - 7.5).abs() < 1e-6
                && l.a[1].max(l.b[1]) > 8.0 + 1e-6
        })
        // The part in front of the wall `y = 8`: the line may go on inside.
        .map(|l| {
            l.length() * (l.a[1].max(l.b[1]) - l.a[1].min(l.b[1]).max(8.0))
                / (l.a[1] - l.b[1]).abs()
        })
        .sum();
    assert!(
        (on - want).abs() <= 1e-6,
        "wall valley {on:.6}, by hand {want:.6}"
    );
    // Where it ends, by hand: it starts on the neighbour's eave line, at
    // `(8.8, 2.75)`, and runs up the neighbour's plane `2.75 + (8.8 - y) tan
    // 20°` along `x = 7.5`, inside the walls too, to where that reaches the
    // eave of the wall without overhang, 3.7: `y = 8.8 - 0.95 / tan 20°`,
    // 6.189896.
    let end = 8.8 - 0.95 / 20f64.to_radians().tan();
    let mut ends: Vec<[f64; 2]> = roof
        .lines
        .iter()
        .filter(|l| {
            l.kind == tectora_roof::LineKind::WallValley
                && (l.a[0] - 7.5).abs() < 1e-6
                && (l.b[0] - 7.5).abs() < 1e-6
        })
        .flat_map(|l| [[l.a[1], l.a[2]], [l.b[1], l.b[2]]])
        .collect();
    ends.sort_by(|p, q| p[0].total_cmp(&q[0]));
    assert_eq!(ends.len(), 2, "one wall valley: {ends:?}");
    for (got, by_hand) in ends.iter().zip([[end, 3.7], [8.8, 2.75]]) {
        assert!(
            (got[0] - by_hand[0]).abs() <= 1e-6 && (got[1] - by_hand[1]).abs() <= 1e-6,
            "the wall valley ends at {got:?}, by hand {by_hand:?}"
        );
    }
}

/// A jog in the east wall whose overhangs make one straight eave: walls
/// `(8.5,0)-(8.5,3)` with overhang 0.5 and `(8,3)-(8,6)` with overhang 1.0,
/// both at 45 degrees from eave 3, have one eave line `x = 9` and one plane
/// `12 - x`; the step `(8.5,3)-(8,3)` has eave 3.2, overhang 1.0. Those two
/// walls' planes are one plane as drawn, so their pieces are one surface,
/// roofed once (`MODEL-017` rule 1, `MODEL-013`). By hand: every plane at
/// 45 degrees, the eave outline the rectangle `[-0.5, 9] x [-0.5, 6.5]`,
/// `9.5 · 7 = 66.5` m² of plan roofed once, area `66.5·√2 = 94.045202`,
/// nothing twice, eaves its perimeter `2·(9.5 + 7) = 33` and no verge.
#[test]
fn a_jog_with_a_straight_eave_from_the_definition_is_one_plane_counted_once() {
    let pts = [
        (0.0, 0.0),
        (8.5, 0.0),
        (8.5, 3.0),
        (8.0, 3.0),
        (8.0, 6.0),
        (0.0, 6.0),
    ];
    let defs = [
        (eave(45.0, 3.0), 0.5),
        (eave(45.0, 3.0), 0.5),
        (eave(45.0, 3.2), 1.0),
        (eave(45.0, 3.0), 1.0),
        (eave(45.0, 3.0), 0.5),
        (eave(45.0, 3.0), 0.5),
    ];
    let r = direct("jog with a straight eave", &pts, &defs);
    let want = 66.5 * 2f64.sqrt();
    assert!(
        (r.area() - want).abs() <= 1e-6,
        "area {:.6}, by hand {want:.6}",
        r.area()
    );
    assert!(
        r.under_overhangs.abs() <= 1e-6,
        "twice {:.6}",
        r.under_overhangs
    );
    let t = line_totals(&r);
    let get = |k: &str| t.iter().find(|x| x.0 == k).map_or(0.0, |x| x.1);
    assert!(
        (get("Eave") - 33.0).abs() <= 1e-6,
        "eaves {:.6}",
        get("Eave")
    );
    let verges = get("Verge") + get("VergeOblique");
    assert!(verges.abs() <= 1e-6, "verges {verges:.6}");
}

/// A rectangle `10 x 8`, overhangs 0.5, 45 degrees, the south wall's eave
/// 3.5 and the others' 3: each hip continued outside the walls is one line
/// with its part inside (`MODEL-010`). By hand: the south plane `4 + y`
/// meets the west plane `3.5 + x` on `y = x - 0.5`, from `(0, -0.5, 3.5)`
/// on the south eave line up to `(4.25, 3.75, 7.75)`, `4.25·√3`; the north
/// plane `11.5 - y` meets it on `x + y = 8`, from the eave corner
/// `(-0.5, 8.5, 3)` up to the same point, `4.75·√3`; the east side alike:
/// four hips, `18·√3 = 31.176915`.
#[test]
fn a_hip_continued_outside_the_walls_from_the_definition_is_one_line() {
    let defs = [
        (eave(45.0, 3.5), 0.5),
        (eave(45.0, 3.0), 0.5),
        (eave(45.0, 3.0), 0.5),
        (eave(45.0, 3.0), 0.5),
    ];
    let r = direct("raised south", &rect(10.0, 8.0), &defs);
    let hips: Vec<f64> = r
        .lines
        .iter()
        .filter(|l| l.kind == tectora_roof::LineKind::Hip)
        .map(|l| l.length())
        .collect();
    let total: f64 = hips.iter().sum();
    let want = 18.0 * 3f64.sqrt();
    assert!(
        (total - want).abs() <= 1e-6,
        "hips {total:.6}, by hand {want:.6}"
    );
    assert_eq!(hips.len(), 4, "hips {hips:?}");
}

/// Whether the plan point `p` lies inside the polygon `q`, more than `eps`
/// from each of its sides.
fn well_inside(q: &[[f64; 3]], p: (f64, f64), eps: f64) -> bool {
    let n = q.len();
    let mut inside = false;
    for k in 0..n {
        let (a, b) = (q[k], q[(k + 1) % n]);
        let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
        let l2 = dx * dx + dy * dy;
        let t = (((p.0 - a[0]) * dx + (p.1 - a[1]) * dy) / l2).clamp(0.0, 1.0);
        if (p.0 - a[0] - t * dx).hypot(p.1 - a[1] - t * dy) <= eps {
            return false;
        }
        if (a[1] > p.1) != (b[1] > p.1) && p.0 < a[0] + (p.1 - a[1]) / (b[1] - a[1]) * dx {
            inside = !inside;
        }
    }
    inside
}

/// An L whose east wing's west wall `(6,4)-(6,12)` stands higher (eave 3.1,
/// overhang 0.3) than the rest (eave 2.5, overhang 0.5 on the south wall,
/// none elsewhere), all at 45 degrees. The walls' roof has the top of that
/// wall's cheek beside the inside corner, where its plane `9.4 - x` lies over
/// the south wing's `6.5 - y` up to their level line at `y = 3.1`; from
/// `y = 4` on the outside piece goes on from the wall line over its whole
/// length, so no eave lies along it there: an eave is an edge of a face,
/// never a line through the middle of one (`MODEL-010`).
#[test]
fn a_cheek_top_from_the_definition_ends_at_its_walls_end() {
    let pts = [
        (0.0, 0.0),
        (12.0, 0.0),
        (12.0, 4.0),
        (6.0, 4.0),
        (6.0, 12.0),
        (0.0, 12.0),
    ];
    let defs = [
        (eave(45.0, 2.5), 0.5),
        (eave(45.0, 2.5), 0.0),
        (eave(45.0, 2.5), 0.0),
        (eave(45.0, 3.1), 0.3),
        (eave(45.0, 2.5), 0.0),
        (eave(45.0, 2.5), 0.0),
    ];
    let r = direct("L with a higher wing", &pts, &defs);
    for l in &r.lines {
        let mid = ((l.a[0] + l.b[0]) / 2.0, (l.a[1] + l.b[1]) / 2.0);
        let through = r.faces.iter().any(|f| well_inside(&f.polygon, mid, 1e-3));
        assert!(
            !(l.kind == tectora_roof::LineKind::Eave && through),
            "an eave through a face: {l:?}"
        );
    }
}

/// Whether lines of `kind` cover the stretch from `a` to `b` in plan (to
/// 1e-6), whichever way and in however many parts.
fn line_between(
    r: &tectora_roof::Roof,
    kind: tectora_roof::LineKind,
    a: (f64, f64),
    b: (f64, f64),
) -> bool {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let len = dx.hypot(dy);
    let (ux, uy) = (dx / len, dy / len);
    let off = |p: [f64; 3]| ((p[0] - a.0) * uy - (p[1] - a.1) * ux).abs();
    let along = |p: [f64; 3]| (p[0] - a.0) * ux + (p[1] - a.1) * uy;
    let covered: f64 = r
        .lines
        .iter()
        .filter(|l| l.kind == kind && off(l.a) < 1e-6 && off(l.b) < 1e-6)
        .map(|l| {
            let (s, t) = (along(l.a), along(l.b));
            (s.max(t).min(len) - s.min(t).max(0.0)).max(0.0)
        })
        .sum();
    (covered - len).abs() < 1e-6
}

/// The L of `a_cheek_top_from_the_definition_ends_at_its_walls_end`: the
/// wing's west wall `(6,4)-(6,12)` (eave 3.1, overhang 0.3, plane `9.4 - x`)
/// is higher at the inside corner `(6, 4)` than the south wing's roof there,
/// wall `(12,4)-(6,4)`'s plane `6.5 - y` (eave 2.5, no overhang). Past the
/// wall's start its eave band `[6, 6.3]` goes on along its eave line over
/// that roof, as long as it lies above it, to their valley `y = x - 2.9`;
/// the band's eave being the higher, the roof under it stays (`MODEL-017`).
/// By hand, all at 45 degrees: plan once the walls' 96 m², the south strip
/// `12 · 0.5` and the wing's strip `0.3 · 8`, 104.4; twice the band past the
/// start, `∫ (4 - (x - 2.9)) dx` over `[6, 6.3]` = 0.225; area
/// `(104.4 + 0.225)·√2 = 147.962094`; the valley `(6, 3.1)-(6.3, 3.4)` and
/// the band's eave from `(6.3, 3.4)`.
#[test]
fn a_higher_band_from_the_definition_goes_on_past_its_walls_end_over_the_lower_roof() {
    let pts = [
        (0.0, 0.0),
        (12.0, 0.0),
        (12.0, 4.0),
        (6.0, 4.0),
        (6.0, 12.0),
        (0.0, 12.0),
    ];
    let defs = [
        (eave(45.0, 2.5), 0.5),
        (eave(45.0, 2.5), 0.0),
        (eave(45.0, 2.5), 0.0),
        (eave(45.0, 3.1), 0.3),
        (eave(45.0, 2.5), 0.0),
        (eave(45.0, 2.5), 0.0),
    ];
    let r = direct("L with a higher wing", &pts, &defs);
    let want = (104.4 + 0.225) * 2f64.sqrt();
    assert!(
        (r.area() - want).abs() <= 1e-6,
        "area {:.6}, by hand {want:.6}",
        r.area()
    );
    assert!(
        (r.under_overhangs - 0.225).abs() <= 1e-6,
        "twice {:.6}",
        r.under_overhangs
    );
    use tectora_roof::LineKind::{Eave, Valley};
    assert!(
        line_between(&r, Valley, (6.0, 3.1), (6.3, 3.4)),
        "the band's valley"
    );
    let eave_x: f64 = r
        .lines
        .iter()
        .filter(|l| l.kind == Eave && (l.a[0] - 6.3).abs() < 1e-6 && (l.b[0] - 6.3).abs() < 1e-6)
        .map(|l| l.length())
        .sum();
    assert!(
        (eave_x - 8.0).abs() <= 1e-6,
        "the band's eave {eave_x:.6}, by hand 8 from y = 3.4"
    );
}

/// The same L with the wing's west wall at eave 2.4 and overhang 0.5
/// (plane `8.9 - x`, 2.9 at its wall line): higher at the corner than the
/// south wing's 2.5, with the lower eave. Its band goes on past the wall's
/// start over the triangle `(6, 3.6) (6, 4) (6.4, 4)` to the valley
/// `y = x - 2.4`; the roof below does not lie under the overhang of a lower
/// eave (rule 1), so it ends at that valley and nothing is roofed twice.
/// By hand: plan `96 + 6 + 0.5 · 8 = 106` once, area `106·√2 = 149.906638`,
/// the valley `(6, 3.6)-(6.4, 4)` of `0.4·√3`, and no step on `y = 4` short
/// of `x = 6.4`.
#[test]
fn a_higher_band_of_a_lower_eave_from_the_definition_goes_on_and_the_roof_below_ends() {
    let pts = [
        (0.0, 0.0),
        (12.0, 0.0),
        (12.0, 4.0),
        (6.0, 4.0),
        (6.0, 12.0),
        (0.0, 12.0),
    ];
    let defs = [
        (eave(45.0, 2.5), 0.5),
        (eave(45.0, 2.5), 0.0),
        (eave(45.0, 2.5), 0.0),
        (eave(45.0, 2.4), 0.5),
        (eave(45.0, 2.5), 0.0),
        (eave(45.0, 2.5), 0.0),
    ];
    let r = direct("L with a higher wing of a lower eave", &pts, &defs);
    let want = 106.0 * 2f64.sqrt();
    assert!(
        (r.area() - want).abs() <= 1e-6,
        "area {:.6}, by hand {want:.6}",
        r.area()
    );
    assert!(
        r.under_overhangs.abs() <= 1e-6,
        "twice {:.6}",
        r.under_overhangs
    );
    use tectora_roof::LineKind::{Valley, WallValley};
    assert!(
        line_between(&r, Valley, (6.0, 3.6), (6.4, 4.0)),
        "the band's valley"
    );
    for l in &r.lines {
        let on = (l.a[1] - 4.0).abs() < 1e-6 && (l.b[1] - 4.0).abs() < 1e-6;
        assert!(
            !(on && l.kind == WallValley && l.a[0].min(l.b[0]) < 6.4 - 1e-6),
            "a step under the band: {l:?}"
        );
    }
}

/// A rectangle `10 x 6` whose east side is two walls in line, `(10,0)-(10,3)`
/// at eave 3.5 with overhang 0.5 (plane `14 - x`) and `(10,3)-(10,6)` at
/// eave 3 with overhang 1.5 (plane `14.5 - x`), both at 45 degrees: the
/// second plane is 0.5 higher, so in front of the joint the first wall's
/// strip runs into the upright face under the second's edge on `y = 3`, a
/// wall valley from `(10, 3, 4)` to `(10.5, 3, 3.5)`, `0.5·√2` (`MODEL-010`).
#[test]
fn a_strip_against_a_higher_strip_in_line_from_the_definition_has_its_wall_valley() {
    let pts = [
        (0.0, 0.0),
        (10.0, 0.0),
        (10.0, 3.0),
        (10.0, 6.0),
        (0.0, 6.0),
    ];
    let defs = [
        (eave(30.0, 3.5), 0.0),
        (eave(45.0, 3.5), 0.5),
        (eave(45.0, 3.0), 1.5),
        (eave(45.0, 3.5), 0.01),
        (eave(45.0, 3.5), 0.5),
    ];
    let r = direct("strips in line", &pts, &defs);
    assert!(
        line_between(
            &r,
            tectora_roof::LineKind::WallValley,
            (10.0, 3.0),
            (10.5, 3.0)
        ),
        "the wall valley in front of the joint"
    );
}

/// The same two strips (`14 - x` with an overhang of 0.5, `14.5 - x` with
/// 1.5): the step on `y = 3` is closed as inside the walls. In front of the
/// walls (`x > 10`) the lower side is a wall valley to its eave line, `x =
/// 10.5`, `0.5·√2`, and the higher side a verge to its own, `x = 11.5`,
/// `1.5·√2` (`MODEL-017`), by the definition and by `roof()`.
#[test]
fn the_step_between_two_strips_in_line_is_a_wall_valley_under_the_higher_verge() {
    let pts = [
        (0.0, 0.0),
        (10.0, 0.0),
        (10.0, 3.0),
        (10.0, 6.0),
        (0.0, 6.0),
    ];
    let defs = [
        (eave(45.0, 3.5), 0.5),
        (eave(45.0, 3.5), 0.5),
        (eave(45.0, 3.0), 1.5),
        (eave(45.0, 3.5), 0.5),
        (eave(45.0, 3.5), 0.5),
    ];
    let built = tectora_roof::roof(&walls(&pts, &defs)).expect("a rectangle");
    for (by, r) in [("direct", direct("step", &pts, &defs)), ("roof", built)] {
        // The lines on `y = 3` in front of the walls, by kind.
        let mut on: Vec<(tectora_roof::LineKind, f64)> = Vec::new();
        for l in &r.lines {
            let (a, b) = (l.a[0].min(l.b[0]), l.a[0].max(l.b[0]));
            if (l.a[1] - 3.0).abs() < 1e-6 && (l.b[1] - 3.0).abs() < 1e-6 && b > 10.0 + 1e-6 {
                let len = (b - a.max(10.0)) * 2f64.sqrt();
                match on.iter_mut().find(|(k, _)| *k == l.kind) {
                    Some((_, sum)) => *sum += len,
                    None => on.push((l.kind, len)),
                }
            }
        }
        assert_eq!(on.len(), 2, "{by}: {on:?}");
        for (kind, len) in on {
            use tectora_roof::LineKind::{VergeLeft, VergeRight, WallValley};
            let want = match kind {
                WallValley => 0.5 * 2f64.sqrt(),
                VergeLeft | VergeRight => 1.5 * 2f64.sqrt(),
                other => panic!("{by}: {other:?} on the step"),
            };
            assert!((len - want).abs() < 1e-6, "{by}: {kind:?} {len}");
        }
    }
}

/// A bay `[3, 6] x [-1, 0]` on the south side whose front `(3,-1)-(6,-1)`
/// has an overhang of 2.5 at 60 degrees (plane `4 + (y + 3.5)/tan 30°`):
/// its west side's plane `4 + (x - 2.5)` (45 degrees, eave 4) and its east
/// side's `4.05 + (6.5 - x)/tan 30°` (60 degrees, eave 4.05) both wrap in
/// front of it, each where it is below the front's plane, and their wraps
/// lie over each other in the middle. There the lower of the two is the
/// candidate, whatever the eaves, as round a corner (`MODEL-017`): at every
/// point of the front's strip where both lie below the front's plane, one
/// surface, at the lower of the two heights.
#[test]
fn overlapping_wraps_from_the_definition_give_the_lower_plane() {
    let pts = [
        (0.0, 0.0),
        (3.0, 0.0),
        (3.0, -1.0),
        (6.0, -1.0),
        (6.0, 0.0),
        (10.0, 0.0),
        (10.0, 8.0),
        (0.0, 8.0),
    ];
    let defs = [
        (eave(45.0, 3.5), 0.5),
        (eave(45.0, 4.0), 0.5),
        (eave(60.0, 4.0), 2.5),
        (eave(60.0, 4.05), 0.5),
        (eave(60.0, 3.5), 0.5),
        (eave(45.0, 3.0), 0.5),
        (eave(45.0, 3.5), 0.5),
        (eave(45.0, 3.0), 0.5),
    ];
    let r = direct("bay with overlapping wraps", &pts, &defs);
    let t60 = 60f64.to_radians().tan();
    let (mut n, mut x) = (0, 3.0137);
    while x < 6.0 {
        let mut y = -3.4871;
        while y < -1.0 {
            let (zw, ze, zf) = (
                4.0 + (x - 2.5),
                4.05 + (6.5 - x) * t60,
                4.0 + (y + 3.5) * t60,
            );
            if zw < zf - 1e-3 && ze < zf - 1e-3 {
                n += 1;
                let k = outside::built_layers(&r, (x, y));
                let want = zw.min(ze);
                assert!(
                    k.len() == 1 && (k[0] - want).abs() < 1e-6,
                    "({x:.3}, {y:.3}): {k:?}, by hand {want:.6}"
                );
            }
            y += 0.05;
        }
        x += 0.05;
    }
    assert!(n > 50, "points where both wrap: {n}");
}

/// The bay of `overlapping_wraps_from_the_definition_give_the_lower_plane`:
/// in front of the bay, where the front's own plane is below both sides'
/// wraps (near its eave, between the two hips), it is the candidate; the
/// wraps cover its wall line, so it is joined across its level lines with
/// the joined wraps beside it, the hips continued as `MODEL-002`'s roof
/// has them (`MODEL-017` rule 2): one surface there, the front's plane.
#[test]
fn a_front_beside_joined_wraps_from_the_definition_is_joined_across_their_hips() {
    let pts = [
        (0.0, 0.0),
        (3.0, 0.0),
        (3.0, -1.0),
        (6.0, -1.0),
        (6.0, 0.0),
        (10.0, 0.0),
        (10.0, 8.0),
        (0.0, 8.0),
    ];
    let defs = [
        (eave(45.0, 3.5), 0.5),
        (eave(45.0, 4.0), 0.5),
        (eave(60.0, 4.0), 2.5),
        (eave(60.0, 4.05), 0.5),
        (eave(60.0, 3.5), 0.5),
        (eave(45.0, 3.0), 0.5),
        (eave(45.0, 3.5), 0.5),
        (eave(45.0, 3.0), 0.5),
    ];
    let r = direct("bay front between hips", &pts, &defs);
    let t60 = 60f64.to_radians().tan();
    let (mut n, mut x) = (0, 3.0137);
    while x < 6.0 {
        let mut y = -3.4871;
        while y < -1.0 {
            let (zw, ze, zf) = (
                4.0 + (x - 2.5),
                4.05 + (6.5 - x) * t60,
                4.0 + (y + 3.5) * t60,
            );
            if zf < zw.min(ze) - 1e-3 {
                n += 1;
                let k = outside::built_layers(&r, (x, y));
                assert!(
                    k.len() == 1 && (k[0] - zf).abs() < 1e-6,
                    "({x:.3}, {y:.3}): {k:?}, by hand {zf:.6}"
                );
            }
            y += 0.05;
        }
        x += 0.05;
    }
    assert!(n > 10, "points of the front's own plane: {n}");
}

/// `MODEL-017`, scope: an L whose inside corner has eaves 0.5 apart is built
/// from the definition with one pitch and, since `MODEL-008` is asked on the
/// wall lines (decided 2026-12-23), also with 30 and 45 degrees there.
///
/// By hand: the wing's east plane, `3.5 + (4.5 - x) tan 30`, meets its west
/// plane `3.5 + x` at `x = t = 4.5 / (1 + √3)`. Its north hip and its valley
/// with the plane `7.5 - y` both go south by the height they rise, so it is
/// 3.5 m long all along: a plan of `3.5 (4.5 - t)`. Its overhang lies over
/// the lower roof between that valley, `0.5 tan 30` further south on the wall
/// line than on the eave line, where it is on `y = 4`, and the lower eave
/// `y = 4.5`: `0.5 (0.5 + 0.25 tan 30)` roofed twice. All else has 45
/// degrees, over the plan `9 x 5 + 5 x 3`: 82.717166 m² of roof.
#[test]
fn an_inside_corner_of_two_pitches_is_built_from_the_definition() {
    use tectora_roof::testing::{Path, roof_with};
    let scope = |pts: &[(f64, f64)], defs: &[(Profile, f64)]| {
        tectora_roof::testing::outside_pieces(&walls(pts, defs))
            .unwrap()
            .is_some()
    };
    let l = [
        (0.0, 0.0),
        (8.0, 0.0),
        (8.0, 4.0),
        (4.0, 4.0),
        (4.0, 7.0),
        (0.0, 7.0),
    ];
    let defs = |p: f64| {
        vec![
            (eave(45.0, 3.0), 0.5),
            (eave(45.0, 3.5), 0.5),
            (eave(45.0, 3.0), 0.5),
            (eave(p, 3.5), 0.5),
            (eave(45.0, 3.5), 0.5),
            (eave(45.0, 3.0), 0.5),
        ]
    };
    assert!(scope(&l, &defs(45.0)), "one pitch");
    assert!(scope(&l, &defs(30.0)), "two pitches");
    let t = 4.5 / (1.0 + 3f64.sqrt());
    let wing = 3.5 * (4.5 - t);
    let twice = 0.5 * (0.5 + 0.25 * tan(30.0));
    let area = (60.0 + twice - wing) * 2f64.sqrt() + wing / cos(30.0);
    assert!((area - 82.717166).abs() < 1e-6, "{area}");
    let drawn = walls(&l, &defs(30.0));
    for r in [roof_with(&drawn, Path::Direct), tectora_roof::roof(&drawn)] {
        let r = r.unwrap();
        assert!((r.area() - area).abs() < 1e-6, "{}", r.area());
        assert!((r.under_overhangs - twice).abs() < 1e-6);
    }
}

/// A rectangle `[0, 8] x [0, 6]` whose north side is two walls in line,
/// `(8,6)-(7.9,6)` (overhang 0.5, eave 3) and `(7.9,6)-(0,6)` (overhang 0.4,
/// eave 3.1), both at 45 degrees: one plane `3.5 + (6 - y)`, one run. The
/// east wall at 30 degrees (plane `3 + (8.5 - x)/√3`, eave 3) is the lower
/// on the north-east corner, so it wraps in front of the run up to the hip
/// where `(8.5 - x)/√3 = 0.5 + (6 - y)`: from `(8.5, 6.5)` through
/// `(7.9, 6.1536)` to `(7.634, 6)` on the wall line, past the short wall's
/// end. Its wrap lies in front of the run, not only of the wall at the
/// corner (`MODEL-017`): at every point of the second wall's strip below
/// the hip one surface, the east plane, nothing twice, and the hip one
/// straight line from `(4, 3.902)` inside the walls to `(8.5, 6.5)`:
/// `√(4.5² + 2.598² + 2.598²) = 5.8095` (as the old construction has it).
#[test]
fn a_wrap_from_the_definition_lies_in_front_of_its_neighbours_run() {
    let pts = [(0.0, 0.0), (8.0, 0.0), (8.0, 6.0), (7.9, 6.0), (0.0, 6.0)];
    let defs = [
        (eave(45.0, 3.0), 0.5),
        (eave(30.0, 3.0), 0.5),
        (eave(45.0, 3.0), 0.5),
        (eave(45.0, 3.1), 0.4),
        (eave(30.0, 3.0), 0.5),
    ];
    let r = direct("wrap along a run", &pts, &defs);
    let s3 = 3f64.sqrt();
    let mut n = 0;
    let mut x = 7.6411;
    while x < 7.9 {
        let mut y = 6.0013;
        while y < 6.4 {
            let (ze, zn) = (3.0 + (8.5 - x) / s3, 3.5 + (6.0 - y));
            if ze < zn - 1e-3 {
                n += 1;
                let k = outside::built_layers(&r, (x, y));
                assert!(
                    k.len() == 1 && (k[0] - ze).abs() < 1e-6,
                    "({x:.3}, {y:.3}): {k:?}, by hand {ze:.6}"
                );
            }
            y += 0.0101;
        }
        x += 0.0103;
    }
    assert!(n > 20, "{n} points below the hip");
    assert!(
        r.under_overhangs.abs() < 1e-9,
        "twice {}",
        r.under_overhangs
    );
    let hip: f64 = r
        .lines
        .iter()
        .filter(|l| l.kind == tectora_roof::LineKind::Hip && l.a[0].min(l.b[0]) >= 4.0 - 1e-6)
        .filter(|l| l.a[1].max(l.b[1]) > 3.0)
        .map(|l| l.length())
        .sum();
    assert!((hip - 33.75f64.sqrt()).abs() < 1e-3, "hip {hip}");
}

/// A plate `[0, 8] x [0, 6]` with a step of 4 mm in its south side: the
/// wall `(4,0)-(4,-0.004)` (overhang 0.3) between `(0,0)-(4,0)` and
/// `(4,-0.004)-(8,-0.004)` (overhangs 0.5). Its strip in front of it,
/// `[3.7, 4] x [-0.004, 0]`, would be joined to it only along the stretch
/// of its wall line just inside which the walls' roof carries its plane, at
/// most its 4 mm; a stretch not longer than `DRAWN_EPS` is not drawn, so
/// the strip is not roofed (decided 2026-12-21, overhang R8): nothing twice
/// (the old reading roofed it, 0.004 · 0.3 =
/// 0.0012 m² twice).
#[test]
fn a_strip_on_a_carried_stretch_shorter_than_drawn_is_not_roofed_from_the_definition() {
    let pts = [
        (0.0, 0.0),
        (4.0, 0.0),
        (4.0, -0.004),
        (8.0, -0.004),
        (8.0, 6.0),
        (0.0, 6.0),
    ];
    let r = direct(
        "step of 4 mm",
        &pts,
        &plate(&[0.5, 0.3, 0.5, 0.5, 0.8, 0.5]),
    );
    assert!(
        r.under_overhangs.abs() < 1e-9,
        "twice {}",
        r.under_overhangs
    );
}

/// The oracle on roofs of two pitches whose wraps go past a corner: the
/// bay with overlapping wraps (`MODEL-017`: the lower of two wraps, and its
/// front joined across their hips) and the wrap in front of a neighbour's
/// run. On these every wall carries its plane just
/// inside its wall line where its strip meets it, so `behind` is true.
#[test]
fn wraps_past_a_corner_from_the_definition_agree_with_the_oracle() {
    let check = |name: &str, pts: &[(f64, f64)], defs: &[(Profile, f64)]| {
        let input = walls(pts, defs);
        let r = direct(name, pts, defs);
        let diff = outside::differences(&input, &r, &|_, _| true, 0.1, 2e-5);
        assert!(
            diff.is_empty(),
            "{name}: {} grid points differ outside the walls, first {:?}",
            diff.len(),
            &diff[..diff.len().min(4)]
        );
    };
    let bay = [
        (0.0, 0.0),
        (3.0, 0.0),
        (3.0, -1.0),
        (6.0, -1.0),
        (6.0, 0.0),
        (10.0, 0.0),
        (10.0, 8.0),
        (0.0, 8.0),
    ];
    check(
        "overlapping wraps",
        &bay,
        &[
            (eave(45.0, 3.5), 0.5),
            (eave(45.0, 4.0), 0.5),
            (eave(60.0, 4.0), 2.5),
            (eave(60.0, 4.05), 0.5),
            (eave(60.0, 3.5), 0.5),
            (eave(45.0, 3.0), 0.5),
            (eave(45.0, 3.5), 0.5),
            (eave(45.0, 3.0), 0.5),
        ],
    );
    check(
        "wrap along a run",
        &[(0.0, 0.0), (8.0, 0.0), (8.0, 6.0), (7.9, 6.0), (0.0, 6.0)],
        &[
            (eave(45.0, 3.0), 0.5),
            (eave(30.0, 3.0), 0.5),
            (eave(45.0, 3.0), 0.5),
            (eave(45.0, 3.1), 0.4),
            (eave(30.0, 3.0), 0.5),
        ],
    );
}

/// Generated plate 0/31/27 (one of 300 in the pose check): the strip of the
/// wall `(7.5,6)-(7.5,8)` (plane `6 - (x - 7.5)`, eave 5.5) lies over the
/// strips of the run `(8,6)-(7.75,6)`, `(7.75,6)-(7.5,6)` (plane
/// `6 - (y - 6)`, eaves 5.2 and 4.5) and ends on its level line with the
/// run's plane going on beneath it: a `Valley` from the wall corner
/// `(7.5,6)` to the corner of the eave lines `(8,6.5)`, `√(3 · 0.5²) =
/// 0.866`, across the joint `x = 7.75` of the run's two strips. A side of
/// another face that only crosses it there does not make it that face's
/// side, so the mirror image has it too.
#[test]
fn a_valley_across_a_joint_of_a_run_from_the_definition_is_kept_in_every_pose() {
    let pts = [
        (0.0, 0.0),
        (3.0, 0.0),
        (8.0, 0.0),
        (8.0, 1.0),
        (8.0, 6.0),
        (7.75, 6.0),
        (7.5, 6.0),
        (7.5, 8.0),
        (5.5, 8.0),
        (5.5, 6.0),
        (4.5, 6.0),
        (0.0, 6.0),
    ];
    let over = [0.0, 0.8, 1.5, 1.5, 0.8, 1.5, 0.5, 0.0, 0.3, 0.8, 0.8, 0.5];
    let n = pts.len();
    let m_pts: Vec<(f64, f64)> = (0..n)
        .map(|i| (-pts[n - 1 - i].0, pts[n - 1 - i].1))
        .collect();
    let m_over: Vec<f64> = (0..n).map(|i| over[(2 * n - 2 - i) % n]).collect();
    for (name, r, sx) in [
        ("0/31/27", direct("0/31/27", &pts, &plate(&over)), 1.0),
        (
            "0/31/27 mirrored",
            direct("0/31/27 mirrored", &m_pts, &plate(&m_over)),
            -1.0,
        ),
    ] {
        assert!(
            line_between(
                &r,
                tectora_roof::LineKind::Valley,
                (7.5 * sx, 6.0),
                (8.0 * sx, 6.5)
            ),
            "{name}: the valley outside the walls"
        );
    }
}

/// Plate 0/31/27 again: the strip of `(7.75,6)-(7.5,6)` (eave 4.5, overhang
/// 1.5, plane `6 - (y - 6)`) ends at its wall's end `x = 7.75`; the strip
/// of `(8,6)-(7.75,6)` beside it has overhang 0.8 only, so the lower
/// strip's side `x = 7.75` is free for `y` from 6.8 to 7.5, and over it
/// lies the strip of `(7.5,6)-(7.5,8)` (eave 5.5, plane `6 - (x - 7.5)`,
/// above for `y > 6 + 0.25`). A higher plane stands across that side all
/// along, so it is a wall valley (`MODEL-017`; Fable decision 2026-12-22,
/// OPEN-008, withdraws the verge of overhang direct4 D2): `0.7·√2 =
/// 0.989949`, and the roof's verges are the rest, `3.8·√2` in all, drawn
/// and mirrored.
#[test]
fn a_sloping_side_of_a_lower_strip_under_a_higher_plane_is_a_wall_valley() {
    let pts = [
        (0.0, 0.0),
        (3.0, 0.0),
        (8.0, 0.0),
        (8.0, 1.0),
        (8.0, 6.0),
        (7.75, 6.0),
        (7.5, 6.0),
        (7.5, 8.0),
        (5.5, 8.0),
        (5.5, 6.0),
        (4.5, 6.0),
        (0.0, 6.0),
    ];
    let over = [0.0, 0.8, 1.5, 1.5, 0.8, 1.5, 0.5, 0.0, 0.3, 0.8, 0.8, 0.5];
    let n = pts.len();
    let m_pts: Vec<(f64, f64)> = (0..n)
        .map(|i| (-pts[n - 1 - i].0, pts[n - 1 - i].1))
        .collect();
    let m_over: Vec<f64> = (0..n).map(|i| over[(2 * n - 2 - i) % n]).collect();
    let r2 = 2f64.sqrt();
    for (name, r, sx) in [
        ("0/31/27", direct("0/31/27", &pts, &plate(&over)), 1.0),
        (
            "0/31/27 mirrored",
            direct("0/31/27 mirrored", &m_pts, &plate(&m_over)),
            -1.0,
        ),
    ] {
        let side = r.lines.iter().find(|l| {
            let at =
                |p: [f64; 3], x: f64, y: f64| (p[0] - x).abs() < 1e-6 && (p[1] - y).abs() < 1e-6;
            (at(l.a, 7.75 * sx, 6.8) && at(l.b, 7.75 * sx, 7.5))
                || (at(l.b, 7.75 * sx, 6.8) && at(l.a, 7.75 * sx, 7.5))
        });
        let kind = side.map(|l| l.kind);
        assert!(
            matches!(kind, Some(tectora_roof::LineKind::WallValley)),
            "{name}: the covered side is {kind:?}"
        );
        let verges = r.length(tectora_roof::LineKind::VergeLeft)
            + r.length(tectora_roof::LineKind::VergeRight)
            + r.length(tectora_roof::LineKind::VergeOblique);
        assert!(
            (verges - 3.8 * r2).abs() < 1e-6,
            "{name}: verges {verges:.6}, by hand {:.6}",
            3.8 * r2
        );
    }
}

/// Mixed roof 2/21/1977: the west side is two walls in line, `(0,8)-(0,6)`
/// (eave 4, overhang 2.5, plane `6.5 + x`) and `(0,6)-(0,0)` (eave 3,
/// overhang 2.5, plane `5.5 + x`), both 45 degrees; the north wall
/// `(10,8)-(0,8)` (eave 3, overhang 0.5, 30 degrees, plane
/// `3 + (8.5 - y)·tan 30°`) wraps round `(0,8)` in front of the upper one
/// and ends at the joint `y = 6`, level there at `3 + 2.5·tan 30° = 4.443`.
/// The lower strip goes on to the joint, its plane rising to 5.5 at its wall
/// line; just inside it the walls' roof is the north plane, below 5.5 for
/// `y > 8.5 - 2.5/tan 30° = 4.170`. So along the joint `y = 6` the lower
/// strip lies under the Wrap for `x < 2.5·(tan 30° - 1) = -1.057` and over
/// it beyond, and the upper strip's own plane is the surface over the joint
/// for `x < 2.5·tan 30° - 3.5 = -2.057`; along the wall line `x = 0` the
/// strip's top stands over the north plane for `y` in `[4.170, 6]`. Each
/// edge is named where it is lower or higher, cut where the two are level
/// (`MODEL-017`, `MODEL-010`): at the foot a `WallValley`, the top of a
/// piece that nothing goes on from its `ShedTop`, a sloping free edge its
/// verge.
#[test]
fn cheeks_at_a_joint_in_line_from_the_definition_are_named_where_they_are_lower_or_higher() {
    let pts = [
        (0.0, 0.0),
        (2.0, 0.0),
        (10.0, 0.0),
        (10.0, 8.0),
        (0.0, 8.0),
        (0.0, 6.0),
    ];
    let defs = [
        (eave(30.0, 3.0), 0.5),
        (eave(30.0, 3.5), 0.8),
        (eave(45.0, 3.5), 1.5),
        (eave(30.0, 3.0), 0.5),
        (eave(45.0, 4.0), 2.5),
        (eave(45.0, 3.0), 2.5),
    ];
    let r = direct("2/21/1977", &pts, &defs);
    let t30 = 30f64.to_radians().tan();
    let (x1, x2) = (2.5 * t30 - 3.5, 2.5 * (t30 - 1.0));
    let y0 = 8.5 - 2.5 / t30;
    use tectora_roof::LineKind::*;
    for (kind, a, b, what) in [
        (WallValley, (-2.5, 6.0), (x2, 6.0), "the lower strip's foot"),
        (
            ShedTop,
            (x1, 6.0),
            (x2, 6.0),
            "the wrap's top over the strip",
        ),
        (WallValley, (x2, 6.0), (0.0, 6.0), "the wrap's foot"),
        (VergeLeft, (x2, 6.0), (0.0, 6.0), "the strip's free edge"),
        (WallValley, (0.0, y0), (0.0, 6.0), "the north plane's foot"),
        (
            ShedTop,
            (0.0, y0),
            (0.0, 6.0),
            "the strip's top on its wall line",
        ),
    ] {
        assert!(line_between(&r, kind, a, b), "{what}: {kind:?} {a:?}-{b:?}");
    }
}

/// Mixed roof 2/21/5432: the wall `(10,0)-(10,1)` (eave 4, overhang 0.5,
/// 60 degrees, plane `B = 4 + (10.5 - x)·t`, `t = tan 60°`) ends at the
/// inside corner `(10,1)` of a wing `[10,13] x [1,3]`; its band `x` in `[10,
/// 10.5]` goes on past its end over the wing's south plane `S = 3.5 + (y -
/// 1)·t`. Behind the wall line `x = 10` its plane stands as far as `y = 2 -
/// 0.5·t = 1.134`, where the wing's north plane `N = 6 - y` (eave 3, 45
/// degrees) is level with it: the two share a hip there, so both go on, to
/// that hip continued `y = 2 - (10.5 - x)·t` (`MODEL-017`; Fable decision
/// 2026-12-22, OPEN-008; review 67 ended the band square at 1.134).
///
/// With `u = 10.5 - x`: `S` comes up to `B` at `y = 1 + 1/(2t) + u` and to
/// `N` on the wing's ridge `y = r = (2.5 + t)/(1 + t) = 1.549038`; the three
/// meet at `u0 = (1 - 1/(2t))/(1 + t) = 0.260363`. So over `S` lie `B`,
/// `min(r - 1, 1/(2t) + u, 1 - u·t)` wide, and beyond the hip `N` up to the ridge.
/// Plan twice `∫ min(0.549038, 0.288675 + u) du` over 0.5, `0.274519 -
/// u0²/2 = 0.240625`; `N`'s part of it is the triangle `(0.5 - u0)²·t/2 =
/// 0.049734`, `B`'s the rest, 0.190891. The band square at 1.134 had
/// 0.066987 of `B`, area 116.412726: now `116.412726 + (0.190891 -
/// 0.066987)·2 + 0.049734·√2 = 116.730868`.
///
/// Lines: the hip on the overhang, from `(10, 1.134)` to `(10.239637,
/// 1.549038)`, falls as `N` does, 0.415063: `√(0.239637² + 2·0.415063²) =
/// 0.634020`; it is one line with its part inside, which starts at `(9.870,
/// 0.909)` where `N`, `B` and the house's south plane `3.5 + (y + 0.01)·t`
/// meet. `B` ends on `S` in a valley from `(10.239637, 1.549038)` to
/// `(10.5, 1.288675)`, `u0·√(2 + 3) = 0.582190`, and at its eave from
/// there back to the house. The wing's ridge comes in to `x = 10.239637`.
/// No line is left of `B`'s verge at 1.134 nor of `N`'s on `x = 10` (1 and
/// 0.586988 m before); under both, `S` has one `WallValley` on `x = 10` from
/// 1 to `r`, `0.549038 / cos 60° = 1.098076`.
#[test]
fn a_band_past_its_walls_end_goes_on_to_the_hip_it_shares_with_the_plane_beside_it() {
    let pts = [
        (0.0, 0.0),
        (10.0, 0.0),
        (10.0, 1.0),
        (13.0, 1.0),
        (13.0, 3.0),
        (10.0, 3.0),
        (10.0, 6.0),
        (0.0, 6.0),
    ];
    let defs = [
        (eave(60.0, 3.5), 0.01),
        (eave(60.0, 4.0), 0.5),
        (eave(60.0, 3.5), 0.0),
        (eave(45.0, 4.0), 0.3),
        (eave(45.0, 3.0), 0.0),
        (eave(45.0, 3.5), 0.0),
        (eave(45.0, 4.0), 0.0),
        (eave(60.0, 3.0), 0.5),
    ];
    let input = walls(&pts, &defs);
    let t = 60f64.to_radians().tan();
    let ridge = (2.5 + t) / (1.0 + t);
    let u0 = (1.0 - 0.5 / t) / (1.0 + t);
    let twice = 0.5 * (ridge - 1.0) - 0.5 * u0 * u0;
    let north = 0.5 * (0.5 - u0).powi(2) * t;
    let area = 116.412726 + (twice - north - 0.5 * (1.0 - 0.5 * t)) * 2.0 + north * 2f64.sqrt();
    use tectora_roof::LineKind::*;
    for (pose, w, _) in eight_poses(&input) {
        let r = tectora_roof::roof(&w).unwrap_or_else(|e| panic!("{pose}: {e:?}"));
        assert!((r.under_overhangs - twice).abs() < 1e-6, "{pose}");
        assert!((twice - 0.240625).abs() < 1e-6);
        assert!((r.area() - area).abs() < 2e-6, "{pose}: {}", r.area());
        assert_eq!(r.length(ShedTop), 0.0, "{pose}: no band in the air");
        assert_eq!(r.length(VergeOblique), 0.0, "{pose}");
        for (kind, length) in [
            (Valley, u0 * 5f64.sqrt()),
            (WallValley, 2.0 * (ridge - 1.0)),
        ] {
            assert!(
                r.lines
                    .iter()
                    .any(|l| l.kind == kind && (l.length() - length).abs() < 1e-6),
                "{pose}: {kind:?} {length}"
            );
        }
        for gone in [1.0, 0.586988] {
            assert!(
                !r.lines.iter().any(|l| {
                    matches!(l.kind, VergeLeft | VergeRight) && (l.length() - gone).abs() < 1e-5
                }),
                "{pose}: a verge of {gone}"
            );
        }
    }
    let r = tectora_roof::roof(&input).unwrap();
    // The hip is one line from inside the house to the wing's ridge; the
    // part on the overhang starts on `x = 10`.
    let hip = r
        .lines
        .iter()
        .find(|l| {
            l.kind == Hip
                && [l.a, l.b]
                    .iter()
                    .any(|p| (p[0] - (10.5 - u0)).abs() < 1e-6 && (p[1] - ridge).abs() < 1e-6)
        })
        .expect("the hip up to the wing's ridge");
    let part = hip.length() * (0.5 - u0) / (hip.a[0] - hip.b[0]).abs();
    assert!((part - 0.634020).abs() < 1e-6, "on the overhang {part}");
    assert!(line_between(&r, WallValley, (10.0, 1.0), (10.0, ridge)));
}

/// A rectangle 6 x 6 whose every wall is at 3.5 on its wall line, the east
/// wall's profile breaking from 45 to 60 degrees exactly there (eave 3,
/// overhang 0.5, knot at 3.5): its overhang and its plane inside meet on
/// its wall line, the pitch break, a `Break` along the whole wall
/// (`MODEL-010`), as the sweep has it. The north wall's eave 2.8 (overhang
/// 0.7) puts the roof in the direct scope.
#[test]
fn a_pitch_break_on_the_wall_line_from_the_definition_is_a_break() {
    let pts = rect(6.0, 6.0);
    let defs = [
        (eave(45.0, 3.0), 0.5),
        (broken(45.0, 3.0, &[(3.5, 60.0)]), 0.5),
        (eave(45.0, 2.8), 0.7),
        (eave(45.0, 3.0), 0.5),
    ];
    let r = direct("break on the wall line", &pts, &defs);
    assert!(
        line_between(&r, tectora_roof::LineKind::Break, (6.0, 0.0), (6.0, 6.0)),
        "the break on the wall line: {:?}",
        r.lines
            .iter()
            .filter(|l| l.kind == tectora_roof::LineKind::Break)
            .collect::<Vec<_>>()
    );
}

/// h/2026/7308: two parallel planes that meet level, the lower one steeper
/// and both rising the same way, are a `Break` (`MODEL-010`: a plane ends on
/// a parallel plane that goes on), in front of a gable as inside the walls;
/// a `Ridge` is where two planes close. The south wall of the wing (eave
/// 4.45, eave line `y = 0`, 50 degrees) and that of the house (3.8 at 50
/// degrees, 5.7 at 25, eave line `y = -0.9`) meet where `4.45 + y·tan 50 =
/// 5.7 + (y - y0)·tan 25`, `y0 = -0.9 + 1.9/tan 50 = 0.694289` the house's
/// own break: `y = 1.276798`. The break runs from the valley of the wing's
/// west end to the gable's eave line at `x = 14.1`, and the ridge is the
/// house's alone, `y = 3.7` above both.
#[test]
fn a_break_between_parallel_planes_goes_on_in_front_of_a_gable_as_a_break() {
    let pts = [
        (0.0, 0.0),
        (10.8, 0.0),
        (10.8, 0.9),
        (13.2, 0.9),
        (13.2, 5.75),
        (10.8, 5.75),
        (10.8, 7.4),
        (0.0, 7.4),
    ];
    let low = || (broken(50.0, 3.8, &[(5.7, 25.0)]), 0.9);
    let high = || (broken(50.0, 4.45, &[(6.35, 25.0)]), 0.9);
    let west = (broken(50.0, 3.8, &[(5.7, 25.0)]), 0.6);
    let end = (gable(), 0.9);
    let defs = [low(), low(), high(), end, high(), low(), low(), west];
    let (steep, flat) = (tan(50.0), tan(25.0));
    let y0 = -0.9 + 1.9 / steep;
    let y = (5.7 - 4.45 - y0 * flat) / (steep - flat);
    assert!((y - 1.276798).abs() < 1e-6, "{y}");
    let r = direct("h/2026/7308", &pts, &defs);
    use tectora_roof::LineKind::{Break, Ridge};
    assert!(
        line_between(&r, Break, (10.8, y), (14.1, y)),
        "{:?}",
        r.lines
    );
    assert!(
        !r.lines
            .iter()
            .any(|l| l.kind == Ridge && l.a[0].max(l.b[0]) > 13.2 && (l.a[1] - y).abs() < 1e-3),
        "no ridge where both planes rise the same way"
    );
}

/// A plate whose outline has an outside corner sharper than a right angle,
/// `(8,0)` between `(0,0)-(8,0)` and `(8,0)-(6,4)` (63.4 degrees): the
/// Corner zone of `MODEL-017` there (in front of neither wall, between both
/// wall lines and their eave lines) meets the two Fronts only in the wall
/// corner, so rule 2 leaves it unjoined, and the plan past the first wall's
/// end behind the second's wall line is no wall's candidate; the roof of
/// the eave outline covers both. Until that is decided the roof keeps the
/// sweep (comb roofs of the work bound, 0.2292 m² of corner).
#[test]
fn an_outside_corner_sharper_than_a_right_angle_is_not_built_from_the_definition() {
    let pts = [(0.0, 0.0), (8.0, 0.0), (6.0, 4.0), (0.0, 4.0)];
    let input = walls(&pts, &plate(&[0.3, 0.2, 0.5, 0.4]));
    assert_eq!(
        tectora_roof::testing::outside_out_of_scope(&input).unwrap(),
        Some("outside corner sharper than a right angle")
    );
    let square = walls(&rect(8.0, 4.0), &plate(&[0.3, 0.2, 0.5, 0.4]));
    assert_eq!(
        tectora_roof::testing::outside_out_of_scope(&square).unwrap(),
        None
    );
}

/// A plate with an inside corner that is no right angle, `(4,3)` between
/// `(8,3)-(4,3)` and `(4,3)-(3,7)` (256 degrees inside): each strip, ending at its
/// wall's end (`MODEL-017`), reaches past the other's eave line, where the
/// roof of the eave outline (`MODEL-002`) ends. Until that is decided the
/// roof keeps the sweep (a star of 10 corners: 0.0907 m² more from the
/// definition).
#[test]
fn an_inside_corner_that_is_no_right_angle_is_not_built_from_the_definition() {
    let pts = [
        (0.0, 0.0),
        (8.0, 0.0),
        (8.0, 3.0),
        (4.0, 3.0),
        (3.0, 7.0),
        (0.0, 7.0),
    ];
    let input = walls(&pts, &plate(&[0.3, 0.2, 0.5, 0.4, 0.6, 0.3]));
    assert_eq!(
        tectora_roof::testing::outside_out_of_scope(&input).unwrap(),
        Some("inside corner that is no right angle")
    );
}

/// A comb of 50 teeth (1 wide, 3 deep, 1 apart) on a back 2 deep, square at
/// both ends, overhangs 0.3, 0.2, 0.25, 0.1 in turn on a plate (202 walls,
/// in the direct scope): the roof from the definition needs no more than
/// half as many steps again as the sweep (`MODEL-014`). A band carried past
/// a wall's end is built only as far as the faces of the walls' roof it can
/// lie over reach (it was 1.94 times the sweep's, 2.5 times on 100 teeth).
#[test]
fn a_long_comb_from_the_definition_needs_about_the_sweeps_work() {
    use std::sync::atomic::{AtomicU64, Ordering};
    static N: AtomicU64 = AtomicU64::new(0);
    fn charge(k: u64) {
        N.fetch_add(k, Ordering::Relaxed);
    }
    let teeth = 50;
    let mut pts = vec![(0.0, -2.0), (2.0 * teeth as f64 - 1.0, -2.0)];
    for t in (0..teeth).rev() {
        let x = 2.0 * t as f64;
        pts.extend([(x + 1.0, 0.0), (x + 1.0, 3.0), (x, 3.0), (x, 0.0)]);
    }
    pts.dedup();
    let over: Vec<f64> = (0..pts.len())
        .map(|i| [0.3, 0.2, 0.25, 0.1][i % 4])
        .collect();
    let input = walls(&pts, &plate(&over));
    assert!(
        tectora_roof::testing::outside_pieces(&input)
            .unwrap()
            .is_some()
    );
    let steps = |path| {
        N.store(0, Ordering::Relaxed);
        let r =
            tectora_roof::work::metered(charge, || tectora_roof::testing::roof_with(&input, path));
        (r.unwrap().area(), N.load(Ordering::Relaxed))
    };
    let (a, sweep) = steps(tectora_roof::testing::Path::Sweep);
    let (b, direct) = steps(tectora_roof::testing::Path::Direct);
    assert!((a - b).abs() < 1e-6, "{a} {b}");
    assert!(
        direct as f64 <= 1.5 * sweep as f64,
        "direct {direct} sweep {sweep}"
    );
}

/// MODEL-017 and MODEL-014 on roofs the definition leaves undecided. It
/// stops as soon as it knows that: at a crossing in front of a gable, a band
/// beside a valley or a piece left bare it takes fewer steps than the
/// tentative roof built for tests, whose failure can then stand in for no
/// reason. And one work meter runs over both constructions and over the
/// check that the sweep's roof is whole: the steps of `roof` are those of
/// the three together, and the check takes some of its own.
#[test]
fn an_undecided_roof_stops_the_definition_and_both_constructions_are_metered() {
    use std::sync::atomic::{AtomicU64, Ordering};
    use tectora_roof::testing::{Path, roof_with};
    static N: AtomicU64 = AtomicU64::new(0);
    fn charge(k: u64) {
        N.fetch_add(k, Ordering::Relaxed);
    }
    let steps = |f: &dyn Fn() -> bool| {
        N.store(0, Ordering::Relaxed);
        let ok = tectora_roof::work::metered(charge, f);
        (ok, N.load(Ordering::Relaxed))
    };
    let t30 = 1.0 / 30f64.to_radians().tan();
    let bare = rows(&[
        [0.0, 0.0, 2.0, 0.0, 0.5, 3.0, t30],
        [2.0, 0.0, 10.0, 0.0, 0.8, 3.5, t30],
        [10.0, 0.0, 10.0, 8.0, 1.5, 3.5, 1.0],
        [10.0, 8.0, 0.0, 8.0, 0.5, 3.0, t30],
        [0.0, 8.0, 0.0, 6.0, 2.5, 4.0, 1.0],
        [0.0, 6.0, 0.0, 0.0, 2.5, 3.0, 1.0],
    ]);
    let crossing = walls(
        &rect(10.0, 6.0),
        &[
            (common::gable(), 1.5),
            (eave(60.0, 3.0), 0.01),
            (eave(45.0, 3.5), 0.01),
            (eave(45.0, 4.0), 0.8),
        ],
    );
    for (name, input) in [("left bare", &bare), ("crossing", &crossing)] {
        let (held, direct) = steps(&|| roof_with(input, Path::Direct).is_ok());
        let (built, tentative) = steps(&|| roof_with(input, Path::Undecided).is_ok());
        let (_, sweep) = steps(&|| roof_with(input, Path::Sweep).is_ok());
        let (_, whole) = steps(&|| roof_with(input, Path::SweepWhole).is_ok());
        let (_, all) = steps(&|| tectora_roof::roof(input).is_ok());
        assert!(!held && built, "{name}");
        assert!(direct < tentative, "{name}: {direct} of {tentative}");
        assert!(direct > 0 && sweep > 0, "{name}: {direct}, {sweep}");
        // The sweep's roof with its check, asked alone, asks once more why
        // the definition has none.
        assert!(whole > sweep + direct, "{name}: {whole}, {sweep}, {direct}");
        let check = whole - sweep - direct;
        assert_eq!(all, direct + sweep + check, "{name}");
    }
}

/// Every pose of `ws`: as drawn, mirrored and turned by 37 degrees (and
/// moved), each from every start wall.
fn poses(ws: &[tectora_roof::Wall]) -> Vec<(String, Vec<tectora_roof::Wall>)> {
    use tectora_roof::{V2, Wall};
    let mirrored: Vec<Wall> = ws
        .iter()
        .rev()
        .map(|w| Wall {
            a: V2::new(-w.b.x, w.b.y),
            b: V2::new(-w.a.x, w.a.y),
            ..w.clone()
        })
        .collect();
    let (c, s) = (37f64.to_radians().cos(), 37f64.to_radians().sin());
    let t = |p: V2| V2::new(p.x * c - p.y * s + 3.0, p.x * s + p.y * c - 2.0);
    let turned: Vec<Wall> = ws
        .iter()
        .map(|w| Wall {
            a: t(w.a),
            b: t(w.b),
            ..w.clone()
        })
        .collect();
    let mut out = Vec::new();
    for (hand, set) in [
        ("drawn", ws.to_vec()),
        ("mirrored", mirrored),
        ("turned", turned),
    ] {
        for start in 0..set.len() {
            let mut w = set.clone();
            w.rotate_left(start);
            out.push((format!("{hand} from wall {start}"), w));
        }
    }
    out
}

/// A roof's figures by hand: area, plan roofed twice, and the lines by
/// kind (`Eave`, `Hip`, `Ridge`, `Valley`, the verges together, since a
/// mirror swaps left and right, `WallValley`).
struct Figures {
    area: f64,
    twice: f64,
    eave: f64,
    hip: f64,
    ridge: f64,
    valley: f64,
    verge: f64,
    wall_valley: f64,
}

/// Asserts that the sweep refuses `pts` for its geometry and that `roof()`
/// builds it from the definition with `fig` in every pose.
fn switched(name: &str, pts: &[(f64, f64)], over: &[f64], fig: &Figures) {
    use tectora_roof::LineKind::*;
    let input = walls(pts, &plate(over));
    let swept = tectora_roof::testing::roof_with(&input, tectora_roof::testing::Path::Sweep);
    assert!(
        matches!(swept, Err(tectora_roof::RoofError::NotCovered(_))),
        "{name}: the sweep gives {:?}",
        swept.map(|r| r.area())
    );
    let mut rep = Report::default();
    for (pose, ws) in poses(&input) {
        let mut c = Case::new(format!("{name} {pose}"));
        match tectora_roof::roof(&ws) {
            Ok(r) => {
                c.eq("area", r.area(), fig.area);
                c.eq("twice", r.under_overhangs, fig.twice);
                c.len(&r, Eave, fig.eave);
                c.len(&r, Hip, fig.hip);
                c.len(&r, Ridge, fig.ridge);
                c.len(&r, Valley, fig.valley);
                c.eq(
                    "verges",
                    r.length(VergeLeft) + r.length(VergeRight) + r.length(VergeOblique),
                    fig.verge,
                );
                c.len(&r, WallValley, fig.wall_valley);
                c.only(
                    &r,
                    &[
                        Eave,
                        Hip,
                        Ridge,
                        Valley,
                        VergeLeft,
                        VergeRight,
                        VergeOblique,
                        WallValley,
                    ],
                );
            }
            Err(e) => c.eq(&format!("{e:?}"), 1.0, 0.0),
        }
        rep.add(c);
    }
    rep.finish(name);
}

/// Plate 4/3/2395, which the sweep refuses ("the overhang of a higher eave
/// has no plane"): the house `[0, 8] x [0, 6]` with a bump `[4, 7] x [6,
/// 6.25]` on the north side; overhangs from `(0, 0)` 1, 0, 2, 1, 0.75,
/// 0.75, 0, 2.25. Every plane is at 6 on its wall line (45 degrees), so
/// inside the walls the roof is `6 +` the distance to the outline.
///
/// By hand. Ridge `y = 3`, `x` 3 to 5 at 9, and over the bump `x = 5.5`,
/// `y` 4.5 to 4.75 at 7.5: 2.25. Hips from `(0,0)` (on to the eave corner
/// `(-1,-1)`) 4, from `(8,0)` 3, from `(8,6)` 3, from `(0,6)` 3, from
/// `(4,6.25)` and `(7,6.25)` out to the eave corners `(3.25,7)` and
/// `(7.75,7)` and in to `(5.5,4.75)` 2.25 each: `17.5·√3`. Valleys: the
/// west bump corner `(4,6)` to `(5.5,4.5)` 1.5, and the east one: the bump's
/// east plane `13 - x` (eave 5) lies over the north strip `12 - y` (eave 4)
/// of `(8,6)-(7,6)` between their level line `y = x - 1` and the hip `y = x
/// - 0.75`, and ends on that level line, `(5.5,4.5)` to `(8,7)`, 2.5:
/// `4·√3`. Eaves `9 + 7 + 4 + 1 + 4.5 + 1 + 6 = 32.5` (the south `y = -1`
/// from the hip, the west `x = -2.25`, the walls without overhang `y = 6`
/// and `x = 8` at 6, the bump's west strip, its north eave between the
/// hips, the strip of `(8,6)-(7,6)`). Verges: south-west corner zone
/// `y = -1` 1.25, `x = 8` below the house 1 and above it 2, the west strip at
/// `y = 6` 2.25, the east plane's end `y = 7` 0.25, and the north strip's
/// side `x = 7` from 6.25 to 8, under the bump's north strip from 6.25 to 7,
/// a verge from there on, 1: `7.75·√2`. WallValleys: the bump's west strip
/// against the house's north plane on `y = 6`, 0.75, and the north strip on
/// `x = 7` against the bump's east plane, 0.25, and against the strip above
/// it up to `y = 7`, 0.75 (Fable decision 2026-12-22, OPEN-008): `1.75·√2`.
/// Roofed twice: under the east plane 0.21875, under the north strip's
/// corner triangle `(7,6.25) (7,7) (7.75,7)` 0.28125: 0.5. Plan `48.75`
/// inside, `28.75` once outside, so the area is
/// `(48.75 + 28.75 + 0.5)·√2 = 78·√2`.
#[test]
fn a_bump_the_sweep_refuses_is_built_from_the_definition_in_every_pose() {
    let (r2, r3) = (2f64.sqrt(), 3f64.sqrt());
    switched(
        "4/3/2395",
        &[
            (0.0, 0.0),
            (8.0, 0.0),
            (8.0, 6.0),
            (7.0, 6.0),
            (7.0, 6.25),
            (4.0, 6.25),
            (4.0, 6.0),
            (0.0, 6.0),
        ],
        &[1.0, 0.0, 2.0, 1.0, 0.75, 0.75, 0.0, 2.25],
        &Figures {
            area: 78.0 * r2,
            twice: 0.5,
            eave: 32.5,
            hip: 17.5 * r3,
            ridge: 2.25,
            valley: 4.0 * r3,
            verge: 7.75 * r2,
            wall_valley: 1.75 * r2,
        },
    );
}

/// Plate 4/1/1557, which the sweep refuses ("the overhang of a higher eave
/// has no plane"): the house `[0, 8] x [0, 6]` with a bay `[-1, 0] x [3.5,
/// 4]` on the west side; overhangs from `(0, 0)` 0.5, 0.4, 0, 1, 3, 0, 0,
/// 1.5, 45 degrees, every plane at 6 on its wall line.
///
/// By hand. The bay's north wall `(0,4)-(-1,4)` has the low eave 3 and the
/// strip `[-1, 0] x [4, 7]` (plane `10 - y`); the west wall above the bay
/// `(0,6)-(0,4)` (eave 5, plane `6 + x`) lies over it on `[-1, 0] x [4, 6]`
/// where `10 - y` is below, `y > 4 - x`, and goes where it would lie under
/// a lower eave's plane: roofed twice `2 - 0.5 = 1.5`, and their level line
/// is a `Valley` from `(0,4)` out to `(-1,5)` 1.25, in to `(0.25,3.75)`
/// 0.25; with the valley from `(0,3.5)` to `(0.25,3.75)` 0.25: `1.5·√3`.
/// Ridges: the house `y = 3` 2, the bay `y = 3.75` from `x = -0.75` to
/// 0.25 at 6.25 1: 3. Hips: from `(0,0)` out to `(-0.5,-0.5)` 3.5, from
/// `(8,0)` out to `(8.4,-0.4)` 3.4, from `(8,6)` 3, from `(0,6)` 3, the
/// bay's two 0.25 each: `13.4·√3`. Eaves `8.9 + 6.4 + 8 + 4 + 1 + 1 + 0.5 +
/// 1` (south from the hip to the east eave line, east, the north wall
/// without overhang at 6, west below the bay, the upper west strip below
/// `y = 6` from 5, the bay's north strip, the bay's west and south walls
/// without overhang at 6) `= 30.8`. Verges: `y = -0.5` west of the hip 1,
/// `x = 8.4` below the south eave 0.1, the east strip's end `y = 6` 0.4,
/// the upper west strip's end `y = 6` 1, the bay strip's sides `x = -1`
/// (`y` 4 to 7; the upper west strip over it ends on the same line, so
/// nothing stands across) 3 and `x = 0` above
/// `y = 6` 1, the lower west strip's end `y = 3.5` west of the bay 0.5:
/// `7·√2`. WallValleys: the bay strip against the walls' roof on `x = 0`, 2,
/// the lower west strip against the bay on `y = 3.5`, 1: `3·√2`. Plan
/// `48.5` inside, `4.95 + 5.25 + 2.4 + 3 = 15.6` once outside: area
/// `(48.5 + 15.6 + 1.5)·√2 = 65.6·√2`.
#[test]
fn a_bay_with_a_low_eave_the_sweep_refuses_is_built_from_the_definition_in_every_pose() {
    let (r2, r3) = (2f64.sqrt(), 3f64.sqrt());
    switched(
        "4/1/1557",
        &[
            (0.0, 0.0),
            (8.0, 0.0),
            (8.0, 6.0),
            (0.0, 6.0),
            (0.0, 4.0),
            (-1.0, 4.0),
            (-1.0, 3.5),
            (0.0, 3.5),
        ],
        &[0.5, 0.4, 0.0, 1.0, 3.0, 0.0, 0.0, 1.5],
        &Figures {
            area: 65.6 * r2,
            twice: 1.5,
            eave: 30.8,
            hip: 13.4 * r3,
            ridge: 3.0,
            valley: 1.5 * r3,
            verge: 7.0 * r2,
            wall_valley: 3.0 * r2,
        },
    );
}

/// Plate 4/3/1396, which the sweep refuses ("the overhang of a higher eave
/// ends above a lower roof"): the house `[0, 10] x [0, 6]` with a shallow
/// bay `[-0.25, 0] x [2, 4]` on the west side; overhangs from `(0, 0)` 1.5,
/// 3, 0, 2, 2.25, 0.25, 0.75, 3, 45 degrees, every plane at 6 on its wall
/// line. The west walls above and below the bay have the planes `6 + x`
/// (eaves 4 and 3), the bay's north, west and south walls `10 - y`, `6.25 +
/// x`, `4 + y` (eaves 3.75, 5.75, 5.25).
///
/// By hand. Ridges: the house `y = 3`, `x` 3 to 7, the bay `y = 3` from
/// 0.75 to 1 at 7: 4.25. Hips: `(0,0)` out to `(-1.5,-1.5)` 4.5, `(10,0)`
/// out to `(11.5,-1.5)` 4.5, `(10,6)` 3, `(0,6)` 3, the bay's corners from
/// the corners of their eave lines `(-0.5,4.25)` and `(-0.5,1.75)` to
/// `(0.75,3)` 1.25 each: `17.5·√3`. Valleys: the upper west plane (eave 4)
/// over the bay's north strip (eave 3.75) ends on their level line `y = 4 -
/// x`, from `(-0.5,4.5)` to `(1,3)` 1.5; the bay's south strip (eave 5.25)
/// over the lower west plane (eave 3) on `y = 2 + x` from `(-0.5,1.5)` to
/// `(1,3)` 1.5: `3·√3`. Eaves `13 + 7.5 + 10 + 2 + 3.5 + 2.5 + 0.5 = 39`.
/// Verges: south `y = -1.5` west of the hip 1.5 and east of it 1.5, the
/// east strip's end `y = 6` 3, the upper west strip's ends `y = 6` 2 and `y
/// = 4` (`x` -2 to -0.5) 1.5, the lower west strip's end `y = 2` (`x` -3 to
/// -0.5) 2.5, the bay's north strip's sides `x = -0.5` 0.5 and `x = 0` above
/// `y = 6` 0.25, the south strip's side `x = -0.5` 0.25: `13·√2`.
/// WallValleys: the bay's north strip on `x = 0` 2 and the lower west strip
/// on `y = 2` 0.25 against the walls' roof; and under a higher plane across
/// (Fable decision 2026-12-22, OPEN-008) the ends of both west strips under
/// the bay's west plane, `x` -0.5 to -0.25, 0.25 each, and the north
/// strip's side `x = -0.5` under the upper west plane from their level line
/// at `y = 4.5` to that plane's end `y = 6`, 1.5: `4.25·√2`; the
/// upper west plane under the bay's north strip ending above it on the hip
/// line `(-0.5,4.25)-(-0.25,4)` `0.25·√3` and on `x = -0.5` level at 5.5,
/// 0.25. Roofed twice: the upper west plane over the north strip `0.875`,
/// the bay's west plane over the upper and lower west planes `0.03125`
/// each, the south strip over the lower west plane `0.09375`: `1.03125`.
/// Plan `60.5` inside, `24 + 18 + 6 + 4 + 0.125 + 0.5 = 52.625` once
/// outside: area `(60.5 + 52.625 + 1.03125)·√2 = 114.15625·√2`.
#[test]
fn a_shallow_bay_the_sweep_refuses_is_built_from_the_definition_in_every_pose() {
    let (r2, r3) = (2f64.sqrt(), 3f64.sqrt());
    switched(
        "4/3/1396",
        &[
            (0.0, 0.0),
            (10.0, 0.0),
            (10.0, 6.0),
            (0.0, 6.0),
            (0.0, 4.0),
            (-0.25, 4.0),
            (-0.25, 2.0),
            (0.0, 2.0),
        ],
        &[1.5, 3.0, 0.0, 2.0, 2.25, 0.25, 0.75, 3.0],
        &Figures {
            area: 114.15625 * r2,
            twice: 1.03125,
            eave: 39.0,
            hip: 17.5 * r3,
            ridge: 4.25,
            valley: 3.0 * r3,
            verge: 13.0 * r2,
            wall_valley: 4.25 * r2 + 0.25 * r3 + 0.25,
        },
    );
}

/// Walls from rows `x0 y0 x1 y1 overhang eave run-per-rise`, one plane each.
fn rows(r: &[[f64; 7]]) -> Vec<tectora_roof::Wall> {
    r.iter()
        .map(|w| tectora_roof::Wall {
            a: tectora_roof::V2::new(w[0], w[1]),
            b: tectora_roof::V2::new(w[2], w[3]),
            overhang: w[4],
            eave_wall: true,
            profile: Profile::new(vec![tectora_roof::Knot {
                z: w[5],
                slope: w[6],
            }])
            .unwrap(),
            yields: false,
            direction: None,
        })
        .collect()
}

const LEFT_BARE: &str = "the roof outside the walls leaves a piece of an overhang without roof";
const NOT_CARRIED: &str = "the roof outside the walls has a plane its walls do not carry";

/// Asserts in every pose of `input` that the definition leaves the roof
/// undecided by the name `why`, and that `roof()` gives the sweep's result
/// (its roof, or its refusal by the name `swept`).
fn held(name: &str, input: &[tectora_roof::Wall], why: &str, swept: Option<&str>) {
    let mut rep = Report::default();
    for (pose, ws) in poses(input) {
        let mut c = Case::new(format!("{name} {pose}"));
        match tectora_roof::testing::roof_with(&ws, tectora_roof::testing::Path::Direct) {
            Err(tectora_roof::RoofError::NotCovered(s)) if s.text() == why => {}
            other => c
                .errors
                .push(format!("direct {:?}", other.map(|r| r.area()))),
        }
        let sweep = tectora_roof::testing::roof_with(&ws, tectora_roof::testing::Path::Sweep);
        let got = tectora_roof::roof(&ws);
        match (swept, &sweep, &got) {
            (
                Some(n),
                Err(tectora_roof::RoofError::NotCovered(s)),
                Err(tectora_roof::RoofError::NotCovered(t)),
            ) if s.text() == n && t.text() == n => {}
            (None, Ok(a), Ok(b)) if a == b => {}
            _ => c.errors.push(format!(
                "sweep {:?}, roof() {:?}",
                sweep.as_ref().map(|r| r.area()),
                got.as_ref().map(|r| r.area())
            )),
        }
        rep.add(c);
    }
    rep.finish(name);
}

/// Plate 4/1/265, which the sweep refuses ("the overhang of a higher eave
/// has no plane"). The Front of `(6,3)-(6,4)` (overhang 3, plane `12 - x`,
/// eave 3) is free under rule 1 on the triangle `(6,3) (6,4) (7,4)`, joined
/// to its wall, and on `(6.25,3) (7,3) (7,3.75)` with `[7, 9] x [3, 4]`,
/// which meet the joined part only at `(7, 4)`: rule 2 drops them, and 2.5
/// m² of declared overhang have no roof (with the wall `(6,3)-(6,4)` 2 mm
/// longer the neck is a side and the roof is 3.23 m² larger). The
/// definition's roof, `103.670693` and `3.04625` twice, is not given: the
/// definition leaves it undecided (`MODEL-017`, D3a), so `roof` keeps the
/// sweep's refusal, in every pose.
#[test]
fn a_roof_whose_overhang_rule_2_leaves_bare_keeps_the_sweeps_refusal() {
    let pts = [
        (0.0, 0.0),
        (0.5, 0.0),
        (0.5, 0.25),
        (3.5, 0.25),
        (3.5, 0.0),
        (6.0, 0.0),
        (6.0, 0.5),
        (6.0, 1.0),
        (6.25, 1.0),
        (6.25, 3.0),
        (6.0, 3.0),
        (6.0, 4.0),
        (6.0, 6.0),
        (3.0, 6.0),
        (0.0, 6.0),
        (0.0, 5.5),
        (0.0, 5.0),
        (-2.25, 5.0),
        (-2.25, 4.0),
        (0.0, 4.0),
        (0.0, 3.0),
    ];
    let over = [
        2.0, 0.0, 1.5, 0.0, 0.75, 2.25, 0.4, 3.0, 0.75, 3.0, 3.0, 0.0, 0.5, 1.5, 0.25, 1.5, 0.4,
        0.4, 2.25, 2.25, 1.0,
    ];
    let input = walls(&pts, &plate(&over));
    let r =
        tectora_roof::testing::roof_with(&input, tectora_roof::testing::Path::Undecided).unwrap();
    assert!(
        (r.area() - 103.670693).abs() < 1e-6 && (r.under_overhangs - 3.04625).abs() < 1e-6,
        "4/1/265: the definition gives {:.6} {:.6}",
        r.area(),
        r.under_overhangs
    );
    held(
        "4/1/265",
        &input,
        LEFT_BARE,
        Some("the overhang of a higher eave has no plane"),
    );
}

/// Mixed roof 2/22/3331, which the sweep refuses ("the overhang of a higher
/// eave has no plane"): the plane of the east wing's south wall
/// `(10,2)-(11.5,2)` (eave 4, overhang 2.5, 60 degrees) is carried by the
/// walls' roof on none of its wall line, yet the definition keeps a small
/// triangle of its strip at `(10, -0.5)`. The definition leaves such a roof
/// undecided (`MODEL-017`, D3b), so `roof` keeps the sweep's refusal, in
/// every pose.
#[test]
fn a_roof_with_a_plane_its_walls_do_not_carry_keeps_the_sweeps_refusal() {
    let (t30, t60) = (
        1.0 / 30f64.to_radians().tan(),
        1.0 / 60f64.to_radians().tan(),
    );
    let input = rows(&[
        [0.0, 0.0, 10.0, 0.0, 0.3, 3.5, 1.0],
        [10.0, 0.0, 10.0, 2.0, 0.0, 3.5, t60],
        [10.0, 2.0, 11.5, 2.0, 2.5, 4.0, t60],
        [11.5, 2.0, 11.5, 4.0, 0.3, 3.0, t30],
        [11.5, 4.0, 10.0, 4.0, 0.8, 4.0, 1.0],
        [10.0, 4.0, 10.0, 6.0, 2.5, 3.0, 1.0],
        [10.0, 6.0, 0.0, 6.0, 1.5, 3.5, t30],
        [0.0, 6.0, 0.0, 0.0, 2.5, 3.5, t30],
    ]);
    held(
        "2/22/3331",
        &input,
        NOT_CARRIED,
        Some("the overhang of a higher eave has no plane"),
    );
}

/// Mixed roofs 2/21/1977 and 2/23/5186, which the sweep builds: from the
/// definition the first has the north plane wrapping in front of the west
/// wall `(0,8)-(0,6)` and ending square at the end of its run `y = 6`, with
/// the strip of `(0,6)-(0,0)` beside it 1.07 m higher at `(0,6)`; the
/// second roofs the whole strip of `(8,1)-(8,6)`, whose plane the walls'
/// roof carries nowhere. The definition leaves both undecided (`MODEL-017`,
/// D3b); `roof` is the sweep's roof, in every pose.
#[test]
fn a_wrap_ending_square_with_a_step_or_an_uncarried_plane_is_left_to_the_sweep() {
    let t30 = 1.0 / 30f64.to_radians().tan();
    let a = rows(&[
        [0.0, 0.0, 2.0, 0.0, 0.5, 3.0, t30],
        [2.0, 0.0, 10.0, 0.0, 0.8, 3.5, t30],
        [10.0, 0.0, 10.0, 8.0, 1.5, 3.5, 1.0],
        [10.0, 8.0, 0.0, 8.0, 0.5, 3.0, t30],
        [0.0, 8.0, 0.0, 6.0, 2.5, 4.0, 1.0],
        [0.0, 6.0, 0.0, 0.0, 2.5, 3.0, 1.0],
    ]);
    held("2/21/1977", &a, NOT_CARRIED, None);
    let b = rows(&[
        [0.0, 0.0, 8.0, 0.0, 0.0, 3.5, t30],
        [8.0, 0.0, 8.0, 1.0, 1.5, 3.5, 1.0],
        [8.0, 1.0, 8.0, 6.0, 2.5, 4.0, 1.0],
        [8.0, 6.0, 0.0, 6.0, 0.5, 4.0, 1.0],
        [0.0, 6.0, 0.0, 0.0, 0.8, 4.0, 1.0],
    ]);
    held("2/23/5186", &b, NOT_CARRIED, None);
}

/// Mixed roof 2/21/3591, undecided by the definition, which the sweep builds
/// short: the wall `(4,8)-(0,8)` has an overhang of 0.5, so its strip is
/// `[0, 4] x [8, 8.5]`, and over `2 < x < 4` the sweep's roof ends at
/// `y = 8.4`, the line of the wall `(7,8.4)-(4,8.4)`. `2 * 0.1 = 0.2` m² of
/// declared overhang have no roof and no wall is named for it, so `roof`
/// refuses it by name, in every pose (`MODEL-017`, the sweep's roof is given
/// whole).
#[test]
fn a_roof_the_sweep_builds_short_of_a_declared_overhang_is_refused_by_name() {
    let (t45, t60) = (1.0, 1.0 / 60f64.to_radians().tan());
    let input = rows(&[
        [0.0, 0.0, 8.0, 0.0, 0.5, 3.0, t45],
        [8.0, 0.0, 8.0, 8.0, 0.8, 3.5, t45],
        [8.0, 8.0, 7.0, 8.0, 0.0, 3.5, t45],
        [7.0, 8.0, 7.0, 8.4, 0.5, 3.0, t45],
        [7.0, 8.4, 4.0, 8.4, 0.0, 3.5, t45],
        [4.0, 8.4, 4.0, 8.0, 2.5, 3.0, t60],
        [4.0, 8.0, 0.0, 8.0, 0.5, 4.0, t60],
        [0.0, 8.0, 0.0, 0.0, 2.5, 4.0, t45],
    ]);
    let sweep =
        tectora_roof::testing::roof_with(&input, tectora_roof::testing::Path::Sweep).unwrap();
    assert!(sweep.without_overhang.is_empty(), "no wall is named");
    let ring: Vec<(f64, f64)> = sweep.outline.iter().map(|p| (p.x, p.y)).collect();
    for x in [2.01, 3.0, 3.99] {
        assert!(outside::inside(&ring, (x, 8.39)), "roof at {x}");
        assert!(!outside::inside(&ring, (x, 8.41)), "no roof at {x}");
    }
    for (pose, ws) in poses(&input) {
        match tectora_roof::roof(&ws) {
            Err(tectora_roof::RoofError::NotCovered(s)) if s.text() == LEFT_BARE => {}
            other => panic!("2/21/3591 {pose}: {:?}", other.map(|r| r.area())),
        }
    }
}

/// The house `[0, 10] x [0, 8]` with a bay `[4, 6] x [-0.25, 0]` on its
/// south side and the walls `north`, `x0 y0 x1 y1 overhang eave
/// run-per-rise`, from `(10, 8)` to `(0, 8)`; eaves at 4, but `east` on the
/// east wall, 45 degrees, overhangs 1 and 0.25 on the bay's front.
fn south_bay(east: f64, north: &[[f64; 7]]) -> Vec<tectora_roof::Wall> {
    let mut r = vec![
        [0.0, 0.0, 4.0, 0.0, 1.0, 4.0, 1.0],
        [4.0, 0.0, 4.0, -0.25, 1.0, 4.0, 1.0],
        [4.0, -0.25, 6.0, -0.25, 0.25, 4.0, 1.0],
        [6.0, -0.25, 6.0, 0.0, 1.0, 4.0, 1.0],
        [6.0, 0.0, 10.0, 0.0, 1.0, 4.0, 1.0],
        [10.0, 0.0, 10.0, 8.0, 1.0, east, 1.0],
    ];
    r.extend_from_slice(north);
    r.push([0.0, 8.0, 0.0, 0.0, 1.0, 4.0, 1.0]);
    rows(&r)
}

/// The walls `r` names as taken without their overhang, all or in part.
fn named_walls(r: &tectora_roof::Roof) -> Vec<usize> {
    (0..r.lead.len())
        .filter(|&k| r.without_overhang.contains(&r.lead[k]))
        .collect()
}

/// `MODEL-024`: out of the scope of the definition a wall is named where a
/// piece of its declared overhang has no roof, one case for every reason
/// such houses are out of it.
///
/// All of them have the bay of [`south_bay`]. All walls move out together
/// (`MODEL-002`): the south walls reach the bay's front when `t` comes to
/// `0.25 + 0.25·t`, at `t = 1/3`, and there the bay's sides, moved out by 1/3,
/// end. So the eave outline runs along `y = -1` to `x = 4 - 1/3`, back to
/// the front's eave line `y = -0.5` and along that to `x = 6 + 1/3`. The
/// strip of the wall `(0,0)-(4,0)` is `[0, 4] x [-1, 0]`: `[11/3, 4] x [-1,
/// -0.5]`, 1/6 m², has no roof; that of `(6,0)-(10,0)` is short of its
/// mirror image. The strips of the bay's sides, `[3, 4]` and `[6, 7]` by
/// `[-0.25, 0]`, and of its front, `[4, 6] x [-0.5, -0.25]`, are roofed. So
/// the walls 0 and 4 are named and no other: the north side is roofed whole
/// in each case, the closed recess up to the eave line `y = 9`.
#[test]
fn a_wall_with_a_bare_piece_of_overhang_out_of_the_scope_is_named_in_every_pose() {
    let plain = [[10.0, 8.0, 0.0, 8.0, 1.0, 4.0, 1.0]];
    // A recess `[4, 5] x [7, 8]` that the overhangs of its sides close, not
    // filled (`MODEL-002`): the walls beside its mouth have different
    // overhangs and are not one wall.
    let closed = [
        [10.0, 8.0, 5.0, 8.0, 0.9, 4.0, 1.0],
        [5.0, 8.0, 5.0, 7.0, 1.0, 4.0, 1.0],
        [5.0, 7.0, 4.0, 7.0, 1.0, 4.0, 1.0],
        [4.0, 7.0, 4.0, 8.0, 1.0, 4.0, 1.0],
        [4.0, 8.0, 0.0, 8.0, 1.0, 4.0, 1.0],
    ];
    // A bay `[4, 6] x [8, 9]` with sides of overhang 0.5 beside walls of 1.
    let bay = [
        [10.0, 8.0, 6.0, 8.0, 1.0, 4.0, 1.0],
        [6.0, 8.0, 6.0, 9.0, 0.5, 4.0, 1.0],
        [6.0, 9.0, 4.0, 9.0, 1.0, 4.0, 1.0],
        [4.0, 9.0, 4.0, 8.0, 0.5, 4.0, 1.0],
        [4.0, 8.0, 0.0, 8.0, 1.0, 4.0, 1.0],
    ];
    let cases = [
        ("one eave height", south_bay(4.0, &plain)),
        ("overhang closes or touches", south_bay(4.5, &closed)),
        (
            "inside corner or joint with eaves level, planes apart",
            south_bay(4.5, &bay),
        ),
    ];
    for (reason, input) in &cases {
        let why = tectora_roof::testing::outside_out_of_scope(input).unwrap();
        assert_eq!(why, Some(*reason));
        for (pose, ws) in poses(input) {
            let r = tectora_roof::roof(&ws).unwrap_or_else(|e| panic!("{reason} {pose}: {e:?}"));
            let n = ws.len();
            let length = |k: usize| (ws[k % n].b - ws[k % n].a).len();
            let is_side = |k: usize| (length(k) - 0.25).abs() < 1e-9;
            let named = named_walls(&r);
            // The south walls are named: beside the bay's sides, 4 long.
            let south =
                |k: usize| (length(k) - 4.0).abs() < 1e-9 && (is_side(k + 1) || is_side(k + n - 1));
            assert!(
                named.len() == 2 && named.iter().all(|&k| south(k)),
                "{reason} {pose}: {named:?}"
            );
        }
        let r = tectora_roof::roof(input).unwrap();
        assert_eq!(named_walls(&r), [0, 4], "{reason}");
        let ring: Vec<(f64, f64)> = r.outline.iter().map(|p| (p.x, p.y)).collect();
        for (x, y, roofed) in [
            (3.65, -0.99, true),
            (3.68, -0.99, false),
            (3.99, -0.51, false),
            (3.99, -0.49, true),
            (6.32, -0.99, false),
            (6.35, -0.99, true),
        ] {
            assert_eq!(
                outside::inside(&ring, (x, y)),
                roofed,
                "{reason} ({x}, {y})"
            );
        }
    }
}

/// The house with that bay and the recess `[4, 5] x [7, 8]` between two walls of
/// one overhang: the overhangs of its sides close the recess, which is filled
/// (`MODEL-002`), and the definition builds the roof (`MODEL-017`). It roofs
/// the strips `[0, 4] x [-1, 0]` and `[6, 10] x [-1, 0]` whole, so no wall is
/// named. The plan is `[-1, 11] x [-1, 9]`, 120 m², less `[4, 6] x [-1, -0.5]`
/// in front of the bay's eave line: 119 m² at 45 degrees. (The sweep ends the
/// strips at `11/3` and `19/3` and is short of 1/3 m² of plan.)
#[test]
fn a_filled_recess_leaves_no_piece_of_overhang_bare_beside_a_bay() {
    let north = [
        [10.0, 8.0, 5.0, 8.0, 1.0, 4.0, 1.0],
        [5.0, 8.0, 5.0, 7.0, 1.0, 4.0, 1.0],
        [5.0, 7.0, 4.0, 7.0, 1.0, 4.0, 1.0],
        [4.0, 7.0, 4.0, 8.0, 1.0, 4.0, 1.0],
        [4.0, 8.0, 0.0, 8.0, 1.0, 4.0, 1.0],
    ];
    let area = 119.0 * 2f64.sqrt();
    built_in_every_pose("filled recess", &south_bay(4.5, &north), area, 0.0, &[]);
}

/// The house with that bay and one of another pitch on its north side, `[4, 6] x
/// [8, 9]` with sides of 60 degrees, no overhang on the north side: two pitches
/// at an inside corner are in the scope (`MODEL-017`, decided 2026-12-24), so
/// the definition roofs the strips beside the south bay whole and no wall is
/// named.
///
/// The plan is `[-1, 11] x [-1, 8]`, 108 m², less `[4, 6] x [-1, -0.5]` in
/// front of the south bay's eave line and with the north bay, `108 - 1 + 2 =
/// 109`. Each side of the north bay lies between its valley with the house,
/// `s tan 60` behind `y = 8` at `s` from the bay's side, and its hip with the
/// bay's front, `s tan 60` behind `y = 9`: 1 m long over all of its 1 m to the
/// ridge. So 2 m² of plan are at 60 degrees and 107 at 45: `107 sqrt 2 + 4 =
/// 155.320851`, nothing roofed twice. Until then the sweep's roof was given,
/// 154.849447 m², which ends the strips at `11/3` and `19/3`, 1/3 m² of plan
/// short, with those two walls named.
#[test]
fn a_bay_of_another_pitch_leaves_no_piece_of_overhang_bare_beside_a_bay() {
    let t60 = 1.0 / 60f64.to_radians().tan();
    let north = [
        [10.0, 8.0, 6.0, 8.0, 0.0, 4.0, 1.0],
        [6.0, 8.0, 6.0, 9.0, 0.0, 4.0, t60],
        [6.0, 9.0, 4.0, 9.0, 0.0, 4.0, 1.0],
        [4.0, 9.0, 4.0, 8.0, 0.0, 4.0, t60],
        [4.0, 8.0, 0.0, 8.0, 0.0, 4.0, 1.0],
    ];
    let area = 107.0 * 2f64.sqrt() + 4.0;
    let input = south_bay(4.5, &north);
    assert_eq!(
        tectora_roof::testing::outside_out_of_scope(&input),
        Ok(None)
    );
    built_in_every_pose("bay of another pitch", &input, area, 0.0, &[]);
}

/// Round an outside corner wider than a right angle the eave line of the
/// neighbour with the smaller overhang cuts the end off a strip: the eave
/// outline ends there (`MODEL-002`), so the overhang is whole and its wall is
/// not named (`MODEL-024`). The plan `(0, 0) (8, 0) (8, 4) (4, 8) (0, 8)` at 45
/// degrees, all eaves level, overhangs 1 but for the slanted wall without one:
/// its line `x + y = 12` cuts `[8, 9] x [3, 4]`, half of it, off the strip of
/// the wall before it, and as much off that of the wall after it.
#[test]
fn an_overhang_that_ends_on_a_neighbours_level_eave_line_is_whole() {
    let input = eaves_but(
        &[(0.0, 0.0), (8.0, 0.0), (8.0, 4.0), (4.0, 8.0), (0.0, 8.0)],
        (45.0, 3.0, 1.0),
        &[(2, 3.0, 0.0)],
    );
    assert_eq!(
        tectora_roof::testing::outside_out_of_scope(&input),
        Ok(Some("one eave height"))
    );
    // The outline is `[-1, 9] x [-1, 9]` less the triangle beyond the line, of
    // legs 9 + 9 - 12 = 6.
    let area = (100.0 - 18.0) * 2f64.sqrt();
    built_in_every_pose("wide corner", &input, area, 0.0, &[]);
}

/// The back of a recess that the overhangs of its sides close (`MODEL-002`):
/// it has no eave and no plane by that rule, so it is not missed.
fn closed_back(ws: &[tectora_roof::Wall], i: usize) -> bool {
    let n = ws.len();
    let (p, q) = (&ws[(i + n - 1) % n], &ws[(i + 1) % n]);
    let u = |w: &tectora_roof::Wall| (w.b - w.a).unit().unwrap();
    let (a, b, c) = (u(p), u(&ws[i]), u(q));
    a.cross(b) < -1e-9
        && b.cross(c) < -1e-9
        && (a + c).len() < 1e-9
        && (ws[i].b - ws[i].a).len() <= p.overhang + q.overhang + 1e-6
}

/// Whether the declared overhang of wall `i` has a place without roof, no
/// face of `r` over it nor within `DRAWN_EPS` along and across the wall: on
/// a lattice of about 6 cm, skewed so that no side of a face runs along it.
fn has_bare_place(ws: &[tectora_roof::Wall], r: &tectora_roof::Roof, i: usize) -> bool {
    let w = &ws[i];
    let (len, u) = ((w.b - w.a).len(), (w.b - w.a).unit().unwrap());
    let out = tectora_roof::V2::new(u.y, -u.x);
    let faces: Vec<Vec<(f64, f64)>> = r
        .faces
        .iter()
        .map(|f| f.polygon.iter().map(|p| (p[0], p[1])).collect())
        .collect();
    let eps = outside::DRAWN_EPS;
    let bare = |s: f64, d: f64| {
        let q = w.a + u * s + out * d;
        !faces.iter().any(|f| outside::inside(f, (q.x, q.y)))
    };
    let (ns, nd) = ((len / 0.06).ceil(), (w.overhang / 0.06).ceil());
    (0..ns as usize * nd as usize).any(|k| {
        let (a, b) = ((k / nd as usize) as f64, (k % nd as usize) as f64);
        let s = (a + 0.5 + 0.3 * ((b * 0.37).fract() - 0.5)) * len / ns;
        let d = (b + 0.5 + 0.3 * ((a * 0.41).fract() - 0.5)) * w.overhang / nd;
        let inside = s > eps && s < len - eps && d > eps && d < w.overhang - eps;
        inside
            && bare(s, d)
            && [(eps, 0.0), (-eps, 0.0), (0.0, eps), (0.0, -eps)]
                .iter()
                .all(|&(x, y)| bare(s + x, d + y))
    })
}

/// `MODEL-024` as a property: every roof that is built covers each declared
/// overhang, but for what is narrower than `DRAWN_EPS` and the back of a
/// closed recess, or names the wall. Houses with a bay or a recess on every
/// other side, eaves at two heights and overhangs from 0 to 1.5; in the
/// scope of the definition and out of it.
#[test]
fn every_built_roof_covers_each_declared_overhang_or_names_the_wall() {
    let mut rng = Rng(20261223);
    let (mut whole, mut named, mut refused, mut inside) = (0, 0, 0, 0);
    for case in 0..1500 {
        let (w, d) = (rng.pick(&[8.0, 10.0]), rng.pick(&[6.0, 8.0]));
        let mut pts = Vec::new();
        for (x, y, ux, uy) in [(0.0, 0.0, 1.0, 0.0), (w, d, -1.0, 0.0)] {
            let at = |t: f64, o: f64| (x + ux * t + uy * o, y + uy * t - ux * o);
            pts.push(at(0.0, 0.0));
            if rng.unit() < 0.8 {
                let (t, b) = (rng.pick(&[1.0, 2.0]), rng.pick(&[1.0, 2.0, 3.0]));
                let o = rng.pick(&[0.25, 0.5, 1.0, 1.5, -0.5, -1.0]);
                pts.extend([at(t, 0.0), at(t, o), at(t + b, o), at(t + b, 0.0)]);
            }
            pts.push(at(w, 0.0));
        }
        let defs: Vec<(Profile, f64)> = pts
            .iter()
            .map(|_| {
                let o = rng.pick(&[0.0, 0.25, 0.5, 0.8, 1.0, 1.5]);
                let z = rng.pick(&[3.0, 3.0, 3.6]);
                (eave(45.0, z), o)
            })
            .collect();
        let ws = walls(&pts, &defs);
        let Ok(r) = tectora_roof::roof(&ws) else {
            refused += 1;
            continue;
        };
        if tectora_roof::testing::outside_out_of_scope(&ws) == Ok(None) {
            inside += 1;
        }
        match r.without_overhang.is_empty() {
            true => whole += 1,
            false => named += 1,
        }
        for i in 0..ws.len() {
            let silent = ws[i].overhang > 0.0
                && !r.without_overhang.contains(&r.lead[i])
                && !closed_back(&ws, i);
            assert!(
                !(silent && has_bare_place(&ws, &r, i)),
                "house {case}: wall {i} is short without a word: {ws:?}"
            );
        }
    }
    // The property is not empty on any side.
    assert!(
        whole > 300 && named > 100 && inside > 100 && refused < 750,
        "{whole} whole, {named} named, {inside} in scope, {refused} refused"
    );
}

/// Walls round `pts` at 45 degrees with overhangs `over` and eaves `eave`.
fn ring45(pts: &[(f64, f64)], over: &[f64], eave: &[f64]) -> Vec<tectora_roof::Wall> {
    let n = pts.len();
    let r: Vec<[f64; 7]> = (0..n)
        .map(|i| {
            let (a, b) = (pts[i], pts[(i + 1) % n]);
            [a.0, a.1, b.0, b.1, over[i], eave[i], 1.0]
        })
        .collect();
    rows(&r)
}

/// Asserts that `roof()` builds `input` (which the sweep refuses) with the
/// figures it has as drawn in every pose, line lengths by kind (the
/// verges together) to 1e-6, and with `hip` of hips.
fn one_roof_in_every_pose(name: &str, input: &[tectora_roof::Wall], hip: f64) {
    use tectora_roof::LineKind::*;
    assert!(
        matches!(
            tectora_roof::testing::roof_with(input, tectora_roof::testing::Path::Sweep),
            Err(tectora_roof::RoofError::NotCovered(_))
        ),
        "{name}: the sweep builds it"
    );
    let kinds = [Eave, Hip, Ridge, Valley, ShedTop, WallValley, Break];
    let figs = |r: &tectora_roof::Roof| {
        let mut f = vec![r.area(), r.under_overhangs];
        f.extend(kinds.iter().map(|&k| r.length(k)));
        f.push(r.length(VergeLeft) + r.length(VergeRight) + r.length(VergeOblique));
        f
    };
    let drawn = figs(&tectora_roof::roof(input).unwrap_or_else(|e| panic!("{name}: {e:?}")));
    let mut rep = Report::default();
    for (pose, ws) in poses(input) {
        let mut c = Case::new(format!("{name} {pose}"));
        match tectora_roof::roof(&ws) {
            Ok(r) => {
                c.len(&r, Hip, hip);
                for (k, (got, want)) in figs(&r).iter().zip(&drawn).enumerate() {
                    c.eq(&format!("figure {k} as drawn"), *got, *want);
                }
            }
            Err(e) => c.eq(&format!("{e:?}"), 1.0, 0.0),
        }
        rep.add(c);
    }
    rep.finish(name);
}

/// MODEL-017, MODEL-010: two roofs the sweep refuses ("the overhang of a higher
/// eave has no plane") on which two parallel walls not in line have one
/// plane in space, and a band carried past the end of one of them lies over
/// the walls' roof beside it. The lines are the same in every pose and
/// hand.
///
/// First roof, 45 degrees on every wall, points `(0,0) (6.75,0) (6.75,6.25)
/// (4.5,6.25) (4.5,6.75) (2.25,6.75) (2.25,6.25) (0,6.25)`, overhangs 0,
/// 0.25, 3, 3, 0, 1, 0, 0.25, eaves 5, 4, 3, 4.5, 3, 4.5, 3, 3. Walls 5
/// (`x = 2.25`, eave 4.5, overhang 1) and 7 (`x = 0`, eave 3, overhang
/// 0.25) both have the plane `z = x + 3.25`; wall 6 (`y = 6.25`, eave 3, no
/// overhang) has `z = 9.25 - y`. Their hip `x + y = 6` starts at the corner
/// of the eave lines `(-0.25, 6.25, 3)`. Wall 5's band, carried past its
/// end between `x = 1.25` and `x = 2.25` over the face of wall 6, lies
/// above it where `x + 3.25 > 9.25 - y`, from that very hip: from
/// `(1.25, 4.75, 4.5)` to `(2.25, 3.75, 5.5)` the band's side and the hip
/// lie on each other, with the plane `x + 3.25` on both sides above them
/// (the face of wall 7 and the band): a plane without width between faces
/// of one plane, no line (`MODEL-010`). The hip is `1.5·√3` long; with the
/// other hips (`7|0` and `0|1` `2.125·√3` each, `4|5` 1.5, `4|7` 1.125,
/// `1|2` 2.5, `1|4` 0.625, times `√3`) the hips are `11.5·√3 = 19.918584`;
/// the other hand had kept the covered stretch, `1·√3` more.
///
/// Second roof, points `(0,0) (10.5,0) (10.5,7.25) (3,7.25) (3,7.5)
/// (0.75,7.5) (0.75,7.25) (0,7.25)`, overhangs 0.5, 0.25, 1, 1.5, 0.5,
/// 0.75, 0.75, 1.5, eaves 3.004, 3.004, 5, 3.004, 5, 4.5, 4, 3: walls 5 and
/// 7 have `z = x + 4.5`, wall 6 `z = 12 - y`, their hip `x + y = 7.5`; wall
/// 5's band lies on it from `(0.25, 7.25)` to `(0.75, 6.75)`, `0.5·√3` that
/// is no line. Wall 2's band (`z = 13.25 - y`) goes on past `(3, 7.25)` as
/// far as wall 2's face stands behind it (review 67 MATH-001): inside the
/// walls wall 3's plane `7.504 - x` meets wall 4's `13 - y` on `y =
/// 7.25` at `x = 1.754`, where wall 4's face runs on into the house and wall
/// 2's begins, so the band is `[1.754, 3]` wide. It is 0.25 above wall 4's
/// plane everywhere, and the two eaves are level (5), so wall 4's roof ends
/// under it (rule 1). Wall 4's hip with wall 5, from `(0.5, 8)` to `(1.754,
/// 6.746)`, lies beside the band and stays whole, 1.254; its hip with wall 3
/// beyond `y = 7.25`, 0.75 in plan from `(1.754, 7.25)` to `(2.504, 8)`, lies
/// under the band and is gone. The other hips: `7|0` and `0|1` 5.373 each,
/// `1|2` 3.377, `2|7` 2.123, `6|7` 0.75. Hips `18.25·√3 = 31.609927`.
#[test]
fn a_band_on_the_hip_of_a_plane_shared_by_two_parallel_walls_is_named_alike_in_every_pose() {
    let a = ring45(
        &[
            (0.0, 0.0),
            (6.75, 0.0),
            (6.75, 6.25),
            (4.5, 6.25),
            (4.5, 6.75),
            (2.25, 6.75),
            (2.25, 6.25),
            (0.0, 6.25),
        ],
        &[0.0, 0.25, 3.0, 3.0, 0.0, 1.0, 0.0, 0.25],
        &[5.0, 4.0, 3.0, 4.5, 3.0, 4.5, 3.0, 3.0],
    );
    one_roof_in_every_pose("review 55 first", &a, 11.5 * 3f64.sqrt());
    let b = ring45(
        &[
            (0.0, 0.0),
            (10.5, 0.0),
            (10.5, 7.25),
            (3.0, 7.25),
            (3.0, 7.5),
            (0.75, 7.5),
            (0.75, 7.25),
            (0.0, 7.25),
        ],
        &[0.5, 0.25, 1.0, 1.5, 0.5, 0.75, 0.75, 1.5],
        &[3.004, 3.004, 5.0, 3.004, 5.0, 4.5, 4.0, 3.0],
    );
    one_roof_in_every_pose("review 55 second", &b, 18.25 * 3f64.sqrt());
}

/// A plate at 45 degrees with a bump, the top of its wall `i` at `6 + k i`.
fn stepped_plate(k: f64) -> Vec<tectora_roof::Wall> {
    let p = [
        (0.0, 0.0),
        (8.0, 0.0),
        (8.0, 6.0),
        (7.0, 6.0),
        (7.0, 6.25),
        (4.0, 6.25),
        (4.0, 6.0),
        (0.0, 6.0),
    ];
    let o = [1.0, 0.0, 2.0, 1.0, 0.75, 0.75, 0.0, 2.25];
    let e: Vec<f64> = (0..8).map(|i| 6.0 - o[i] + k * i as f64).collect();
    ring45(&p, &o, &e)
}

/// MODEL-008: heights within `SURFACE_EPS` of a tie have the tie's roof (math
/// review own-core-95, MATH-002). The plate of the test below, whose wall tops are
/// at `6 + k i`: a fraction of a nanometre to 0.7 um apart. `roof` refused it at
/// `k` from 1e-9 to 3e-9 and at 1e-7, and built it at 5e-10 and at 1e-8.
#[test]
fn a_plate_whose_wall_tops_are_nanometres_apart_has_the_roof_of_one_height() {
    let level = tectora_roof::roof(&stepped_plate(0.0)).expect("one height");
    assert!((level.area() - 110.308658).abs() < 1e-6, "{}", level.area());
    for k in [1e-15, 5e-10, 1e-9, 2e-9, 3e-9, 1e-8, 3e-8, 1e-7, 3e-7] {
        for (pose, walls) in poses(&stepped_plate(k)) {
            let r = tectora_roof::roof(&walls).unwrap_or_else(|e| panic!("{k} {pose}: {e:?}"));
            assert!(
                (r.area() - level.area()).abs() < 1e-5,
                "{k} {pose}: {}",
                r.area()
            );
        }
    }
}

/// MODEL-008, MODEL-012: the same plate with steps of 0.5 um to 2 mm from wall
/// to wall, as drawn and rounded to the four decimals a height is typed with, has
/// one roof in every pose (math review own-core-96, MATH-002: from 0.5 um to
/// 0.3 mm it was refused as drawn and built mirrored). By hand: every plane is at
/// 45 degrees and the eave outline is that of the plate, `10.25 x 7 + 4.75 + 1 =
/// 77.5` m2 of plan; under the overhang of 2 m of the wall `(8, 6)-(7, 6)` goes on
/// the plane of the wall beside it, half a square metre at one height and `k`
/// square metres more with the steps. The area is `√2 (78 + k)`; the lines are
/// those of the drawn pose, a side of a hundredth of a millimetre here or there.
#[test]
fn a_plate_with_steps_of_a_micrometre_to_millimetres_has_one_roof_in_every_pose() {
    let typed = |k: f64| {
        let mut w = stepped_plate(k);
        for w in &mut w {
            let z = (w.profile.knots()[0].z * 1e4).round() / 1e4;
            w.profile = eave(45.0, z);
        }
        w
    };
    let mut cases: Vec<(String, f64, Vec<tectora_roof::Wall>)> = Vec::new();
    for k in [
        5e-7, 1e-6, 1.5e-6, 3e-6, 1e-5, 5e-5, 1e-4, 1.5e-4, 3e-4, 7e-4, 1e-3, 2e-3,
    ] {
        cases.push((format!("{k}"), k, stepped_plate(k)));
    }
    for k in [1e-4, 2e-4, 3e-4, 1e-3] {
        cases.push((format!("typed {k}"), k, typed(k)));
    }
    let mut bad = Vec::new();
    for (name, k, walls) in &cases {
        let want = 2f64.sqrt() * (78.0 + k);
        let mut first: Option<std::collections::BTreeMap<String, f64>> = None;
        for (pose, w, mirrored) in eight_poses(walls) {
            let r = match tectora_roof::roof(&w) {
                Ok(r) => r,
                Err(e) => {
                    bad.push(format!("{name}, {pose}: {e:?}"));
                    continue;
                }
            };
            if (r.area() - want).abs() > 5e-6 {
                bad.push(format!("{name}, {pose}: area {}, want {want}", r.area()));
            }
            let mut got: std::collections::BTreeMap<String, f64> = Default::default();
            for l in &r.lines {
                let kind = match (format!("{:?}", l.kind).as_str(), mirrored) {
                    ("VergeLeft", true) => "VergeRight".to_string(),
                    ("VergeRight", true) => "VergeLeft".to_string(),
                    (k, _) => k.to_string(),
                };
                *got.entry(kind).or_default() += l.length();
            }
            let of = |m: &std::collections::BTreeMap<String, f64>, k: &str| {
                m.get(k).copied().unwrap_or(0.0)
            };
            let first = first.get_or_insert_with(|| got.clone());
            for kind in got.keys().chain(first.keys()) {
                let (a, b) = (of(&got, kind), of(first, kind));
                if (a - b).abs() > 2e-5 {
                    bad.push(format!("{name}, {pose}: {kind} {a}, as drawn {b}"));
                }
            }
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// MODEL-017, scope: on generated plate 4/9/1747 (all at 45 degrees, wall tops at
/// 6) the sweep's roof and the definition's both fail their self-check, 0.5 m² more
/// roof than outline. No roof is given: `roof` refuses it by that failure. Until
/// 2026-12-24 this was asked on the plate above with tops 1 or 3 nm apart, which
/// are one height since; its failure is asked below the levelling, in
/// `search.rs::a_walls_roof_that_fails_its_self_check_is_the_answer`.
#[test]
fn a_roof_that_fails_the_self_check_of_both_constructions_is_refused() {
    use tectora_roof::RoofError::Unsound;
    let p = [
        (0.0, 0.0),
        (2.0, 0.0),
        (2.0, -0.4),
        (5.0, -0.4),
        (5.0, 0.0),
        (6.0, 0.0),
        (6.0, 0.25),
        (6.0, 0.5),
        (5.5, 0.5),
        (5.5, 1.0),
        (6.0, 1.0),
        (6.0, 6.0),
        (0.0, 6.0),
        (0.0, 4.0),
        (1.0, 4.0),
        (1.0, 1.0),
        (0.0, 1.0),
    ];
    let o = [
        1.0, 0.0, 0.25, 1.5, 1.0, 1.0, 0.0, 1.5, 3.0, 1.0, 1.0, 0.0, 2.25, 0.0, 0.4, 0.5, 0.5,
    ];
    let input = ring45(&p, &o, &o.map(|o| 6.0 - o));
    let unsound = |r: &Result<tectora_roof::Roof, tectora_roof::RoofError>| matches!(r, Err(Unsound { cover, outline }) if (cover - outline - 0.5).abs() < 1e-6);
    let sweep = tectora_roof::testing::roof_with(&input, tectora_roof::testing::Path::Sweep);
    assert!(unsound(&sweep), "the sweep gives {sweep:?}");
    let direct = tectora_roof::testing::roof_with(&input, tectora_roof::testing::Path::Direct);
    assert!(unsound(&direct), "the definition gives {direct:?}");
    assert!(unsound(&tectora_roof::roof(&input)));
}

/// `walls` in eight poses: drawn, from three other starts, turned by 37
/// and 90 degrees with a shift, and mirrored (a mirror swaps a verge's
/// side, so `VergeLeft` and `VergeRight` are swapped back).
fn eight_poses(walls: &[tectora_roof::Wall]) -> Vec<(String, Vec<tectora_roof::Wall>, bool)> {
    use tectora_roof::V2;
    let n = walls.len();
    let mut out = vec![("drawn".to_string(), walls.to_vec(), false)];
    for k in [1, n / 2, n - 1] {
        let mut t = walls.to_vec();
        t.rotate_left(k);
        out.push((format!("start {k}"), t, false));
    }
    for (deg, dx, dy) in [(37.0f64, 3.7, -2.1), (90.0, -11.3, 5.5)] {
        let (c, s) = (deg.to_radians().cos(), deg.to_radians().sin());
        let f = |p: V2| V2::new(c * p.x - s * p.y + dx, s * p.x + c * p.y + dy);
        let t = walls
            .iter()
            .map(|w| {
                let mut x = w.clone();
                x.a = f(w.a);
                x.b = f(w.b);
                x
            })
            .collect();
        out.push((format!("turned {deg}"), t, false));
    }
    let m: Vec<tectora_roof::Wall> = walls
        .iter()
        .rev()
        .map(|w| {
            let mut x = w.clone();
            x.a = V2::new(-w.b.x, w.b.y);
            x.b = V2::new(-w.a.x, w.a.y);
            x
        })
        .collect();
    let mut mt = m.clone();
    mt.rotate_left(1);
    out.push(("mirrored".to_string(), m, true));
    out.push(("mirrored, start 1".to_string(), mt, true));
    out
}

/// Asserts that `roof_with(walls, path)` has `area`, `twice` and the line
/// lengths `want` by kind (every other kind none) to 1e-6, in eight poses.
fn gives_in_every_pose(
    name: &str,
    walls: &[tectora_roof::Wall],
    path: Option<tectora_roof::testing::Path>,
    area: f64,
    twice: f64,
    want: &[(&str, f64)],
) {
    for (pose, w, mirrored) in eight_poses(walls) {
        let r = match path {
            Some(path) => tectora_roof::testing::roof_with(&w, path),
            None => tectora_roof::roof(&w),
        }
        .unwrap_or_else(|e| panic!("{name}, {pose}, {path:?}: {e:?}"));
        assert!(
            (r.area() - area).abs() <= 1e-6,
            "{name}, {pose}, {path:?}: area {:.6}, by hand {area}",
            r.area()
        );
        assert!(
            (r.under_overhangs - twice).abs() <= 1e-6,
            "{name}, {pose}, {path:?}: twice {:.6}, by hand {twice}",
            r.under_overhangs
        );
        let mut got: std::collections::BTreeMap<String, f64> = Default::default();
        for l in &r.lines {
            let k = match (format!("{:?}", l.kind).as_str(), mirrored) {
                ("VergeLeft", true) => "VergeRight".to_string(),
                ("VergeRight", true) => "VergeLeft".to_string(),
                (k, _) => k.to_string(),
            };
            *got.entry(k).or_default() += l.length();
        }
        for (k, v) in &got {
            let w = want.iter().find(|x| x.0 == k).map_or(0.0, |x| x.1);
            assert!(
                (v - w).abs() <= 1e-6,
                "{name}, {pose}, {path:?}: {k} {v:.6}, by hand {w}"
            );
        }
        for (k, v) in want {
            assert!(
                got.contains_key(*k),
                "{name}, {pose}, {path:?}: no {k}, by hand {v}"
            );
        }
    }
}

/// A rectangle `10 x 6` with gables east and west between two eave walls
/// at 45 degrees (`MODEL-017`, in front of a gable): south eave 3,
/// overhang 0.5, plane `z_S = 3.5 + y`; north eave 4, overhang 1.0,
/// `z_N = 11 - y`; level on `y = 3.75` at 7.25, the ridge of the walls'
/// roof. East gable overhang 0.3, west 0.8. In front of each gable the two
/// faces the walls' roof has on its wall line go on as the same planes
/// between `y = 0`, the ridge `y = 3.75` and `y = 6` continued, and round
/// each outside corner the eave wall's plane is the candidate in the
/// Corner zone. No point has two candidates: the plan is the eave outline
/// `11.1 x 7.5 = 83.25`, area `83.25·√2 = 117.733279`, nothing twice.
/// Eave `2 x 11.1 = 22.2` (at 3 and at 4), Ridge 11.1, and on each gable's
/// eave line a verge of the south plane `4.25·√2` (`y` -0.5 to 3.75) and
/// of the north plane `3.25·√2` (3.75 to 7): east the south plane's end
/// (right), the north plane's start (left), west the other way round, so
/// VergeLeft and VergeRight each `7.5·√2 = 10.606602`. The sweep builds
/// the same.
#[test]
fn gables_between_two_eave_heights_from_the_definition_have_the_eave_walls_planes_in_front() {
    let defs = [
        (eave(45.0, 3.0), 0.5),
        (common::gable(), 0.3),
        (eave(45.0, 4.0), 1.0),
        (common::gable(), 0.8),
    ];
    let input = walls(&rect(10.0, 6.0), &defs);
    assert!(
        tectora_roof::testing::outside_pieces(&input)
            .unwrap()
            .is_some(),
        "gables between outside corners are in the direct scope"
    );
    let r2 = 2f64.sqrt();
    let want = [
        ("Eave", 22.2),
        ("Ridge", 11.1),
        ("VergeLeft", 7.5 * r2),
        ("VergeRight", 7.5 * r2),
    ];
    for path in [
        tectora_roof::testing::Path::Direct,
        tectora_roof::testing::Path::Sweep,
    ] {
        gives_in_every_pose("two gables", &input, Some(path), 83.25 * r2, 0.0, &want);
    }
}

/// The plan's second example (`MODEL-017`, in front of a gable): south
/// eave 3, north eave 4, both 45 degrees and overhang 0.5, gables 0.4:
/// `z_S = 3.5 + y`, `z_N = 10.5 - y`, level on `y = 3.5` at 7. Plan
/// `10.8 x 7 = 75.6`, area `75.6·√2 = 106.914545`, twice 0; Eave 21.6,
/// Ridge 10.8, per gable verges `4·√2` (south) and `3·√2` (north):
/// VergeLeft and VergeRight each `7·√2 = 9.899495`. With the east gable
/// without overhang it has no Front: the south and north Fronts end at
/// `x = 10`, their end sides go on as the walls' roof's verges there
/// (the same verges), and the plan is `10.4 x 7 = 72.8`, area
/// `72.8·√2 = 102.954745`, Eave 20.8, Ridge 10.4, verges as before.
#[test]
fn a_gable_with_or_without_overhang_from_the_definition_continues_the_verges() {
    let r2 = 2f64.sqrt();
    for (east, plan, len) in [(0.4, 75.6, 10.8), (0.0, 72.8, 10.4)] {
        let defs = [
            (eave(45.0, 3.0), 0.5),
            (common::gable(), east),
            (eave(45.0, 4.0), 0.5),
            (common::gable(), 0.4),
        ];
        let input = walls(&rect(10.0, 6.0), &defs);
        assert!(
            tectora_roof::testing::outside_pieces(&input)
                .unwrap()
                .is_some(),
            "east {east}: in the direct scope"
        );
        let want = [
            ("Eave", 2.0 * len),
            ("Ridge", len),
            ("VergeLeft", 7.0 * r2),
            ("VergeRight", 7.0 * r2),
        ];
        for path in [
            tectora_roof::testing::Path::Direct,
            tectora_roof::testing::Path::Sweep,
        ] {
            gives_in_every_pose(
                &format!("east {east}"),
                &input,
                Some(path),
                plan * r2,
                0.0,
                &want,
            );
        }
    }
}

/// The walls of `pts` with `defs`, after asserting that the sweep refuses
/// the roof for the overhang of a higher eave that ends above a lower roof
/// and that the roof is in the direct scope, so `roof()` answers it from
/// the definition.
fn refused_by_the_sweep(
    name: &str,
    pts: &[(f64, f64)],
    defs: &[(Profile, f64)],
) -> Vec<tectora_roof::Wall> {
    let input = walls(pts, defs);
    assert!(
        tectora_roof::testing::outside_pieces(&input)
            .unwrap()
            .is_some(),
        "{name}: in the direct scope"
    );
    let e =
        tectora_roof::testing::roof_with(&input, tectora_roof::testing::Path::Sweep).unwrap_err();
    assert!(
        format!("{e:?}").contains("the overhang of a higher eave ends above a lower roof"),
        "{name}: the sweep gives {e:?}"
    );
    input
}

/// A gable house `[0, 10] x [0, 6]` at 45 degrees with a bay `[3, 7] x
/// [-0.4, 0]` whose front is a gable, built from the definition where the
/// sweep refuses it. South walls eave 4, overhang 0.8: `z_S = 4.8 + y`;
/// north eave 4, overhang 0.5: `z_N = 10.5 - y`, ridge `y = 2.85` at 7.65;
/// the bay's sides eave 3, overhang 0.8: `z_1 = 0.8 + x` (west side, eave
/// line `x = 2.2`) and `z_3 = 10.8 - x`, ridge `x = 5` at 5.8; the bay's
/// front a gable with overhang 0.3, east and west gables 0.3.
///
/// Faces: N `[-0.3, 10.3] x [2.85, 6.5]`, 38.69. S the rectangle
/// `[-0.3, 10.3] x [-0.8, 2.85]` (38.69) less `[3, 7] x [-0.8, -0.7]`
/// (0.4) and less the triangle under the valleys `(3.3, -0.7) (5, 1)
/// (6.7, -0.7)` (`1.7² = 2.89`): 35.4. Its band past each south wall's end
/// lies over the bay's roof and its continuation in the gable's Front,
/// from the valley `y = x - 4` where `z_S = z_1` to `y = -0.7`, the
/// gable's eave line, where the bay's roof ends (short of the band's own
/// eave line `y = -0.8`). The bay's west face
/// is its walls' roof `[3, 5] x [-0.4, 0]` with the triangle `(4, 0) (5, 0)
/// (5, 1)`, its Front `[2.2, 3] x [-0.4, 0]`, its Corner with the gable
/// `[2.2, 3] x [-0.7, -0.4]` and its piece in front of the gable `[3, 5] x
/// [-0.7, -0.4]` (the ridge `x = 5` continued): `2.8 x 0.7 + 0.5 = 2.46`,
/// the east face alike. Plan `38.69 + 35.4 + 4.92 = 79.01`, area
/// `79.01·√2 = 111.737014`. Twice: S over each bay face, `[2.2, 3] x
/// [-0.7, 0]` (0.56) and over the bay `0.7 x 0.3 + 0.7²/2 = 0.455`: 1.015,
/// twice that 2.03.
///
/// Lines: Ridge `10.6 + 1.7 = 12.3`. Valley two of `(3.3, -0.7, 4.1)` to
/// `(5, 1, 5.8)`, `1.7·√3`: 5.888973. Eave: south `2 x 3.3`, north 10.6,
/// the bay's sides `2 x 0.7`, and the band's level end on the gable's eave
/// line `2 x 0.3` (`x` 3 to 3.3 at 4.1): 19.2. Verges: each gable end of
/// S and N `3.65·√2`, each bay face's side on the gable's eave line `2.8·√2`
/// and the end side of each south Front `0.1·√2` (`x = 3`, `y` -0.8 to
/// -0.7, beyond the bay's roof): VergeLeft and VergeRight each
/// `(7.3 + 2.8 + 0.1)·√2 = 14.424978`. WallValley: the edge `y = 0` of
/// each bay face, `x` 2.2 to 4 (under S's Front and band), `1.8·√2`:
/// `3.6·√2 = 5.091169`.
#[test]
fn a_gable_fronted_bay_under_a_higher_eave_is_built_from_the_definition() {
    let pts = [
        (0.0, 0.0),
        (3.0, 0.0),
        (3.0, -0.4),
        (7.0, -0.4),
        (7.0, 0.0),
        (10.0, 0.0),
        (10.0, 6.0),
        (0.0, 6.0),
    ];
    let defs = [
        (eave(45.0, 4.0), 0.8),
        (eave(45.0, 3.0), 0.8),
        (common::gable(), 0.3),
        (eave(45.0, 3.0), 0.8),
        (eave(45.0, 4.0), 0.8),
        (common::gable(), 0.3),
        (eave(45.0, 4.0), 0.5),
        (common::gable(), 0.3),
    ];
    let input = refused_by_the_sweep("gable bay", &pts, &defs);
    let (r2, r3) = (2f64.sqrt(), 3f64.sqrt());
    let want = [
        ("Eave", 19.2),
        ("Ridge", 12.3),
        ("Valley", 3.4 * r3),
        ("VergeLeft", 10.2 * r2),
        ("VergeRight", 10.2 * r2),
        ("WallValley", 3.6 * r2),
    ];
    gives_in_every_pose("gable bay", &input, None, 79.01 * r2, 2.03, &want);
}

/// An L-shaped hip roof with a gable-fronted bay, built from the definition
/// where the sweep refuses it. The L `(0, 0) (10, 0) (10, 4) (4, 4) (4, 9)
/// (0, 9)` at 45 degrees, eave 4, overhang 0.8; the bay `[5, 8] x [-0.4,
/// 0]` on the south wall, sides eave 3 and overhang 0.8 (`z_1 = x - 1.2`,
/// `z_3 = 11.8 - x`, ridge `x = 6.5` at 5.3), front a gable with overhang
/// 0.3. `z_S = 4.8 + y`.
///
/// The L's faces on its eave outline (`11.6 x 5.6 + 5.6 x 5 = 92.96`): S
/// `(11.6 + 6)/2 x 2.8 = 24.64`, the east triangle 7.84, the inner north
/// face `6 x 2.8 = 16.8`, the wing's east face `5 x 2.8 = 14`, the wing's
/// north triangle 7.84, west `(10.6 + 5)/2 x 2.8 = 21.84`. S loses
/// `[5, 8] x [-0.8, -0.7]` (0.3) and the triangle `(5.3, -0.7) (6.5, 0.5)
/// (7.7, -0.7)` under the valleys `y = x - 6` (1.44): its band goes on over
/// the bay's roof to the gable's eave line `y = -0.7`. Each bay face:
/// `[4.2, 6.5] x [-0.7, 0]` (1.61) with the triangle `(6, 0) (6.5, 0)
/// (6.5, 0.5)` (0.125): 1.735. Plan `92.96 - 1.74 + 3.47 = 94.69`, area
/// `94.69·√2 = 133.911882`. Twice: S over each bay face, `0.8 x 0.7 +
/// 0.7 x 0.3 + 0.7²/2 = 1.015`: 2.03.
///
/// Lines: Hip five of `2.8·√3` (`14·√3 = 24.248711`); Valley the L's
/// inside corner `2.8·√3` and the bay's two `1.2·√3`: `5.2·√3 =
/// 9.006664`; Ridge `6 + 5 + 1.2 = 12.2`. Eave: the L's eave outline
/// `5.8 + 2.8 + 5.6 + 6 + 5 + 5.6 + 10.6 = 41.4`, the bands' level ends on
/// the gable's eave line `2 x 0.3`, the bay's sides `2 x 0.7`: 43.4. Verges
/// each `(2.3 + 0.1)·√2 = 3.394113`. WallValley `2 x 1.8·√2 = 5.091169`.
#[test]
fn an_l_shaped_hip_roof_with_a_gable_fronted_bay_is_built_from_the_definition() {
    let pts = [
        (0.0, 0.0),
        (5.0, 0.0),
        (5.0, -0.4),
        (8.0, -0.4),
        (8.0, 0.0),
        (10.0, 0.0),
        (10.0, 4.0),
        (4.0, 4.0),
        (4.0, 9.0),
        (0.0, 9.0),
    ];
    let mut defs = vec![(eave(45.0, 4.0), 0.8); 10];
    defs[1] = (eave(45.0, 3.0), 0.8);
    defs[2] = (common::gable(), 0.3);
    defs[3] = (eave(45.0, 3.0), 0.8);
    let input = refused_by_the_sweep("L with gable bay", &pts, &defs);
    let (r2, r3) = (2f64.sqrt(), 3f64.sqrt());
    let want = [
        ("Eave", 43.4),
        ("Hip", 14.0 * r3),
        ("Ridge", 12.2),
        ("Valley", 5.2 * r3),
        ("VergeLeft", 2.4 * r2),
        ("VergeRight", 2.4 * r2),
        ("WallValley", 3.6 * r2),
    ];
    gives_in_every_pose("L with gable bay", &input, None, 94.69 * r2, 2.03, &want);
}

/// A hip roof `[0, 10] x [0, 8]` at 45 degrees (eave 4, overhang 0.8)
/// with a gable-fronted bay `[4, 8] x [-0.4, 0]` whose sides have no
/// overhang, built from the definition where the sweep refuses it. The
/// sides' eave 3 is on their wall lines: `z_1 = x - 1`, `z_3 = 11 - x`,
/// ridge `x = 6` at 5; the gable's overhang 0.3. `z_S = 4.8 + y`.
///
/// The hip roof on the eave outline `11.6 x 9.6 = 111.36` (S and N
/// `(11.6 + 2)/2 x 4.8 = 32.64`, E and W `9.6 x 4.8 / 2 = 23.04`, ridge
/// `y = 4` from 4 to 6). S loses `[4, 8] x [-0.8, -0.7]` (0.4) and the
/// triangle `(5.1, -0.7) (6, 0.2) (6.9, -0.7)` under the valleys `y = x -
/// 5.8` (0.81): its band goes on over the bay's roof to the gable's eave
/// line `y = -0.7`. Each bay face: `[4, 6] x [-0.7, 0]` (its walls' roof and,
/// the side having no overhang, its piece in front of the gable from the
/// side's wall line) with the triangle `(5.8, 0) (6, 0) (6, 0.2)` (0.02):
/// 1.42. Plan `111.36 - 1.21 + 2.84 = 112.99`, area `112.99·√2 =
/// 159.791990`. Twice: S's band over each bay face `0.7 x 1.1 + 0.7²/2 =
/// 1.015`: 2.03.
///
/// Lines: Hip four of `4.8·√3` (`19.2·√3 = 33.255376`); Valley two of
/// `0.9·√3` (3.117691); Ridge `2 + 0.9 = 2.9`. Eave: the eave outline
/// `4.8 + 2.8 + 9.6 + 11.6 + 9.6 = 38.4`, the bands' level ends on the
/// gable's eave line `2 x 1.1` (`x` 4 to 5.1 at 4.1), each side's eave on
/// its wall line under S's band, `2 x 0.4`, and the level lower side `x =
/// 4` of each bay face's piece in front of the gable under S's band,
/// `y` -0.4 to -0.7, `2 x 0.3` (a level bottom edge outside the walls is
/// an eave): 42. Verges each `(2 + 0.1)·√2 = 2.969848` (a bay face on
/// the gable's eave line, and S's end side `x = 4` from -0.8 to -0.7). WallValley: each bay face's edge `y =
/// 0`, `x` 4 to 5.8, `1.8·√2`: `3.6·√2 = 5.091169`.
#[test]
fn a_gable_fronted_bay_whose_sides_have_no_overhang_is_built_from_the_definition() {
    let pts = [
        (0.0, 0.0),
        (4.0, 0.0),
        (4.0, -0.4),
        (8.0, -0.4),
        (8.0, 0.0),
        (10.0, 0.0),
        (10.0, 8.0),
        (0.0, 8.0),
    ];
    let mut defs = vec![(eave(45.0, 4.0), 0.8); 8];
    defs[1] = (eave(45.0, 3.0), 0.0);
    defs[2] = (common::gable(), 0.3);
    defs[3] = (eave(45.0, 3.0), 0.0);
    let input = refused_by_the_sweep("bay sides without overhang", &pts, &defs);
    let (r2, r3) = (2f64.sqrt(), 3f64.sqrt());
    let want = [
        ("Eave", 42.0),
        ("Hip", 19.2 * r3),
        ("Ridge", 2.9),
        ("Valley", 1.8 * r3),
        ("VergeLeft", 2.1 * r2),
        ("VergeRight", 2.1 * r2),
        ("WallValley", 3.6 * r2),
    ];
    gives_in_every_pose(
        "bay sides without overhang",
        &input,
        None,
        112.99 * r2,
        2.03,
        &want,
    );
}

/// A house `[0, 10] x [0, 6]` with half-hips east and west (`MODEL-007`,
/// `MODEL-017`, in front of a gable: a half-hip is an eave wall whose eave
/// is its height on its eave line). South and north eave 3, 45 degrees,
/// overhang 0.5: `z_S = 3.5 + y`, `z_N = 9.5 - y`, ridge `y = 3` at 6.5.
/// The half-hips 5.5 on their eave lines `x = 10.5` and `x = -0.5`, 45
/// degrees, overhang 0.5: `z_E = 16 - x`, `z_W = 6 + x`. S and E are level
/// on `x = 12.5 - y`, from the ridge's end `(9.5, 3)` to `(10.5, 2)` on
/// E's eave line at 5.5; below that S is the lower and wraps into E's
/// Front up to its eave line, where its side is a verge.
///
/// Faces: S `(-0.5, -0.5) (10.5, -0.5) (10.5, 2) (9.5, 3) (0.5, 3)
/// (-0.5, 2)`, `11 x 3.5 - 2 x 0.5 = 37.5`, N alike; each half-hip the
/// triangle `(10.5, 2) (9.5, 3) (10.5, 4)`, 1. Plan 77, area `77·√2 =
/// 108.894444`, nothing twice. Ridge 9; four hips of `√3` (6.928203);
/// Eave `2 x 11` and each half-hip's level lower end 2: 26; on each
/// half-hip's eave line a verge of S and of N, `2.5·√2` each: VergeLeft
/// and VergeRight each `5·√2 = 7.071068`. The sweep builds the same.
#[test]
fn half_hips_from_the_definition_are_eave_walls_at_their_height() {
    let defs = [
        (eave(45.0, 3.0), 0.5),
        (eave(45.0, 5.5), 0.5),
        (eave(45.0, 3.0), 0.5),
        (eave(45.0, 5.5), 0.5),
    ];
    let mut input = walls(&rect(10.0, 6.0), &defs);
    input[1].eave_wall = false;
    input[3].eave_wall = false;
    assert!(
        tectora_roof::testing::outside_pieces(&input)
            .unwrap()
            .is_some(),
        "half-hips are in the direct scope"
    );
    let (r2, r3) = (2f64.sqrt(), 3f64.sqrt());
    let want = [
        ("Eave", 26.0),
        ("Hip", 4.0 * r3),
        ("Ridge", 9.0),
        ("VergeLeft", 5.0 * r2),
        ("VergeRight", 5.0 * r2),
    ];
    for path in [
        tectora_roof::testing::Path::Direct,
        tectora_roof::testing::Path::Sweep,
    ] {
        gives_in_every_pose("half-hips", &input, Some(path), 77.0 * r2, 0.0, &want);
    }
}

/// Asserts that `roof_with(walls, path)` (`roof()` for `None`) names no
/// wall as taken without its overhang (`MODEL-024`), in eight poses.
fn none_without_overhang(
    name: &str,
    walls: &[tectora_roof::Wall],
    path: Option<tectora_roof::testing::Path>,
) {
    for (pose, w, _) in eight_poses(walls) {
        let r = match path {
            Some(path) => tectora_roof::testing::roof_with(&w, path),
            None => tectora_roof::roof(&w),
        }
        .unwrap_or_else(|e| panic!("{name}, {pose}, {path:?}: {e:?}"));
        assert!(
            r.without_overhang.is_empty(),
            "{name}, {pose}, {path:?}: named without overhang {:?}",
            r.without_overhang
        );
    }
}

/// A half-hip above the walls' roof (`MODEL-007`, `MODEL-017`, in front of
/// a gable; `MODEL-024`): the plane of a half-hip whose height `H` is above
/// the ridge is reached nowhere, so its Front is roofed as a gable's is, by
/// the faces the walls' roof has on its wall line, and its overhang is not
/// left out.
///
/// The house of `half_hips_from_the_definition_are_eave_walls_at_their_height`
/// (`z_S = 3.5 + y`, `z_N = 9.5 - y`, ridge `y = 3` at 6.5) with half-hips at
/// `H` 7 and 9: S and N go on in front of each half-hip to its eave line,
/// so the plan is the eave outline `11 x 7 = 77`, area `77·√2 =
/// 108.894444`, nothing twice; Eave 22, Ridge 11, on each half-hip's eave
/// line a verge of S and of N, `3.5·√2` each: VergeLeft and VergeRight each
/// `7·√2 = 9.899495`. On the gable bay of
/// `a_gable_fronted_bay_under_a_higher_eave_is_built_from_the_definition`
/// with a half-hip at 9 on the east gable (overhang 0.3, ridge 7.65) the
/// figures are that roof's: area `79.01·√2`, 2.03 twice.
#[test]
fn a_half_hip_above_the_roof_from_the_definition_keeps_its_overhang() {
    let r2 = 2f64.sqrt();
    for h in [7.0, 9.0] {
        let defs = [
            (eave(45.0, 3.0), 0.5),
            (eave(45.0, h), 0.5),
            (eave(45.0, 3.0), 0.5),
            (eave(45.0, h), 0.5),
        ];
        let mut input = walls(&rect(10.0, 6.0), &defs);
        input[1].eave_wall = false;
        input[3].eave_wall = false;
        let want = [
            ("Eave", 22.0),
            ("Ridge", 11.0),
            ("VergeLeft", 7.0 * r2),
            ("VergeRight", 7.0 * r2),
        ];
        for path in [
            tectora_roof::testing::Path::Direct,
            tectora_roof::testing::Path::Sweep,
        ] {
            let name = format!("half-hips at {h}");
            gives_in_every_pose(&name, &input, Some(path), 77.0 * r2, 0.0, &want);
            none_without_overhang(&name, &input, Some(path));
        }
    }
    let pts = [
        (0.0, 0.0),
        (3.0, 0.0),
        (3.0, -0.4),
        (7.0, -0.4),
        (7.0, 0.0),
        (10.0, 0.0),
        (10.0, 6.0),
        (0.0, 6.0),
    ];
    let defs = [
        (eave(45.0, 4.0), 0.8),
        (eave(45.0, 3.0), 0.8),
        (common::gable(), 0.3),
        (eave(45.0, 3.0), 0.8),
        (eave(45.0, 4.0), 0.8),
        (eave(45.0, 9.0), 0.3),
        (eave(45.0, 4.0), 0.5),
        (common::gable(), 0.3),
    ];
    let mut input = walls(&pts, &defs);
    input[5].eave_wall = false;
    let r3 = 3f64.sqrt();
    let want = [
        ("Eave", 19.2),
        ("Ridge", 12.3),
        ("Valley", 3.4 * r3),
        ("VergeLeft", 10.2 * r2),
        ("VergeRight", 10.2 * r2),
        ("WallValley", 3.6 * r2),
    ];
    gives_in_every_pose("bay, half-hip at 9", &input, None, 79.01 * r2, 2.03, &want);
    none_without_overhang("bay, half-hip at 9", &input, None);
}

/// The roofs in front of a gable against the test oracle (`MODEL-017`, in
/// front of a gable): on a grid of 0.1 m the surfaces `roof` builds outside
/// the walls are the oracle's, with `behind` (where a wall carries its
/// plane just inside its wall line) in closed form from the walls alone, so
/// the oracle's gable strips are asked independently of the kernel. The
/// walls' roof of each, at 45 degrees:
///
/// - the gable bay of
///   `a_gable_fronted_bay_under_a_higher_eave_is_built_from_the_definition`:
///   the house `min(4.8 + y, 10.5 - y)`, the bay `min(0.8 + x, 10.8 - x)`,
///   the bay's roof where it is the higher over `3 <= x <= 7` (it rises
///   into the house to the valleys) and alone in the bay (`y < 0`), where
///   the south walls carry nothing;
/// - the bay whose sides have no overhang of
///   `a_gable_fronted_bay_whose_sides_have_no_overhang_is_built_from_the_definition`:
///   the hip roof `4.8 + min(y, 8 - y, x, 10 - x)`, the bay `min(x - 1,
///   11 - x)`, alike;
/// - the two gables of
///   `gables_between_two_eave_heights_from_the_definition_have_the_eave_walls_planes_in_front`:
///   `min(3.5 + y, 11 - y)`.
#[test]
fn roofs_in_front_of_a_gable_agree_with_the_oracle() {
    type Height = fn((f64, f64)) -> f64;
    let bay_pts = |a: f64, b: f64| {
        [
            (0.0, 0.0),
            (a, 0.0),
            (a, -0.4),
            (b, -0.4),
            (b, 0.0),
            (10.0, 0.0),
            (10.0, if a == 3.0 { 6.0 } else { 8.0 }),
            (0.0, if a == 3.0 { 6.0 } else { 8.0 }),
        ]
    };
    let bay = {
        let defs = [
            (eave(45.0, 4.0), 0.8),
            (eave(45.0, 3.0), 0.8),
            (common::gable(), 0.3),
            (eave(45.0, 3.0), 0.8),
            (eave(45.0, 4.0), 0.8),
            (common::gable(), 0.3),
            (eave(45.0, 4.0), 0.5),
            (common::gable(), 0.3),
        ];
        walls(&bay_pts(3.0, 7.0), &defs)
    };
    let bay_h: Height = |(x, y)| {
        let (main, b) = ((4.8 + y).min(10.5 - y), (0.8 + x).min(10.8 - x));
        if y < 0.0 {
            b
        } else if (3.0..=7.0).contains(&x) {
            main.max(b)
        } else {
            main
        }
    };
    let bare = {
        let mut defs = vec![(eave(45.0, 4.0), 0.8); 8];
        defs[1] = (eave(45.0, 3.0), 0.0);
        defs[2] = (common::gable(), 0.3);
        defs[3] = (eave(45.0, 3.0), 0.0);
        walls(&bay_pts(4.0, 8.0), &defs)
    };
    let bare_h: Height = |(x, y)| {
        let main = 4.8 + y.min(8.0 - y).min(x).min(10.0 - x);
        let b = (x - 1.0).min(11.0 - x);
        if y < 0.0 {
            b
        } else if (4.0..=8.0).contains(&x) {
            main.max(b)
        } else {
            main
        }
    };
    let two = {
        let defs = [
            (eave(45.0, 3.0), 0.5),
            (common::gable(), 0.3),
            (eave(45.0, 4.0), 1.0),
            (common::gable(), 0.8),
        ];
        walls(&rect(10.0, 6.0), &defs)
    };
    let two_h: Height = |(_, y)| (3.5 + y).min(11.0 - y);
    let bay_walls: [usize; 2] = [1, 3];
    for (name, input, h, in_bay) in [
        ("gable bay", &bay, bay_h, Some(bay_walls)),
        ("bay sides without overhang", &bare, bare_h, Some(bay_walls)),
        ("two gables", &two, two_h, None),
    ] {
        let r = tectora_roof::roof(input).unwrap_or_else(|e| panic!("{name}: {e:?}"));
        let ws = outside::walls(input);
        let behind = |i: usize, p: (f64, f64)| {
            (ws[i].z(p) - h(p)).abs() < 1e-7
                && !(p.1 < 0.0 && in_bay.is_some_and(|b| !b.contains(&i)))
        };
        let diff = outside::differences(input, &r, &behind, 0.1, 2e-5);
        assert!(
            diff.is_empty(),
            "{name}: {} grid points differ outside the walls, first {:?}",
            diff.len(),
            &diff[..diff.len().min(4)]
        );
    }
}

/// A face of the walls' roof whose side on a gable's wall line is no
/// longer than `DRAWN_EPS` does not go on as a piece of its own; at the
/// gable's end, of the plane of the eave wall round that corner, it goes
/// on into that wall's Corner piece (`MODEL-017`, in front of a gable;:
/// the strip was left bare and the ridge booked as two shed tops).
///
/// The gable bay of
/// `a_gable_fronted_bay_under_a_higher_eave_is_built_from_the_definition`
/// with the north eave raised to `10.3 - 2·side`: `z_N = 16.8 - 2·side -
/// y`, level with `z_S = 4.8 + y` on `y = 6 - side`, so the north face has
/// a side `side` long on each gable's wall line. The plan is that roof's:
/// S `[-0.3, 10.3] x [-0.8, 6 - side]` less 3.29, N `10.6 x (0.5 + side)`,
/// the bay's faces 4.92: 79.01, area `79.01·√2`, 2.03 twice. Ridge
/// `10.6 + 1.7 = 12.3` (the ridge goes on in front of each gable to its
/// eave line), on each gable's eave line verges `(6.8 - side)·√2` and `(0.5 +
/// side)·√2`, so every line total is that roof's, at `side` 6 mm and at
/// 4.9 mm alike.
#[test]
fn a_ridge_within_drawn_of_a_gables_end_from_the_definition_goes_on_in_front() {
    let pts = [
        (0.0, 0.0),
        (3.0, 0.0),
        (3.0, -0.4),
        (7.0, -0.4),
        (7.0, 0.0),
        (10.0, 0.0),
        (10.0, 6.0),
        (0.0, 6.0),
    ];
    let (r2, r3) = (2f64.sqrt(), 3f64.sqrt());
    let want = [
        ("Eave", 19.2),
        ("Ridge", 12.3),
        ("Valley", 3.4 * r3),
        ("VergeLeft", 10.2 * r2),
        ("VergeRight", 10.2 * r2),
        ("WallValley", 3.6 * r2),
    ];
    for side in [0.006, 0.0049] {
        let defs = [
            (eave(45.0, 4.0), 0.8),
            (eave(45.0, 3.0), 0.8),
            (common::gable(), 0.3),
            (eave(45.0, 3.0), 0.8),
            (eave(45.0, 4.0), 0.8),
            (common::gable(), 0.3),
            (eave(45.0, 10.3 - 2.0 * side), 0.5),
            (common::gable(), 0.3),
        ];
        let name = format!("ridge {side} from the gables' end");
        let input = refused_by_the_sweep(&name, &pts, &defs);
        gives_in_every_pose(&name, &input, None, 79.01 * r2, 2.03, &want);
    }
}

/// A half-hip whose triangle lies wholly in its overhang is the lowest of
/// the three planes there (`MODEL-017`; Fable decision 2026-12-22,
/// OPEN-008), and the roof is continuous in its height `H`. The house `10 x
/// 6` of `half_hips_from_the_definition_are_eave_walls_at_their_height`:
/// south and north planes `3.5 + y` and `9.5 - y`, ridge `y = 3` at 6.5,
/// overhang 0.5 all round, half-hips east and west at 45 degrees, eave `H`.
///
/// In front of the east wall the half-hip's plane is `H + 0.5 - u`, `u` out
/// from the wall line; at `H = 6.25` it is above the ridge on the wall line
/// (6.75) and at the eave line 0.25 below it. It is the lowest where `3.5 +
/// y > H + 0.5 - u` and alike north: a triangle with its base on the eave
/// line, `2h` long with `h = 6.5 - H`, and its tip `h` inward of it, at
/// `H = 6.25` 0.0625 of plan each. Every plane is at 45 degrees over the
/// eave outline `11 x 7`, nothing twice: area `77·√2` at every `H`. Lines:
/// eaves `2·11 + 2·2h`, the ridge `11 - 2h`, four hips of `h·√3`, on each
/// side four verges of `(3.5 - h)·√2`, two left and two right. At `H = 6.5` and
/// above `h = 0`: the plain gables. At `H = 6` (one overhang below the ridge)
/// the tips reach the wall line and below it the half-hip has a face inside:
/// the same formulas on both sides.
#[test]
fn a_half_hip_only_in_its_overhang_is_the_lowest_plane_there_and_goes_on_through_its_ends() {
    let (r2, r3) = (2f64.sqrt(), 3f64.sqrt());
    for height in [7.0, 6.51, 6.5, 6.49, 6.25, 6.01, 6.0, 5.99, 5.5] {
        let defs = [
            (eave(45.0, 3.0), 0.5),
            (eave(45.0, height), 0.5),
            (eave(45.0, 3.0), 0.5),
            (eave(45.0, height), 0.5),
        ];
        let mut input = walls(&rect(10.0, 6.0), &defs);
        input[1].eave_wall = false;
        input[3].eave_wall = false;
        let h = (6.5f64 - height).max(0.0);
        let mut want = vec![
            ("Eave", 22.0 + 4.0 * h),
            ("Ridge", 11.0 - 2.0 * h),
            ("VergeLeft", 2.0 * (3.5 - h) * r2),
            ("VergeRight", 2.0 * (3.5 - h) * r2),
        ];
        if h > 0.0 {
            want.push(("Hip", 4.0 * h * r3));
        }
        let name = format!("half-hip at {height}");
        for path in [None, Some(tectora_roof::testing::Path::Direct)] {
            gives_in_every_pose(&name, &input, path, 77.0 * r2, 0.0, &want);
        }
    }
}

/// The gable bay of
/// `a_gable_fronted_bay_under_a_higher_eave_is_built_from_the_definition`
/// with its gable's wall on `y = front` and the gable's overhang `og`.
fn gable_bay(front: f64, og: f64) -> Vec<tectora_roof::Wall> {
    let pts = [
        (0.0, 0.0),
        (3.0, 0.0),
        (3.0, front),
        (7.0, front),
        (7.0, 0.0),
        (10.0, 0.0),
        (10.0, 6.0),
        (0.0, 6.0),
    ];
    let defs = [
        (eave(45.0, 4.0), 0.8),
        (eave(45.0, 3.0), 0.8),
        (common::gable(), og),
        (eave(45.0, 3.0), 0.8),
        (eave(45.0, 4.0), 0.8),
        (common::gable(), 0.3),
        (eave(45.0, 4.0), 0.5),
        (common::gable(), 0.3),
    ];
    walls(&pts, &defs)
}

/// The figures of `gable_bay(-0.4, og)` by hand (`MODEL-017`, in front of
/// a gable): area, plan roofed twice, lines.
///
/// The bay's roof ends on the gable's eave line `y = -0.4 - og`; the band
/// of S (`z_S = 4.8 + y`) lies over it from the valley `y = x - 4` down to
/// `y = -b`, `b = min(0.4 + og, 0.8)`: where the bay's roof ends, or the
/// band's own eave line. N `38.69`. S `38.69` less `[3, 7] x [-0.8, -b]`,
/// `4·(0.8 - b)`, and less the triangle under the valleys `(4 - b, -b)
/// (5, 1) (6 + b, -b)`, `(1 + b)²`. Each bay face `[2.2, 5] x [-0.4 - og,
/// 0]` with the triangle 0.5: `2.8·(0.4 + og) + 0.5`. Twice: over each bay
/// face S's Front `[2.2, 3] x [-b, 0]`, `0.8·b`, and the band, `1 + y`
/// wide, `b - b²/2`.
///
/// Valley two of `(1 + b)·√3`. Ridge `10.6` and the bay's from `-0.4 - og`
/// to 1. Eave: south `2 x 3.3`, north 10.6, the bay's sides `2·(0.4 + og)`
/// and the band's level end from `x = 3` to the valley, `2·(1 - b)`.
/// Verges each `2 x 3.65`, a bay face on the gable's eave line 2.8 (at `og`
/// 0 the side's Front 0.8 and the walls' roof 2, on the gable's wall line)
/// and the end side of S's Front beyond the bay's roof, `0.8 - b`, all by
/// `√2`. WallValley the bay's faces' edge `y = 0`, `x` 2.2 to 4:
/// `2 x 1.8·√2`.
fn gable_bay_by_hand(og: f64) -> (f64, f64, [(&'static str, f64); 6]) {
    let (r2, r3) = (2f64.sqrt(), 3f64.sqrt());
    let b = (0.4 + og).min(0.8);
    let bay = 2.8 * (0.4 + og) + 0.5;
    let south = 38.69 - 4.0 * (0.8 - b) - (1.0 + b) * (1.0 + b);
    let verge = (7.3 + 2.8 + 0.8 - b) * r2;
    (
        (38.69 + south + 2.0 * bay) * r2,
        2.0 * (0.8 * b + b - b * b / 2.0),
        [
            ("Eave", 17.2 + 2.0 * (0.4 + og) + 2.0 * (1.0 - b)),
            ("Ridge", 10.6 + 1.4 + og),
            ("Valley", 2.0 * (1.0 + b) * r3),
            ("VergeLeft", verge),
            ("VergeRight", verge),
            ("WallValley", 3.6 * r2),
        ],
    )
}

/// The band of a higher eave over the roof in front of a gable grows with
/// the gable's overhang until the band's own eave line is reached, and the
/// roof does not jump there (`MODEL-017`, in front of a gable; Fable
/// decision 2026-12-22, own-core-64 decision 1). `og` 0 (the band ends on
/// the gable's wall line), 0.2, 0.3999, 0.4 (its eave line), 0.4001 and
/// 0.8. By hand, for instance: `og` 0 area `77.06·√2 = 108.979297`, 0.2
/// `78.38·√2 = 110.846059`, 0.4 `79.62·√2 = 112.599684` and valley `3.6·√3
/// = 6.235383`, 0.8 `81.86·√2 = 115.767522`. Where the sweep builds the
/// roof it builds this one, and so does the definition.
#[test]
fn a_band_over_a_gables_front_grows_with_the_gables_overhang_to_its_eave_line() {
    use tectora_roof::testing::Path;
    let r2 = 2f64.sqrt();
    for (og, plan) in [(0.0, 77.06), (0.2, 78.38), (0.4, 79.62), (0.8, 81.86)] {
        let (area, _, _) = gable_bay_by_hand(og);
        assert!((area - plan * r2).abs() < 1e-9, "og {og}: {area:.6}");
    }
    for og in [0.0, 0.2, 0.3999, 0.4, 0.4001, 0.8] {
        let input = gable_bay(-0.4, og);
        assert!(
            tectora_roof::testing::outside_pieces(&input)
                .unwrap()
                .is_some(),
            "og {og}: in the direct scope"
        );
        let (area, twice, want) = gable_bay_by_hand(og);
        let name = format!("og {og}");
        for path in [None, Some(Path::Direct)] {
            gives_in_every_pose(&name, &input, path, area, twice, &want);
        }
        let swept = tectora_roof::testing::roof_with(&input, Path::Sweep);
        assert_eq!(
            swept.is_ok(),
            og >= 0.4,
            "og {og}: the sweep gives {swept:?}"
        );
        if og >= 0.4 {
            gives_in_every_pose(&name, &input, Some(Path::Sweep), area, twice, &want);
        }
    }
}

/// Where the gable's wall stands under the lower roof does not decide the
/// band above that roof (`MODEL-017`, in front of a gable; Fable decision
/// 2026-12-22, own-core-64 decision 1, drawings A and B). A: the bay `[3,
/// 7] x [-0.4, 0]` with a gable overhang of 0.5; B: `[3, 7] x [-0.9, 0]`
/// with a gable without overhang. Both roofs end on `y = -0.9` and are one:
/// `b = 0.8`, plan `38.69 + 35.45 + 2 x 3.02 = 80.18`, area `80.18·√2 =
/// 113.391643`, twice `2 x (0.64 + 0.48) = 2.24`, Eave `17.2 + 1.8 + 0.4 =
/// 19.4`, Ridge 12.5, Valley `3.6·√3`, verges each `10.1·√2`, WallValley
/// `3.6·√2`.
#[test]
fn a_gables_wall_under_the_lower_roof_does_not_decide_the_band_above_it() {
    let (r2, r3) = (2f64.sqrt(), 3f64.sqrt());
    let want = [
        ("Eave", 19.4),
        ("Ridge", 12.5),
        ("Valley", 3.6 * r3),
        ("VergeLeft", 10.1 * r2),
        ("VergeRight", 10.1 * r2),
        ("WallValley", 3.6 * r2),
    ];
    for (name, front, og) in [("A", -0.4, 0.5), ("B", -0.9, 0.0)] {
        let input = gable_bay(front, og);
        for path in [None, Some(tectora_roof::testing::Path::Direct)] {
            gives_in_every_pose(name, &input, path, 80.18 * r2, 2.24, &want);
        }
    }
}

/// The gable bay of `gable_bay(-0.4, og)` whose front is a half-hip at 4.6
/// with an overhang `og`.
fn half_hip_bay(og: f64) -> Vec<tectora_roof::Wall> {
    let mut input = gable_bay(-0.4, og);
    input[2].profile = eave(45.0, 4.6);
    input
}

/// The figures of `half_hip_bay(og)` by hand (`MODEL-017`, in front of a
/// half-hip or an eave wall): area, plan roofed twice, lines.
///
/// The half-hip's plane is `4.6 + (y + 0.4 + og)`, above the house's
/// `z_S = 4.8 + y` by `0.2 + og` everywhere, and the band meets the bay's
/// sides (`0.8 + x`, `10.8 - x`) in the valleys `y = x - 4`, left of the
/// hips `x = 4.2 + og + y`: under the band lie the bay's sides alone. So at
/// 45 degrees area, twice, Valley and WallValley are `gable_bay_by_hand`'s.
/// On the front's eave line the half-hip has its eave where the sides are
/// above 4.6, `x` 3.8 to 6.2: 2.4 more Eave, and each side's verge there
/// is `3.8 - 2.2 = 1.6` instead of 2.8. The hips from `(3.8, -0.4 - og)` to
/// `(5, 0.8 - og)`: `1.2·√3` each, and the bay's ridge begins there:
/// `0.2 + og` to its end `(5, 1)`.
fn half_hip_bay_by_hand(og: f64) -> (f64, f64, [(&'static str, f64); 7]) {
    let (r2, r3) = (2f64.sqrt(), 3f64.sqrt());
    let b = (0.4 + og).min(0.8);
    let (area, twice, _) = gable_bay_by_hand(og);
    let verge = (7.3 + 1.6 + 0.8 - b) * r2;
    (
        area,
        twice,
        [
            ("Eave", 17.2 + 2.4 + 2.0 * (0.4 + og) + 2.0 * (1.0 - b)),
            ("Hip", 2.4 * r3),
            ("Ridge", 10.6 + 0.2 + og),
            ("Valley", 2.0 * (1.0 + b) * r3),
            ("VergeLeft", verge),
            ("VergeRight", verge),
            ("WallValley", 3.6 * r2),
        ],
    )
}

/// The band of a higher eave lies over a lower wing whose front is a
/// half-hip as over one with a gable, and the roof grows with the
/// half-hip's overhang without a jump (`MODEL-017`, in front of a half-hip
/// or an eave wall; Fable decision 2026-12-22, own-core-65 MATH-001). By
/// hand: plan `77.06` at `og` 0, `78.38` at 0.2, `38.69 + 35.4459 + 5.424 =
/// 79.5599` at 0.39, `79.62` at 0.4, `81.86` at 0.8. `roof()` gives it in
/// eight poses, and so does the definition.
///
/// Below 0.4 the sweep builds a roof without any band over the bay
/// (`77.3552·√2` at 0.39): `roof()` does not return it (`MODEL-017`, the bay
/// without its bands).
#[test]
fn a_band_over_a_bay_with_a_half_hip_grows_with_its_overhang_to_its_eave_line() {
    use tectora_roof::testing::{Path, roof_with};
    let r2 = 2f64.sqrt();
    for (og, plan) in [
        (0.0, 77.06),
        (0.2, 78.38),
        (0.39, 79.5599),
        (0.3999, 79.61939999),
        (0.4, 79.62),
        (0.8, 81.86),
    ] {
        let input = half_hip_bay(og);
        let (area, twice, want) = half_hip_bay_by_hand(og);
        assert!((area - plan * r2).abs() < 1e-7, "og {og}: {:.6}", area / r2);
        let name = format!("half-hip, og {og}");
        for path in [None, Some(Path::Direct)] {
            gives_in_every_pose(&name, &input, path, area, twice, &want);
        }
        let swept = roof_with(&input, Path::Sweep).unwrap();
        if og >= 0.4 {
            gives_in_every_pose(&name, &input, Some(Path::Sweep), area, twice, &want);
        } else {
            assert!(swept.area() < area - 1.0, "og {og}: {}", swept.area());
        }
    }
    let bandless = roof_with(&half_hip_bay(0.39), Path::Sweep).unwrap();
    assert!((bandless.area() / r2 - 77.3552).abs() < 1e-4);
}

/// Over a hipped bay the front's plane ends on the house's wall line and the
/// house's plane stands behind the whole bay, so its band runs across it
/// (`MODEL-017`, a plane that reaches the line of walls that stand on both
/// sides of it, and how wide the band is; Fable decision 2026-12-22, review
/// 67 round 2). The bay of `gable_bay` hipped: its front an eave wall at 3
/// with overhang `of`, plane `3.4 + of + y`, below `z_S = 4.8 + y` for `of <
/// 1.4`.
///
/// On `y = 0` the front is `w = 4.8 - 2·of` wide and at `3.4 + of`, where the
/// south walls on both sides still stand (to 4.8): it ends there in a wall
/// front `w` long. South and north 38.69 each, the front `r·(5.6 + w) / 2`
/// with `r = 0.4 + of`, the bay's sides `r²` together. `of` 0.5: `77.38 +
/// 4.23 + 0.81 = 82.42`; 1: `77.38 + 5.88 + 1.96 = 85.22`. Twice: the south
/// plane's band over the bay, `5.6 x 0.8 = 4.48`.
///
/// Eave `10.6 + 10.6 + 5.6 + 2·r`, Ridge 10.6, two hips `r·√3`, WallFront
/// `w`, WallValley the sides' tops under the south walls `2·r·√2`, verges the
/// gables' `7.3·√2` on each hand; no ShedTop.
#[test]
fn a_house_band_runs_across_a_hipped_bay_whose_front_ends_on_the_house_wall_line() {
    let (r2, r3) = (2f64.sqrt(), 3f64.sqrt());
    for (of, plan, eaves, front) in [(0.5, 82.42, 28.6, 3.8), (1.0, 85.22, 29.6, 2.8)] {
        let mut input = gable_bay(-0.4, of);
        input[2].profile = eave(45.0, 3.0);
        input[2].eave_wall = true;
        let r = 0.4 + of;
        let by_hand = 77.38 + r * (5.6 + front) / 2.0 + r * r;
        assert!((by_hand - plan).abs() < 1e-9, "of {of}: {by_hand}");
        let want = [
            ("Eave", eaves),
            ("Hip", 2.0 * r * r3),
            ("Ridge", 10.6),
            ("VergeLeft", 7.3 * r2),
            ("VergeRight", 7.3 * r2),
            ("WallFront", front),
            ("WallValley", 2.0 * r * r2),
        ];
        for path in [None, Some(tectora_roof::testing::Path::Direct)] {
            let name = format!("hipped bay, of {of}");
            gives_in_every_pose(&name, &input, path, plan * r2, 4.48, &want);
        }
    }
}

/// A lower front that runs on parallel to the higher eave and never comes
/// back to its line carries no band where nothing of the higher plane stands
/// behind it (`MODEL-017`, how wide the band is; review 67 MATH-001). At 45
/// degrees: south wall `(0,0)-(3,0)` eave 4, overhang 0.8 (`4.8 + y`), the
/// side `x = 3` eave 3, 0.8 (`0.8 + x`), the front `y = -0.4` eave 3, 0.5
/// (`3.9 + y`), north eave 4, 0.5 (`10.5 - y`), gables 0.3.
///
/// The front meets the side in `x = 3.1 + y` and runs through the house to
/// the north plane at `y = 3.3`; the south plane ends on its cheek `x = 3.1`
/// and at the ridge `y = 2.85`. So the band is 0.1 wide. Plan: south `3.4 x
/// 3.65 = 12.41`, north `12.41 + 7.2 x 3.2 = 35.45`, front `7.2 x 4.2 +
/// 0.405 = 30.645`, side `0.9² / 2 = 0.405`: 78.91; twice `(0.8 + 0.1) x 0.8
/// = 0.72`. Eave `3.4 + 0.9 + 8.1 + 10.6 = 23`, Hip `0.9·√3`, Ridge `3.4 +
/// 7.2`, no ShedTop, WallValley `(0.9 + 3.3)·√2`. Verges by `√2`: left the
/// south plane's west side 3.65, the north plane's east side 3.2 and its
/// side on the cheek 0.45, right the south plane's east side 3.65, the
/// north plane's west side 3.65 and the front's 4.2.
///
/// The plane that stands beside the south plane behind `y = 0` is the
/// front's, 0.9 below it across the upright cheek: the two are not level, so
/// the band does not go on over it as over a hip
/// (`a_band_past_its_walls_end_goes_on_to_the_hip_it_shares_with_the_plane_beside_it`),
/// it ends square in its verge at `x = 3.1` from the ridge down to its eave
/// line, `3.65·√2` in one line.
///
/// The sweep ends the band on the hip, at `x = 2.3` on the band's eave line:
/// 78.59; `roof()` is the definition's.
#[test]
fn a_band_past_a_lower_front_that_runs_on_is_as_wide_as_the_plane_behind_it() {
    use tectora_roof::testing::{Path, roof_with};
    let (r2, r3) = (2f64.sqrt(), 3f64.sqrt());
    let pts = [
        (0.0, 0.0),
        (3.0, 0.0),
        (3.0, -0.4),
        (10.0, -0.4),
        (10.0, 6.0),
        (0.0, 6.0),
    ];
    let defs = [
        (eave(45.0, 4.0), 0.8),
        (eave(45.0, 3.0), 0.8),
        (eave(45.0, 3.0), 0.5),
        (common::gable(), 0.3),
        (eave(45.0, 4.0), 0.5),
        (common::gable(), 0.3),
    ];
    let input = walls(&pts, &defs);
    let want = [
        ("Eave", 23.0),
        ("Hip", 0.9 * r3),
        ("Ridge", 10.6),
        ("VergeLeft", 7.3 * r2),
        ("VergeRight", 11.5 * r2),
        ("WallValley", 4.2 * r2),
    ];
    for path in [None, Some(Path::Direct)] {
        gives_in_every_pose("one-sided", &input, path, 78.91 * r2, 0.72, &want);
    }
    let r = tectora_roof::roof(&input).unwrap();
    assert!(line_between(
        &r,
        tectora_roof::LineKind::VergeRight,
        (3.1, 2.85),
        (3.1, -0.8)
    ));
    let swept = roof_with(&input, Path::Sweep).unwrap();
    assert!((swept.area() - 78.59 * r2).abs() < 1e-6, "{}", swept.area());
}

/// h/2026/208: every wall at 73 degrees with a break 2.4 above its eave to
/// 52, overhang 0.9; a house with eaves at 4.8 and a hipped bay `[9.9, 10.2]
/// x [2.5, 5.55]` with eaves at 5.35 and no overhang at its south side. The
/// band of the house's east wall goes on past `y = 2.5` in front of the bay,
/// over the triangle `(10.2, 2.5) (10.63185, 2.5) (10.2, 2.93185)`, where it
/// takes the place of the bay's south plane (rule 1: its eave is lower), so
/// the 0.0932 there are roofed once. Roofed twice is the east plane under
/// the bay's north side: with `a = 2.4/tan 73 = 0.733754` and the valley of
/// the two at `x = 10.8 - 0.55/tan 73 = 10.631848` on the eave line, below
/// the break `0.9·a - (a - 0.168152)²/2 = 0.500426`; above it the
/// quadrilateral from `y = 5.55` to the valley, `(9.470290, 5.55) (10.066246,
/// 5.55) (10.066246, 5.884398) (9.636539, 5.716246)`, 0.121385.
#[test]
fn a_band_in_the_place_of_a_bays_side_is_counted_once() {
    let pts = [
        (0.0, 0.0),
        (9.9, 0.0),
        (9.9, 2.5),
        (10.2, 2.5),
        (10.2, 5.55),
        (9.9, 5.55),
        (9.9, 8.0),
        (0.0, 8.0),
    ];
    let main = || broken(73.0, 4.8, &[(7.2, 52.0)]);
    let bay = || broken(73.0, 5.35, &[(7.75, 52.0)]);
    let defs = [
        (main(), 0.9),
        (main(), 0.9),
        (bay(), 0.0),
        (bay(), 0.9),
        (bay(), 0.9),
        (main(), 0.9),
        (main(), 0.9),
        (common::gable(), 0.9),
    ];
    let twice = 0.500426 + 0.121385;
    for (pose, w, _) in eight_poses(&walls(&pts, &defs)) {
        let r = tectora_roof::roof(&w).unwrap_or_else(|e| panic!("{pose}: {e:?}"));
        assert!(
            (r.under_overhangs - twice).abs() < 2e-6,
            "{pose}: {} for {twice}",
            r.under_overhangs
        );
    }
}

/// 2/21/5432 above with the eave `e` of the wall `(10,0)-(10,1)` about the
/// height at which the foot of the hip it shares with the wing's north plane,
/// `y0 = 6 - e - t/2` on `x = 10` (`t = tan 60°`), reaches the wall's end `y
/// = 1`, `e = 4.133975`: just past it at 4.128, within the wall at 4.14 and
/// at 4.2. At 4.128 and 4.130 it is 6 and 4 mm past (`DRAWN_EPS` between
/// them). What goes on over the overhang is the walls' roof's own surface,
/// the lower of the two planes, wherever the foot stands (`MODEL-017`; Fable
/// decision 2026-12-22, OPEN-008; math review own-core-71, MATH-002).
///
/// With `u = 10.5 - x`, `r = (2.5 + t)/(1 + t)` the wing's ridge and
/// `v = (e - 3.5)/t`: over the wing's south plane the wall's plane `B` is `v + u`
/// wide, up to `uc = r - 1 - v` where it, the south plane and the north plane
/// `N` meet, and beyond `uc` `N` goes up to the ridge. So plan twice is
/// `v·uc + uc²/2 + (0.5 - uc)·(r - 1)`, and `N` has `n = t/2·(0.5 - uc)²` of
/// the overhang, in front of the wall too where the foot lies within it.
/// Inside, `B` has the triangle over `N`'s side of the level line `yn =
/// (2.5 - 0.01·t)/(1 + t)` of `N` with the house's south plane, `(y0 - yn)²
/// / 2t`. Planes at 60 degrees count twice, `N` `√2`: the roof is a
/// constant and `2·(twice - n) + √2·n + (2 - √2)·(y0 - yn)²/2t`, 116.730868 at `e = 4`.
/// So 116.736169 with 0.257135 twice at 4.128 and 116.736165 with 0.257350
/// at 4.130; 2 mm of eave move 4 mm² and 2 cm², not 0.46 m².
///
/// No plane ends in the air (`ShedTop`), also not on `x = 10` between the
/// foot and the wall's end, and nothing stands between the two at `y = 1`.
#[test]
fn a_band_and_the_plane_beside_it_go_on_wherever_the_foot_of_their_hip_stands() {
    let pts = [
        (0.0, 0.0),
        (10.0, 0.0),
        (10.0, 1.0),
        (13.0, 1.0),
        (13.0, 3.0),
        (10.0, 3.0),
        (10.0, 6.0),
        (0.0, 6.0),
    ];
    let (t, r2) = (3f64.sqrt(), 2f64.sqrt());
    let ridge = (2.5 + t) / (1.0 + t);
    let yn = (2.5 - 0.01 * t) / (1.0 + t);
    let figures = |e: f64| {
        let v = (e - 3.5) / t;
        let uc = ridge - 1.0 - v;
        let twice = v * uc + uc * uc / 2.0 + (0.5 - uc) * (ridge - 1.0);
        let n = t / 2.0 * (0.5 - uc).powi(2);
        let inside = (6.0 - e - 0.5 * t - yn).powi(2) / (2.0 * t);
        (twice, 2.0 * (twice - n) + r2 * n + (2.0 - r2) * inside)
    };
    for (e, area, twice) in [
        (4.128, 116.736169, 0.257135),
        (4.130, 116.736165, 0.257350),
        (4.140, 116.736106, 0.258403),
        (4.200, 116.734351, 0.264022),
    ] {
        let (tw, grown) = figures(e);
        assert!((tw - twice).abs() < 1e-6, "{tw} {twice}");
        let by_hand = 116.730868 + grown - figures(4.0).1;
        assert!((by_hand - area).abs() < 2e-6, "{by_hand} {area}");
        let defs = [
            (eave(60.0, 3.5), 0.01),
            (eave(60.0, e), 0.5),
            (eave(60.0, 3.5), 0.0),
            (eave(45.0, 4.0), 0.3),
            (eave(45.0, 3.0), 0.0),
            (eave(45.0, 3.5), 0.0),
            (eave(45.0, 4.0), 0.0),
            (eave(60.0, 3.0), 0.5),
        ];
        use tectora_roof::LineKind::*;
        use tectora_roof::testing::{Path, roof_with};
        for (pose, w, _) in eight_poses(&walls(&pts, &defs)) {
            let r = roof_with(&w, Path::Direct).unwrap_or_else(|x| panic!("{e} {pose}: {x:?}"));
            assert!((r.area() - area).abs() < 2e-6, "{e} {pose}: {}", r.area());
            let got = r.under_overhangs;
            assert!((got - twice).abs() < 1e-6, "{e} {pose}: twice {got}");
            assert_eq!(r.length(ShedTop), 0.0, "{e} {pose}: a plane in the air");
            let wv = r.length(WallValley);
            // The wing's south plane up to its ridge, and its north plane
            // along the back wall, `0.5·√2`.
            let want = 2.0 * (ridge - 1.0) + 0.5 * r2;
            assert!((wv - want).abs() < 1e-6, "{e} {pose}: wall valley {wv}");
        }
    }
}

/// 2/21/5432 above with the wall `(10,0)-(10,1)` so high that its own plane
/// is no roof (`MODEL-017`, an overhang whose own plane is no roof; Fable
/// decision 2026-12-22, OPEN-008): from an eave of `6 - yn = 5.091276` its
/// plane is nowhere the lowest over its strip. Behind the wall stand the
/// house's south plane `A` (60 degrees) up to `yn = (2.5 - 0.01·t)/(1 + t)` and
/// the wing's north plane `N` (45) from there to the ridge `r = (2.5 + t)/(1 +
/// t)`, 0.549038 past the wall's end. Both pass along it, so both go on over its
/// overhang, 0.5 wide, `N` past the end over the wing's south plane: plan
/// twice `(r - 1)/2 = 0.274519`.
///
/// Area, with the constant `c` of the test above: the strip past the end is
/// `N`'s, `√2·(r - 1)/2`, and in front of the wall `N` has `0.5·(1 - yn)` that
/// the wall's own plane had: `c + √2·(r - 1)/2 - (2 - √2)·(1 - yn)/2 =
/// 116.631665`, the limit of the roof as the eave comes up to 5.091276, and the
/// same at every eave above. Until then the strip was left out (115.260171) and
/// above an eave of 5.25 the part past the end (116.270171). Neither plane ends in the
/// air.
#[test]
fn the_planes_that_pass_along_a_wall_above_the_roof_go_on_over_its_overhang() {
    use tectora_roof::LineKind::*;
    let pts = [
        (0.0, 0.0),
        (10.0, 0.0),
        (10.0, 1.0),
        (13.0, 1.0),
        (13.0, 3.0),
        (10.0, 3.0),
        (10.0, 6.0),
        (0.0, 6.0),
    ];
    let (t, r2) = (3f64.sqrt(), 2f64.sqrt());
    let ridge = (2.5 + t) / (1.0 + t);
    let yn = (2.5 - 0.01 * t) / (1.0 + t);
    // The constant, from the roof at an eave of 4 (as `figures` above).
    let v = 0.5 / t;
    let uc = ridge - 1.0 - v;
    let n = t / 2.0 * (0.5 - uc).powi(2);
    let inside = (2.0 - 0.5 * t - yn).powi(2) / (2.0 * t);
    let c = 116.730868 - 2.0 * (0.240625 - n) - r2 * n - (2.0 - r2) * inside;
    let area = c + r2 * (ridge - 1.0) / 2.0 - (2.0 - r2) * (1.0 - yn) / 2.0;
    assert!((area - 116.631665).abs() < 2e-6, "{area}");
    for e in [5.095, 5.2, 6.0, 9.0] {
        let defs = [
            (eave(60.0, 3.5), 0.01),
            (eave(60.0, e), 0.5),
            (eave(60.0, 3.5), 0.0),
            (eave(45.0, 4.0), 0.3),
            (eave(45.0, 3.0), 0.0),
            (eave(45.0, 3.5), 0.0),
            (eave(45.0, 4.0), 0.0),
            (eave(60.0, 3.0), 0.5),
        ];
        for (pose, w, _) in eight_poses(&walls(&pts, &defs)) {
            let r = tectora_roof::roof(&w).unwrap_or_else(|x| panic!("{e} {pose}: {x:?}"));
            assert!((r.area() - area).abs() < 3e-6, "{e} {pose}: {}", r.area());
            let twice = r.under_overhangs;
            assert!(
                (twice - (ridge - 1.0) / 2.0).abs() < 1e-6,
                "{e} {pose}: twice {twice}"
            );
            assert_eq!(r.length(ShedTop), 0.0, "{e} {pose}: a plane in the air");
            let wv = r.length(WallValley);
            let want = 2.0 * (ridge - 1.0) + 0.5 * r2;
            assert!((wv - want).abs() < 1e-6, "{e} {pose}: wall valley {wv}");
            assert!(r.without_overhang.is_empty(), "{e} {pose}");
        }
    }
}

/// The L of `only_the_plane_that_passes_a_high_wall_roofs_its_overhang`
/// (overhangs.rs, where its figures are derived) in every pose, by the
/// definition: only the plane that passes along the high wall goes on over
/// its strip, in front of its own stretch of it.
#[test]
fn a_plane_that_rises_to_a_wall_above_the_roof_ends_on_it_in_every_pose() {
    let pts = [
        (0.0, 0.0),
        (10.0, 0.0),
        (10.0, 4.0),
        (4.0, 4.0),
        (4.0, 10.0),
        (0.0, 10.0),
    ];
    let t = 30f64.to_radians().tan();
    let sloped = (1.0 + t * t).sqrt();
    let want = [
        ("Eave", 38.5),
        ("Hip", 14.0 * (2.0 + t * t).sqrt()),
        ("Ridge", 4.0),
        ("ShedTop", 2.5),
        ("VergeLeft", 2.0 * sloped),
        ("VergeRight", 4.5 * sloped),
        ("WallValley", 2.5 * sloped),
    ];
    for high in [6.5, 8.0] {
        let mut defs = vec![(eave(30.0, 3.0), 0.5); 6];
        defs[2].0 = eave(30.0, high);
        let input = walls(&pts, &defs);
        for path in [None, Some(tectora_roof::testing::Path::Direct)] {
            gives_in_every_pose(
                "L with a high inner wall",
                &input,
                path,
                84.25 * sloped,
                0.0,
                &want,
            );
        }
    }
}

/// The house `12.65 x 8` of eaves with a bay east (34 degrees, eaves 3,
/// overhangs 0.4, the bay's south wall 0.6) whose east wall south of the bay,
/// `(11.85,0)-(11.85,3)`, has its eave at 6 (`MODEL-017`, an overhang whose own
/// plane is no roof).
fn bay_beside_a_high_wall() -> Vec<tectora_roof::Wall> {
    let pts = [
        (0.0, 0.0),
        (11.85, 0.0),
        (11.85, 3.0),
        (12.9, 3.0),
        (12.9, 4.3),
        (11.85, 4.3),
        (11.85, 7.2),
        (0.0, 7.2),
    ];
    let mut defs = vec![(eave(34.0, 3.0), 0.4); 8];
    defs[1].0 = eave(34.0, 6.0);
    defs[2].1 = 0.6;
    walls(&pts, &defs)
}

/// Behind the high wall of `bay_beside_a_high_wall` stand the house's south
/// plane `3 + (y + 0.4)·t` and, from `y = 2.15`, the bay's north plane `N = 3 +
/// (4.7 - y)·t`, which runs into the house to its valley with the plane of the
/// wall north of the bay. Both pass along the wall, so both go on over its
/// strip `[11.85, 12.25]`, and `N` past its end over the bay, whose own south
/// plane `S = 3 + (y - 2.4)·t` lies under it up to `y = 3.55`. From there `N` is
/// the roof on both sides of the wall line and nothing is carried out from it
/// (decided 2026-12-23, math review own-core-82, MATH-002): it does not hang
/// over the bay's east plane `E = 3 + (13.3 - x)·t` past their hip, over the
/// triangle `(12.15, 3.55) (12.25, 3.55) (12.25, 3.65)`, `0.1²/2 = 0.005`.
///
/// Plan once `12.65·8 + 1.05·2.3 = 103.615`, twice `0.4·1.15 = 0.46`. Eaves
/// `8 + 2·12.65 + 2.9 + 1.05 + 2.3 + 1.45` and the band's level end over that
/// triangle 0.1, 41.1; ridges 4.65 and 2.55; hips `3·4 + 1.45 + 2·1.15 = 15.75`
/// and the valley 2.55, each `√(2 + t²)`; the verges of the south plane 2.55
/// and of `N` 1.4, and `S`'s
/// wall valley on the house 1.15, each by `1/cos 34°`.
#[test]
fn a_band_whose_plane_runs_across_its_wall_line_is_whole_in_every_pose() {
    let t = 34f64.to_radians().tan();
    let sloped = (1.0 + t * t).sqrt();
    let hip = (2.0 + t * t).sqrt();
    gives_in_every_pose(
        "bay beside a high wall",
        &bay_beside_a_high_wall(),
        None,
        104.075 * sloped,
        0.46,
        &[
            ("Eave", 41.1),
            ("Hip", 15.75 * hip),
            ("Ridge", 7.2),
            ("Valley", 2.55 * hip),
            ("VergeLeft", 1.4 * sloped),
            ("VergeRight", 2.55 * sloped),
            ("WallValley", 1.15 * sloped),
        ],
    );
}

/// Walls of eaves at one pitch, eave height and overhang but for the walls
/// `other`: (wall, eave height, overhang).
fn eaves_but(
    pts: &[(f64, f64)],
    (pitch, z, over): (f64, f64, f64),
    other: &[(usize, f64, f64)],
) -> Vec<tectora_roof::Wall> {
    let mut defs = vec![(eave(pitch, z), over); pts.len()];
    for &(i, z, over) in other {
        defs[i] = (eave(pitch, z), over);
    }
    walls(pts, &defs)
}

/// Asserts that `roof()` gives `input` in every pose with the `area`, `twice`
/// of it roofed twice, and the walls `named` as left without their overhang.
fn built_in_every_pose(
    name: &str,
    input: &[tectora_roof::Wall],
    area: f64,
    twice: f64,
    named: &[usize],
) {
    let height = |w: &tectora_roof::Wall| w.profile.first_knot().unwrap();
    let who = |ws: &[tectora_roof::Wall], of: &[usize]| {
        let mut out: Vec<(i64, i64)> = of
            .iter()
            .map(|&k| ((ws[k].b - ws[k].a).len(), height(&ws[k])))
            .map(|(l, z)| ((l * 1e6).round() as i64, (z * 1e6).round() as i64))
            .collect();
        out.sort_unstable();
        out
    };
    for (pose, w, _) in eight_poses(input) {
        let r = tectora_roof::roof(&w).unwrap_or_else(|e| panic!("{name} {pose}: {e:?}"));
        assert!(
            (r.area() - area).abs() <= 1e-6 && (r.under_overhangs - twice).abs() <= 1e-6,
            "{name} {pose}: area {:.6}, twice {:.6}, by hand {area:.6} and {twice:.6}",
            r.area(),
            r.under_overhangs
        );
        let got = who(&w, &named_walls(&r));
        assert_eq!(got, who(input, named), "{name} {pose}");
    }
}

/// h/2026/2659 with the wall 7, `(0, 5.45)-(-0.3, 5.45)`, at an eave of 6.85.
fn wall_whose_plane_is_a_face_elsewhere() -> Vec<tectora_roof::Wall> {
    let pts = [
        (0.0, 0.0),
        (17.65, 0.0),
        (17.65, 6.05),
        (6.3, 6.05),
        (6.3, 9.25),
        (0.0, 9.25),
        (0.0, 6.05),
        (0.0, 5.45),
        (-0.3, 5.45),
        (-0.3, 2.4),
        (0.0, 2.4),
    ];
    let mut input = eaves_but(
        &pts,
        (49.0, 3.85, 0.8),
        &[(3, 2.55, 0.8), (5, 2.55, 0.8), (7, 6.85, 0.8)],
    );
    input[4].profile = eave(63.0, 4.9);
    input[4].overhang = 0.2;
    input[4].eave_wall = false;
    input
}

/// A short wall whose plane no wall line carries, and which is a face of the
/// roof 1.5 m away all the same (`MODEL-017`; math review own-core-82,
/// MATH-001): its overhang is an ordinary one, and the roof is built.
///
/// `t = tan 49°`. The house `19.25 x 7.65`, the wing north of it `7.9 x 2.6`
/// and the bay's overhang `0.3 x 4.65` are 169.1975 of plan. Of it lies under
/// the wing's half-hip (63 degrees, 4.9 on its eave line, the ridge at `2.55 +
/// 3.95t`) the triangle `h² / (t · tan 63°)`, `h = 3.95t - 2.35`.
///
/// Twice: the plane of the bay's west wall ends on that of the wing's east
/// wall at `x = a = 3.15 - 0.65/t`. It and the plane of the high wall lie over
/// the wing's west plane on `[-0.8, a] x [6.05, 6.25]`, and over the house's
/// west plane on `[-0.3, a] x [5.45, 6.05]` but for the triangle beyond the
/// valley from `(a, b)`, `b = 5.45 + 3/t - a`, `(6.05 - b)² / 2`. The house's
/// north plane lies over the wing's east plane up to its eave line, 0.8 wide
/// and `0.8 + 1.3/t` and `1.3/t` long.
#[test]
fn a_wall_whose_plane_is_a_face_elsewhere_keeps_its_overhang() {
    let t = 49f64.to_radians().tan();
    let u = 63f64.to_radians().tan();
    let h = 3.95 * t - 2.35;
    let tip = h * h / (t * u);
    let a = 3.15 - 0.65 / t;
    let b = 5.45 + 3.0 / t - a;
    let twice =
        (a + 0.8) * 0.2 + (a + 0.3) * 0.6 - 0.5 * (6.05 - b).powi(2) + 0.8 * (0.4 + 1.3 / t);
    let area = (169.1975 - tip + twice) * (1.0 + t * t).sqrt() + tip * (1.0 + u * u).sqrt();
    let input = wall_whose_plane_is_a_face_elsewhere();
    built_in_every_pose("plane elsewhere", &input, area, twice, &[]);
}

/// Where the planes that pass along a high wall cannot go on over its strip
/// without parting the eave outline, the strip is left out whole and the wall
/// named; the roof is built (`MODEL-017`; math review own-core-82, MATH-001).
/// Both plates are 45 degrees, `6 - overhang` at the eaves, but for the one
/// high wall 4.
///
/// 0/1/857, wall 4 `(9.5, 8)-(9.5, 10)` with overhang 0.3 and eave 11.7: the
/// house 80, the bay 2, the strips of the step `0.25 x 1.5`, of the bay's
/// north side `1 x 1.5` and of its west side `0.01 x 3.5`; nothing twice.
///
/// 4/1/476, wall 4 `(6, 1)-(7.5, 1)` with overhang 1.5 and eave 10.5: the
/// house 36, the strips `3 x 0.5` and `0.25 x 0.5` beside it, the bay with
/// its overhangs `1.9 x 2` and the strip north of the bay `0.5 x 3`, 42.925;
/// that strip's plane, 0.5 below the bay's, runs on under the bay's overhang
/// to their valley `y = x - 4.5`, which over `x` 6 to 6.5 is `0.5·7.5 -
/// (6.5² - 6²)/2 = 0.625` to `y = 3`.
#[test]
fn a_passed_wall_whose_strip_would_part_the_outline_is_left_out_whole() {
    let r2 = 2f64.sqrt();
    let raised = |pts: &[(f64, f64)], over: &[f64], z: f64| {
        let mut defs = plate(over);
        defs[4].0 = eave(45.0, z);
        walls(pts, &defs)
    };
    let a = raised(
        &[
            (0.0, 0.0),
            (10.0, 0.0),
            (10.0, 8.0),
            (9.75, 8.0),
            (9.5, 8.0),
            (9.5, 10.0),
            (8.5, 10.0),
            (8.5, 8.0),
            (0.0, 8.0),
        ],
        &[0.0, 0.0, 1.5, 0.0, 0.3, 1.5, 0.01, 0.0, 0.0],
        11.7,
    );
    built_in_every_pose("0/1/857", &a, 83.91 * r2, 0.0, &[4]);
    let b = raised(
        &[
            (0.0, 0.0),
            (2.0, 0.0),
            (6.0, 0.0),
            (6.0, 0.5),
            (6.0, 1.0),
            (7.5, 1.0),
            (7.5, 1.5),
            (6.0, 1.5),
            (6.0, 6.0),
            (0.0, 6.0),
        ],
        &[0.0, 0.0, 3.0, 0.25, 1.5, 0.4, 1.5, 0.5, 0.0, 0.0],
        10.5,
    );
    built_in_every_pose("4/1/476", &b, 43.55 * r2, 0.625, &[4]);
}

/// Where the rule for a wall above the roof starts if a plane rises to it
/// (`MODEL-017`; math review own-core-82, GAP-MATH-001): at the eave height at
/// which the wall's top passes the highest plane on its line. On the L of
/// `only_the_plane_that_passes_a_high_wall_roofs_its_overhang` the wall `y =
/// 4` stands `0.5t` above its eave and the south plane is `3 + 4.5t` on it, so
/// the rule starts at an eave of `3 + 4t = 5.3094`.
///
/// Below it the wall's own plane is roof next to the line and the whole strip
/// `[4, 10.5] x [4, 4.5]` is roofed: 3 of plan east of the wing's eave line
/// `x = 4.5` beside the 82, and the west plane past the wall's end over the
/// wing's east plane, `[2, 4.5] x [4, 4.5]`, 1.25 twice. Above it the south
/// plane ends on the wall: 84.25 of plan. The step, `2/cos 30° = 2.309401`,
/// comes from the decision that a plane that rises to a wall ends on it.
#[test]
fn a_wall_is_above_the_roof_from_where_its_top_passes_the_planes_on_its_line() {
    let t = 30f64.to_radians().tan();
    let sloped = (1.0 + t * t).sqrt();
    let start = 3.0 + 4.0 * t;
    let pts = [
        (0.0, 0.0),
        (10.0, 0.0),
        (10.0, 4.0),
        (4.0, 4.0),
        (4.0, 10.0),
        (0.0, 10.0),
    ];
    let l = |z: f64| eaves_but(&pts, (30.0, 3.0, 0.5), &[(2, z, 0.5)]);
    for z in [5.3, start - 0.006] {
        built_in_every_pose("L below", &l(z), 86.25 * sloped, 1.25, &[]);
    }
    for z in [start + 0.001, 5.31, 5.8, 5.95] {
        built_in_every_pose("L above", &l(z), 84.25 * sloped, 0.0, &[2]);
    }
}

/// A wall above the roof takes no place from the plane round its corner
/// (`MODEL-017`). The same L with the wall `y = 4` at an eave of 3.9 and an
/// overhang of 3, the east wall's 2. The wall's top `3.9 + 3t = 5.632` is above
/// the south plane there, `3 + 4.5t = 5.598`, which ends on it; the east plane
/// `3 + (12 - x)·t` passes along it from their hip at `x = 7.5` and goes on over
/// `[7.5, 12] x [4, 7]`, 13.5, round the corner too. There the wall's own plane
/// `3.9 + (7 - y)·t` would be the lower one next to `(10, 7)`, 3.9 against 4.155,
/// but it is no roof. Plan `12.5 x 4.5 + 5 x 6.5 + 13.5 = 102.25`.
#[test]
fn a_wall_above_the_roof_takes_nothing_from_the_plane_round_its_corner() {
    let t = 30f64.to_radians().tan();
    let pts = [
        (0.0, 0.0),
        (10.0, 0.0),
        (10.0, 4.0),
        (4.0, 4.0),
        (4.0, 10.0),
        (0.0, 10.0),
    ];
    let input = eaves_but(&pts, (30.0, 3.0, 0.5), &[(1, 3.0, 2.0), (2, 3.9, 3.0)]);
    let area = 102.25 * (1.0 + t * t).sqrt();
    built_in_every_pose("corner of a high wall", &input, area, 0.0, &[2]);
}

/// h/2026/13945: the back of the notch `[0, 0.65] x [2.4, 5.45]` in the west
/// side is a high wall, every other eave 3.5 at 15 degrees, overhangs 0.9 but
/// the notch's south side without one.
fn notch_with_a_high_back() -> Vec<tectora_roof::Wall> {
    let pts = [
        (0.0, 0.0),
        (11.85, 0.0),
        (11.85, 0.45),
        (19.0, 0.45),
        (19.0, 8.7),
        (6.05, 8.7),
        (6.05, 6.15),
        (0.0, 6.15),
        (0.0, 5.45),
        (0.65, 5.45),
        (0.65, 2.4),
        (0.0, 2.4),
    ];
    let mut input = eaves_but(&pts, (15.0, 3.5, 0.9), &[(9, 6.5, 0.9), (10, 3.5, 0.0)]);
    input[3].profile = gable();
    input[3].eave_wall = false;
    input
}

/// h/2026/1533: the back of the notch `[14.9, 15.6] x [5.1, 6.65]` in the
/// east side of a bay is a high wall with an overhang of 1.2; 17 degrees, every
/// other eave 3.35 and overhang 0.75, a gable west with 0.4.
fn notch_in_a_bay_with_a_high_back() -> Vec<tectora_roof::Wall> {
    let pts = [
        (0.0, 0.0),
        (12.9, 0.0),
        (12.9, 3.2),
        (15.6, 3.2),
        (15.6, 5.1),
        (14.9, 5.1),
        (14.9, 6.65),
        (15.6, 6.65),
        (15.6, 7.2),
        (12.9, 7.2),
        (12.9, 9.0),
        (0.0, 9.0),
    ];
    let mut input = eaves_but(&pts, (17.0, 3.35, 0.75), &[(5, 4.85, 1.2)]);
    input[11].profile = gable();
    input[11].overhang = 0.4;
    input[11].eave_wall = false;
    input
}

/// h/2026/16835: the back of the notch `[7.1, 10.2] x [5.9, 7.75]` in the
/// north side of a house of 32 degrees is a high wall; west of it a wing, its
/// eaves 0.8 higher. Gables east and north.
fn notch_beside_a_higher_wing() -> Vec<tectora_roof::Wall> {
    let pts = [
        (0.0, 0.0),
        (15.65, 0.0),
        (15.65, 7.75),
        (10.2, 7.75),
        (10.2, 5.9),
        (7.1, 5.9),
        (7.1, 7.75),
        (6.5, 7.75),
        (6.5, 13.5),
        (0.0, 13.5),
        (0.0, 7.75),
    ];
    let o = 0.85;
    let mut input = eaves_but(
        &pts,
        (32.0, 3.45, o),
        &[(5, 9.45, o), (7, 4.25, o), (9, 4.25, o)],
    );
    for i in [1, 8] {
        input[i].profile = gable();
        input[i].eave_wall = false;
    }
    input
}

/// h/2026/8165: the back of the notch `[0, 1.25] x [1.75, 5.15]` in the west
/// side of a house of 31 degrees is a high wall.
fn notch_with_a_high_back_and_three_overhangs() -> Vec<tectora_roof::Wall> {
    let pts = [
        (0.0, 0.0),
        (15.7, 0.0),
        (15.7, 7.3),
        (13.6, 7.3),
        (13.6, 12.0),
        (5.7, 12.0),
        (5.7, 7.3),
        (0.0, 7.3),
        (0.0, 5.15),
        (1.25, 5.15),
        (1.25, 1.75),
        (0.0, 1.75),
    ];
    let other = [(4, 4.4, 0.35), (7, 4.4, 0.75), (9, 10.4, 0.55)];
    eaves_but(&pts, (31.0, 4.4, 0.55), &other)
}

/// The band of a high wall goes on past both ends of the wall over all of the
/// lower roof there, and ends where its plane is the roof on both sides of
/// the line (`MODEL-017`; math review own-core-82, MATH-002). One pitch in
/// each roof, so the area is the plan by `1/cos`.
///
/// 13945: the outline is `13.65 x 7.95` and `14.75 x 10.05` less their common
/// `7.6 x 7.5` and the open notch `0.65 x 2.15`, 198.3575. The house's south
/// and north planes pass behind the back `x = 0.65` and go on to its eave line
/// `x = -0.25`. North of the notch they lie over the plane of its side,
/// `y - 4.55` from its eave line, as far as the north plane, `7.05 - y`, is
/// above it: to `y = 5.8`; south of it over `2.4 - y` as far as the west plane
/// comes to the line, `x + 0.9 = 1.55`, to `y = 0.85`. Twice `0.9·(1.25 +
/// 1.55) = 2.52`.
///
/// 16835: the outline is `17.35 x 9.45` and the wing `8.2 x 6.6` beyond it
/// less the open notch `1.4 x 1.85`, 208.5175. In the strip of the back,
/// `y` 5.05 to 5.9, no plane rises or is lower but where the bands are twice:
/// the planes of the walls west of the notch go on past `x = 7.1` to 7.95 over
/// the back's strip and the plane that passes there, `y` from the ridge 2.95
/// to 6.75, `0.85·3.8`; the wing's east plane, 4.25 at `x = 7.35`, over the
/// north plane, 3.45 at `y = 8.6`, from their valley `y = x + 1.25 - 0.8/t` to
/// 8.6 over `x` 6.5 to 7.35, on both sides of the back's line `x = 7.1`.
///
/// 1533: the outline is `14.05 x 10.5` and the bay `2.7 x 5.5` less the open
/// notch `0.25 x 0.05`, 162.3625. The bay's planes go on over the back's strip,
/// 1.2 wide, over the planes of the notch's sides: down to `y = 4.4`, where the
/// one of the south side, `5.85 - y`, has come up to the bay's east plane on the
/// line, `16.35 - 14.9`, and up to the hip of the one of the north side, `y -
/// 5.9`, with the bay's north plane, `7.95 - y`, at 6.925: `1.2·(1.45 + 1.025) =
/// 2.97` twice. Beyond, the north plane is the roof on both sides of the line
/// and does not hang over the bay's east plane past their hip, over the triangle
/// `(15.325, 6.925) (16.1, 6.925) (16.1, 7.7)`, `0.775²/2 = 0.3003`.
///
/// 8165: the outline is `16.8 x 8.4`, the wing `9 x 4.5`, `0.2 x 3.25` beside
/// the deeper overhang of the west wall and less the open notch `1.25 x 2.3`,
/// 179.395. Beyond the back's ends the bands lie over the planes of the
/// notch's sides, 0.55 wide, up to `(7.85 + 4.6)/2 = 6.225` and down to
/// `(2.3 - 0.55)/2 = 0.875`: `0.55·3.05 = 1.6775` twice.
#[test]
fn the_band_of_a_high_wall_ends_where_its_plane_is_the_roof_on_both_sides() {
    let t15 = 15f64.to_radians().tan();
    let s15 = (1.0 + t15 * t15).sqrt();
    let h15 = (2.0 + t15 * t15).sqrt();
    gives_in_every_pose(
        "13945",
        &notch_with_a_high_back(),
        None,
        200.8775 * s15,
        2.52,
        &[
            ("Eave", 55.2),
            ("Hip", 16.2 * h15),
            ("Ridge", 18.85),
            ("Valley", 7.6 * h15),
            ("VergeLeft", 7.25 * s15),
            ("VergeRight", 7.75 * s15),
            ("WallValley", 3.0 * s15),
        ],
    );
    let t = 32f64.to_radians().tan();
    // The valley `y = x + c` between the wing's plane and the north plane.
    let c = 1.25 - 0.8 / t;
    let over_north = 0.85 * (8.6 - c) - 0.5 * (7.35f64.powi(2) - 6.5f64.powi(2));
    let twice = 0.85 * 3.8 + over_north;
    let area = (208.5175 + twice) * (1.0 + t * t).sqrt();
    built_in_every_pose("16835", &notch_beside_a_higher_wing(), area, twice, &[]);
    let area = (162.3625 + 2.97) / 17f64.to_radians().cos();
    built_in_every_pose("1533", &notch_in_a_bay_with_a_high_back(), area, 2.97, &[]);
    let t = 31f64.to_radians().tan();
    let area = 181.0725 * (1.0 + t * t).sqrt();
    let three = notch_with_a_high_back_and_three_overhangs();
    built_in_every_pose("8165", &three, area, 1.6775, &[]);
    // Its hips are one length from both hands (0.35 mm apart before).
    for (pose, w, _) in eight_poses(&three) {
        let hips = tectora_roof::roof(&w)
            .unwrap()
            .length(tectora_roof::LineKind::Hip);
        let want = 24.1 * (2.0 + t * t).sqrt();
        assert!(
            (hips - want).abs() < 1e-6,
            "{pose}: hips {hips}, by hand {want}"
        );
    }
}

/// h/2026/223: the bands of a house's north walls over a lower wing
/// (`MODEL-017`; math review own-core-82). 15 degrees, every overhang 0.95,
/// the house's eaves 3.75, the wing's 2.4.
///
/// The outline is `18.75 x 8.5` and the wing `7.1 x 4.8` less the open notch
/// `1.05 x 0.3`, 193.14. The north plane of the west wall `(4.5, 6.6)-(0,
/// 6.6)` lies in front of it over the wing's strip, `0.95 x 0.95`, and past
/// its end as far as it stands behind the line, to `x = 5.35`, where the walls'
/// roof steps down to the wing: `0.85 x 0.95`, together 1.71. The east wall's
/// lies over the wing's east plane from its eave line to the wing's ridge,
/// `x` 10.65 to 7.625: `3.025 x 0.95 = 2.87375`. The valley of the wing's
/// planes comes out on the line 1.2 m beyond that end and does not touch the
/// band.
#[test]
fn a_band_that_ends_on_the_ridge_under_it_is_not_asked_of_a_valley_beyond() {
    let pts = [
        (0.0, 0.0),
        (16.85, 0.0),
        (16.85, 6.6),
        (9.7, 6.6),
        (9.7, 11.4),
        (4.5, 11.4),
        (4.5, 9.65),
        (5.55, 9.65),
        (5.55, 7.45),
        (4.5, 7.45),
        (4.5, 6.6),
        (0.0, 6.6),
    ];
    let low = [3, 4, 5, 6, 7, 8, 9].map(|i| (i, 2.4, 0.95));
    let input = eaves_but(&pts, (15.0, 3.75, 0.95), &low);
    let t = 15f64.to_radians().tan();
    let area = (193.14 + 4.58375) * (1.0 + t * t).sqrt();
    built_in_every_pose("223", &input, area, 4.58375, &[]);
}

/// h/2026/17743 with the north wall `(2.65, 6.45)-(0, 6.45)` at an eave of
/// 6.75: 33 degrees, every overhang 0.7, the house's and the wing's eaves 3.75,
/// the bay's 5.2.
fn wing_beside_a_raised_wall() -> Vec<tectora_roof::Wall> {
    let pts = [
        (0.0, 0.0),
        (15.85, 0.0),
        (15.85, 6.45),
        (10.65, 6.45),
        (10.65, 10.95),
        (7.9, 10.95),
        (7.9, 13.1),
        (4.45, 13.1),
        (4.45, 10.95),
        (2.65, 10.95),
        (2.65, 6.45),
        (0.0, 6.45),
    ];
    let other = [(5, 5.2, 0.7), (6, 5.2, 0.7), (7, 5.2, 0.7), (10, 6.75, 0.7)];
    eaves_but(&pts, (33.0, 3.75, 0.7), &other)
}

/// Also past the end of an ordinary wall nothing is carried out from a plane
/// that is the roof on both sides of the line (`MODEL-017`), however its face
/// is cut into pieces: one figure in every pose (232.520337 m² as drawn and
/// 232.496490 mirrored before).
///
/// The outline is `17.25 x 7.85`, the wing `9.4 x 4.5` and the bay `4.85 x
/// 2.15`, 188.14. The raised wall's band, 0.7 wide, goes from the wing's west
/// eave line `x = 1.95` to its ridge `x = (1.95 + 11.35)/2 = 6.65`: beyond, the
/// wing's east plane is the roof before and behind the line. The band of the
/// bay's west wall ends in the same way where the wing's west plane comes to
/// its line, 2.5 behind the north eave line; that of its east wall, 1.45 above
/// the wing's north plane, in the valley `1.45/t` behind it at the eave line
/// and 0.7 more at the wall.
#[test]
fn a_band_ends_where_its_plane_is_the_roof_on_both_sides_however_faces_are_cut() {
    let t = 33f64.to_radians().tan();
    let twice = 0.7 * (6.65 - 1.95) + 0.7 * 2.5 + 0.7 * (1.45 / t + 0.35);
    let area = (188.14 + twice) * (1.0 + t * t).sqrt();
    let input = wing_beside_a_raised_wall();
    built_in_every_pose("17743", &input, area, twice, &[]);
}

/// h/2026/13495: a house and a wing with the eave 0.65 lower; 69 degrees,
/// from 1.65 above the eave 43; every overhang 0.85.
fn low_wing_under_a_house_overhang() -> Vec<tectora_roof::Wall> {
    let high = || broken(69.0, 4.25, &[(5.9, 43.0)]);
    let low = || broken(69.0, 3.6, &[(5.25, 43.0)]);
    let mut input = walls(
        &[
            (0.0, 0.0),
            (20.0, 0.0),
            (20.0, 9.85),
            (20.0, 16.7),
            (13.05, 16.7),
            (13.05, 9.85),
            (8.4, 9.85),
            (8.4, 16.7),
            (0.0, 16.7),
            (0.0, 9.85),
        ],
        &[
            (high(), 0.85),
            (high(), 0.85),
            (high(), 0.85),
            (eave(63.0, 6.1), 0.85),
            (high(), 0.85),
            (high(), 0.85),
            (low(), 0.85),
            (common::gable(), 0.85),
            (low(), 0.85),
            (high(), 0.85),
        ],
    );
    input[3].eave_wall = false;
    input
}

/// A lower roof that the sweep leaves out under a higher overhang comes from
/// the definition (`MODEL-017`), also where that leaves something else
/// undecided (here in front of the half-hip): its roof has every face of the
/// sweep's and one more. The wing's east plane goes on under the overhang of
/// the house wall `(13.05, 9.85)-(8.4, 9.85)` to that wall line, as far as it
/// is the lower. With `s` = tan 69 and `f` = tan 43 the breaks are 1.65/s
/// behind the eave lines `x = 9.25` and `y = 10.7`, 5.25 and 5.9 high. The
/// planes meet on the wing's break 0.65/s beyond the house's, on the house's
/// break 0.65/f behind the wing's, and from there in the diagonal to the wall
/// line. The piece left out is above the wing's break, at 43 degrees.
#[test]
fn a_lower_roof_the_sweep_leaves_out_comes_from_the_definition() {
    use tectora_roof::testing::{Path, roof_with};
    let (s, f) = (69f64.to_radians().tan(), 43f64.to_radians().tan());
    let (behind, wide) = (0.85 - 1.65 / s, 0.65 / f);
    let plan = behind * (wide + behind / 2.0) + wide * 0.65 / s / 2.0;
    for (pose, w, _) in eight_poses(&low_wing_under_a_house_overhang()) {
        let r = tectora_roof::roof(&w).unwrap_or_else(|e| panic!("{pose}: {e:?}"));
        let short = roof_with(&w, Path::Sweep).unwrap();
        let more = (
            r.under_overhangs - short.under_overhangs,
            r.area() - short.area(),
        );
        let want = (plan, plan * (1.0 + f * f).sqrt());
        assert!(
            (more.0 - want.0).abs() < 1e-6 && (more.1 - want.1).abs() < 1e-6,
            "{pose}: {more:?}, by hand {want:?}"
        );
        assert!(named_walls(&r).is_empty(), "{pose}");
        let why = roof_with(&w, Path::Direct).unwrap_err();
        assert_eq!(
            why,
            tectora_roof::RoofError::NotCovered(tectora_roof::Refusal::GableUndecided)
        );
    }
}

/// h/2026/1914 is refused by the name of what the sweep's roof lacks
/// (`MODEL-017`). The wing's south wall `(13.45, 0.6)-(13.9, 0.6)`, eave 5.55
/// and overhang 0.4, hangs over the house's lower roof. The sweep starts its
/// plane on the hip of the lower roof, at `x = 14.25 - 0.6`, and leaves the
/// overhang out from there to `x = 14.05`, `0.4 x 0.4`. Between the wall line
/// `x = 13.45` and 13.65 it has the lower plane in the place of the wing's, so
/// neither roof has all faces of the other.
#[test]
fn a_roof_that_lacks_an_overhang_over_a_lower_roof_is_refused_in_every_pose() {
    use tectora_roof::testing::{Path, roof_with};
    let mut input = walls(
        &[
            (0.0, 0.0),
            (13.45, 0.0),
            (13.45, 0.6),
            (13.9, 0.6),
            (13.9, 5.5),
            (13.45, 5.5),
            (13.45, 6.75),
            (0.0, 6.75),
        ],
        &vec![(eave(52.0, 4.7), 0.8); 8],
    );
    input[0].overhang = 0.0;
    input[2].overhang = 0.4;
    (input[2].profile, input[4].profile) = (eave(52.0, 5.55), eave(52.0, 5.55));
    for k in [3, 7] {
        (input[k].profile, input[k].eave_wall) = (common::gable(), false);
    }
    let why =
        "one of two roofs over each other is missing where an overhang lies over a lower roof";
    for (pose, w, _) in eight_poses(&input) {
        let twice = |p: Path| roof_with(&w, p).unwrap().under_overhangs;
        let lacks = twice(Path::Undecided) - twice(Path::Sweep);
        assert!((lacks - 0.16).abs() < 1e-6, "{pose}: {lacks}");
        match tectora_roof::roof(&w) {
            Err(tectora_roof::RoofError::NotCovered(x)) if x.text() == why => {}
            other => panic!("{pose}: {:?}", other.map(|r| r.area())),
        }
    }
}

/// One building has one answer in both hands (`MODEL-012`). A house at
/// 32 degrees with a wing, a notch in its south side and a bay `[12.3, 12.75] x
/// [0.6, 5.5]` whose sides hang over the house's lower roof, eave 3.35 over 2.5.
/// Its eave outline is `13.5 · 7.25 - 1.15 · 1.2 + 9.9 · 8.8 + 0.45 · 6.1 =
/// 186.36`; the sides' overhangs go in over the house's roof as far as their
/// planes behind the bay, to `x = 11.75` and 12.1, twice `1.35 · 0.8 + 1 · 0.4 =
/// 1.48`. With the notch's east side `x = 5.05` at 4.0 its overhang `[4.65, 5.05]`
/// goes on over the plane of the notch's back, `2.5 + (y - 0.8)·tan 32°`, as far as
/// that comes up to its own, `4 + (x - 4.65)·tan 32°`: from `y = 0.8` over
/// `1.5/tan 32° = 2.400502` at the eave line and 0.4 more at the wall, twice
/// `0.4 · (2.400502 + 0.2) = 1.040201` more. In all `(186.36 + 1.48 + 1.040201)/
/// cos 32° = 222.723454`. The hip from `(5.05, 2.4005)` comes to the ridge
/// `y = 3.225` a quarter of a millimetre beside its end; the faces of one hand
/// leave that sliver free, and it is no hole in the outline. Until 2026-12-24 it
/// was one there, and that hand was refused.
#[test]
fn a_sliver_between_the_faces_of_one_hand_is_no_hole_in_the_outline() {
    let pts = [
        (0.0, 0.0),
        (3.1, 0.0),
        (3.1, 1.2),
        (5.05, 1.2),
        (5.05, 0.0),
        (12.3, 0.0),
        (12.3, 0.6),
        (12.75, 0.6),
        (12.75, 5.5),
        (12.3, 5.5),
        (12.3, 6.45),
        (9.1, 6.45),
        (9.1, 15.25),
        (0.0, 15.25),
        (0.0, 6.45),
    ];
    let mut input = eaves_but(&pts, (32.0, 2.5, 0.4), &[(6, 3.35, 0.4), (8, 3.35, 0.8)]);
    input[5].overhang = 0.8;
    for (k, over) in [(7, 0.8), (12, 0.4)] {
        (input[k].profile, input[k].eave_wall, input[k].overhang) = (common::gable(), false, over);
    }
    input[9].overhang = 0.8;
    let mut high = input.clone();
    high[3].profile = eave(32.0, 4.0);
    let plan = 13.5 * 7.25 - 1.15 * 1.2 + 9.9 * 8.8 + 0.45 * 6.1;
    let sides = 1.35 * 0.8 + 0.4;
    let raised = 0.4 * (1.5 / 32f64.to_radians().tan() + 0.2);
    for (input, twice) in [(input, sides), (high, sides + raised)] {
        for (pose, w, _) in eight_poses(&input) {
            let r = tectora_roof::roof(&w).unwrap_or_else(|e| panic!("{pose}: {e:?}"));
            assert!((r.under_overhangs - twice).abs() < 1e-6, "{pose}");
            let area = (plan + twice) / common::cos(32.0);
            assert!((r.area() - area).abs() < 1e-6, "{pose}: {}", r.area());
        }
    }
}

/// The walls whose plane is missing over or under another roof.
fn lacking_walls(r: &tectora_roof::Roof) -> Vec<usize> {
    (0..r.lead.len())
        .filter(|&k| r.layer_left_out.contains(&r.lead[k]))
        .collect()
}

/// h/2026/18077, out of the scope of the definition (eaves level with planes
/// apart, `MODEL-024`): the wall whose plane the sweep lacks under a higher
/// overhang is named for that. The low house's east wall `x = 7.1`, eave 1.15,
/// has its overhang to `x = 8.1`. The bay beside it, its west wall `x = 7.65`
/// and its north wall `y = 10.15` with eave 2.55 and overhang 1, hangs over it:
/// `0.55 · 2.6 = 1.43` in the slot in front of the west wall and `1 · 1` round the
/// corner and in front of the north wall, 2.43 m² of plan with one roof in the
/// place of two; the sweep has no plan roofed twice.
///
/// The bay's west wall is not named: the sweep has no face of its plane
/// anywhere, the bay's north plane covers the bay and that overhang, so nothing
/// of it hangs there. The wall 0.55 long between the two is named by the sweep
/// for its own overhang, as its plane is no roof.
#[test]
fn a_wall_whose_overhang_is_missing_under_a_higher_one_is_named_in_every_pose() {
    let pts = [
        (0.0, 0.0),
        (10.1, 0.0),
        (10.1, 7.55),
        (9.4, 7.55),
        (9.4, 10.15),
        (7.65, 10.15),
        (7.65, 7.55),
        (7.1, 7.55),
        (7.1, 15.25),
        (0.0, 15.25),
        (0.0, 7.55),
    ];
    let mut input = eaves_but(&pts, (49.0, 2.55, 1.0), &[(7, 1.15, 1.0), (9, 1.15, 1.0)]);
    for k in [3, 4, 5] {
        input[k].profile = eave(39.0, 2.55);
    }
    for k in [1, 8] {
        (input[k].profile, input[k].eave_wall, input[k].overhang) = (common::gable(), false, 0.3);
    }
    for (pose, w, _) in eight_poses(&input) {
        let r = tectora_roof::roof(&w).unwrap_or_else(|e| panic!("{pose}: {e:?}"));
        assert!(r.under_overhangs.abs() < 1e-9, "{pose}");
        let (named, lacking) = (named_walls(&r), lacking_walls(&r));
        if pose == "drawn" {
            assert_eq!((&named[..], &lacking[..]), (&[6][..], &[7][..]));
            // The wall's strip by squares of 1 cm: the bay's roof and no other.
            let low = |x: f64| 1.15 + (8.1 - x) * 49f64.to_radians().tan();
            let one = |&(x, y): &(f64, f64)| match outside::built_layers(&r, (x, y))[..] {
                [z] => z > low(x) + 0.1,
                _ => false,
            };
            let square = |i: i32, j: i32| (7.105 + 0.01 * i as f64, 7.555 + 0.01 * j as f64);
            let strip = (0..100).flat_map(|i| (0..370).map(move |j| square(i, j)));
            let lacking = strip
                .filter(|&(x, y)| x < 7.65 || y > 10.15)
                .filter(one)
                .count();
            assert_eq!(lacking, 24_300);
        }
        let len = |k: &usize| (w[*k].b - w[*k].a).len();
        let of = |walls: &[usize], want: f64| matches!(walls, [k] if (len(k) - want).abs() < 1e-9);
        assert!(
            of(&named, 0.55) && of(&lacking, 7.7),
            "{pose}: {named:?} {lacking:?}"
        );
    }
}

/// h/2026/4903: a wall is named for a second roof only where one lies over the
/// place. The wall `x = 17.05`, set back 0.45 between two walls `x = 17.5` of
/// overhang 0.65, has overhang 1.15 at the same eave: `17.05 + 1.15 = 18.2` against
/// 18.15. The given roof has its strip of 5 cm along the middle of the wall only;
/// at both ends `0.05 x 0.585` of plan lies free, so its overhang is not fully
/// roofed, and no second roof is missing.
#[test]
fn a_wall_with_a_bare_strip_is_not_named_for_a_second_roof_in_every_pose() {
    let pts = [
        (0.0, 0.0),
        (10.5, 0.0),
        (10.5, 1.5),
        (17.5, 1.5),
        (17.5, 5.75),
        (17.05, 5.75),
        (17.05, 7.4),
        (17.5, 7.4),
        (17.5, 8.15),
        (6.65, 8.15),
        (6.65, 6.45),
        (0.0, 6.45),
    ];
    let mut input = eaves_but(&pts, (48.0, 4.0, 0.65), &[(1, 4.0, 1.25), (5, 4.0, 1.15)]);
    input[11].profile = eave(58.0, 6.5);
    (input[11].overhang, input[11].eave_wall) = (0.25, false);
    for (pose, w, _) in eight_poses(&input) {
        let r = tectora_roof::roof(&w).unwrap_or_else(|e| panic!("{pose}: {e:?}"));
        let named = named_walls(&r);
        let long = |k: usize| (w[k].b - w[k].a).len();
        assert!(
            matches!(named[..], [k] if (long(k) - 1.65).abs() < 1e-9),
            "{pose}: {named:?}"
        );
        assert_eq!(lacking_walls(&r), [], "{pose}");
    }
}

/// A place without any roof is no second roof missing (`MODEL-017`): the roof is
/// given and names the wall. Two raised plates at 45 degrees, wall lines at 6; one
/// short wall has a higher eave than its neighbours and the sweeps leave its
/// strip out.
///
/// P/4/1/256, wall `(4, 6)-(4, 7)`, eave 8.6: house 36, south with its corners
/// `6 + 3 + 0.5`, east `3 + 2.25 + 0.75 + 9` with the bay, the bay in the north
/// `1 + 0.5`, west `2.25 + 1.5 + 1.75` and the notch -0.75: 66.75 m² of plan, and
/// bare `0.4 · 1`. P/0/1/2944, wall `(8.5, 1.5)-(8, 1.5)`, eave 8.2: `64 + 0.25 + 1
/// · 0.8 + 0.5 · 0.5 + 0.5 · 8 = 69.3`, and bare `1 · 0.8`. Times √2 94.398755 and
/// 98.005000 m².
#[test]
fn a_named_bare_strip_is_no_second_roof_missing_in_every_pose() {
    let plate_256 = [
        (0.0, 0.0, 1.0),
        (6.0, 0.0, 3.0),
        (6.0, 1.0, 0.0),
        (8.25, 1.0, 0.75),
        (8.25, 2.0, 3.0),
        (6.0, 2.0, 3.0),
        (6.0, 3.0, 0.0),
        (6.0, 6.0, 0.0),
        (4.0, 6.0, 0.4),
        (4.0, 7.0, 0.0),
        (3.0, 7.0, 0.5),
        (3.0, 6.0, 0.0),
        (0.0, 6.0, 2.25),
        (0.0, 5.0, 0.0),
        (1.5, 5.0, 0.0),
        (1.5, 4.5, 0.0),
        (0.0, 4.5, 1.5),
        (0.0, 3.5, 0.5),
    ];
    let plate_2944 = [
        (0.0, 0.0, 0.0),
        (8.0, 0.0, 0.0),
        (8.0, 0.5, 0.8),
        (8.0, 1.0, 0.8),
        (8.5, 1.0, 0.5),
        (8.5, 1.5, 0.8),
        (8.0, 1.5, 0.0),
        (8.0, 8.0, 0.0),
        (0.0, 8.0, 0.5),
        (0.0, 6.0, 0.5),
    ];
    for (plate, raised, high, plan) in [
        (&plate_256[..], 8, 8.6, 66.75),
        (&plate_2944[..], 5, 8.2, 69.3),
    ] {
        let pts: Vec<_> = plate.iter().map(|&(x, y, _)| (x, y)).collect();
        let mut input = eaves_but(&pts, (45.0, 6.0, 0.0), &[]);
        for (w, &(_, _, o)) in input.iter_mut().zip(plate) {
            (w.profile, w.overhang) = (eave(45.0, 6.0 - o), o);
        }
        input[raised].profile = eave(45.0, high);
        let long = (input[raised].b - input[raised].a).len();
        for (pose, w, _) in eight_poses(&input) {
            let r = tectora_roof::roof(&w).unwrap_or_else(|e| panic!("{pose}: {e:?}"));
            let area = plan * 2f64.sqrt();
            assert!((r.area() - area).abs() < 1e-6, "{pose}: {}", r.area());
            assert!(r.under_overhangs.abs() < 1e-9, "{pose}");
            assert_eq!(lacking_walls(&r), [], "{pose}");
            let of = |k: usize| (w[k].b - w[k].a).len();
            assert!(
                matches!(named_walls(&r)[..], [k] if (of(k) - long).abs() < 1e-9),
                "{pose}: {:?}",
                named_walls(&r)
            );
        }
    }
}

/// Where the sweep's roof leaves bare what the definition roofs, and has nothing
/// else than the definition, the definition's roof is given (`MODEL-017`): the
/// raised plate P/0/1/63, a bay `[8.5, 9] x [8, 10]` whose west wall has its eave at
/// 7. The bay's front goes on past that wall over `[8, 8.5] x [9.5, 10]`; `0.5 ·
/// 1.5` further south stays bare and the wall is named. Plan: `80 + 1 + 1`, south
/// `10.01 · 0.5`, round the bay `1.25 + 0.5 + 0.25`, west `1.6 + 0.3 + 1 + 1.5 +
/// 0.025`: 93.43; twice `0.8 · 1.5 - 0.8²/2 + 0.01 · 1.5 - 0.01²/2 = 0.89495`. Times √2
/// 133.395624 m²; the sweep leaves the 0.5 with the front bare, 132.688517.
#[test]
fn a_piece_the_sweep_leaves_bare_is_the_definitions_in_every_pose() {
    let plate = [
        (0.0, 0.0, 0.5),
        (10.0, 0.0, 0.0),
        (10.0, 8.0, 0.0),
        (9.0, 8.0, 0.5),
        (9.0, 10.0, 0.5),
        (8.5, 10.0, 0.5),
        (8.5, 8.0, 0.0),
        (0.0, 8.0, 0.8),
        (0.0, 6.0, 1.5),
        (-0.5, 6.0, 0.5),
        (-0.5, 4.0, 1.5),
        (0.0, 4.0, 0.01),
    ];
    let pts: Vec<_> = plate.iter().map(|&(x, y, _)| (x, y)).collect();
    let mut input = eaves_but(&pts, (45.0, 6.0, 0.0), &[]);
    for (w, &(_, _, o)) in input.iter_mut().zip(&plate) {
        (w.profile, w.overhang) = (eave(45.0, 6.0 - o), o);
    }
    input[5].profile = eave(45.0, 7.0);
    for (pose, w, _) in eight_poses(&input) {
        let r = tectora_roof::roof(&w).unwrap_or_else(|e| panic!("{pose}: {e:?}"));
        let area = (93.43 + 0.89495) * 2f64.sqrt();
        assert!((r.area() - area).abs() < 1e-6, "{pose}: {}", r.area());
        assert!((r.under_overhangs - 0.89495).abs() < 1e-6, "{pose}");
        assert_eq!(named_walls(&r).len(), 1, "{pose}");
    }
}

/// The pieces of one plane are one face also where their corners meet some
/// micrometres apart (`MODEL-014`): a house of 20 by 5 m with two hipped wings of
/// 5 by 2.5 m in front, every plane 40 degrees, overhang 0.5, turned by 9.6 degrees
/// and drawn to the millimetre, as `tectora-core` hands it over. Eight faces: two of
/// the house, three of each wing; `21 · 6 + 2 · 6 · 3 = 162` m² of plan, to 1 mm of
/// its outline. The south plane comes from 17 pieces and stayed in them, for two of
/// its corners lie 1.7 micrometres apart.
#[test]
fn the_pieces_of_a_plane_whose_corners_lie_micrometres_apart_are_one_face() {
    let rows = [
        (2.4649322882393916, 0.4170718797218096, Some(2.0)),
        (7.394968825893084, 1.2508558381850583, Some(2.0)),
        (6.978090548362833, 3.715793090955273, Some(5.0)),
        (11.908127086016526, 4.549577049418522, Some(2.0)),
        (12.325005363546778, 2.084639796648307, Some(2.0)),
        (17.254877480783996, 2.918395947791132, Some(2.0)),
        (16.837999203253744, 5.3833332005613475, Some(5.0)),
        (19.302855440928028, 5.800197776552702, None),
        (18.469098885867524, 10.730072282093133, Some(5.0)),
        (-1.2508828443307696, 7.394964255560561, None),
        (-0.41712628927026785, 2.465089750020131, Some(5.0)),
        (2.04805401070914, 2.8820091324920245, Some(2.0)),
    ];
    let pts: Vec<_> = rows.iter().map(|&(x, y, _)| (x, y)).collect();
    let mut input = eaves_but(&pts, (40.0, 5.0, 0.5), &[]);
    for (w, (_, _, low)) in input.iter_mut().zip(rows) {
        match low {
            Some(z) => w.profile = eave(40.0, z),
            None => (w.profile, w.eave_wall) = (common::gable(), false),
        }
    }
    let r = tectora_roof::roof(&input).unwrap();
    assert_eq!(r.faces.len(), 8);
    let plan = r.area() * 40f64.to_radians().cos();
    assert!((plan - 162.0).abs() < 0.09, "{plan}");
}

/// h/2026/10148: what is missing is asked by the faces the given roof itself has
/// inside the walls (`MODEL-024`); the definition's roof of this house differs
/// inside and has no plan roofed twice. The wing's east wall `x = 8.6`, eave
/// 4.45 and overhang 0.85, has its plane up to its line on the given roof, and
/// its overhang ends at 9.45 under that of the bay's half-hip `y = 10.7`, which
/// begins at 9.35: `0.1 x 0.85` of plan has one roof.
///
/// On h/2026/17892 the definition's roof has more plan roofed twice than the
/// given one, but only by planes the given one does not have at those wall
/// lines: no wall is named.
#[test]
fn a_wall_is_named_for_what_hangs_from_the_given_roof_in_every_pose() {
    let pts = [
        (0.0, 0.0),
        (15.15, 0.0),
        (15.15, 9.05),
        (14.1, 9.05),
        (14.1, 10.7),
        (9.35, 10.7),
        (9.35, 9.05),
        (8.6, 9.05),
        (8.6, 17.35),
        (2.85, 17.35),
        (2.85, 9.05),
        (0.0, 9.05),
    ];
    let mut input = eaves_but(&pts, (33.0, 4.45, 0.85), &[]);
    for k in [7, 9] {
        input[k].profile = eave(23.0, 4.45);
    }
    input[4].profile = eave(52.0, 5.5);
    input[4].eave_wall = false;
    for k in [1, 8, 11] {
        (input[k].profile, input[k].eave_wall) = (common::gable(), false);
    }
    for (pose, w, _) in eight_poses(&input) {
        let r = tectora_roof::roof(&w).unwrap_or_else(|e| panic!("{pose}: {e:?}"));
        assert!(r.under_overhangs.abs() < 1e-9, "{pose}");
        assert_eq!(named_walls(&r), [], "{pose}");
        let lacking = lacking_walls(&r);
        let long = |k: usize| (w[k].b - w[k].a).len();
        assert!(
            matches!(lacking[..], [k] if (long(k) - 8.3).abs() < 1e-9),
            "{pose}: {lacking:?}"
        );
    }
    let pts = [
        (0.0, 0.0),
        (11.1, 0.0),
        (11.1, 7.6),
        (9.55, 7.6),
        (9.55, 9.8),
        (8.35, 9.8),
        (8.35, 7.6),
        (7.4, 7.6),
        (7.4, 11.2),
        (0.0, 11.2),
        (0.0, 7.6),
    ];
    let other = [(7, 5.3, 0.95), (9, 5.3, 0.95), (10, 4.6, 0.5)];
    let mut input = eaves_but(&pts, (28.0, 4.6, 0.95), &other);
    for k in [3, 4, 5] {
        input[k].profile = eave(48.0, 4.6);
    }
    for k in [1, 8] {
        (input[k].profile, input[k].eave_wall) = (common::gable(), false);
    }
    for (pose, w, _) in eight_poses(&input) {
        let r = tectora_roof::roof(&w).unwrap_or_else(|e| panic!("{pose}: {e:?}"));
        assert_eq!(
            (named_walls(&r), lacking_walls(&r)),
            (vec![], vec![]),
            "{pose}"
        );
    }
}

/// The roofs over a wall whose own plane is no roof agree with the oracle
/// outside the walls in every pose: the L, 2/21/5432 and the bay above, and a
/// house `10.85 x 7.4` with a notch `0.5 x 3.3` in its west side whose north
/// wall is high. The planes of the walls `x = 0` on both sides of that notch
/// are one plane, and the face at the high wall's outside corner bears the
/// label of either, by the hand of the plan.
/// The five houses are those of the tests above; on 13945 the ridge comes out
/// on one of the oracle's samples behind the high wall, where no plane has the
/// name of the roof and the oracle took the wall for an ordinary one.
#[test]
fn roofs_over_a_wall_above_the_roof_agree_with_the_oracle() {
    let l = [
        (0.0, 0.0),
        (10.0, 0.0),
        (10.0, 4.0),
        (4.0, 4.0),
        (4.0, 10.0),
        (0.0, 10.0),
    ];
    let mut l_defs = vec![(eave(30.0, 3.0), 0.5); 6];
    l_defs[2].0 = eave(30.0, 8.0);
    let mixed = [
        (0.0, 0.0),
        (10.0, 0.0),
        (10.0, 1.0),
        (13.0, 1.0),
        (13.0, 3.0),
        (10.0, 3.0),
        (10.0, 6.0),
        (0.0, 6.0),
    ];
    let mixed_defs = [
        (eave(60.0, 3.5), 0.05),
        (eave(60.0, 6.0), 0.5),
        (eave(60.0, 3.5), 0.0),
        (eave(45.0, 4.0), 0.3),
        (eave(45.0, 3.0), 0.0),
        (eave(45.0, 3.5), 0.0),
        (eave(45.0, 4.0), 0.0),
        (eave(60.0, 3.0), 0.5),
    ];
    let notch = [
        (0.0, 0.0),
        (10.85, 0.0),
        (10.85, 7.4),
        (0.0, 7.4),
        (0.0, 5.7),
        (0.5, 5.7),
        (0.5, 2.4),
        (0.0, 2.4),
    ];
    let mut notch_defs = vec![(eave(25.0, 3.1), 0.4); 8];
    notch_defs[4].0 = eave(25.0, 4.6);
    for (name, input) in [
        ("L", walls(&l, &l_defs)),
        ("5432", walls(&mixed, &mixed_defs)),
        ("bay", bay_beside_a_high_wall()),
        ("notch", walls(&notch, &notch_defs)),
        // A ridge on one of the oracle's samples behind the wall.
        ("13945", notch_with_a_high_back()),
        ("16835", notch_beside_a_higher_wing()),
        ("1533", notch_in_a_bay_with_a_high_back()),
        ("8165", notch_with_a_high_back_and_three_overhangs()),
        ("plane elsewhere", wall_whose_plane_is_a_face_elsewhere()),
        ("17743", wing_beside_a_raised_wall()),
    ] {
        // The generated houses are big: as drawn and mirrored.
        let house = input.len() > 8;
        for (pose, w, mirrored) in eight_poses(&input) {
            if house && pose != "drawn" && !mirrored {
                continue;
            }
            let r = tectora_roof::testing::roof_with(&w, tectora_roof::testing::Path::Direct)
                .unwrap_or_else(|e| panic!("{name} {pose}: {e:?}"));
            let ws = outside::walls(&w);
            let behind = |i: usize, x: (f64, f64)| {
                let z = ws[i].z(x);
                outside::built_layers(&r, x)
                    .first()
                    .is_some_and(|k| (k - z).abs() < 1e-4)
            };
            let diff = outside::differences(&w, &r, &behind, 0.1, 1e-4);
            assert!(diff.is_empty(), "{name} {pose}: {:?}", diff.first());
        }
    }
}

/// `MODEL-028`, its two worked cases, with their figures there: a band goes on past
/// its wall's end while the walls' roof, before any band, has different planes on
/// the two sides of the wall line. On P/4/1/36 the band's own plane lies in front
/// of the line; on P/4/1/324 another wall's band lies over the bay, and under it and
/// under the house wall's strip the bay's west plane.
#[test]
fn a_band_beside_another_band_is_carried_by_the_walls_roof_in_every_pose() {
    let plate_36 = [
        (0.0, 0.0, 1.5),
        (1.0, 0.0, 2.0),
        (1.0, -0.5, 1.5),
        (2.0, -0.5, 0.0),
        (2.0, 0.0, 2.0),
        (3.0, 0.0, 0.0),
        (8.0, 0.0, 0.4),
        (8.0, 3.0, 0.0),
        (8.0, 6.0, 1.0),
        (7.0, 6.0, 1.0),
        (0.0, 6.0, 1.5),
        (0.0, 5.0, 0.75),
    ];
    let plate_324 = [
        (0.0, 0.0, 2.25),
        (2.0, 0.0, 1.5),
        (10.0, 0.0, 1.5),
        (10.0, 3.0, 0.0),
        (10.0, 8.0, 0.75),
        (0.0, 8.0, 1.5),
        (0.0, 7.5, 0.4),
        (0.0, 7.0, 0.25),
        (-0.5, 7.0, 2.25),
        (-0.5, 6.0, 0.5),
        (0.0, 6.0, 3.0),
        (0.0, 5.0, 0.75),
    ];
    for (plate, raised, high, once, twice) in [
        (&plate_36, 4, 5.5, 71.95, 0.875 + 1.5),
        (&plate_324, 10, 4.5, 124.6, 1.25 + 1.0 + 0.06875),
    ] {
        let pts: Vec<_> = plate.iter().map(|&(x, y, _)| (x, y)).collect();
        let mut input = eaves_but(&pts, (45.0, 6.0, 0.0), &[]);
        for (w, &(_, _, o)) in input.iter_mut().zip(plate) {
            (w.profile, w.overhang) = (eave(45.0, 6.0 - o), o);
        }
        input[raised].profile = eave(45.0, high);
        for (pose, w, mirrored) in eight_poses(&input) {
            let r = tectora_roof::roof(&w).unwrap_or_else(|e| panic!("{pose}: {e:?}"));
            let area = (once + twice) * 2f64.sqrt();
            assert!((r.area() - area).abs() < 1e-6, "{pose}: {}", r.area());
            assert!((r.under_overhangs - twice).abs() < 1e-6, "{pose}");
            // The oracle finds a band's end to 1 cm: turned, a point of its grid
            // lies nearer than that beside it.
            if pose != "drawn" && !mirrored {
                continue;
            }
            let ws = outside::walls(&w);
            let behind = |i: usize, x: (f64, f64)| {
                let z = ws[i].z(x);
                (outside::built_layers(&r, x).first()).is_some_and(|k| (k - z).abs() < 1e-4)
            };
            let diff = outside::differences(&w, &r, &behind, 0.1, 1e-4);
            assert!(diff.is_empty(), "{pose}: {:?}", diff.first());
        }
    }
}

/// A valley that comes out on a band's wall line past its end
/// (`MODEL-017`, undecided (b); math review own-core-71, MATH-001). 5432's
/// wing beside a house whose north wall `y = 1.6` ends at the inside corner
/// `(9.6, 1.6)`, every wall at 60 degrees but the wing's north one (45).
/// With `t = tan 60°` just inside `x = 10` past the wall's end `y = 1`:
/// the band's plane `B = 4.866 + (10 - x)·t` to `y = 1.1`; the house's north
/// plane `N = 4 + (1.6 - y)·t` to `y = 1.2`, where it meets the plane of the
/// wall `x = 9.6`, `Q = 4 + (x - 9.6)·t = 4.693`, in the valley from the
/// inside corner; `Q` to 1.307, and the wing's north plane `P = 6 - y` to its
/// ridge 1.549. All stand over the wing's south plane, 3.5 to 4.451. Which
/// of three planes goes on beyond a valley is not decided, so `roof()` keeps
/// the sweep's roof, the walls' roof's own formula `min(B, max(N, Q), P)`
/// over the band as far as it is above the south plane.
///
/// Plan twice as on 5432, where only `B` and `P` meet the south plane:
/// `0.240625` with `r = (2.5 + t)/(1 + t)` and `u0 = (1 - 1/(2t))/(1 + t)`.
/// The planes `N` and `Q` leave that alone: they end where `B` comes down to
/// them, at `x = 10.05` (`N` and `Q` on `B`: `y = 1.15`; `Q` and `P` on `B`:
/// `y = 1.221`), 0.19 before the south plane.
#[test]
fn a_band_beside_a_valley_that_comes_out_on_its_wall_line_is_not_decided() {
    let pts = [
        (0.0, -5.0),
        (10.0, -5.0),
        (10.0, 1.0),
        (13.0, 1.0),
        (13.0, 3.0),
        (9.6, 3.0),
        (9.6, 1.6),
        (0.0, 1.6),
    ];
    let defs = [
        (eave(60.0, 3.5), 0.01),
        (eave(60.0, 4.0), 0.5),
        (eave(60.0, 3.5), 0.0),
        (eave(60.0, 3.5), 0.3),
        (eave(45.0, 3.0), 0.0),
        (eave(60.0, 4.0), 0.0),
        (eave(60.0, 4.0), 0.0),
        (eave(60.0, 3.0), 0.5),
    ];
    let input = walls(&pts, &defs);
    held("valley on the wall line", &input, NOT_CARRIED, None);
    let t = 60f64.to_radians().tan();
    let ridge = (2.5 + t) / (1.0 + t);
    let u0 = (1.0 - 0.5 / t) / (1.0 + t);
    let r = tectora_roof::roof(&input).unwrap();
    let twice = 0.5 * (ridge - 1.0) - 0.5 * u0 * u0;
    assert!((r.under_overhangs - twice).abs() < 1e-6);
    use tectora_roof::LineKind::*;
    // 0.05 beyond the wall line both seams of `Q` end on `B`.
    let y = 2.0 - 0.45 * t;
    assert!(line_between(&r, Valley, (9.6, 1.6), (10.05, 1.15)));
    assert!(line_between(&r, Hip, (9.6, 2.0), (10.05, y)));
    assert_eq!(r.length(ShedTop), 0.0, "no plane ends in the air");
}

/// A wing higher than the house's ridge: its side's band goes on past the
/// inside corner, and beyond the hip behind the wall line the plane there
/// goes on over it (`MODEL-017`; Fable decision 2026-12-22, OPEN-008; the
/// shape of h/2026/2927, whose pitch is 16 degrees). All at 45 degrees,
/// overhangs 0.5: the house `[0, 14] x [0, 6]`, eaves 3, ridge `y = 3` at
/// 6.5; the wing `[5, 9] x [6, 12]`, eaves 7, its side planes `16.5 - x` and
/// `2.5 + x`, ridge `x = 7` at 9.5.
///
/// Behind `x = 9`, `x < 9`, stands the side's plane at 7.5 as far as `y = 4`,
/// where the south plane `3.5 + y` is level with it (their hip `y = 13 -
/// x`), and from there that plane as far as it is above the north plane
/// `9.5 - y` beside it, to `y = 3`. So over the strip `[9, 9.5]` past the wall's
/// end lie the side's plane from the wall to the hip `y = 13 - x` and the
/// south plane from there to `y = 3`, the north plane under both, and alike
/// west.
///
/// Plan once `15 x 7 + 5 x 6 = 135`, twice `2 x 0.5 x (3 + 0.5) = 3.5` (the
/// strip and the side's Front over the house's), area `138.5·√2`. Eaves: the
/// house `15 + 2 x 7 + 2 x 5.5`, the wing `5 + 2 x 9` (`y` 3.5 to 12.5).
/// Hips: the house's four `3.5·√3`, the wing's two at its north end and the
/// two of its sides with the south plane `2.5·√3` each. Ridge: the house's
/// as far as the wing's eave lines, `2 x 1.5`, and the wing's from 6 to 10.
/// The south plane's ends on `x` 4.5 and 9.5 from `y = 3` to 3.5 are verges;
/// the north plane ends in a wall valley on the wing's walls and their
/// lines, `y` 6.5 to 3.
#[test]
fn a_band_of_a_wing_above_the_ridge_goes_on_to_its_hip_with_the_houses_far_plane() {
    let (r2, r3) = (2f64.sqrt(), 3f64.sqrt());
    let pts = [
        (0.0, 0.0),
        (14.0, 0.0),
        (14.0, 6.0),
        (9.0, 6.0),
        (9.0, 12.0),
        (5.0, 12.0),
        (5.0, 6.0),
        (0.0, 6.0),
    ];
    let defs: Vec<(Profile, f64)> = [3.0, 3.0, 3.0, 7.0, 7.0, 7.0, 3.0, 3.0]
        .iter()
        .map(|&e| (eave(45.0, e), 0.5))
        .collect();
    let input = walls(&pts, &defs);
    let want = [
        ("Eave", 63.0),
        ("Hip", 24.0 * r3),
        ("Ridge", 7.0),
        ("VergeLeft", 0.5 * r2),
        ("VergeRight", 0.5 * r2),
        ("WallValley", 7.0 * r2),
    ];
    for path in [None, Some(tectora_roof::testing::Path::Direct)] {
        gives_in_every_pose("high wing", &input, path, 138.5 * r2, 3.5, &want);
    }
}

/// The wing above the ridge of the test above and the house of
/// `a_half_hip_only_in_its_overhang_is_the_lowest_plane_there_and_goes_on_through_its_ends`
/// against the test oracle, with the walls' roof in closed form: the house
/// `min(3.5 + y, 9.5 - y, 3.5 + x, 17.5 - x)` beside the wing and `min(3.5 +
/// y, 16.5 - x, 2.5 + x, 19.5 - y)` in its width; the half-hips' house
/// `min(3.5 + y, 9.5 - y)`, whose half-hips at 6.25 no wall line carries.
#[test]
fn a_band_beyond_a_hip_and_a_half_hip_in_its_overhang_agree_with_the_oracle() {
    let pts = [
        (0.0, 0.0),
        (14.0, 0.0),
        (14.0, 6.0),
        (9.0, 6.0),
        (9.0, 12.0),
        (5.0, 12.0),
        (5.0, 6.0),
        (0.0, 6.0),
    ];
    let defs = [3.0, 3.0, 3.0, 7.0, 7.0, 7.0, 3.0, 3.0].map(|e| (eave(45.0, e), 0.5));
    let wing = walls(&pts, &defs);
    let tips = [3.0, 6.25, 3.0, 6.25].map(|e| (eave(45.0, e), 0.5));
    let mut tips = walls(&rect(10.0, 6.0), &tips);
    tips[1].eave_wall = false;
    tips[3].eave_wall = false;
    type Height = fn((f64, f64)) -> f64;
    let over_wing: Height = |(x, y)| {
        if (5.0..9.0).contains(&x) {
            (3.5 + y).min(16.5 - x).min(2.5 + x).min(19.5 - y)
        } else {
            (3.5 + y).min(9.5 - y).min(3.5 + x).min(17.5 - x)
        }
    };
    let over_tips: Height = |(_, y)| (3.5 + y).min(9.5 - y);
    for (name, input, h) in [
        ("wing above the ridge", wing, over_wing),
        ("half-hip in its overhang", tips, over_tips),
    ] {
        let r = tectora_roof::roof(&input).unwrap_or_else(|e| panic!("{name}: {e:?}"));
        let ws = outside::walls(&input);
        let behind = |i: usize, p: (f64, f64)| (ws[i].z(p) - h(p)).abs() < 1e-7;
        let diff = outside::differences(&input, &r, &behind, 0.1, 2e-5);
        assert!(
            diff.is_empty(),
            "{name}: {} grid points differ outside the walls, first {:?}",
            diff.len(),
            &diff[..diff.len().min(4)]
        );
    }
}

/// h/2026/4539 and 8918: where a side outside the walls is cut twice within
/// a millimetre, the short stretch between the cuts has the name of what it
/// is, in every pose: a valley stays a valley up to its corner (the face
/// beside it was looked for past that corner, 0.0011 m booked as a wall
/// valley in the mirrored plan), and a level eave does not become a valley
/// where a plane comes up to it (0.0002 m, level with it only within the
/// tolerance of the crossing).
#[test]
fn a_stretch_shorter_than_a_millimetre_is_named_alike_in_every_pose() {
    let two = |p: f64, e: f64, k: f64, q: f64| (broken(p, e, &[(k, q)]), 0.95);
    let low = || two(62.0, 3.95, 5.75, 36.0);
    let high = || two(62.0, 4.9, 6.7, 36.0);
    let a = walls(
        &[
            (0.0, 0.0),
            (13.2, 0.0),
            (13.2, 2.3),
            (20.6, 2.3),
            (20.6, 9.15),
            (9.15, 9.15),
            (9.15, 8.35),
            (0.0, 8.35),
            (0.0, 7.25),
            (0.4, 7.25),
            (0.4, 1.25),
            (0.0, 1.25),
        ],
        &[
            high(),
            high(),
            low(),
            (gable(), 0.95),
            low(),
            low(),
            high(),
            high(),
            high(),
            high(),
            high(),
            high(),
        ],
    );
    let e = |h: f64, o: f64| (eave(27.0, h), o);
    let mut b = walls(
        &[
            (0.0, 0.0),
            (10.85, 0.0),
            (10.85, 2.75),
            (15.2, 2.75),
            (15.2, 11.55),
            (7.3, 11.55),
            (7.3, 9.9),
            (4.4, 9.9),
            (4.4, 8.55),
            (7.3, 8.55),
            (7.3, 7.0),
            (0.0, 7.0),
        ],
        &[
            e(4.05, 0.0),
            e(4.05, 0.45),
            e(4.05, 0.45),
            (eave(38.0, 5.75), 0.45),
            e(4.05, 0.45),
            e(4.05, 0.45),
            e(5.0, 0.8),
            e(5.0, 0.45),
            e(5.0, 0.45),
            e(4.05, 0.45),
            e(4.05, 0.45),
            (gable(), 0.45),
        ],
    );
    b[3].eave_wall = false;
    for (name, input) in [("h/2026/4539", a), ("h/2026/8918", b)] {
        let drawn = tectora_roof::roof(&input).unwrap();
        let mut want: std::collections::BTreeMap<String, f64> = Default::default();
        for l in &drawn.lines {
            *want.entry(format!("{:?}", l.kind)).or_default() += l.length();
        }
        let want: Vec<(&str, f64)> = want.iter().map(|(k, v)| (k.as_str(), *v)).collect();
        gives_in_every_pose(
            name,
            &input,
            None,
            drawn.area(),
            drawn.under_overhangs,
            &want,
        );
    }
}

/// A bay wholly under the overhang of the higher eave beside it has its own
/// roof there (`MODEL-017`; math review own-core-57, GAP-2). At 45 degrees:
/// the house `[0, 10] x [0, 6]`, south walls eave 4 and overhang 0.8 (`4.8 +
/// y`), north eave 4 and 0.5 (`10.5 - y`), gables 0.3; the bay `[3, 7] x
/// [-0.4, 0]`, sides eave 1 and overhang 0.8, gable front 0.3: its faces
/// `x - 1.2` and `8.8 - x` reach 3.8 at `x = 5`, below the band's lowest 4.
///
/// Plan once: the house's eave outline `10.6 x 7.3 = 77.38` less `[3, 7] x
/// [-0.8, -0.7]`, where the band ends on the gable's eave line, `76.98`. The
/// bay's faces `[2.2, 7.8] x [-0.7, 0]`, 3.92, all under it: area
/// `80.9·√2 = 114.409877`, twice 3.92. Eave: north 10.6, south `2 x 3.3`,
/// the bay's sides `2 x 0.7`, the band's level end over the gable 4. Ridge
/// `10.6 + 0.7`. Verges, each hand: the house's `3.65 + 3.65`, a bay face
/// 2.8 and the band's side 0.1, by `√2`. WallValley: the bay's faces on the
/// house's wall line `y = 0`, `5.6·√2`.
///
/// The sweep builds a roof here too, without the bay's: 110.269060. `roof()`
/// is the definition's.
#[test]
fn a_bay_under_the_overhang_beside_it_has_its_own_roof() {
    use tectora_roof::testing::Path;
    let r2 = 2f64.sqrt();
    let mut input = gable_bay(-0.4, 0.3);
    for i in [1, 3] {
        input[i].profile = eave(45.0, 1.0);
    }
    let verge = 10.2 * r2;
    let want = [
        ("Eave", 22.6),
        ("Ridge", 11.3),
        ("VergeLeft", verge),
        ("VergeRight", verge),
        ("WallValley", 5.6 * r2),
    ];
    for path in [None, Some(Path::Direct)] {
        gives_in_every_pose(
            "bay under the overhang",
            &input,
            path,
            80.9 * r2,
            3.92,
            &want,
        );
    }
    let swept = tectora_roof::testing::roof_with(&input, Path::Sweep).unwrap();
    assert!((swept.area() - 110.269060).abs() < 1e-6, "{}", swept.area());
}

/// Which construction `roof()` returns (`MODEL-017`, scope): the
/// definition's roof wherever the roof is in its scope and it is decided,
/// also where the sweep builds another one; the sweep's result, roof or
/// refusal, where the definition is undecided and where the roof is out of
/// the scope. (Fable decision 2026-12-22, OPEN-008. Until then the
/// definition was asked only where the sweep refused a roof for its geometry
/// outside the walls.)
#[test]
fn roof_is_the_definitions_where_it_is_decided_and_the_sweeps_elsewhere() {
    use tectora_roof::testing::{Path, roof_with};
    let t30 = 1.0 / 30f64.to_radians().tan();
    // In scope, both build it: the definition's, not the sweep's.
    let mut both = gable_bay(-0.4, 0.3);
    both[1].profile = eave(45.0, 1.0);
    both[3].profile = eave(45.0, 1.0);
    let (d, s) = (
        roof_with(&both, Path::Direct),
        roof_with(&both, Path::Sweep),
    );
    assert!(d.is_ok() && s.is_ok() && d != s);
    assert_eq!(tectora_roof::roof(&both), d);
    // In scope, the sweep refuses it: the definition's.
    let refused = gable_bay(-0.4, 0.2);
    let d = roof_with(&refused, Path::Direct);
    assert!(d.is_ok() && roof_with(&refused, Path::Sweep).is_err());
    assert_eq!(tectora_roof::roof(&refused), d);
    // In scope and undecided (2/21/1977): the sweep's, 154.057605, not the
    // tentative figure of the definition, 154.308523.
    let undecided = rows(&[
        [0.0, 0.0, 2.0, 0.0, 0.5, 3.0, t30],
        [2.0, 0.0, 10.0, 0.0, 0.8, 3.5, t30],
        [10.0, 0.0, 10.0, 8.0, 1.5, 3.5, 1.0],
        [10.0, 8.0, 0.0, 8.0, 0.5, 3.0, t30],
        [0.0, 8.0, 0.0, 6.0, 2.5, 4.0, 1.0],
        [0.0, 6.0, 0.0, 0.0, 2.5, 3.0, 1.0],
    ]);
    assert!(roof_with(&undecided, Path::Direct).is_err());
    let s = roof_with(&undecided, Path::Sweep);
    assert!((s.as_ref().unwrap().area() - 154.057605).abs() < 1e-6);
    let u = roof_with(&undecided, Path::Undecided).unwrap();
    assert!((u.area() - 154.308523).abs() < 1e-6);
    assert_eq!(tectora_roof::roof(&undecided), s);
    // Undecided in front of a gable (2/23/3454): two hips of the walls' roof
    // cross within the south gable's overhang of 1.5.
    let crossing = walls(
        &rect(10.0, 6.0),
        &[
            (common::gable(), 1.5),
            (eave(60.0, 3.0), 0.01),
            (eave(45.0, 3.5), 0.01),
            (eave(45.0, 4.0), 0.8),
        ],
    );
    let gable = "the roof in front of a gable is not decided";
    held("2/23/3454", &crossing, gable, None);
    // By the class of the definition's failure. Undecided, or a roof that
    // fails its own check: the sweep's result, a roof or a refusal.
    use tectora_roof::testing::answer;
    use tectora_roof::{Refusal, RoofError};
    let swept = RoofError::NotCovered(Refusal::Bare);
    for why in [
        RoofError::NotCovered(Refusal::Undecided),
        RoofError::NotCovered(Refusal::LeftBare),
        RoofError::NotCovered(Refusal::NotCarried),
        RoofError::NotCovered(Refusal::GableUndecided),
        RoofError::NotCovered(Refusal::NotOutline),
        RoofError::Unsound {
            cover: 1.0,
            outline: 2.0,
        },
    ] {
        assert_eq!(answer(Err(why.clone()), || s.clone()), s, "{why:?}");
        let refused = answer(Err(why.clone()), || Err(swept.clone()));
        assert_eq!(refused, Err(swept.clone()), "{why:?}");
        // A defect of the sweep's own does not take the place of the name.
        if matches!(why, RoofError::NotCovered(_)) {
            let broken = || Err(RoofError::Internal("the sweep's"));
            assert_eq!(answer(Err(why.clone()), broken), Err(why));
        }
    }
    // Any other failure is the answer, by its name; the sweep is not asked.
    for why in [
        RoofError::NotCovered(Refusal::TooMany),
        RoofError::NotCovered(Refusal::Above),
        RoofError::NotCovered(Refusal::Ends),
        RoofError::NotCovered(Refusal::Bare),
        RoofError::NotCovered(Refusal::LeansApart),
        RoofError::NotCovered(Refusal::LeansUnder),
        RoofError::NotCovered(Refusal::UnderALean),
        RoofError::Input("text"),
        RoofError::Courtyard,
        RoofError::NoPlanes,
        RoofError::Open,
        RoofError::Budget,
        RoofError::NotFinite,
        RoofError::Internal("text"),
        // The roof of the walls the definition starts from, not its own.
        RoofError::WallsUnsound {
            cover: 1.0,
            outline: 2.0,
        },
    ] {
        let got = answer(Err(why.clone()), || panic!("the sweep is asked"));
        assert_eq!(got, Err(why));
    }
    // Out of the scope (every eave at one height): the sweep's, though the
    // definition's construction is never asked for a figure there.
    let out = walls(
        &rect(8.0, 6.0),
        &[0.5, 1.0, 0.3, 0.8].map(|o| (eave(45.0, 3.0), o)),
    );
    assert_eq!(tectora_roof::testing::outside_pieces(&out).unwrap(), None);
    assert_eq!(tectora_roof::roof(&out), roof_with(&out, Path::Sweep));
}

/// The bays of the two tests above against the test oracle (`MODEL-017`, in
/// front of a half-hip or an eave wall): on a grid of 0.1 m the surfaces
/// `roof` builds outside the walls are the oracle's, with `behind` in closed
/// form. The walls' roof: the house `min(4.8 + y, 10.5 - y)`; the bay with
/// the half-hip `min(0.8 + x, 10.8 - x, 5 + og + y)`, the higher of the two
/// over `3 <= x <= 7`; the hipped bay `min(0.8 + x, 10.8 - x, 3.4 + of + y)`
/// alone in the bay, the house alone behind it.
#[test]
fn roofs_in_front_of_a_half_hip_or_an_eave_wall_agree_with_the_oracle() {
    let house = |y: f64| (4.8 + y).min(10.5 - y);
    for (name, front, v) in [
        ("half-hip", 4.6, 0.2),
        ("half-hip", 4.6, 0.39),
        ("half-hip", 4.6, 0.6),
        ("hipped", 3.0, 0.5),
        ("hipped", 3.0, 1.0),
    ] {
        let mut input = gable_bay(-0.4, v);
        input[2].profile = eave(45.0, front);
        input[2].eave_wall = name == "hipped";
        let h = |(x, y): (f64, f64)| {
            let f = front + 0.4 + v + y;
            let bay = (0.8 + x).min(10.8 - x).min(f);
            if y < 0.0 {
                bay
            } else if name != "hipped" && (3.0..=7.0).contains(&x) {
                house(y).max(bay)
            } else {
                house(y)
            }
        };
        let r = tectora_roof::roof(&input).unwrap_or_else(|e| panic!("{name} {v}: {e:?}"));
        let ws = outside::walls(&input);
        let behind = |i: usize, p: (f64, f64)| {
            (ws[i].z(p) - h(p)).abs() < 1e-7 && !(p.1 < 0.0 && ![1, 2, 3].contains(&i))
        };
        let diff = outside::differences(&input, &r, &behind, 0.1, 2e-5);
        assert!(
            diff.is_empty(),
            "{name} {v}: {} grid points differ outside the walls, first {:?}",
            diff.len(),
            &diff[..diff.len().min(4)]
        );
    }
}

/// A house of 7.5 by 12.2 m, eaves 3 m, 40 degrees, overhang 0.5 m, its west
/// side a gable stub of 1.2 m and an eave whose common corner is drawn `d`
/// beside their line. The stub's upright face goes on along its eave line
/// from there, across the west eave's strip, and the eave's plane is the
/// sliver in front of it: no face stands above a wall's own plane that is
/// not cut off from it (MODEL-017). Every plane has one pitch and covers the
/// eave outline once, so the area is the outline's over the cosine; the
/// eaves are its sides but the stub's.
#[test]
fn an_eave_that_ends_on_the_gable_beside_it_is_no_breach() {
    for d in [0.006, 0.01, 0.03, 0.1, 0.3] {
        let pts = [(0.0, 0.0), (7.5, 0.0), (7.5, 12.2), (0.0, 12.2), (d, 11.0)];
        let e = (eave(40.0, 3.0), 0.5);
        let defs = [e.clone(), e.clone(), e.clone(), (gable(), 0.5), e];
        let r = build(&pts, &defs).unwrap_or_else(|e| panic!("{d}: {e:?}"));
        // The eave outline moves each wall out by 0.5; at a corner turning
        // by `t` its sides gain `0.5 tan(t / 2)` each, and the area half of
        // the overhang times both.
        let (stub, west) = ((d / 1.2f64).atan(), (d / 11.0f64).atan());
        let gain = |t: f64| 0.5 * (t / 2.0).tan();
        let quarter = std::f64::consts::FRAC_PI_2;
        let (g3, g4, g0) = (
            gain(quarter + stub),
            gain(-stub - west),
            gain(quarter + west),
        );
        let walls = 7.5 * 12.2 - d * 12.2 / 2.0;
        let length = 7.5 + 12.2 + 7.5 + d.hypot(1.2) + d.hypot(11.0);
        let plan = walls + 0.5 * length + 0.5 * (2.0 * 0.5 + g3 + g4 + g0);
        let mut c = Case::new(format!("corner {d} out"));
        c.eq("area", r.area(), plan / cos(40.0));
        let eaves = 7.5 + 12.2 + 7.5 + d.hypot(11.0) + 2.0 * (0.5 + 0.5) + g3 + g4 + 2.0 * g0;
        c.len(&r, tectora_roof::LineKind::Eave, eaves);
        let mut report = Report::default();
        report.add(c);
        report.finish("an eave that ends on the gable beside it");
    }
}

/// `MODEL-017`, "Where a wall in line with it catches its plane up" and "Nor does it
/// go on beyond the eave line of a plane that goes on from it": roofs whose figures
/// are by hand (`tests/pitches_apart.rs`; math review own-core-94), point by point.
/// Read from the drawn walls, the plane that comes round the corner goes no farther
/// behind its line than it is roof just inside, the one that caught it up goes on
/// from there, and no band hangs beside a plane that would be the lower past its own
/// eave. Until then the oracle had these four off over 0.525, 1.1975, 1.5225 and
/// 0.0625 m² of plan.
#[test]
fn planes_caught_up_behind_the_line_agree_with_the_oracle() {
    type Row<'a> = ((f64, f64), f64, &'a [(f64, f64)]);
    let house: &[Row] = &[
        ((0.0, 0.0), 0.0, &[(3.001, 20.0)]),
        ((4.0, 0.0), 0.5, &[(2.6498962308951453, 35.0)]),
        ((8.0, 0.0), 1.5, &[(2.2, 45.0)]),
        ((8.0, 5.0), 0.3, &[(3.4, 45.0)]),
        ((0.0, 5.0), 0.3, &[(3.4, 45.0)]),
    ];
    let mixed_2308: &[Row] = &[
        ((0.0, 0.0), 1.5, &[(4.0, 60.0)]),
        ((8.0, 0.0), 0.5, &[]),
        ((8.0, 6.0), 0.0, &[(4.0, 30.0)]),
        ((5.0, 6.0), 0.0, &[(3.0, 60.0)]),
        ((0.0, 6.0), 2.5, &[(3.0, 30.0)]),
        ((0.0, 4.0), 0.01, &[(3.5, 60.0)]),
    ];
    let mixed_2116: &[Row] = &[
        ((0.0, 0.0), 1.0, &[(3.0, 30.0)]),
        ((1.0, 0.0), 0.0, &[(3.505, 45.0)]),
        ((6.0, 0.0), 1.5, &[(3.0, 60.0)]),
        ((6.0, 6.0), 0.0, &[(3.006, 45.0)]),
        ((0.0, 6.0), 0.8, &[(3.5, 30.0), (4.3, 60.0)]),
    ];
    let raised_4810: &[Row] = &[
        ((0.0, 0.0), 0.5, &[(3.0, 30.0)]),
        ((8.0, 0.0), 1.0, &[(3.5, 60.0)]),
        ((8.0, 0.5), 0.5, &[(3.001, 45.0), (4.201, 60.0)]),
        ((8.4, 0.5), 0.8, &[(6.5, 45.0), (7.3, 30.0)]),
        ((8.4, 2.5), 0.0, &[(3.006, 30.0)]),
        ((8.0, 2.5), 0.5, &[(3.506, 60.0)]),
        ((8.0, 3.5), 0.8, &[(3.0, 45.0)]),
        ((8.0, 8.0), 0.5, &[(3.501, 60.0)]),
        ((0.0, 8.0), 0.8, &[(3.505, 45.0)]),
    ];
    for (name, of) in [
        ("house 8 x 5", house),
        ("2/21/2308", mixed_2308),
        ("3/22/2116", mixed_2116),
        ("P/3/22/4810", raised_4810),
    ] {
        let pts: Vec<_> = of.iter().map(|w| w.0).collect();
        let defs: Vec<_> = (of.iter())
            .map(|&(_, over, profile)| match profile {
                [] => (gable(), over),
                [(z, pitch), breaks @ ..] => (broken(*pitch, *z, breaks), over),
            })
            .collect();
        let drawn = walls(&pts, &defs);
        let mirror = |w: &tectora_roof::Wall| {
            let mut x = w.clone();
            x.a = tectora_roof::V2::new(-w.b.x, w.b.y);
            x.b = tectora_roof::V2::new(-w.a.x, w.a.y);
            x
        };
        let mirrored: Vec<_> = drawn.iter().rev().map(mirror).collect();
        for input in [drawn, mirrored] {
            let r = tectora_roof::roof(&input).unwrap_or_else(|e| panic!("{name}: {e:?}"));
            let ws = outside::walls(&input);
            let behind = |i: usize, x: (f64, f64)| {
                let z = ws[i].z(x);
                (outside::built_layers(&r, x).iter()).any(|k| (k - z).abs() < 1e-4)
            };
            let diff = outside::differences(&input, &r, &behind, 0.05, 1e-4);
            assert!(
                diff.is_empty(),
                "{name}: {} grid points differ, first {:?}",
                diff.len(),
                &diff[..diff.len().min(4)]
            );
        }
    }
}
