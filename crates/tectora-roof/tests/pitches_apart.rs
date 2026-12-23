//! Walls of two pitches at an inside corner or in line (`MODEL-008`,
//! `MODEL-017`): which of two planes goes on is asked on the wall line, at the
//! heights the walls end at, not on the eave line. Generated houses with the
//! figures by hand from the drawn walls.
mod common;

use common::*;
use tectora_roof::testing::{Path, roof_with};
use tectora_roof::{V2, Wall};

/// Walls as `x, y, eave height, pitch, overhang` of their first corner; a
/// pitch of 90 is a gable.
fn house(rows: &[(f64, f64, f64, f64, f64)]) -> Vec<Wall> {
    let pts: Vec<_> = rows.iter().map(|r| (r.0, r.1)).collect();
    let defs: Vec<_> = rows
        .iter()
        .map(|r| match r.3 {
            90.0 => (gable(), r.4),
            pitch => (eave(pitch, r.2), r.4),
        })
        .collect();
    walls(&pts, &defs)
}

/// The mirror image of `drawn`.
fn mirrored(drawn: &[Wall]) -> Vec<Wall> {
    let one = |w: &Wall| {
        let mut x = w.clone();
        (x.a, x.b) = (V2::new(-w.b.x, w.b.y), V2::new(-w.a.x, w.a.y));
        x
    };
    drawn.iter().rev().map(one).collect()
}

/// Asserts that the definition decides the roof and that `roof` has its area
/// and plan roofed twice by hand, from every start, turned and mirrored.
fn covers(name: &str, drawn: &[Wall], area: f64, twice: f64) {
    assert!(
        roof_with(drawn, Path::Direct).is_ok(),
        "{name}: not decided"
    );
    let mut poses: Vec<Vec<Wall>> = (0..drawn.len())
        .map(|k| {
            let mut w = drawn.to_vec();
            w.rotate_left(k);
            w
        })
        .collect();
    for deg in [37.0f64, 90.0, 200.0] {
        let (s, c) = deg.to_radians().sin_cos();
        let at = |p: V2| V2::new(c * p.x - s * p.y + 3.7, s * p.x + c * p.y - 2.1);
        let turned = |w: &Wall| {
            let mut x = w.clone();
            (x.a, x.b) = (at(w.a), at(w.b));
            x
        };
        poses.push(drawn.iter().map(turned).collect());
    }
    poses.push(mirrored(drawn));
    for (k, w) in poses.iter().enumerate() {
        let r = tectora_roof::roof(w).unwrap_or_else(|e| panic!("{name}, pose {k}: {e:?}"));
        for (what, got, want) in [
            ("area", r.area(), area),
            ("twice", r.under_overhangs, twice),
        ] {
            assert!(
                (got - want).abs() <= 1e-6,
                "{name}, pose {k}: {what} {got:.6}, by hand {want:.6}"
            );
        }
    }
}

/// The plan area inside the corners `p`.
fn plan(p: &[(f64, f64)]) -> f64 {
    let n = p.len();
    let twice: f64 = (0..n)
        .map(|i| p[i].0 * p[(i + 1) % n].1 - p[(i + 1) % n].0 * p[i].1)
        .sum();
    twice.abs() / 2.0
}

fn tan(deg: f64) -> f64 {
    deg.to_radians().tan()
}

fn cos(deg: f64) -> f64 {
    deg.to_radians().cos()
}

/// House 10642: 22 degrees from 3.15, a wing of 15 degrees from 2 in the
/// north east, overhangs 0.95. The body's north plane stands behind its wall
/// line `y = 6.4` as far as `x = 17.35`, so its band goes on over the whole
/// wing, `0.95 x 8.6` with the overhang in the east.
#[test]
fn a_band_goes_on_over_a_wing_of_another_pitch_as_far_as_its_plane_stands_behind_it() {
    let rows = [
        (0.0, 0.0, 3.15, 22.0, 0.95),
        (17.35, 0.0, 3.15, 22.0, 0.95),
        (17.35, 6.4, 2.0, 15.0, 0.95),
        (17.35, 10.25, 2.0, 15.0, 0.95),
        (9.7, 10.25, 2.0, 15.0, 0.95),
        (9.7, 6.4, 3.15, 22.0, 0.95),
        (6.3, 6.4, 3.15, 22.0, 0.95),
        (6.3, 10.25, 3.15, 22.0, 0.95),
        (0.0, 10.25, 3.15, 22.0, 0.95),
        (0.0, 6.4, 3.15, 22.0, 0.95),
    ];
    let twice = 0.95 * 8.6;
    let once = 19.25 * 8.3 + 8.2 * 3.85 + 9.55 * 3.85;
    let wing = 9.55 * 4.8;
    let area = (once - wing + twice) / cos(22.0) + wing / cos(15.0);
    assert!((area - 252.855913).abs() < 1e-6, "{area}");
    covers("house 10642", &house(&rows), area, twice);
}

