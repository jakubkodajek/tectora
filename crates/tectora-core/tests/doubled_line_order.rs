//! `GEO-010`: the warning `doubled_line` tells what lies on the roof, not in
//! which order the buildings stand in the job.

mod support;
use support::buildings::*;
use support::*;
use tectora_core::RoofPart;
use tectora_core::check::WarningKind;

/// The doubled length told on each building, m.
fn doubled(roof: &Roof) -> Vec<f64> {
    (roof.geos.iter())
        .map(|g| {
            (g.warnings.iter())
                .filter(|w| w.kind == WarningKind::DoubledLine)
                .map(|w| w.value)
                .sum::<f64>()
                // An empty sum is -0.0.
                + 0.0
        })
        .collect()
}

fn house() -> RoofPart {
    gable("House", 0.0, 0.0, 10.0, 8.0, 40.0, 3.0)
}

/// A low hipped box whose far corners come 3 cm out of the house's back
/// slope: the valley of 6 cm and the hip of 8 cm on either side of it meet in
/// a point, 21 degrees apart, and at that size lie within 2.5 cm of each
/// other. They are two lines and nothing is counted twice; the warning came
/// with the box listed first alone (CORE-MATH-R1-05).
#[test]
fn a_box_in_a_house_counts_no_line_twice_whichever_is_listed_first() {
    let small = block("Box", 2.6, 5.0, 1.5, 2.0, [(20.0, 4.2, 0.1); 4]);
    let first = calc(&job(vec![house(), small.clone()]));
    let last = calc(&job(vec![small, house()]));
    // The figures: the house's own lines whole, and the box adds its eave
    // out of the slope, a break, two hips and two valleys.
    let alone = calc(&job(vec![house()]));
    for roof in [&first, &last] {
        for code in ["F", "OL", "OR"] {
            near(code, roof.line(code), alone.line(code), 1e-9);
        }
        near("G", roof.line("G"), 0.155275, 1e-6);
        near("K", roof.line("K"), 0.122194, 1e-6);
    }
    assert_eq!(doubled(&first), [0.0, 0.0]);
    assert_eq!(doubled(&last), [0.0, 0.0]);
}

/// The next number under `n` of a fixed sequence.
fn draw(seed: &mut u64, n: u64) -> usize {
    *seed = seed
        .wrapping_mul(6_364_136_223_846_793_005)
        .wrapping_add(1_442_695_040_888_963_407);
    ((*seed >> 33) % n) as usize
}

/// Houses with one or two smaller buildings in or at them, in every order: each
/// building is told the same.
#[test]
fn the_order_of_the_buildings_changes_no_doubled_line() {
    let mut seed = 12345;
    let mut told = 0;
    for case in 0..700 {
        let mut parts = vec![house()];
        for name in ["B", "C"].iter().take(1 + case % 2) {
            let w = [0.3, 0.5, 1.0, 2.0, 3.0][draw(&mut seed, 5)];
            let d = [0.3, 0.5, 1.0, 1.5, 2.0][draw(&mut seed, 5)];
            let x = draw(&mut seed, 100) as f64 / 10.0;
            let y = draw(&mut seed, 80) as f64 / 10.0;
            let over = [0.0, 0.1, 0.3, 0.5][draw(&mut seed, 4)];
            let pitch = [5.0, 20.0, 40.0, 60.0][draw(&mut seed, 4)];
            let on = 3.0 + (y.min(4.0) + 0.5) * tan(40.0);
            let eave = [on, 3.0, on - over * tan(40.0)][draw(&mut seed, 3)];
            let sloped = [0b1111, 0b0101, 0b0001, 0b0011][draw(&mut seed, 4)];
            let wall = |k: usize| (if sloped >> k & 1 == 1 { pitch } else { G }, eave, over);
            parts.push(block(name, x, y, w, d, [0, 1, 2, 3].map(wall)));
        }
        let orders: &[&[usize]] = if parts.len() == 2 {
            &[&[0, 1], &[1, 0]]
        } else {
            &[&[0, 1, 2], &[1, 2, 0], &[2, 1, 0], &[1, 0, 2]]
        };
        let by_building = |order: &[usize]| {
            let roof = calc(&job(order.iter().map(|&i| parts[i].clone()).collect()));
            // A building the core gives no roof is `DEP-006`'s matter.
            let whole = roof.geos.iter().all(|g| g.error.is_none());
            let mut out = vec![0.0; parts.len()];
            for (value, &i) in doubled(&roof).into_iter().zip(order) {
                out[i] = value;
            }
            whole.then_some(out)
        };
        let Some(want) = by_building(orders[0]) else {
            continue;
        };
        told += usize::from(want.iter().any(|v| *v > 0.0));
        for order in &orders[1..] {
            let Some(got) = by_building(order) else {
                continue;
            };
            for (a, b) in got.iter().zip(&want) {
                assert!(
                    (a - b).abs() < 1e-6,
                    "{case} {order:?}: {got:?} for {want:?}\n{parts:?}"
                );
            }
        }
    }
    // The sequence has jobs with a line that is told.
    assert!(told >= 5, "{told}");
}

