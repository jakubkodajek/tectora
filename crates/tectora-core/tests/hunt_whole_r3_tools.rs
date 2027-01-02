//! Round 3 of hunt 2026-12-31-whole-mcp, package tools: the calculation
//! helpers on a wall whose pitch break is at its eave (`MODEL-006`).

use tectora_core::edit::calc::{Target, meeting, roof_height, solve, triangle};
use tectora_core::edit::plain_edge;
use tectora_core::geom::Point2;
use tectora_core::model::{EdgeDef, PitchBreak};

/// The eave is at 3.0 m; a job may be stored with the break to 5 mm below it.
const AT_EAVE: [f64; 4] = [3.0, 2.9999999, 2.998, 2.995];

/// A wall at 40 degrees, eave 3.0, overhang 0.5, broken to 20 at `height`.
fn wall(height: f64, more: &[(f64, f64)]) -> EdgeDef {
    let mut e = plain_edge(Point2::new(0.0, 0.0), 40.0, 3.0, 0.5);
    let all = std::iter::once((height, 20.0)).chain(more.iter().copied());
    e.breaks = all
        .map(|(height, pitch_deg)| PitchBreak { height, pitch_deg })
        .collect();
    e
}

fn tan(deg: f64) -> f64 {
    deg.to_radians().tan()
}

#[test]
fn a_wall_broken_at_its_eave_rises_at_the_pitch_of_the_break() {
    for h in AT_EAVE {
        let e = wall(h, &[]);
        for d in [0.0, 1.5, 4.0] {
            let want = 3.0 + (d + 0.5) * tan(20.0);
            assert!((roof_height(&e, d) - want).abs() < 1e-9, "{h} at {d}");
        }
        let (w, top) = meeting(&e, &e, 8.0).unwrap();
        assert!((w - 4.0).abs() < 1e-9 && (top - 3.0 - 4.5 * tan(20.0)).abs() < 1e-9);
    }
}

#[test]
fn a_break_above_one_at_the_eave_counts_from_there() {
    for h in AT_EAVE {
        let e = wall(h, &[(4.0, 10.0)]);
        let to_break = 1.0 / tan(20.0);
        let want = 4.0 + (5.5 - to_break) * tan(10.0);
        assert!((roof_height(&e, 5.0) - want).abs() < 1e-9, "{h}");
    }
}

#[test]
fn solving_a_wall_broken_at_its_eave_sets_the_pitch_of_the_break() {
    for h in AT_EAVE {
        let e = wall(h, &[]);
        let z = 3.0 + 4.5 * tan(30.0);
        let p = solve(&e, 4.0, z, Target::Pitch).unwrap();
        assert_eq!(p.pitch_deg, None, "{h}");
        let breaks = p.breaks.unwrap();
        assert!((breaks[0].pitch_deg - 30.0).abs() < 1e-3, "{breaks:?}");
        // The top break is the one solved for.
        let p = solve(&wall(h, &[(4.0, 10.0)]), 9.0, 6.0, Target::Pitch).unwrap();
        let breaks = p.breaks.unwrap();
        assert_eq!(breaks[0].pitch_deg, 20.0);
        let want = (2.0 / (9.5 - 1.0 / tan(20.0))).atan().to_degrees();
        assert!((breaks[1].pitch_deg - want).abs() < 1e-3, "{breaks:?}");
    }
}

#[test]
fn a_triangle_on_a_wall_broken_at_its_eave_starts_at_the_eave() {
    for h in AT_EAVE {
        let t = triangle(&wall(h, &[]), Some(4.0), None, Some(6.0), false).unwrap();
        let want = (3.0f64 / 4.5).atan().to_degrees();
        assert!((t.pitch_deg - want).abs() < 1e-4, "{h}: {t:?}");
        assert!((t.rafter - 3.0f64.hypot(4.5)).abs() < 1e-9, "{h}: {t:?}");
    }
}

/// One farther below is a wrong input: no roof is calculated there, and the
/// helpers go by the wall's own pitch as before.
#[test]
fn a_break_farther_below_the_eave_is_not_taken_for_one_at_it() {
    let want = 3.0 + 4.5 * tan(40.0);
    assert!((roof_height(&wall(2.99, &[]), 4.0) - want).abs() < 1e-9);
}