/// House 10121: 29 degrees from 4.15 with gables in the west and east, a bay
/// `[2.15, 8.05]` of 22 degrees from 3.45 in front of the south side. The two
/// south walls beside the bay have overhangs of 0.6 and 0.9; both bands go on
/// over the bay to the step between their planes on `x = 7.3`.
#[test]
fn two_bands_go_on_over_a_bay_of_another_pitch_to_the_step_between_them() {
    let rows = [
        (0.0, 0.0, 4.15, 29.0, 0.6),
        (2.15, 0.0, 3.45, 22.0, 0.6),
        (2.15, -0.75, 3.45, 22.0, 0.6),
        (8.05, -0.75, 3.45, 22.0, 0.6),
        (8.05, 0.0, 4.15, 29.0, 0.9),
        (15.15, 0.0, 0.0, 90.0, 0.8),
        (15.15, 9.45, 4.15, 29.0, 0.6),
        (0.0, 9.45, 0.0, 90.0, 0.6),
    ];
    let twice = 0.6 * 5.75 + 0.9 * 1.35;
    let area = (7.9 * 10.65 + 8.65 * 10.95) / cos(29.0) + 7.1 * 1.35 / cos(22.0);
    assert!((area - 214.829489).abs() < 1e-6, "{area}");
    covers("house 10121", &house(&rows), area, twice);
}

/// House 6248: 19 degrees from 2.85, a bay of 15 degrees from 3.85 with its
/// sides on `x = 0.75` and `x = 2.1`, overhangs 0.45. The bay's roof stands
/// 1.2 deep over the body's on its wall lines and ends there at a step, its
/// shed top 1.35 long.
#[test]
fn a_higher_bay_of_another_pitch_ends_at_a_step_over_the_house() {
    let mut rows = vec![
        (0.0, 0.0),
        (13.85, 0.0),
        (13.85, 7.05),
        (11.65, 7.05),
        (11.65, 15.35),
        (3.75, 15.35),
        (3.75, 7.05),
        (2.1, 7.05),
        (2.1, 10.05),
        (0.75, 10.05),
        (0.75, 7.05),
        (0.0, 7.05),
    ]
    .into_iter()
    .map(|(x, y)| (x, y, 2.85, 19.0, 0.45))
    .collect::<Vec<_>>();
    for r in &mut rows[7..10] {
        (r.2, r.3) = (3.85, 15.0);
    }
    let once = 14.75 * 7.95 + 8.8 * 8.3;
    let area = (once - 1.35 * 1.2) / cos(19.0) + 2.25 * 4.2 / cos(15.0);
    assert!((area - 209.337874).abs() < 1e-6, "{area}");
    covers("house 6248", &house(&rows), area, 1.08);
}