/// `part` turned about the origin by `deg` and moved to (`x`, `y`).
fn turned(mut part: RoofPart, deg: f64, x: f64, y: f64) -> RoofPart {
    let (sin, cos) = deg.to_radians().sin_cos();
    for e in &mut part.edges {
        let p = e.start;
        (e.start.x, e.start.y) = (p.x * cos - p.y * sin + x, p.x * sin + p.y * cos + y);
    }
    part
}

/// A house 10 x 8 m of 40 degrees without overhang.
fn bare_house() -> RoofPart {
    let wall = |k: usize| (if k.is_multiple_of(2) { 40.0 } else { G }, 3.0, 0.0);
    block("House", 0.0, 0.0, 10.0, 8.0, [0, 1, 2, 3].map(wall))
}

/// A box `w` x `d` with the walls of the bits of `sloped` at `pitch`, turned
/// by `deg` about its corner (`x`, `y`).
fn turned_box(size: [f64; 2], sloped: u32, wall: [f64; 3], at: [f64; 3]) -> RoofPart {
    let [pitch, eave, over] = wall;
    let def = |k: u32| (if sloped >> k & 1 == 1 { pitch } else { G }, eave, over);
    let part = block("Box", 0.0, 0.0, size[0], size[1], [0, 1, 2, 3].map(def));
    turned(part, at[0], at[1], at[2])
}

/// The doubled length on the house and on the box, the house listed first and
/// the box listed first.
fn both_orders(house: &RoofPart, small: &RoofPart) -> [Vec<f64>; 2] {
    let first = calc(&job(vec![house.clone(), small.clone()]));
    let last = calc(&job(vec![small.clone(), house.clone()]));
    let mut swapped = doubled(&last);
    swapped.reverse();
    [doubled(&first), swapped]
}

/// Listed after the house, the valley of these boxes comes in pieces of one
/// straight line, the last of them so short that it lies within 2.5 cm of the
/// hip beside it; listed first, it comes whole. It is one line either way, and
/// nothing is counted twice: area and line totals are those of the other order
/// (CORE-MATH-R1-05 again: 8 cm were told in the one order).
#[test]
fn a_valley_cut_into_pieces_doubles_no_line() {
    let on = |y: f64| 3.0 + y * tan(40.0);
    let hips = 0b1111;
    for (size, sloped, wall, at) in [
        // The repro jobs `doubled_house_first` and `doubled_box_first`.
        (
            [1.0, 1.5],
            hips,
            [40.0, 5.737073801326159, 0.1],
            [5.0, 5.769760685065589, 3.27],
        ),
        (
            [1.0, 2.0],
            hips,
            [40.0, on(3.0), 0.1],
            [0.09f64.asin().to_degrees(), 3.9027, 3.005],
        ),
    ] {
        let small = turned_box(size, sloped, wall, at);
        let [first, last] = both_orders(&bare_house(), &small);
        assert_eq!(first, [0.0, 0.0], "{at:?}");
        assert_eq!(last, [0.0, 0.0], "{at:?}");
    }
}

/// A line that lies within a face of the house, not along a side of it, is the
/// house's too, whichever building it is booked to.
#[test]
fn a_doubled_line_within_a_face_is_told_on_that_building_in_any_order() {
    for (size, at, eave) in [
        ([0.15, 1.0], [20.0, 2.6013, 0.005], 3.0),
        ([0.15, 0.5], [5.0, 1.2536, 0.0], 3.005),
    ] {
        let small = turned_box(size, 0b0001, [40.0, eave, 0.0], at);
        let [first, last] = both_orders(&bare_house(), &small);
        assert!(first.iter().all(|v| *v > 0.05), "{first:?}");
        for (a, b) in first.iter().zip(&last) {
            near("doubled", *a, *b, 1e-6);
        }
    }
}

