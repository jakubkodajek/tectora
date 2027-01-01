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
