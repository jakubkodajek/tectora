//! `INP-007`: turns change neither the width nor the depth of a chimney or
//! roof opening, however many follow each other (FIELD-02 of the hunt
//! 2026-12-31 whole-objects).

use tectora_core::edit::openings::{OpeningBox, opening_box, reshape_opening};
use tectora_core::edit::probe::chimney_from_rect;
use tectora_core::geom::Point2;

/// Turns `corners` to each angle in turn, by the box read from them as the
/// MCP tool does, and gives the largest change of width or depth from the
/// box at the start, in m, over all steps.
fn worst_change(corners: &mut Vec<Point2>, angles: impl Iterator<Item = f64>) -> f64 {
    let start = opening_box(corners).unwrap();
    let mut worst = 0.0_f64;
    for rotation_deg in angles {
        let was = opening_box(corners).unwrap();
        *corners = reshape_opening(
            corners,
            &OpeningBox {
                rotation_deg,
                ..was
            },
        )
        .unwrap();
        let now = opening_box(corners).unwrap();
        worst = worst
            .max((now.width - start.width).abs())
            .max((now.depth - start.depth).abs());
    }
    worst
}

/// One millimetre, with room for the arithmetic.
const MM: f64 = 1e-3 + 1e-9;

fn chimney() -> Vec<Point2> {
    chimney_from_rect(2.0, 3.0, 0.6, 0.45, 0.0, 6.0).corners
}

#[test]
fn a_hundred_turns_of_a_tenth_of_a_degree_keep_the_size() {
    let worst = worst_change(&mut chimney(), (1..=100).map(|i| f64::from(i) / 10.0));
    assert!(worst <= MM, "{worst}");
}

#[test]
fn turns_of_one_degree_all_the_way_round_keep_the_size() {
    let mut c = chimney();
    let worst = worst_change(&mut c, (1..=360).map(f64::from));
    assert!(worst <= MM, "{worst}");
    // Back where it was, not only as large: the turn is about its corner.
    assert_eq!(c, chimney());
}

#[test]
fn a_turn_and_back_gives_the_size_exactly() {
    let mut c = chimney();
    worst_change(&mut c, [30.0, 0.0].into_iter());
    let b = opening_box(&c).unwrap();
    assert_eq!((b.width, b.depth), (0.6, 0.45));
}

/// Squares, slots much longer than wide (first side the short or the long
/// one) and a mirrored one, whose corners run clockwise.
#[test]
fn a_rectangle_of_any_shape_keeps_its_size() {
    for (w, d) in [
        (0.6, 0.6),
        (0.1, 0.1),
        (0.3, 5.0),
        (5.0, 0.3),
        (0.1, 10.0),
        (1.237, 0.853),
    ] {
        for clockwise in [false, true] {
            let mut c = chimney_from_rect(-7.0, 11.0, w, d, 0.0, 6.0).corners;
            if clockwise {
                c.reverse();
            }
            let turns = (1..=720).map(|i| f64::from(i) * 0.7);
            let worst = worst_change(&mut c, turns);
            assert!(worst <= MM, "{w} x {d}, clockwise {clockwise}: {worst}");
        }
    }
}

#[test]
fn an_opening_of_another_shape_keeps_its_size() {
    let shape =
        |c: &[(f64, f64)]| -> Vec<Point2> { c.iter().map(|&(x, y)| Point2::new(x, y)).collect() };
    for mut c in [
        shape(&[
            (0.0, 0.0),
            (1.0, 0.0),
            (1.5, 0.5),
            (1.0, 1.0),
            (0.0, 1.0),
            (-0.5, 0.5),
        ]),
        shape(&[(0.0, 0.0), (1.2, 0.0), (0.4, 0.9)]),
        shape(&[(0.0, 0.0), (1.2, 0.0), (0.9, 0.7), (0.2, 0.7)]),
    ] {
        let first = c.clone();
        let worst = worst_change(&mut c, (1..=360).map(f64::from));
        assert!(worst <= MM, "{first:?}: {worst}");
    }
}

#[test]
fn a_size_that_is_typed_is_stored_as_typed_at_every_angle() {
    for deg in 0..360 {
        let c = chimney_from_rect(2.0, 3.0, 0.6, 0.45, f64::from(deg), 6.0).corners;
        let was = opening_box(&c).unwrap();
        let wide = reshape_opening(
            &c,
            &OpeningBox {
                width: 0.613,
                ..was
            },
        )
        .unwrap();
        let now = opening_box(&wide).unwrap();
        assert_eq!((now.width, now.depth), (0.613, was.depth), "{deg}");
        // Typed together with a turn.
        let to = OpeningBox {
            width: 0.613,
            depth: 0.451,
            rotation_deg: f64::from(deg) + 10.0,
            ..was
        };
        let now = opening_box(&reshape_opening(&c, &to).unwrap()).unwrap();
        assert_eq!((now.width, now.depth), (0.613, 0.451), "{deg}");
    }
}