/// What is counted twice stays told, in both orders and with its length.
#[test]
fn a_line_beside_another_is_told_in_any_order() {
    let ridge = 3.0 + 4.0 * tan(40.0);
    let shed = 0b0001;
    let gable = 0b0101;
    let sine = |s: f64| s.asin().to_degrees();
    let cases = [
        // The box's eave 1 and 2 cm before the house's.
        (
            "eave 1 cm",
            [2.0, 2.0],
            shed,
            [40.0, 3.0, 0.0],
            [0.0, 4.0, -0.01],
            2.0,
        ),
        (
            "eave 2 cm",
            [2.0, 2.0],
            shed,
            [40.0, 3.0, 0.0],
            [0.0, 4.0, -0.02],
            2.0,
        ),
        // Its ridge 1 cm beside the house's, at the same height.
        (
            "ridge 1 cm",
            [2.0, 4.02],
            gable,
            [40.0, ridge - 2.01 * tan(40.0), 0.0],
            [0.0, 4.0, 2.0],
            2.0,
        ),
        // An eave at an angle of a sine of 0.05.
        (
            "sine 0.05",
            [0.3, 0.5],
            shed,
            [41.0, 3.0, 0.0],
            [sine(0.05), 4.0, -0.005],
            0.3,
        ),
        // A house of the same walls 2 cm higher.
        (
            "2 cm higher",
            [6.0, 8.0],
            gable,
            [40.0, 3.02, 0.0],
            [0.0, 8.0, 0.0],
            2.0,
        ),
    ];
    for (name, size, sloped, wall, at, least) in cases {
        let [first, last] = both_orders(&bare_house(), &turned_box(size, sloped, wall, at));
        assert!(first.iter().all(|v| *v > least), "{name}: {first:?}");
        for (a, b) in first.iter().zip(&last) {
            near(name, *a, *b, 1e-6);
        }
    }
}

/// Boxes turned by any angle, set near the lines of the house: told the same
/// whichever is listed first, wherever the core gives the same roof in both
/// orders. Where it does not (a line more or a longer one in one order, a few
/// in ten thousand), the notice follows the roof there is.
#[test]
fn the_order_changes_no_doubled_line_of_a_turned_box() {
    let mut seed = 7;
    let (mut told, mut other_roof) = (0, 0);
    let bare = bare_house();
    for case in 0..1500 {
        let mut one_of = |of: &[f64]| of[draw(&mut seed, of.len() as u64)];
        let w = one_of(&[0.15, 0.3, 0.6, 1.0, 2.0, 3.0]);
        let d = one_of(&[0.3, 0.5, 1.0, 1.5, 2.0]);
        let pitch = one_of(&[5.0, 20.0, 39.5, 40.0, 41.0, 60.0]);
        let over = one_of(&[0.0, 0.1, 0.3]);
        let higher = one_of(&[0.0, 0.01, 0.1]);
        let off = one_of(&[0.0, 0.005, 0.01, 0.02, -0.01, -0.02]);
        let narrow = one_of(&[2.866, 5.0, 5.164, 8.627]);
        let any = draw(&mut seed, 36_000) as f64 / 100.0;
        let deg = if case % 2 == 0 { narrow } else { any };
        let x = draw(&mut seed, 900) as f64 / 100.0;
        let y = [
            off,
            4.0 - d / 2.0 + off,
            draw(&mut seed, 300) as f64 / 100.0,
        ][draw(&mut seed, 3)];
        let sloped = [0b1111, 0b0101, 0b0001, 0b0011][draw(&mut seed, 4)];
        let eave = 3.0 + y.max(0.0) * tan(40.0) + higher;
        let small = turned_box([w, d], sloped, [pitch, eave, over], [deg, x, y]);
        let first = calc(&job(vec![bare.clone(), small.clone()]));
        let last = calc(&job(vec![small.clone(), bare.clone()]));
        if first
            .geos
            .iter()
            .chain(&last.geos)
            .any(|g| g.error.is_some())
        {
            continue;
        }
        let same = (first.area - last.area).abs() < 1e-5
            && (first.lines.keys().chain(last.lines.keys()))
                .all(|c| (first.line(c) - last.line(c)).abs() < 1e-3);
        if !same {
            other_roof += 1;
            continue;
        }
        let (a, mut b) = (doubled(&first), doubled(&last));
        b.reverse();
        told += usize::from(a.iter().any(|v| *v > 0.0));
        for (a, b) in a.iter().zip(&b) {
            assert!((a - b).abs() < 1e-3, "{case}: {a} for {b}\n{small:?}");
        }
    }
    assert!(told >= 50, "{told}");
    assert!(other_roof <= 15, "{other_roof} roofs differ by order");
}
