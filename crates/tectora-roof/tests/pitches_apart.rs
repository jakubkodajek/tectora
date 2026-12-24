//! Walls of two pitches at an inside corner or in line (`MODEL-008`,
//! `MODEL-017`): which of two planes goes on is asked on the wall line, at the
//! heights the walls end at, not on the eave line. Generated houses with the
//! figures by hand from the drawn walls.
mod common;

use common::*;
use tectora_roof::testing::{Path, roof_with};
use tectora_roof::{Knot, LineKind, Profile, V2, Wall};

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
    has_figures(name, drawn, area, twice);
}

/// Asserts that `roof` has the area and the plan roofed twice by hand, from
/// every start, turned and mirrored.
fn has_figures(name: &str, drawn: &[Wall], area: f64, twice: f64) {
    let mut poses: Vec<Vec<Wall>> = (0..drawn.len())
        .map(|k| {
            let mut w = drawn.to_vec();
            w.rotate_left(k);
            w
        })
        .collect();
    for deg in [37.0f64, 90.0, 180.0, 200.0, 270.0] {
        let (s, c) = deg.to_radians().sin_cos();
        let at = |p: V2| V2::new(c * p.x - s * p.y + 3.7, s * p.x + c * p.y - 2.1);
        let turned = |w: &Wall| {
            let mut x = w.clone();
            (x.a, x.b) = (at(w.a), at(w.b));
            x
        };
        poses.push(drawn.iter().map(turned).collect());
        poses.push(mirrored(drawn).iter().map(turned).collect());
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

/// A wall drawn: its start, its overhang and the knots of its profile.
type Drawn<'a> = (f64, f64, f64, &'a [(f64, f64)]);

/// A wall of a generated roof as `x, y, overhang` of its first corner and its
/// eave and pitch, with a second pitch from the height it starts at.
fn mixed(rows: &[Drawn<'_>]) -> Vec<Wall> {
    let pts: Vec<_> = rows.iter().map(|r| (r.0, r.1)).collect();
    let defs: Vec<_> = rows
        .iter()
        .map(|r| {
            let knot = |&(z, pitch): &(f64, f64)| Knot {
                z,
                slope: 1.0 / tan(pitch),
            };
            let knots = r.3.iter().map(knot).collect();
            (Profile::new(knots).unwrap(), r.2)
        })
        .collect();
    walls(&pts, &defs)
}

/// The plane of a wall `z = c + x gx + y gy`, and its pitch.
#[derive(Clone, Copy)]
struct Pl(f64, f64, f64, f64);

/// The plane of `pitch` that is at `z` on the line `at` and rises to the
/// `north`, `south`, `east` or `west`.
fn north(z: f64, pitch: f64, at: f64) -> Pl {
    Pl(z - at * tan(pitch), 0.0, tan(pitch), pitch)
}
fn south(z: f64, pitch: f64, at: f64) -> Pl {
    Pl(z + at * tan(pitch), 0.0, -tan(pitch), pitch)
}
fn east(z: f64, pitch: f64, at: f64) -> Pl {
    Pl(z - at * tan(pitch), tan(pitch), 0.0, pitch)
}
fn west(z: f64, pitch: f64, at: f64) -> Pl {
    Pl(z + at * tan(pitch), -tan(pitch), 0.0, pitch)
}

/// A line in plan, `a x + b y = c`: where two planes are level, or square to
/// an axis.
type InPlan = (f64, f64, f64);
fn level(p: Pl, q: Pl) -> InPlan {
    (p.1 - q.1, p.2 - q.2, q.0 - p.0)
}
fn x_at(x: f64) -> InPlan {
    (1.0, 0.0, x)
}
fn y_at(y: f64) -> InPlan {
    (0.0, 1.0, y)
}

/// Where two lines in plan cross.
fn cross(l: InPlan, m: InPlan) -> (f64, f64) {
    let d = l.0 * m.1 - l.1 * m.0;
    ((l.2 * m.1 - l.1 * m.2) / d, (l.0 * m.2 - l.2 * m.0) / d)
}

/// The roof's area and the plan roofed twice, from each plane's plan and the
/// plan of the whole roof.
fn sum(faces: &[(Pl, Vec<(f64, f64)>)], outline: &[(f64, f64)]) -> (f64, f64) {
    let area = faces.iter().map(|(p, x)| plan(x) / cos(p.3)).sum();
    let plans: f64 = faces.iter().map(|(_, x)| plan(x)).sum();
    (area, plans - plan(outline))
}

/// Mixed roof 3/23/3468. The bay's east wall `(9.5, 6)-(9.5, 8.25)` (30
/// degrees from 3.001, overhang 1.5) and the house's east wall
/// `(10, 1)-(10, 6)` (45 degrees from 3, overhang 1) have their eave lines
/// on `x = 11`, but stand half a metre apart: neither has caught up with the
/// other on its wall line (`MODEL-008`), and the house keeps its own planes
/// behind its 5 m. Asked on the eave lines, the flatter plane of the 2.25 m
/// took them over, 134.147116 m² of roof. The third wall with that eave line,
/// `(10, 0)-(10, 1)`, is at `3.504 + tan 30 = 4.081` on the wall line where the
/// long one is at `3.8 + 0.2 tan 60 = 4.146`: they part at a step on `y = 1`.
///
/// The planes are cut where two of them are level, at the pitch breaks and on
/// two steps: `sx`, where the bay's east plane comes to the height at which
/// the plane of the short wall `(10, 6)-(9.5, 6)` is over its wall line, and
/// `x = 5.5`, between the two walls beside the bay. Two overhangs lie over a
/// lower roof: the short wall's over the bay's east plane, up to its hip with
/// the house's east plane, whose eave is lower than that one's; and the one
/// west of the bay over the bay's planes as far as the bay's ridge `x46`.
/// East of that the bay's east plane is the roof on both sides of `y = 6`, and
/// "where one plane is the roof on both sides of the wall line, nothing is
/// carried out from it" (`MODEL-017`, h/2026/1533).
///
/// Carried on to `sx`, as long as that sentence was not built, the roof had
/// 167.822499 m² and 3.425939 roofed twice. Between `x46 = 8.454456` and `sx =
/// 8.635707` that was too much of the wall's own plane, `(0.153818 + 0.214235)
/// / 2 * 0.181251 = 0.033355` in plan at 60 degrees, 0.066710, and of the plane
/// carried with it 0.024417 in plan at 30 degrees, 0.028195.
#[test]
fn a_plane_does_not_take_over_a_wall_that_only_its_eave_line_is_in_line_with() {
    let drawn = mixed(&[
        (0.0, 0.0, 0.5, &[(3.005, 45.0), (4.205, 70.0)]),
        (10.0, 0.0, 1.0, &[(3.504, 30.0), (4.304, 60.0)]),
        (10.0, 1.0, 1.0, &[(3.0, 45.0), (3.8, 60.0)]),
        (10.0, 6.0, 0.5, &[(3.5, 60.0)]),
        (9.5, 6.0, 1.5, &[(3.001, 30.0)]),
        (9.5, 8.25, 0.0, &[(3.004, 45.0)]),
        (6.5, 8.25, 0.3, &[(3.0, 45.0), (3.4, 30.0)]),
        (6.5, 6.0, 1.5, &[(3.501, 60.0)]),
        (5.5, 6.0, 1.0, &[(3.006, 60.0)]),
        (0.0, 6.0, 0.0, &[(3.0, 30.0), (4.2, 70.0)]),
    ]);
    // Where the planes from 30 degrees up turn steeper.
    let (b1, b9) = (11.0 - 0.8 / tan(30.0), 1.2 / tan(30.0));
    let (p0, p0b) = (north(3.005, 45.0, -0.5), north(4.205, 70.0, 0.7));
    let (p1, p1b) = (west(3.504, 30.0, 11.0), west(4.304, 60.0, b1));
    let (p2, p2b) = (west(3.0, 45.0, 11.0), west(3.8, 60.0, 10.2));
    let p3 = south(3.5, 60.0, 6.5);
    let p4 = west(3.001, 30.0, 11.0);
    let p5 = south(3.004, 45.0, 8.25);
    let (p6, p6b) = (east(3.0, 45.0, 6.2), east(3.4, 30.0, 6.6));
    let p7 = south(3.501, 60.0, 7.5);
    let p8 = south(3.006, 60.0, 7.0);
    let (p9, p9b) = (east(3.0, 30.0, 0.0), east(4.2, 70.0, b9));
    let sx = cross(level(p3, p4), y_at(6.0)).0;
    let up = |p, q, r| cross(level(p, q), level(p, r));
    let on = |p, q, x| cross(level(p, q), x_at(x));
    let across = |p, q, y| cross(level(p, q), y_at(y));
    let x24 = across(p2, p4, 6.0).0;
    let x46 = across(p4, p6b, 6.0).0;
    let faces = vec![
        (
            p0,
            vec![
                (11.0, -0.5),
                on(p0, p1, 11.0),
                across(p0, p1, 0.7),
                across(p0, p9b, 0.7),
                on(p0, p9, b9),
                across(p0, p9, -0.5),
            ],
        ),
        (
            p0b,
            vec![
                across(p0, p1, 0.7),
                on(p0b, p1, b1),
                across(p0b, p1b, 1.0),
                across(p0b, p2b, 1.0),
                up(p0b, p2b, p3),
                up(p0b, p3, p9b),
                across(p0, p9b, 0.7),
            ],
        ),
        (
            p1,
            vec![
                (11.0, 1.0),
                (b1, 1.0),
                on(p0b, p1, b1),
                across(p0, p1, 0.7),
                on(p0, p1, 11.0),
            ],
        ),
        (p1b, vec![(b1, 1.0), across(p0b, p1b, 1.0), on(p0b, p1, b1)]),
        (
            p2,
            vec![
                (11.0, 1.0),
                (11.0, 6.0),
                (x24, 6.0),
                (x24, 6.5),
                across(p2, p3, 6.5),
                on(p2, p3, 10.2),
                (10.2, 1.0),
            ],
        ),
        (
            p2b,
            vec![
                on(p2, p3, 10.2),
                up(p0b, p2b, p3),
                across(p0b, p2b, 1.0),
                (10.2, 1.0),
            ],
        ),
        (
            p3,
            vec![
                across(p3, p4, 6.5),
                up(p3, p4, p9b),
                up(p0b, p3, p9b),
                up(p0b, p2b, p3),
                on(p2, p3, 10.2),
                across(p2, p3, 6.5),
            ],
        ),
        (
            p4,
            vec![
                across(p4, p5, 8.25),
                on(p4, p5, x46),
                on(p4, p7, x46),
                on(p4, p7, 5.5),
                on(p4, p8, 5.5),
                up(p4, p8, p9b),
                up(p3, p4, p9b),
                (sx, 6.0),
                (10.0, 6.0),
                on(p2b, p3, 10.0),
                on(p2, p3, 10.2),
                across(p2, p3, 6.5),
                (x24, 6.5),
                (x24, 6.0),
                (11.0, 6.0),
                (11.0, 8.25),
            ],
        ),
        (
            p5,
            vec![
                across(p5, p6, 8.25),
                on(p5, p6, 6.6),
                up(p4, p5, p6b),
                across(p4, p5, 8.25),
            ],
        ),
        (
            p6,
            vec![
                (6.2, 6.0),
                (6.6, 6.0),
                on(p5, p6, 6.6),
                across(p5, p6, 8.25),
                (6.2, 8.25),
            ],
        ),
        (
            p6b,
            vec![(6.6, 6.0), (x46, 6.0), up(p4, p5, p6b), on(p5, p6, 6.6)],
        ),
        (
            p7,
            vec![
                (5.5, 7.5),
                on(p4, p7, 5.5),
                on(p4, p7, x46),
                on(p5, p7, x46),
                up(p5, p7, p6b),
                across(p6b, p7, 7.5),
            ],
        ),
        (
            p8,
            vec![
                (5.5, 7.0),
                on(p4, p8, 5.5),
                up(p4, p8, p9b),
                on(p8, p9, b9),
                across(p8, p9, 7.0),
            ],
        ),
        (
            p9,
            vec![
                (0.0, -0.5),
                across(p0, p9, -0.5),
                on(p0, p9, b9),
                on(p8, p9, b9),
                across(p8, p9, 7.0),
                (0.0, 7.0),
            ],
        ),
        (
            p9b,
            vec![
                on(p0, p9, b9),
                across(p0, p9b, 0.7),
                up(p0b, p3, p9b),
                up(p3, p4, p9b),
                up(p4, p8, p9b),
                on(p8, p9, b9),
            ],
        ),
    ];
    let outline = [
        (0.0, -0.5),
        (11.0, -0.5),
        (11.0, 8.25),
        (6.2, 8.25),
        (6.2, 7.5),
        (5.5, 7.5),
        (5.5, 7.0),
        (0.0, 7.0),
    ];
    let (area, twice) = sum(&faces, &outline);
    assert!((area - 167.727594).abs() < 1e-6, "{area}");
    assert!((twice - 3.368167).abs() < 1e-6, "{twice}");
    covers("mixed roof 3/23/3468", &drawn, area, twice);
}

/// Mixed roof 2/21/472. On `y = 8` the wall `x > 7` is at `3 + 1.5 tan 30 =
/// 3.866` on the wall line and the one west of it at `3.5 + 0.5 tan 60 =
/// 4.366`, on `x = 0` the walls are at 4 and 3.006: both pairs part at an
/// upright step, on `x = 7` and on `y = 5` (`MODEL-008`), and every plane
/// ends on the step at the end of its own wall or where it is level with
/// another. Nothing is roofed twice.
#[test]
fn walls_in_line_at_two_heights_part_at_a_step_on_two_sides_of_a_house() {
    let drawn = mixed(&[
        (0.0, 0.0, 0.0, &[(3.0, 45.0)]),
        (10.0, 0.0, 0.01, &[(4.0, 60.0)]),
        (10.0, 8.0, 1.5, &[(3.0, 30.0)]),
        (7.0, 8.0, 0.5, &[(3.5, 60.0)]),
        (0.0, 8.0, 0.0, &[(4.0, 45.0)]),
        (0.0, 5.0, 0.01, &[(3.0, 30.0)]),
    ]);
    let p0 = north(3.0, 45.0, 0.0);
    let p1 = west(4.0, 60.0, 10.01);
    let p2 = south(3.0, 30.0, 9.5);
    let p3 = south(3.5, 60.0, 8.5);
    let p4 = east(4.0, 45.0, 0.0);
    let p5 = east(3.0, 30.0, -0.01);
    let top = cross(level(p0, p1), level(p0, p2));
    let on = |p, q, x| cross(level(p, q), x_at(x));
    let faces = vec![
        (
            p0,
            vec![
                (-0.01, 0.0),
                (10.01, 0.0),
                on(p0, p1, 10.01),
                top,
                (7.0, top.1),
                on(p0, p5, 7.0),
            ],
        ),
        (p1, vec![on(p0, p1, 10.01), top, on(p1, p2, 10.01)]),
        (
            p2,
            vec![
                (7.0, 9.5),
                (7.0, top.1),
                top,
                on(p1, p2, 10.01),
                (10.01, 9.5),
            ],
        ),
        (
            p3,
            vec![
                (0.0, 8.5),
                on(p3, p4, 0.0),
                cross(level(p3, p4), y_at(5.0)),
                (7.0, 5.0),
                (7.0, 8.5),
            ],
        ),
        (
            p4,
            vec![(0.0, 5.0), cross(level(p3, p4), y_at(5.0)), on(p3, p4, 0.0)],
        ),
        (
            p5,
            vec![(-0.01, 0.0), on(p0, p5, 7.0), (7.0, 5.0), (-0.01, 5.0)],
        ),
    ];
    let outline = [
        (-0.01, 0.0),
        (10.01, 0.0),
        (10.01, 9.5),
        (7.0, 9.5),
        (7.0, 8.5),
        (0.0, 8.5),
        (0.0, 5.0),
        (-0.01, 5.0),
    ];
    let (area, twice) = sum(&faces, &outline);
    assert!((area - 127.288207).abs() < 1e-6, "{area}");
    assert!(twice.abs() < 1e-9, "{twice}");
    covers("mixed roof 2/21/472", &drawn, area, 0.0);
}

/// Mixed roof 3/21/2367. On `y = 8` the wall `x > 6` is at `3.4 + 0.1 tan 60
/// = 3.573` on the wall line and the one west of it, without an overhang, at
/// 3.5; on `x = 0` the walls are at `3.006 + 0.3 tan 30 = 3.179` and 3.297.
/// Both pairs part at an upright step, on `x = 6` and on `y = 6`
/// (`MODEL-008`). Nothing is roofed twice.
#[test]
fn walls_in_line_a_few_centimetres_apart_on_their_line_part_at_a_step() {
    let drawn = mixed(&[
        (0.0, 0.0, 1.5, &[(3.005, 45.0)]),
        (8.0, 0.0, 0.0, &[(3.001, 60.0), (3.401, 70.0)]),
        (8.0, 8.0, 0.5, &[(3.0, 45.0), (3.4, 60.0)]),
        (6.0, 8.0, 0.0, &[(3.5, 60.0)]),
        (0.0, 8.0, 0.3, &[(3.006, 30.0)]),
        (0.0, 6.0, 0.3, &[(2.997, 45.0)]),
    ]);
    let b1 = 8.0 - 0.4 / tan(60.0);
    let p0 = north(3.005, 45.0, -1.5);
    let (p1, p1b) = (west(3.001, 60.0, 8.0), west(3.401, 70.0, b1));
    let (p2, p2b) = (south(3.0, 45.0, 8.5), south(3.4, 60.0, 8.1));
    let p3 = south(3.5, 60.0, 8.0);
    let p4 = east(3.006, 30.0, -0.3);
    let p5 = east(2.997, 45.0, -0.3);
    let on = |p, q, x| cross(level(p, q), x_at(x));
    let across = |p, q, y| cross(level(p, q), y_at(y));
    let top = cross(level(p0, p5), level(p5, p1b));
    let north_top = cross(level(p4, p1b), level(p4, p2b));
    let faces = vec![
        (
            p0,
            vec![
                across(p0, p5, -1.5),
                across(p0, p1, -1.5),
                on(p0, p1, b1),
                top,
            ],
        ),
        (
            p1,
            vec![
                (8.0, -1.5),
                on(p1, p2, 8.0),
                across(p1, p2, 8.1),
                on(p1, p2b, b1),
                on(p0, p1, b1),
                across(p0, p1, -1.5),
            ],
        ),
        (
            p1b,
            vec![
                on(p1, p2b, b1),
                north_top,
                (north_top.0, 6.0),
                (top.0, 6.0),
                top,
                on(p0, p1, b1),
            ],
        ),
        (
            p2,
            vec![
                (6.0, 8.5),
                (8.0, 8.5),
                on(p1, p2, 8.0),
                across(p1, p2, 8.1),
                (6.0, 8.1),
            ],
        ),
        (
            p2b,
            vec![
                (6.0, 8.1),
                on(p2b, p4, 6.0),
                north_top,
                on(p1, p2b, b1),
                across(p1, p2, 8.1),
            ],
        ),
        (p3, vec![(6.0, 8.0), on(p3, p4, 6.0), across(p3, p4, 8.0)]),
        (
            p4,
            vec![
                (-0.3, 6.0),
                (north_top.0, 6.0),
                north_top,
                on(p2b, p4, 6.0),
                on(p3, p4, 6.0),
                across(p3, p4, 8.0),
                (-0.3, 8.0),
            ],
        ),
        (
            p5,
            vec![
                (-0.3, -1.5),
                across(p0, p5, -1.5),
                top,
                (top.0, 6.0),
                (-0.3, 6.0),
            ],
        ),
    ];
    let outline = [
        (-0.3, -1.5),
        (8.0, -1.5),
        (8.0, 8.5),
        (6.0, 8.5),
        (6.0, 8.0),
        (-0.3, 8.0),
    ];
    let (area, twice) = sum(&faces, &outline);
    assert!((area - 131.787453).abs() < 1e-6, "{area}");
    assert!(twice.abs() < 1e-9, "{twice}");
    covers("mixed roof 3/21/2367", &drawn, area, 0.0);
}

/// Mixed roof 3/21/3367, a run of planes behind a wall that reaches past its
/// end (`MODEL-017`). The wall `(1, 0)-(2, 0)` (45 degrees from 3.5, overhang
/// 0.8: `4.3 + y`) goes on past its end `x = 2` over the wing south of it.
/// Behind it stands, from its start to `x = 1.294`, the plane of the west wall
/// (`3.006 + x`): the two are level on `x = 1.294 + y`, a hip whose foot lies
/// behind the wall itself. The run of the two planes reaches past the end, so
/// the west plane goes on in front of the wall too, as the lower of the two,
/// as far as that hip: a triangle of `0.294 x 0.294 / 2 = 0.0432` m² the
/// wall's plane had, at a step of up to 0.294 m on the wall line. At one
/// pitch the area stays, 95.250916 m²; the hip goes on from the wall line by
/// `0.294 sqrt 3 = 0.5092` to `x = 1`, and the shed top of 0.294 m on the wall
/// line goes.
#[test]
fn a_plane_beside_a_walls_own_goes_on_before_it_where_the_run_passes_its_end() {
    let drawn = mixed(&[
        (0.0, 0.0, 0.5, &[(3.006, 45.0)]),
        (1.0, 0.0, 0.8, &[(3.5, 45.0)]),
        (2.0, 0.0, 0.5, &[(3.0, 30.0), (4.2, 70.0)]),
        (2.0, -2.25, 0.0, &[(3.001, 60.0)]),
        (5.0, -2.25, 0.0, &[(3.0, 45.0)]),
        (5.0, 0.0, 0.5, &[(3.506, 45.0)]),
        (6.0, 0.0, 0.5, &[(3.504, 45.0), (3.904, 30.0)]),
        (6.0, 1.0, 0.5, &[(3.004, 45.0)]),
        (6.0, 8.0, 0.0, &[(3.497, 45.0)]),
        (5.0, 8.0, 0.8, &[(3.506, 45.0)]),
        (0.0, 8.0, 1.0, &[(3.0, 45.0)]),
        (0.0, 6.0, 0.0, &[(3.006, 45.0)]),
    ]);
    let own = north(3.5, 45.0, -0.8);
    let beside = east(3.006, 45.0, 0.0);
    // The wing's planes from the west, turning steeper at 4.2, and the east.
    let b = 1.5 + 1.2 / tan(30.0);
    let (w1, w2) = (east(3.0, 30.0, 1.5), east(4.2, 70.0, b));
    let e = west(3.0, 45.0, 5.0);
    let foot = cross(level(own, beside), x_at(1.0));
    let top = cross(level(own, beside), level(own, e));
    assert!((foot.1 + 0.294).abs() < 1e-9 && (top.0 - 2.497).abs() < 1e-9);
    let face = plan(&[
        (1.0, -0.8),
        cross(level(own, w1), y_at(-0.8)),
        cross(level(own, w1), x_at(b)),
        cross(level(own, w2), level(own, e)),
        top,
        foot,
    ]) * 2f64.sqrt();
    assert!((face - 4.301429).abs() < 1e-6, "{face}");
    covers("mixed roof 3/21/3367", &drawn, 95.250916, 1.618236);
    for (hand, walls, sign, wall) in [
        ("drawn", drawn.clone(), 1.0, 1),
        ("mirrored", mirrored(&drawn), -1.0, 10),
    ] {
        let r = tectora_roof::roof(&walls).unwrap();
        let of_wall = r.faces.iter().filter(|f| f.wall == wall);
        let got: f64 = of_wall.map(|f| f.area).sum();
        assert!((got - face).abs() < 1e-6, "{hand}: {got:.6} for {face:.6}");
        let hip = r.lines.iter().any(|l| {
            let near = |p: [f64; 3], q: (f64, f64)| {
                (p[0] - sign * q.0).abs() < 1e-6 && (p[1] - q.1).abs() < 1e-6
            };
            l.kind == LineKind::Hip
                && (near(l.a, foot) && near(l.b, top) || near(l.a, top) && near(l.b, foot))
        });
        assert!(hip, "{hand}: no hip from {foot:?} to {top:?}");
        let shed = r.lines.iter().any(|l| l.kind == LineKind::ShedTop);
        assert!(!shed, "{hand}: a shed top on the wall line");
    }
}

/// Mixed roof 3/21/323, a tie on the wall line (`MODEL-008`). On `y = 0` the
/// wall `(0, 0)-(1, 0)` has no overhang and starts at 3.506 with 30 degrees,
/// from 3.906 with 70; the one in line with it comes in over 0.5 m of
/// overhang from 3.006 with 45 and is at 3.506 there too. The steeper of the
/// two ends on the line, so of the 45 degree plane the overhang is left and the
/// other goes on over all 10 m. (A step on `x = 1` instead of the tie would give
/// 143.204692 m².)
#[test]
fn a_plane_that_comes_in_at_the_height_the_next_wall_starts_at_ends_on_the_line() {
    tied_on_the_line(3.506, 150.930823);
}

/// Mixed roof 3/21/323 with its first wall from `z` on, no lower than the plane
/// in its line on the wall line: that one is caught up at `y0`.
fn tied_on_the_line(z: f64, want: f64) {
    let drawn = mixed(&[
        (0.0, 0.0, 0.0, &[(z, 30.0), (z + 0.4, 70.0)]),
        (1.0, 0.0, 0.5, &[(3.006, 45.0)]),
        (10.0, 0.0, 0.3, &[(3.505, 45.0)]),
        (10.0, 8.0, 0.5, &[(3.5, 60.0)]),
        (0.0, 8.0, 1.5, &[(3.5, 30.0)]),
        (0.0, 6.0, 0.5, &[(2.997, 45.0)]),
    ]);
    let b = 0.4 / tan(30.0);
    let y0 = (z - 3.506) / (tan(45.0) - tan(30.0));
    let (p0, p0b) = (north(z, 30.0, 0.0), north(z + 0.4, 70.0, b));
    let p1 = north(3.006, 45.0, -0.5);
    let p2 = west(3.505, 45.0, 10.3);
    let p3 = south(3.5, 60.0, 8.5);
    let p4 = east(3.5, 30.0, -1.5);
    let p5 = east(2.997, 45.0, -0.5);
    let on = |p, q, x| cross(level(p, q), x_at(x));
    let across = |p, q, y| cross(level(p, q), y_at(y));
    let low = cross(level(p0b, p4), level(p0b, p5));
    let south_top = cross(level(p0b, p4), level(p0b, p2));
    let north_top = cross(level(p3, p4), level(p3, p2));
    let faces = vec![
        (
            p0,
            vec![
                across(p0, p5, 0.0),
                (1.0, 0.0),
                (1.0, y0),
                across(p0, p2, y0),
                across(p0, p2, b),
                across(p0, p5, b),
            ],
        ),
        (
            p0b,
            vec![across(p0, p5, b), across(p0, p2, b), south_top, low],
        ),
        (
            p1,
            vec![
                (1.0, -0.5),
                (10.3, -0.5),
                on(p1, p2, 10.3),
                across(p1, p2, y0),
                (1.0, y0),
            ],
        ),
        (
            p2,
            vec![
                on(p1, p2, 10.3),
                on(p2, p3, 10.3),
                north_top,
                south_top,
                across(p0, p2, b),
                across(p0, p2, y0),
            ],
        ),
        (
            p3,
            vec![(-1.5, 8.5), north_top, on(p2, p3, 10.3), (10.3, 8.5)],
        ),
        (
            p4,
            vec![
                (-1.5, 6.0),
                (low.0, 6.0),
                low,
                south_top,
                north_top,
                (-1.5, 8.5),
            ],
        ),
        (
            p5,
            vec![
                (-0.5, 0.0),
                across(p0, p5, 0.0),
                across(p0, p5, b),
                low,
                (low.0, 6.0),
                (-0.5, 6.0),
            ],
        ),
    ];
    let outline = [
        (-0.5, 0.0),
        (1.0, 0.0),
        (1.0, -0.5),
        (10.3, -0.5),
        (10.3, 8.5),
        (-1.5, 8.5),
        (-1.5, 6.0),
        (-0.5, 6.0),
    ];
    let (area, twice) = sum(&faces, &outline);
    assert!((area - want).abs() < 1e-6, "{area}");
    assert!(twice.abs() < 1e-9, "{twice}");
    has_figures(&format!("mixed roof 3/21/323 from {z}"), &drawn, area, 0.0);
}

/// Mixed roof 2/22/4859, the same tie with the plane that goes on on the
/// shorter wall. On `x = 0` the wall `7 < y < 8` starts at 4 with 30
/// degrees, the one south of it comes in from 3.5 over 0.5 m with 45 and is at
/// 4 there: it is steeper and ends on the line. Every plane but that of 30
/// degrees has 45: the triangle of that one, from `x = 0` to the west end of
/// the ridge, is all that is not `sqrt 2` of its plan. The ridge is where
/// `3.3 + y = 12.01 - y`. (A step on `y = 7` would give 143.702323 m².)
#[test]
fn a_long_plane_that_ends_on_the_line_leaves_the_roof_to_the_short_walls() {
    let drawn = mixed(&[
        (0.0, 0.0, 0.3, &[(3.0, 45.0)]),
        (10.0, 0.0, 0.0, &[(3.5, 45.0)]),
        (10.0, 2.0, 2.5, &[(3.0, 45.0)]),
        (10.0, 8.0, 0.01, &[(4.0, 45.0)]),
        (0.0, 8.0, 0.0, &[(4.0, 30.0)]),
        (0.0, 7.0, 0.5, &[(3.5, 45.0)]),
    ]);
    // Its foot runs from the hip with the south plane, `3.3 + y = 4`, to the
    // north eave line `y = 8.01`, where the north plane is at 4 too.
    let ridge = (12.01 + 3.3) / 2.0;
    let deep = (ridge - 4.0) / tan(30.0);
    let flat = (8.01 - 0.7) * deep / 2.0;
    let all = 0.5 * 7.3 + 10.0 * 8.31 + 2.5 * 6.01;
    let area = (all - flat) * 2f64.sqrt() + flat / cos(30.0);
    assert!((area - 137.926841).abs() < 1e-6, "{area}");
    has_figures("mixed roof 2/22/4859", &drawn, area, 0.0);
}

/// Raised house H/2026/19222: a house `[0, 14.8] x [0, 7.85]` with a wing of
/// 6.65 m on its west and a bay of 38 degrees beside that wing, whose south
/// side is 0.85 m from the house's: the overhangs of 0.8 close the recess
/// between two eaves at 5, and it is filled to its mouth `x = 9.25`
/// (`MODEL-002`, `MODEL-017`). The bay's east wall has its eave at 8, its band
/// goes on over the house as far as the house's ridge. The definition leaves
/// the filled walls to the sweeps, and it is the filled walls they are asked
/// for: on the drawn ones the house's north plane is missing under that band.
///
/// Plan: `16.4 x 9.45 + 10.85 x 3.7 + 8.25 x 0.95`. Twice: the bay's east band
/// over the house's north side `[9.25, 10.05] x [3.925, 8.65]`, and the wing's
/// east band over the bay's north plane from `y = 12.35` to the valley of the
/// two. Of 38 degrees are the bay's north plane and its east plane; what lies
/// round them is worked out from the planes.
#[test]
fn a_filled_recess_beside_a_raised_wall_keeps_the_lower_roof_under_its_band() {
    let rows = [
        (0.0, 0.0, 5.0, 31.0, 0.8),
        (14.8, 0.0, 5.0, 31.0, 0.8),
        (14.8, 7.85, 5.0, 31.0, 0.8),
        (6.65, 7.85, 6.15, 31.0, 0.8),
        (6.65, 8.7, 5.0, 38.0, 0.8),
        (9.25, 8.7, 8.0, 38.0, 0.8),
        (9.25, 11.55, 5.0, 38.0, 0.8),
        (6.65, 11.55, 6.15, 31.0, 0.8),
        (6.65, 12.5, 6.15, 31.0, 0.8),
        (0.0, 12.5, 6.15, 31.0, 0.8),
        (0.0, 7.85, 5.0, 31.0, 0.8),
    ];
    let (a, b) = (tan(31.0), tan(38.0));
    // Eave lines: the house's south at -0.8, its north at 8.65, the bay's north
    // at 12.35 and east at 10.05, the wing's east at 7.45.
    let once = 16.4 * 9.45 + 10.85 * 3.7 + 8.25 * 0.95;
    let ridge = (8.65 - 0.8) / 2.0;
    let valley = |x: f64| 12.35 - (1.15 + (7.45 - x) * a) / b;
    let twice = 0.8 * (8.65 - ridge) + 0.8 * (12.35 - (valley(6.65) + valley(7.45)) / 2.0);
    // The bay's east plane: from its eave at 8 up to where it meets the house's
    // south plane and the bay's north one, on the hip of those two.
    let (low, high) = (-0.8 + 3.0 / a, 12.35 - 3.0 / b);
    let run = (high - low) / (1.0 / a + 1.0 / b);
    let tip = (10.05 - run / b, low + run / a);
    let east = plan(&[(10.05, low), (10.05, high), tip]);
    // The bay's north plane, down to the step over the wing on `y = 7.85`.
    let top = (12.35 - 7.85) * b;
    let hip = {
        // Level with the house's south and west planes, `y = x`.
        let y = (12.35 * b + 0.8 * -a) / (a + b);
        (y, y)
    };
    let north = plan(&[
        (10.05, 12.35),
        (10.05, high),
        tip,
        hip,
        (-0.8 + top / a, 7.85),
        (7.45 - (top - 1.15) / a, 7.85),
        (6.65, valley(6.65)),
        (6.65, 12.35),
    ]);
    let steep = east + north;
    let area = (once + twice - steep) / cos(31.0) + steep / cos(38.0);
    assert!((twice - 5.203648).abs() < 1e-6 && (area - 245.566231).abs() < 1e-6);
    has_figures("raised house 19222", &house(&rows), area, twice);
}

/// A flatter plane a millimetre above the steeper one in its line on the wall
/// line catches it up behind the line, and from there on the roof is the tie's
/// (`MODEL-008`), round the corner beyond the steeper wall too: in front of the
/// east wall the caught-up plane has no more than the few millimetres it has
/// behind it. Gone on round the corner it stood up to 0.34 m over the roof just
/// inside, and the roofs had 65.596764, 55.831557 and 150.951083 m².
///
/// A house `8 x 5`: on `y = 0` the west half without overhang from 3.001 with
/// 20 degrees, the east half over 0.5 m to 3 on the line with 35; the other
/// walls with 45 to 3.7 on their lines. The two planes are level at `y0 = 0.001
/// / (tan 35 - tan 20)`, 3 mm behind the line. Under an east overhang of 1.5 m
/// the hip leaves the roof through the south eave line, under one of 0.3 m
/// through the east one. The third is mixed roof 3/21/323 a millimetre above its
/// tie, 4.8 cm² of roof more than there.
#[test]
fn a_plane_caught_up_behind_the_line_keeps_no_strip_round_the_corner() {
    for (overhang, want) in [(1.5, 65.429825), (0.3, 55.718885)] {
        let drawn = mixed(&[
            (0.0, 0.0, 0.0, &[(3.001, 20.0)]),
            (4.0, 0.0, 0.5, &[(3.0 - 0.5 * tan(35.0), 35.0)]),
            (8.0, 0.0, overhang, &[(3.7 - overhang, 45.0)]),
            (8.0, 5.0, 0.3, &[(3.4, 45.0)]),
            (0.0, 5.0, 0.3, &[(3.4, 45.0)]),
        ]);
        let (e, y0) = (8.0 + overhang, 0.001 / (tan(35.0) - tan(20.0)));
        let (p0, p1) = (north(3.001, 20.0, 0.0), north(3.0, 35.0, 0.0));
        let (p2, p3) = (west(3.7, 45.0, 8.0), south(3.7, 45.0, 5.0));
        let p4 = east(3.7, 45.0, 0.0);
        let on = |p, q, x| cross(level(p, q), x_at(x));
        let across = |p, q, y| cross(level(p, q), y_at(y));
        let east_top = cross(level(p0, p2), level(p0, p3));
        let west_top = cross(level(p0, p4), level(p0, p3));
        // From the south eave line round to the top of the hip.
        let (of_p1, of_p0, of_p2) = if overhang > 1.0 {
            let (foot, turn) = (across(p1, p2, -0.5), across(p1, p2, y0));
            (vec![foot, turn], vec![turn], vec![turn, foot, (e, -0.5)])
        } else {
            let foot = on(p0, p2, e);
            (vec![(e, -0.5), (e, y0)], vec![(e, y0), foot], vec![foot])
        };
        let faces = vec![
            (
                p0,
                [
                    vec![(-0.3, 0.0), (4.0, 0.0), (4.0, y0)],
                    of_p0,
                    vec![east_top, west_top, on(p0, p4, -0.3)],
                ]
                .concat(),
            ),
            (p1, [vec![(4.0, y0), (4.0, -0.5)], of_p1].concat()),
            (
                p2,
                [of_p2, vec![(e, 5.3), across(p2, p3, 5.3), east_top]].concat(),
            ),
            (
                p3,
                vec![across(p2, p3, 5.3), across(p3, p4, 5.3), west_top, east_top],
            ),
            (p4, vec![on(p0, p4, -0.3), west_top, (-0.3, 5.3)]),
        ];
        let outline = [
            (-0.3, 0.0),
            (4.0, 0.0),
            (4.0, -0.5),
            (e, -0.5),
            (e, 5.3),
            (-0.3, 5.3),
        ];
        let (area, twice) = sum(&faces, &outline);
        assert!((area - want).abs() < 1e-6, "{area}");
        assert!(twice.abs() < 1e-9, "{twice}");
        covers(&format!("east overhang {overhang}"), &drawn, area, 0.0);
    }
    tied_on_the_line(3.507, 150.931307);
}

/// Mixed roof 3/22/2116. On the south the steep plane of the wall without overhang
/// (45 degrees from 3.505) is caught up 0.17 m behind the line by the one beside it
/// (30 degrees from 3.0, 1 m of overhang); in front of the east wall, whose own
/// plane is above the roof on its wall line, the caught-up plane ends there, the
/// other goes on, and the north plane comes round the other corner. Of those two the
/// lower is the roof, as far as the ridge and no farther: 69.461747 m².
#[test]
fn a_plane_going_on_round_the_corner_ends_at_the_one_from_the_other_corner() {
    let drawn = mixed(&[
        (0.0, 0.0, 1.0, &[(3.0, 30.0)]),
        (1.0, 0.0, 0.0, &[(3.505, 45.0)]),
        (6.0, 0.0, 1.5, &[(3.0, 60.0)]),
        (6.0, 6.0, 0.0, &[(3.006, 45.0)]),
        (0.0, 6.0, 0.8, &[(3.5, 30.0), (4.3, 60.0)]),
    ]);
    let k = -0.8 + 0.8 / tan(30.0);
    let (p0, p1) = (north(3.0, 30.0, -1.0), north(3.505, 45.0, 0.0));
    let (p2, p3) = (west(3.0, 60.0, 7.5), south(3.006, 45.0, 6.0));
    let (p4, p5) = (east(3.5, 30.0, -0.8), east(4.3, 60.0, k));
    let on = |p, q, x| cross(level(p, q), x_at(x));
    let across = |p, q, y| cross(level(p, q), y_at(y));
    let up = on(p0, p1, 0.0).1;
    let (te, tw) = (
        cross(level(p0, p2), level(p0, p3)),
        cross(level(p0, p5), level(p0, p3)),
    );
    let faces = vec![
        (
            p0,
            vec![
                (1.0, -1.0),
                (1.0, up),
                across(p0, p2, up),
                te,
                tw,
                on(p0, p4, k),
                on(p0, p4, -0.8),
                (-0.8, -1.0),
            ],
        ),
        (
            p1,
            vec![
                across(p1, p2, 0.0),
                across(p0, p2, up),
                (1.0, up),
                (1.0, 0.0),
            ],
        ),
        (
            p2,
            vec![
                (7.5, 6.0),
                across(p2, p3, 6.0),
                te,
                across(p0, p2, up),
                across(p1, p2, 0.0),
                (7.5, 0.0),
            ],
        ),
        (
            p3,
            vec![
                (-0.8, 6.0),
                on(p3, p4, -0.8),
                on(p3, p4, k),
                tw,
                te,
                across(p2, p3, 6.0),
            ],
        ),
        (
            p4,
            vec![
                on(p0, p4, -0.8),
                on(p0, p4, k),
                on(p3, p4, k),
                on(p3, p4, -0.8),
            ],
        ),
        (p5, vec![on(p0, p4, k), tw, on(p3, p4, k)]),
    ];
    let outline = [
        (-0.8, -1.0),
        (1.0, -1.0),
        (1.0, 0.0),
        (7.5, 0.0),
        (7.5, 6.0),
        (-0.8, 6.0),
    ];
    let (area, twice) = sum(&faces, &outline);
    assert!((area - 69.461747).abs() < 1e-6 && twice.abs() < 1e-9);
    has_figures("mixed roof 3/22/2116", &drawn, area, twice);
}

/// Raised mixed roof P/3/21/187. On the west the plane of the northern wall (45
/// degrees) is caught up behind the line by the southern wall's (30 degrees, then 60),
/// which is the roof from there on, also where its upper part is above the
/// caught-up plane carried on. Round the north corner the same planes go on, and the
/// north plane has its eave as far as its hip with them: no piece of its overhang
/// is left to the plane that ended (0.4899 m² were missing): 101.927986 m².
#[test]
fn a_caught_up_plane_takes_nothing_from_the_overhang_round_the_corner() {
    let drawn = mixed(&[
        (0.0, 0.0, 0.5, &[(3.004, 45.0)]),
        (2.0, 0.0, 0.0, &[(3.501, 60.0)]),
        (10.0, 0.0, 0.5, &[(3.004, 30.0)]),
        (10.0, 6.0, 0.5, &[(6.504, 30.0)]),
        (0.0, 6.0, 0.8, &[(3.006, 45.0)]),
        (0.0, 3.0, 1.5, &[(2.997, 30.0), (4.197, 60.0)]),
    ]);
    let k = -1.5 + 1.2 / tan(30.0);
    let (p0, p1) = (north(3.004, 45.0, -0.5), north(3.501, 60.0, 0.0));
    let (p2, p3) = (west(3.004, 30.0, 10.5), south(6.504, 30.0, 6.5));
    let p4 = east(3.006, 45.0, -0.8);
    let (low, high) = (east(2.997, 30.0, -1.5), east(4.197, 60.0, k));
    let on = |p, q, x| cross(level(p, q), x_at(x));
    let across = |p, q, y| cross(level(p, q), y_at(y));
    let up = on(p0, p1, 0.0).1;
    let caught = across(p4, low, 0.0).0;
    let (south_top, north_top) = (
        cross(level(p0, p2), level(p0, high)),
        cross(level(p3, p2), level(p3, high)),
    );
    let faces = vec![
        (
            p0,
            vec![
                (2.0, -0.5),
                (2.0, up),
                across(p0, p2, up),
                south_top,
                on(p0, low, k),
                across(p0, low, -0.5),
            ],
        ),
        (
            p1,
            vec![
                across(p1, p2, 0.0),
                across(p0, p2, up),
                (2.0, up),
                (2.0, 0.0),
            ],
        ),
        (
            p2,
            vec![
                across(p2, p3, 6.5),
                north_top,
                south_top,
                across(p0, p2, up),
                across(p1, p2, 0.0),
                (10.5, 0.0),
                (10.5, 6.5),
            ],
        ),
        (
            p3,
            vec![across(p3, high, 6.5), north_top, across(p2, p3, 6.5)],
        ),
        (
            p4,
            vec![(-0.8, 3.0), (caught, 3.0), (caught, 6.5), (-0.8, 6.5)],
        ),
        (
            low,
            vec![
                across(p0, low, -0.5),
                on(p0, low, k),
                (k, 6.5),
                (caught, 6.5),
                (caught, 3.0),
                (-1.5, 3.0),
                (-1.5, -0.5),
            ],
        ),
        (
            high,
            vec![
                on(p0, low, k),
                south_top,
                north_top,
                across(p3, high, 6.5),
                (k, 6.5),
            ],
        ),
    ];
    let outline = [
        (-1.5, -0.5),
        (2.0, -0.5),
        (2.0, 0.0),
        (10.5, 0.0),
        (10.5, 6.5),
        (-0.8, 6.5),
        (-0.8, 3.0),
        (-1.5, 3.0),
    ];
    let (area, twice) = sum(&faces, &outline);
    assert!((area - 101.927986).abs() < 1e-6 && twice.abs() < 1e-9);
    covers("raised mixed roof P/3/21/187", &drawn, area, twice);
}

/// Three walls in line, 3 m each, on the front of a house `9 x 5` whose other
/// walls have 45 degrees: 50 degrees coming in to 3 m over 0.5 m of overhang, 35
/// degrees without overhang 1.8 um up, and 20 degrees coming in 0.9 um up. The
/// third is within `SURFACE_EPS` of the lowest and at one height with it; the
/// middle one is not. It is flatter than the first and over it, so it catches it
/// up on the line (`MODEL-008`), and it stands behind the third, a step between
/// them: 35 degrees behind the first 6 m, 20 behind the last 3. Taken pair by
/// pair from the other hand the middle wall came down to the third and with it to
/// the first, 63.622085 m².
#[test]
fn walls_in_line_are_levelled_with_the_lowest_of_them_on_either_hand() {
    let from = |pitch: f64, up: f64| 3.0 + up - 0.5 * tan(pitch);
    let drawn = mixed(&[
        (0.0, 0.0, 0.5, &[(from(50.0, 0.0), 50.0)]),
        (3.0, 0.0, 0.0, &[(3.0 + 1.8e-6, 35.0)]),
        (6.0, 0.0, 0.5, &[(from(20.0, 0.9e-6), 20.0)]),
        (9.0, 0.0, 0.3, &[(3.4, 45.0)]),
        (9.0, 5.0, 0.3, &[(3.4, 45.0)]),
        (0.0, 5.0, 0.3, &[(3.4, 45.0)]),
    ]);
    let (p0, p1, p2) = (
        north(3.0, 50.0, 0.0),
        north(3.0, 35.0, 0.0),
        north(3.0, 20.0, 0.0),
    );
    let (pe, pn, pw) = (
        west(3.7, 45.0, 9.0),
        south(3.7, 45.0, 5.0),
        east(3.7, 45.0, 0.0),
    );
    let on = |p, q, x| cross(level(p, q), x_at(x));
    let west_top = cross(level(p1, pw), level(p1, pn));
    let east_top = cross(level(p2, pe), level(p2, pn));
    let faces = vec![
        (p0, vec![(-0.3, -0.5), (3.0, -0.5), (3.0, 0.0), (-0.3, 0.0)]),
        (
            p1,
            vec![
                (-0.3, 0.0),
                (6.0, 0.0),
                on(p1, pn, 6.0),
                west_top,
                on(p1, pw, -0.3),
            ],
        ),
        (
            p2,
            vec![
                (6.0, -0.5),
                (9.3, -0.5),
                on(p2, pe, 9.3),
                east_top,
                on(p2, pn, 6.0),
            ],
        ),
        (pe, vec![on(p2, pe, 9.3), (9.3, 5.3), east_top]),
        (pw, vec![on(p1, pw, -0.3), west_top, (-0.3, 5.3)]),
        (
            pn,
            vec![
                (9.3, 5.3),
                (-0.3, 5.3),
                west_top,
                on(p1, pn, 6.0),
                on(p2, pn, 6.0),
                east_top,
            ],
        ),
    ];
    let outline = [
        (-0.3, -0.5),
        (3.0, -0.5),
        (3.0, 0.0),
        (6.0, 0.0),
        (6.0, -0.5),
        (9.3, -0.5),
        (9.3, 5.3),
        (-0.3, 5.3),
    ];
    let (hand, twice) = sum(&faces, &outline);
    assert!(
        (hand - 68.493363).abs() < 1e-6 && twice.abs() < 1e-9,
        "{hand} {twice}"
    );
    for w in [drawn.clone(), mirrored(&drawn)] {
        for k in 0..w.len() {
            let mut w = w.clone();
            w.rotate_left(k);
            let area = tectora_roof::roof(&w).unwrap().area();
            // 1.8 um of height moves it by some 7e-6 m².
            assert!((area - hand).abs() < 1e-5, "start {k}: {area} {hand}");
        }
    }
}

/// Raised mixed roof P/3/22/4810. A house with 30 degrees on the south has on the
/// east side a bay 0.4 m deep, `(8, 0.5)-(8.4, 2.5)`, whose front is raised above
/// the roof and has no plane, and beyond it 1 m of wall with 60 degrees from
/// 3.506 at `x = 8.5`. The house's south plane passes over the bay between the two
/// valleys and goes on behind the wall line beyond it as far as its hip with that
/// steep plane. Its band ends there: past the steep plane's eave line it had
/// hung on over the bay's north plane, higher than the steep plane would be
/// there, with nothing under or beside it: 0.1235 m² of plan, 120.805916 m².
#[test]
fn a_band_does_not_go_on_beyond_the_eave_of_the_plane_beside_it() {
    let drawn = mixed(&[
        (0.0, 0.0, 0.5, &[(3.0, 30.0)]),
        (8.0, 0.0, 1.0, &[(3.5, 60.0)]),
        (8.0, 0.5, 0.5, &[(3.001, 45.0), (4.201, 60.0)]),
        (8.4, 0.5, 0.8, &[(6.5, 45.0), (7.3, 30.0)]),
        (8.4, 2.5, 0.0, &[(3.006, 30.0)]),
        (8.0, 2.5, 0.5, &[(3.506, 60.0)]),
        (8.0, 3.5, 0.8, &[(3.0, 45.0)]),
        (8.0, 8.0, 0.5, &[(3.501, 60.0)]),
        (0.0, 8.0, 0.8, &[(3.505, 45.0)]),
    ]);
    let p0 = north(3.0, 30.0, -0.5);
    let p1 = west(3.5, 60.0, 9.0);
    let (p2, p4) = (north(3.001, 45.0, 0.0), south(3.006, 30.0, 2.5));
    let (p5, p6) = (west(3.506, 60.0, 8.5), west(3.0, 45.0, 8.8));
    let (p7, p8) = (south(3.501, 60.0, 8.5), east(3.505, 45.0, -0.8));
    let on = |p, q, x| cross(level(p, q), x_at(x));
    let across = |p, q, y| cross(level(p, q), y_at(y));
    // The two valleys on the bay are level lines.
    let (low, high) = (on(p0, p2, 0.0).1, on(p0, p4, 0.0).1);
    let east_top = cross(level(p0, p6), level(p0, p7));
    let west_top = cross(level(p0, p8), level(p0, p7));
    let faces = vec![
        (
            p0,
            vec![
                (-0.8, -0.5),
                (9.0, -0.5),
                on(p0, p1, 9.0),
                across(p0, p1, low),
                (9.2, low),
                (9.2, high),
                across(p0, p5, high),
                across(p0, p5, 3.5),
                across(p0, p6, 3.5),
                east_top,
                west_top,
                on(p0, p8, -0.8),
            ],
        ),
        (
            p1,
            vec![on(p0, p1, 9.0), on(p1, p2, 9.0), across(p0, p1, low)],
        ),
        (p2, vec![(8.0, 0.0), (9.2, 0.0), (9.2, low), (8.0, low)]),
        (p4, vec![(8.0, high), (9.2, high), (9.2, 2.5), (8.0, 2.5)]),
        (
            p5,
            vec![
                across(p0, p5, high),
                on(p4, p5, 8.5),
                (8.5, 3.5),
                across(p0, p5, 3.5),
            ],
        ),
        (
            p6,
            vec![
                (8.8, 3.5),
                (8.8, 8.5),
                across(p6, p7, 8.5),
                east_top,
                across(p0, p6, 3.5),
            ],
        ),
        (
            p7,
            vec![
                across(p6, p7, 8.5),
                (-0.8, 8.5),
                on(p7, p8, -0.8),
                west_top,
                east_top,
            ],
        ),
        (p8, vec![on(p0, p8, -0.8), west_top, on(p7, p8, -0.8)]),
    ];
    let outline = [
        (-0.8, -0.5),
        (9.0, -0.5),
        (9.0, 0.0),
        (9.2, 0.0),
        (9.2, 2.5),
        (8.5, 2.5),
        (8.5, 3.5),
        (8.8, 3.5),
        (8.8, 8.5),
        (-0.8, 8.5),
    ];
    let (area, twice) = sum(&faces, &outline);
    assert!((area - 120.663306).abs() < 1e-6, "{area}");
    assert!((twice - 1.352630).abs() < 1e-6, "{twice}");
    has_figures("raised mixed roof P/3/22/4810", &drawn, area, twice);
}

/// A house `9 x 5` whose south side is three walls of 3 m in line, `front` their
/// eave, pitch and overhang, the other walls 45 degrees from 3.4 with 0.3 m. The
/// plane of the first wall and that of the third are at 3.0 on the wall line; the
/// wall between them starts higher and stands upright there. So the two are no
/// neighbours, and the third takes nothing from the first beyond the wall between
/// (MODEL-008): the middle plane, the flatter, catches the first one up at `yc`
/// behind the line and goes on over both walls, and the third, lower and flatter
/// from the start, keeps its own 3 m beside a step on `x = 6`.
fn over_a_wall_between(front: [(f64, f64, f64); 3], want: f64) {
    let [w0, w1, w2] = front;
    let drawn = house(&[
        (0.0, 0.0, w0.0, w0.1, w0.2),
        (3.0, 0.0, w1.0, w1.1, w1.2),
        (6.0, 0.0, w2.0, w2.1, w2.2),
        (9.0, 0.0, 3.4, 45.0, 0.3),
        (9.0, 5.0, 3.4, 45.0, 0.3),
        (0.0, 5.0, 3.4, 45.0, 0.3),
    ]);
    let [p0, p1, p2] = front.map(|(z, pitch, over)| north(z, pitch, -over));
    let (pe, pn, pw) = (
        west(3.4, 45.0, 9.3),
        south(3.4, 45.0, 5.3),
        east(3.4, 45.0, -0.3),
    );
    let on = |p, q, x| cross(level(p, q), x_at(x));
    let yc = on(p0, p1, 0.0).1;
    // The first plane reaches the west one before it is caught up, or not.
    let hip = on(p0, pw, -0.3);
    let (own, from) = if hip.1 < yc {
        (vec![hip], cross(level(p0, pw), y_at(yc)))
    } else {
        (vec![], (-0.3, yc))
    };
    let west_top = cross(level(p1, pw), level(p1, pn));
    let east_top = cross(level(p2, pe), level(p2, pn));
    let onto_west = if own.is_empty() {
        on(p1, pw, -0.3)
    } else {
        from
    };
    let mut first = vec![(-0.3, -w0.2), (3.0, -w0.2), (3.0, yc), from];
    first.extend(&own);
    let mut west_side = own.clone();
    west_side.extend([onto_west, west_top, (-0.3, 5.3)]);
    let middle = vec![
        from,
        (3.0, yc),
        (3.0, 0.0),
        (6.0, 0.0),
        on(p1, pn, 6.0),
        west_top,
        onto_west,
    ];
    let third = vec![
        (6.0, -w2.2),
        (9.3, -w2.2),
        on(p2, pe, 9.3),
        east_top,
        on(p2, pn, 6.0),
    ];
    let north_side = vec![
        (9.3, 5.3),
        (-0.3, 5.3),
        west_top,
        on(p1, pn, 6.0),
        on(p2, pn, 6.0),
        east_top,
    ];
    let faces = [
        (p0, first),
        (p1, middle),
        (p2, third),
        (pe, vec![on(p2, pe, 9.3), (9.3, 5.3), east_top]),
        (pn, north_side),
        (pw, west_side),
    ];
    let outline = [
        (-0.3, -w0.2),
        (3.0, -w0.2),
        (3.0, 0.0),
        (6.0, 0.0),
        (6.0, -w2.2),
        (9.3, -w2.2),
        (9.3, 5.3),
        (-0.3, 5.3),
    ];
    let (area, twice) = sum(&faces, &outline);
    assert!(
        (area - want).abs() < 1e-6 && twice.abs() < 1e-9,
        "{area} {twice}"
    );
    has_figures("three walls in line", &drawn, area, 0.0);
}

/// MODEL-008: planes at one height on the wall line are settled together only
/// with their neighbours, not across a wall that stands upright between them. The
/// flatter one had gone on over the first wall's 3 m too: 63.965529 m² for
/// 67.128535, and 65.887333 for 68.499927.
#[test]
fn a_plane_does_not_go_on_beyond_a_wall_that_stands_between() {
    over_a_wall_between(
        [(2.5, 45.0, 0.5), (3.2, 35.0, 0.0), (3.0, 20.0, 0.0)],
        67.128535,
    );
    over_a_wall_between(
        [(2.5, 45.0, 0.5), (3.01, 35.0, 0.0), (3.0, 20.0, 0.0)],
        66.535607,
    );
    let came = |pitch: f64| 3.0 - 0.5 * tan(pitch);
    over_a_wall_between(
        [
            (came(50.0), 50.0, 0.5),
            (3.002, 35.0, 0.0),
            (came(20.0), 20.0, 0.5),
        ],
        68.499927,
    );
}

/// MODEL-008: planes within `SURFACE_EPS` of one height on the wall line are the
/// tie, whichever construction answers, and just below it the step is the roof. The
/// sweeps had kept the tie to 0.1 µm only and gave the step from there on. Mixed
/// roof 3/21/323 (above, 150.930823 m² by hand at the tie and 143.204692 with the
/// step), and a house `8 x 5` with 20 degrees from 3 beside 35 degrees that come in
/// at 3 over half a metre: the 35 degree plane ends on the line and the 20 degree
/// one goes on, 65.423464 m² by hand, or both keep their own beside a step on
/// `x = 4`, 68.899294. So with the 20 degrees over the same half metre, 1.4634 m²
/// more, which has the tie on the wall line of two planes that both come in there.
#[test]
fn a_tie_on_the_wall_line_holds_within_a_micrometre_on_either_side() {
    let two = |off: f64, over: f64| {
        house(&[
            (0.0, 0.0, 3.0 + off - over * tan(20.0), 20.0, over),
            (4.0, 0.0, 3.0 - 0.5 * tan(35.0), 35.0, 0.5),
            (8.0, 0.0, 2.2, 45.0, 1.5),
            (8.0, 5.0, 3.4, 45.0, 0.3),
            (0.0, 5.0, 3.4, 45.0, 0.3),
        ])
    };
    let mixed_323 = |off: f64| {
        mixed(&[
            (0.0, 0.0, 0.0, &[(3.506 + off, 30.0), (3.906, 70.0)]),
            (1.0, 0.0, 0.5, &[(3.006, 45.0)]),
            (10.0, 0.0, 0.3, &[(3.505, 45.0)]),
            (10.0, 8.0, 0.5, &[(3.5, 60.0)]),
            (0.0, 8.0, 1.5, &[(3.5, 30.0)]),
            (0.0, 6.0, 0.5, &[(2.997, 45.0)]),
        ])
    };
    let near = |name: String, drawn: &[Wall], want: f64| {
        for w in [drawn.to_vec(), mirrored(drawn)] {
            for k in 0..w.len() {
                let mut w = w.clone();
                w.rotate_left(k);
                let area = tectora_roof::roof(&w).unwrap().area();
                assert!((area - want).abs() < 2e-5, "{name}, start {k}: {area}");
            }
        }
    };
    let strip = 4.3 * 0.5 / cos(20.0);
    for off in [-9e-7, -5e-7, -2e-7, -5e-8, 0.0, 2e-7, 5e-7, 9e-7, 1.1e-6] {
        near(format!("house {off}"), &two(off, 0.0), 65.423464);
        near(format!("both {off}"), &two(off, 0.5), 65.423464 + strip);
        near(format!("3/21/323 {off}"), &mixed_323(off), 150.930823);
    }
    near("house, below".into(), &two(-1.1e-6, 0.0), 68.899294);
    near("both, below".into(), &two(-1.1e-6, 0.5), 68.899294 + strip);
    near("3/21/323, below".into(), &mixed_323(-1.1e-6), 143.204692);
}

/// Asserts that `roof` has the area `want` to 1e-5 m² from every start, as drawn,
/// turned and mirrored.
fn area_in_every_pose(name: &str, drawn: &[Wall], want: f64) {
    let (s, c) = 37f64.to_radians().sin_cos();
    let at = |p: V2| V2::new(c * p.x - s * p.y + 3.7, s * p.x + c * p.y - 2.1);
    let turned = |w: &Wall| {
        let mut x = w.clone();
        (x.a, x.b) = (at(w.a), at(w.b));
        x
    };
    let turned: Vec<Wall> = drawn.iter().map(turned).collect();
    for (pose, w) in [
        ("drawn", drawn.to_vec()),
        ("mirrored", mirrored(drawn)),
        ("turned", turned.clone()),
        ("turned and mirrored", mirrored(&turned)),
    ] {
        for k in 0..w.len() {
            let mut w = w.clone();
            w.rotate_left(k);
            match tectora_roof::roof(&w) {
                Ok(r) => assert!(
                    (r.area() - want).abs() < 1e-5,
                    "{name}, {pose}, start {k}: {} want {want}",
                    r.area()
                ),
                Err(e) => panic!("{name}, {pose}, start {k}: {e:?}"),
            }
        }
    }
}

/// MODEL-008: with hips the tie begins at `SURFACE_EPS` as with gables, whichever
/// construction answers (math review own-core-96, MATH-005). A house `12 x 8` of 40
/// degrees from 3 over half a metre whose south side has 25 degrees from `x = 6`
/// on, its plane `off` from the other's height on the wall line. On the tie the 25
/// degrees go on over the first half, 142.614633 m² by hand: the strip in front
/// of the wall line of each its own, behind it the lowest of the 25 degrees and the
/// three hips. Below it each keeps its own half beside a step on `x = 6`,
/// 147.363582; above it the 25 degrees are caught up micrometres behind the line
/// and go on there as on the tie. From 1.0 to 1.4 um below the tie the
/// definition's roof failed on a crack of 2.7 um at the corner where the two
/// wall lines meet, and the sweep's roof of the tie was given, 142.614625.
#[test]
fn a_tie_with_hips_begins_at_a_micrometre_on_either_side() {
    let hips = |off: f64| {
        house(&[
            (0.0, 0.0, 3.0, 40.0, 0.5),
            (
                6.0,
                0.0,
                3.0 + 0.5 * (tan(40.0) - tan(25.0)) + off,
                25.0,
                0.5,
            ),
            (12.0, 0.0, 3.0, 40.0, 0.5),
            (12.0, 8.0, 3.0, 40.0, 0.5),
            (0.0, 8.0, 3.0, 40.0, 0.5),
        ])
    };
    for off in [-1.5e-6, -1.3e-6, -1.1e-6] {
        area_in_every_pose(&format!("hips {off}"), &hips(off), 147.363582);
        assert!(roof_with(&hips(off), Path::Direct).is_ok(), "{off}");
    }
    for off in [-0.9e-6, 0.0, 0.9e-6, 1.1e-6, 1.3e-6, 1.5e-6] {
        area_in_every_pose(&format!("hips {off}"), &hips(off), 142.614633);
    }
}

/// MODEL-008: heights on the wall line are grouped from the lowest up, whatever the
/// overhangs and so the eaves (math review own-core-96, MATH-004). A house `9 x 5`
/// whose south side is three walls of 3 m, 50, 20 and 45 degrees, their planes on
/// the wall line at 3, 0.7 um above and 1.4 um above. The first two are at one
/// height, where the 20 degrees go on over both, and the third has its own plane
/// beside a step on `x = 6`: by hand 68.035174 m² with the overhangs 0, 0.3 and
/// 0.8 and 68.408761 with 0.8, 0.3 and 0. Asked by the eaves from the lowest up,
/// the 20 degrees came up to the 45 degrees first and went on over all three,
/// 63.812261 with the one order of the overhangs and not with the other.
#[test]
fn heights_on_the_wall_line_are_grouped_from_the_lowest_up_whatever_the_eaves() {
    let three = |over: [f64; 3], tops: [f64; 3]| {
        let at = |k: usize, pitch: f64| {
            let z = 3.0 + tops[k] - over[k] * tan(pitch);
            (3.0 * k as f64, 0.0, z, pitch, over[k])
        };
        house(&[
            at(0, 50.0),
            at(1, 20.0),
            at(2, 45.0),
            (9.0, 0.0, 3.4, 45.0, 0.3),
            (9.0, 5.0, 3.4, 45.0, 0.3),
            (0.0, 5.0, 3.4, 45.0, 0.3),
        ])
    };
    for tops in [[0.0, 0.7e-6, 1.4e-6], [0.0, 0.0, 1.4e-6]] {
        let named = |over: &str| format!("{over}, tops {tops:?}");
        area_in_every_pose(
            &named("0, 0.3, 0.8"),
            &three([0.0, 0.3, 0.8], tops),
            68.035174,
        );
        area_in_every_pose(
            &named("0.8, 0.3, 0"),
            &three([0.8, 0.3, 0.0], tops),
            68.408761,
        );
    }
}
