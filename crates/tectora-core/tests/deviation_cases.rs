//! The accepted deviations of `docs/spec/deviations.md`, each as a fixed
//! case that shows it. A test here fails when the deviation **stops**
//! occurring: then the engine changed what it gives for that class of
//! roof, and the `DEV` entry (and whatever warns the user about it) must be
//! decided again, in the same change.
//!
//! Expected figures are the closed forms the roof would have without the
//! deviation and the measured size of the deviation, not copied outputs.

mod support;
use support::*;

/// DEV-011: on a long narrow roof at a low pitch with an overhang of a few
/// centimetres the core lets the hips cross and books about twice the area
/// (confirmed in DACAD: 127.40 m² instead of 63.69). The own core gives the
/// closed form (GEO-003), the eave outline at 15 degrees, and no warning.
#[test]
fn dev_011_hips_cross_on_a_long_narrow_roof_at_low_pitch() {
    let (w, d, pitch, ov) = (15.09, 4.0, 15.0, 0.03);
    let roof = calc(&uniform(
        &[(0.0, 0.0), (w, 0.0), (w, d), (0.0, d)],
        pitch,
        3.0,
        ov,
    ));
    let exact = (w + 2.0 * ov) * (d + 2.0 * ov) / cos(pitch);
    assert!((roof.area - exact).abs() < 1e-9, "{} {exact}", roof.area);
    assert_eq!(kinds(&roof, 0), vec![]);
}

/// DEV-004: the float32 core loses precision away from the origin; an
/// 82.86 m² L roof moved to (-120, 260) loses about 0.04 m². The own core's
/// area does not depend on the place (MODEL-012): (10.6 x 4.6 + 4.6 x 5) m
/// at 30 degrees at both.
#[test]
fn dev_004_a_roof_moved_from_the_origin_changes_its_area() {
    let walls = [
        (0.0, 0.0),
        (10.0, 0.0),
        (10.0, 4.0),
        (4.0, 4.0),
        (4.0, 9.0),
        (0.0, 9.0),
    ];
    let base = calc(&uniform(&walls, 30.0, 3.0, 0.3));
    let moved: Vec<(f64, f64)> = walls.iter().map(|&(x, y)| (x - 120.0, y + 260.0)).collect();
    let roof = calc(&uniform(&moved, 30.0, 3.0, 0.3));
    let want = (10.6 * 4.6 + 4.6 * 5.0) / cos(30.0);
    for got in [base.area, roof.area] {
        assert!((got - want).abs() < 1e-9, "{got} {want}");
    }
}