/// House 15278: 32 degrees from 4.75 with gables of overhang 0.1, a bay of 46
/// degrees from 4.2 in front of the north side `y = 9.1`, overhangs 0.7. The
/// bay's ridge `x = 1.475` meets the house's north plane at `yr`; its sides pass the house's eave line `y = 9.8` `dx` in from their own
/// and are level with its plane `dw` in on the wall line.
#[test]
fn a_steeper_bay_ends_at_its_ridge_on_the_houses_plane() {
    let rows = [
        (0.0, 0.0, 4.75, 32.0, 0.7),
        (16.15, 0.0, 4.75, 32.0, 0.7),
        (16.15, 9.1, 4.75, 32.0, 0.7),
        (13.2, 9.1, 4.75, 32.0, 0.7),
        (13.2, 18.25, 0.0, 90.0, 0.1),
        (3.35, 18.25, 4.75, 32.0, 0.7),
        (3.35, 9.1, 4.75, 32.0, 0.7),
        (2.1, 9.1, 4.2, 46.0, 0.7),
        (2.1, 9.8, 4.2, 46.0, 0.7),
        (0.85, 9.8, 4.2, 46.0, 0.7),
        (0.85, 9.1, 4.75, 32.0, 0.7),
        (0.0, 9.1, 0.0, 90.0, 0.1),
    ];
    let (t, u) = (tan(32.0), tan(46.0));
    let main = 16.95 * 10.5 + 11.25 * 8.55;
    let ridge = 4.2 + (2.8 - 1.475) * u;
    let yr = 9.8 - (ridge - 4.75) / t;
    let dx = 0.55 / u;
    let hole = (2.65 - 2.0 * dx) * (9.8 - yr) / 2.0;
    let dw = (4.75 + 0.7 * t - 4.2) / u;
    let bay = 2.65 * 1.4 + (2.65 - 2.0 * dw) * (9.1 - yr) / 2.0;
    let area = (main - hole) / cos(32.0) + bay / cos(46.0);
    // The bay goes on under the house's band, 0.7 deep, and under the overhang
    // of the wing beside it, 0.15 wide.
    let twice = 0.7 * (dx + dw) + 0.7 * 0.15;
    assert!((area - 327.724894).abs() < 1e-6, "{area}");
    covers("house 15278", &house(&rows), area, twice);
}

/// House 15099: 52 degrees from 5.55, a lower building of 55 degrees from 4.45
/// in the north east, overhangs 0.8. The lower south plane runs in under the
/// overhangs of the house's east side and of its bay `[13.9, 16.85] x [0.65,
/// 2.45]` to their walls, the lower west plane under the house's north side.
#[test]
fn a_lower_building_of_another_pitch_runs_in_under_the_higher_overhangs() {
    let (e, p, l, q) = (5.55, 52.0, 4.45, 55.0);
    let rows = [
        (0.0, 0.0, e, p, 0.8),
        (13.9, 0.0, e, p, 0.8),
        (13.9, 0.65, e, p, 0.8),
        (16.85, 0.65, e, p, 0.8),
        (16.85, 2.45, e, p, 0.8),
        (13.9, 2.45, e, p, 0.8),
        (13.9, 3.15, l, q, 0.8),
        (17.25, 3.15, l, q, 0.8),
        (17.25, 12.25, l, q, 0.8),
        (11.1, 12.25, l, q, 0.8),
        (11.1, 9.1, e, p, 0.8),
        (0.0, 9.1, e, p, 0.8),
    ];
    let (t, u) = (tan(p), tan(q));
    let once = 15.5 * 10.7 + 2.95 * 3.4 + 7.75 * 3.15 + 3.35 * 6.65 + 0.4 * 0.9;
    // The west plane, from its eave line `x = 10.3` to where the band of `y =
    // 9.1` is level with it, `1.1 / u` at the eave line of the band and
    // `(1.1 + 0.8 t) / u` at the wall.
    let west = 0.8 * (1.1 + 0.4 * t) / u;
    // The south plane `4.45 + (y - 2.35) u` under the bay's north band as far
    // as `yb`, and west of `x = 14.7` under the east band as far as that is
    // over it, 13.9 at `ye`; beyond the hip with the lower east plane that one
    // under the bay's north band up to its eave line `y = 3.25`.
    let yb = (1.1 + 3.25 * t + 2.35 * u) / (t + u);
    let ye = 2.35 + (1.1 + 0.8 * t) / u;
    let level = ((yb - 2.35) * u - 1.1) / t;
    let hip = 18.05 - (yb - 2.35);
    let end = 18.05 - 1.1 / u;
    let south = 3.75 * (yb - 2.45)
        + 0.8 * 0.1
        + (ye - yb) * (0.8 - level) / 2.0
        + (3.25 - yb) * (17.65 - (hip + end) / 2.0);
    let twice = west + south;
    // What lies at 55 degrees: south, east, north and west plane.
    let yv = (1.1 + 9.9 * t + 2.35 * u) / (t + u);
    let r = 14.175;
    let yn = 9.9 - ((r - 10.3) * u - 1.1) / t;
    let xn = 10.3 + (1.1 + 0.8 * t) / u;
    let xr = 18.05 - (yv - 2.35);
    let steep = plan(&[
        (18.05, 2.35),
        (xr, yv),
        (4.8 + yv, yv),
        (13.9, ye),
        (13.9, 2.45),
        (16.85, 2.45),
        (16.85, 2.35),
    ]) + plan(&[(18.05, 13.05), (r, 9.175), (r, yn), (xr, yv), (18.05, 2.35)])
        + plan(&[(10.3, 13.05), (r, 9.175), (18.05, 13.05)])
        + plan(&[(10.3, 9.1), (xn, 9.1), (r, yn), (r, 9.175), (10.3, 13.05)]);
    let area = (once + twice - steep) / cos(p) + steep / cos(q);
    assert!((area - 376.236802).abs() < 1e-6, "{area} {twice}");
    covers("house 15099", &house(&rows), area, twice);
}

