//! Roofs DACAD gives wrong, as fixed cases: `docs/spec/deviations.md` says
//! what DACAD does there, and each test holds Tectora's core to the figure
//! of the geometry, as a closed form.

mod support;
use support::*;

/// DEV-011: on a long narrow roof at a low pitch with an overhang of a few
/// centimetres DACAD lets the hips cross and books about twice the area
/// (127.40 m² instead of 63.69). Tectora gives the closed form (GEO-003),
/// the eave outline at 15 degrees, and no warning.
#[test]
fn hips_do_not_cross_on_a_long_narrow_roof_at_low_pitch() {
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

/// DEV-004: DACAD's float32 core loses precision away from the origin; an
/// 82.86 m² L roof moved to (-120, 260) loses about 0.04 m². Tectora's area
/// does not depend on the place (MODEL-012): (10.6 x 4.6 + 4.6 x 5) m
/// at 30 degrees at both.
#[test]
fn a_roof_moved_from_the_origin_keeps_its_area() {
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