/// House 3242: 36 degrees from 4.7 with a gable in the west, a wing of 22
/// degrees from 3.65 in the east, overhangs 0.5. The house's south and east
/// planes and the wing's planes, `x1(z)` where the east one is at `z`.
#[test]
fn a_flatter_wing_runs_in_behind_the_wall_line_of_the_steeper_house() {
    let rows = [
        (0.0, 0.0, 4.7, 36.0, 0.5),
        (10.3, 0.0, 4.7, 36.0, 0.5),
        (10.3, 0.65, 3.65, 22.0, 0.5),
        (15.35, 0.65, 3.65, 22.0, 0.5),
        (15.35, 8.3, 3.65, 22.0, 0.5),
        (5.0, 8.3, 3.65, 22.0, 0.5),
        (5.0, 8.0, 4.7, 36.0, 0.5),
        (0.0, 8.0, 0.0, 90.0, 0.5),
    ];
    let (t, u) = (tan(36.0), tan(22.0));
    let y0 = (3.65 - 4.7 + 8.8 * u - 0.5 * t) / (t + u);
    let r = (8.8 + 0.15) / 2.0;
    let x1 = |z: f64| 10.8 - (z - 4.7) / t;
    let (xa, xb) = (x1(4.7 + (y0 + 0.5) * t), x1(3.65 + (8.8 - r) * u));
    let yb = 0.15 + (4.7 - 3.65) / u;
    let yv = 0.15 + (4.7 + 0.5 * t - 3.65) / u;
    let south = plan(&[(-0.5, -0.5), (10.8, -0.5), (xa, y0), (-0.5, y0)]) + 5.8 * (4.0 - y0);
    let east = plan(&[(10.8, -0.5), (xa, y0), (xb, r), (10.8, yb)]);
    let wing = plan(&[
        (10.3, 0.15),
        (15.85, 0.15),
        (15.85, 8.8),
        (4.5, 8.8),
        (4.5, 8.0),
        (5.3, 8.0),
        (5.3, y0),
        (xa, y0),
        (xb, r),
        (10.3, yv),
    ]);
    let once = 11.3 * 9.0 + 5.05 * 8.65 + 6.3 * 0.3;
    let steep = south + east + 5.8 * 4.5;
    let area = steep / cos(36.0) + wing / cos(22.0);
    assert!((area - 171.763242).abs() < 1e-6, "{area}");
    covers("house 3242", &house(&rows), area, steep + wing - once);
}

/// House 11150: 38 degrees from 3.1 with a gable in the east, a gabled bay of
/// 50 degrees from 2.6 through the west side, 0.3 in front of it. Both of the
/// bay's planes end on the house's north plane, at `yb` and `yr`.
#[test]
fn a_steeper_bay_under_the_eave_beside_it_is_built_from_the_definition() {
    let rows = [
        (0.0, 0.0, 3.1, 38.0, 0.55),
        (11.55, 0.0, 0.0, 90.0, 0.15),
        (11.55, 8.8, 3.1, 38.0, 0.55),
        (0.0, 8.8, 3.1, 38.0, 0.55),
        (0.0, 8.25, 2.6, 50.0, 0.55),
        (-0.3, 8.25, 0.0, 90.0, 0.15),
        (-0.3, 3.35, 2.6, 50.0, 0.55),
        (0.0, 3.35, 3.1, 38.0, 0.55),
    ];
    let (t, u) = (tan(38.0), tan(50.0));
    let yb = (2.6 + 8.8 * u - 3.1 - 9.35 * t) / (u - t);
    let yr = (3.1 + 9.35 * t - 2.6 + 2.8 * u) / (t + u);
    // Where the west plane is as high as the north plane at `y`, and where the
    // bay's two planes are as high as the west plane at `x`.
    let xw = |y: f64| -0.55 + (9.35 - y);
    let up = |x: f64| (3.1 + (x + 0.55) * t - 2.6) / u;
    let bay = plan(&[
        (-0.45, 8.8),
        (-0.45, yb),
        (xw(yb), yb),
        (0.0, 8.8 - up(0.0)),
        (0.0, 8.8),
    ]) + plan(&[
        (-0.45, 2.8),
        (-0.45, yr),
        (xw(yr), yr),
        (0.0, 2.8 + up(0.0)),
        (0.0, 2.8),
    ]);
    let west = plan(&[
        (-0.55, -0.55),
        (4.4, 4.4),
        (xw(yr), yr),
        (-0.45, 2.8 + up(-0.45)),
        (-0.45, 3.35),
        (-0.55, 3.35),
    ]) + plan(&[
        (-0.55, 9.35),
        (xw(yb), yb),
        (-0.45, 8.8 - up(-0.45)),
        (-0.45, 8.25),
        (-0.55, 8.25),
    ]);
    let south = plan(&[(-0.55, -0.55), (4.4, 4.4), (11.7, 4.4), (11.7, -0.55)]);
    let north = plan(&[
        (-0.55, 9.35),
        (xw(yb), yb),
        (-0.45, yb),
        (-0.45, yr),
        (xw(yr), yr),
        (4.4, 4.4),
        (11.7, 4.4),
        (11.7, 9.35),
    ]);
    let area = bay / cos(50.0) + (west + south + north) / cos(38.0);
    let twice = bay + west + south + north - (12.25 * 9.9 - 0.1 * 4.9);
    assert!((area - 156.076787).abs() < 1e-6, "{area}");
    covers("house 11150", &house(&rows), area, twice);
}

/// Mixed roof 2/22/4360, 45 degrees but for three walls: on `x = 3` a level
/// top 0.2 m long ends at the foot of an upright cheek. It is named by the
/// cheek (`MODEL-017`) on both hands of the plan, whichever of the line's two
/// walls comes first.
#[test]
fn a_level_top_at_a_cheeks_foot_is_named_alike_on_both_hands() {
    let drawn = house(&[
        (0.0, 0.0, 4.0, 45.0, 1.5),
        (2.0, 0.0, 3.0, 45.0, 0.3),
        (2.0, -1.0, 3.5, 45.0, 0.0),
        (3.0, -1.0, 4.0, 45.0, 0.5),
        (3.0, 0.0, 3.5, 45.0, 2.5),
        (4.0, 0.0, 4.0, 45.0, 0.0),
        (6.0, 0.0, 3.5, 60.0, 0.8),
        (6.0, 1.0, 3.0, 30.0, 0.8),
        (6.0, 8.0, 3.5, 45.0, 2.5),
        (0.0, 8.0, 4.0, 60.0, 0.0),
    ]);
    let lengths = |walls: &[Wall], verges: [&str; 2]| {
        let mut out = std::collections::BTreeMap::new();
        for l in &tectora_roof::roof(walls).unwrap().lines {
            let kind = match format!("{:?}", l.kind).as_str() {
                "VergeLeft" => verges[0].to_string(),
                "VergeRight" => verges[1].to_string(),
                k => k.to_string(),
            };
            *out.entry(kind).or_insert(0.0) += l.length();
        }
        out
    };
    let a = lengths(&drawn, ["VergeLeft", "VergeRight"]);
    let b = lengths(&mirrored(&drawn), ["VergeRight", "VergeLeft"]);
    assert!(a.keys().eq(b.keys()), "{a:?} {b:?}");
    for (kind, l) in &a {
        assert!((l - b[kind]).abs() <= 1e-6, "{kind}: {l:.6} {:.6}", b[kind]);
    }
}
