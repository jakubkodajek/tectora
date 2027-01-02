//! `INP-007`, which old wall each wall of an outline given anew is, where the
//! place alone does not say it (decisions D1, D3 and D4 of 2027-01-02): a wall
//! that went takes its roof with it, a corner written to the centimetre is the
//! old one, and neither the first corner nor the way round counts.

use tectora_core::calc::generate_project;
use tectora_core::edit::outline::{default_wall, keep_walls, match_walls};
use tectora_core::edit::plain_edge;
use tectora_core::geom::Point2;
use tectora_core::model::{EdgeDef, Project, RoofPart};
use tectora_core::quantities::roof_totals;

type Xy = (f64, f64);

const RECT: &[Xy] = &[(0.0, 0.0), (12.0, 0.0), (12.0, 8.0), (0.0, 8.0)];
const BIG: &[Xy] = &[(0.0, 0.0), (15.0, 0.0), (15.0, 10.0), (0.0, 10.0)];
const SQUARE: &[Xy] = &[(0.0, 0.0), (11.0, 0.0), (11.0, 11.0), (0.0, 11.0)];
const L: &[Xy] = &[
    (0.0, 0.0),
    (14.0, 0.0),
    (14.0, 6.0),
    (6.0, 6.0),
    (6.0, 11.0),
    (0.0, 11.0),
];
/// An L whose wing is 7 m wide and ends in a gable.
const BIG_L: &[Xy] = &[
    (0.0, 0.0),
    (18.0, 0.0),
    (18.0, 8.0),
    (7.0, 8.0),
    (7.0, 15.0),
    (0.0, 15.0),
];
const T: &[Xy] = &[
    (0.0, 0.0),
    (15.0, 0.0),
    (15.0, 6.0),
    (10.0, 6.0),
    (10.0, 11.0),
    (4.0, 11.0),
    (4.0, 6.0),
    (0.0, 6.0),
];
const Z: &[Xy] = &[
    (0.0, 0.0),
    (9.0, 0.0),
    (9.0, 4.0),
    (16.0, 4.0),
    (16.0, 11.0),
    (7.0, 11.0),
    (7.0, 7.0),
    (0.0, 7.0),
];
const U: &[Xy] = &[
    (0.0, 0.0),
    (16.0, 0.0),
    (16.0, 12.0),
    (11.0, 12.0),
    (11.0, 5.0),
    (4.0, 5.0),
    (4.0, 10.0),
    (0.0, 10.0),
];

fn at((x, y): Xy) -> Point2 {
    Point2::new(x, y)
}

fn mm(v: f64) -> f64 {
    (v * 1000.0).round() / 1000.0
}

/// 40 degrees from 3 m with 0.5 m of overhang, the walls `gables` gables.
fn house(points: &[Xy], gables: &[usize]) -> RoofPart {
    let wall = |(i, &p): (usize, &Xy)| {
        let pitch = if gables.contains(&i) { 90.0 } else { 40.0 };
        plain_edge(at(p), pitch, 3.0, 0.5)
    };
    RoofPart::new("House", points.iter().enumerate().map(wall).collect())
}

/// Every wall another pitch: 30 degrees and its number.
fn unlike(points: &[Xy]) -> RoofPart {
    let wall = |(i, &p): (usize, &Xy)| plain_edge(at(p), 30.0 + i as f64, 3.0, 0.5);
    RoofPart::new("House", points.iter().enumerate().map(wall).collect())
}

/// `points` from corner `first` on, the other way round with `back`.
fn from_corner(points: &[Xy], first: usize, back: bool) -> Vec<Xy> {
    let mut out = points.to_vec();
    out.rotate_left(first);
    if back {
        out.reverse();
    }
    out
}

/// A building on `points` as `set_outline` makes it, every wall `fresh`.
fn anew(points: &[Xy], fresh: &EdgeDef) -> RoofPart {
    let wall = |&p: &Xy| EdgeDef {
        start: at(p),
        ..fresh.clone()
    };
    let mut new = RoofPart::new("House", points.iter().map(wall).collect());
    new.normalize_ccw();
    new
}

/// `old` with the outline `points` as `set_outline` gives it, and the walls it
/// names as new, each by its first corner.
fn given(old: &RoofPart, points: &[Xy], fresh: &EdgeDef) -> (RoofPart, Vec<Xy>) {
    let mut new = anew(points, fresh);
    let told = keep_walls(old, &mut new, fresh);
    let named = (told.iter())
        .map(|&k| (new.edges[k].start.x, new.edges[k].start.y))
        .collect();
    (new, named)
}

/// The walls as (first corner, pitch), from the lowest corner on.
fn listed(part: &RoofPart) -> Vec<(Xy, f64)> {
    let mut out: Vec<(Xy, f64)> = (part.edges.iter())
        .map(|e| ((e.start.x, e.start.y), e.pitch_deg))
        .collect();
    out.sort_by(|a, b| a.partial_cmp(b).unwrap());
    out
}

fn sorted(mut of: Vec<Xy>) -> Vec<Xy> {
    of.sort_by(|a, b| a.partial_cmp(b).unwrap());
    of
}

/// The area and the lengths of F, of OL and OR, and of T of a house.
fn figures(part: &RoofPart) -> [f64; 4] {
    let mut p = Project::new("House");
    p.parts.push(part.clone());
    let geos = generate_project(&p);
    let long = |code: &str| -> f64 {
        (geos.iter().flat_map(|g| &g.lines))
            .filter(|l| l.dacad_code() == code)
            .map(|l| {
                let side = |i: usize| (l.a[i] - l.b[i]).powi(2);
                (side(0) + side(1) + side(2)).sqrt()
            })
            .sum()
    };
    [
        roof_totals(&p).roof_area,
        long("F"),
        long("OL") + long("OR"),
        long("T"),
    ]
}

/// From every corner and both ways round `old` on `points` is the house whose
/// walls `gables` are gables, and the walls `new` (numbers in `points`) are
/// the ones named; its figures are those of that house, F, OL + OR and T.
#[track_caller]
fn becomes(old: &RoofPart, points: &[Xy], gables: &[usize], new: &[usize], want: [f64; 3]) {
    let built = house(points, gables);
    let named = sorted(new.iter().map(|&i| points[i]).collect());
    let eave = default_wall(old).unwrap();
    for first in 0..points.len() {
        for back in [false, true] {
            let (got, told) = given(old, &from_corner(points, first, back), &eave);
            let what = format!("from {first}, back {back}");
            assert_eq!(listed(&got), listed(&built), "{what}");
            assert_eq!(sorted(told), named, "{what}: named new");
            if first == 0 && !back {
                let [area, f, o, t] = figures(&got);
                assert!((area - figures(&built)[0]).abs() < 0.01, "{area} m2");
                for (code, got, want) in [("F", f, want[0]), ("O", o, want[1]), ("T", t, want[2])] {
                    assert!((got - want).abs() < 0.02, "{code} {got}, want {want}");
                }
            }
        }
    }
}

// ------------------------------------------------- D1: a wall that is gone

/// OUTA-01: the wing of an L comes down and a recess is cut in the wall it
/// stood on. The gable of the wing goes with it: no piece of the cut eave and
/// no wall of the recess has it. Nor has a wall of a bay there.
#[test]
fn a_wing_taken_down_takes_its_gable_with_it() {
    let old = house(BIG_L, &[1, 4]);
    let back = |y: f64| {
        [
            (0.0, 0.0),
            (18.0, 0.0),
            (18.0, 8.0),
            (12.0, 8.0),
            (12.0, y),
            (9.0, y),
            (9.0, 8.0),
            (0.0, 8.0),
        ]
    };
    // Of the wall beside the wing, 11 m, the piece (18,8)-(12,8) has 6 m and
    // the one from (9,8) on 2 m.
    let new = [3, 4, 5, 6];
    becomes(&old, &back(6.5), &[1], &new, [13.0, 11.74, 50.0]);
    becomes(&old, &back(9.5), &[1], &new, [16.0, 11.74, 50.0]);
}

/// CODE-001: the walls beside two recesses cut from a wing run the way of the
/// gable that is gone, and each recess lies in the same position. They are as
/// long, so neither can be told to be it: both are new.
#[test]
fn of_two_recesses_neither_gets_the_gable_that_is_gone() {
    let old = house(
        &[
            (0.0, 0.0),
            (12.0, 0.0),
            (12.0, 11.0),
            (6.0, 11.0),
            (6.0, 8.0),
            (0.0, 8.0),
        ],
        &[3],
    );
    let points = [
        (0.0, 0.0),
        (12.0, 0.0),
        (12.0, 11.0),
        (7.5, 11.0),
        (7.5, 8.0),
        (6.0, 8.0),
        (6.0, 11.0),
        (2.5, 11.0),
        (2.5, 8.0),
        (0.0, 8.0),
    ];
    let eave = default_wall(&old).unwrap();
    for first in 0..points.len() {
        for back in [false, true] {
            let (got, told) = given(&old, &from_corner(&points, first, back), &eave);
            let what = format!("from {first}, back {back}");
            assert_eq!(listed(&got), listed(&house(&points, &[])), "{what}");
            for wall in [(7.5, 11.0), (2.5, 11.0)] {
                assert!(told.contains(&wall), "{what}: {told:?}");
            }
        }
    }
}

/// The wing comes down and the recess lies beside the wall that is left of its
/// side: the piece past the recess is on its line and is no wall of the wing.
#[test]
fn a_recess_under_a_wing_taken_down_gets_no_gable() {
    let points = [
        (0.0, 0.0),
        (18.0, 0.0),
        (18.0, 8.0),
        (7.0, 8.0),
        (7.0, 6.5),
        (3.0, 6.5),
        (3.0, 8.0),
        (0.0, 8.0),
    ];
    let old = house(BIG_L, &[1, 4]);
    let (got, told) = given(&old, &points, &default_wall(&old).unwrap());
    assert_eq!(listed(&got), listed(&house(&points, &[1])));
    assert_eq!(told, points[3..7]);
}

/// The stem of a T comes down and a porch is cut from a corner: the wall behind
/// stands on both wings, so the porch is no wall of the stem.
#[test]
fn a_porch_gets_no_wall_of_a_stem_taken_down() {
    let points = [
        (0.0, 0.0),
        (15.0, 0.0),
        (15.0, 4.0),
        (11.0, 4.0),
        (11.0, 6.0),
        (0.0, 6.0),
    ];
    let (got, told) = given(&unlike(T), &points, &fresh());
    let pitches: Vec<f64> = got.edges.iter().map(|e| e.pitch_deg).collect();
    assert_eq!(pitches, [30.0, 31.0, 12.0, 12.0, 36.0, 37.0]);
    assert_eq!(told, points[2..4]);
}

/// OUTA-01: the wing comes down and a porch is cut from a corner elsewhere, as
/// many corners as before.
#[test]
fn a_porch_gets_no_gable_of_a_wing_taken_down() {
    let points = [
        (0.0, 0.0),
        (11.0, 0.0),
        (11.0, 2.0),
        (14.0, 2.0),
        (14.0, 6.0),
        (0.0, 6.0),
    ];
    let old = house(L, &[1, 4]);
    becomes(&old, &points, &[3], &[1, 2], [10.5, 6.52, 39.0]);
}

/// The wing comes down and a porch is cut from the corner it stood at: two new
/// walls where two were, one of them the way of the wing's gable.
#[test]
fn a_porch_in_the_place_of_a_wing_gets_no_gable() {
    let points = [
        (0.0, 0.0),
        (18.0, 0.0),
        (18.0, 8.0),
        (4.0, 8.0),
        (4.0, 5.0),
        (0.0, 5.0),
    ];
    let old = house(BIG_L, &[1, 4]);
    // As a reading in the order of the list (`INP-007`, 2) the same corners
    // are the L with a wider, lower wing, so one corner more is put in.
    let mut cut = points.to_vec();
    cut.insert(1, (7.0, 0.0));
    let (got, told) = given(&old, &cut, &default_wall(&old).unwrap());
    assert_eq!(listed(&got), listed(&house(&cut, &[2])));
    assert_eq!(told, [(0.0, 0.0), (4.0, 8.0), (4.0, 5.0)]);
}

/// OUTA-02: a gable pushed out and a porch cut from its corner: the gable is
/// the long wall, not the cheek of the porch.
#[test]
fn a_gable_pushed_out_beside_a_porch_stays_on_the_long_wall() {
    let old = house(RECT, &[1, 3]);
    let east = [
        (0.0, 0.0),
        (13.0, 0.0),
        (13.0, 3.0),
        (16.0, 3.0),
        (16.0, 8.0),
        (0.0, 8.0),
    ];
    becomes(&old, &east, &[3, 5], &[1, 2], [15.5, 19.58, 37.0]);
    // The mirror image: out to the west.
    let west = [
        (-1.0, 0.0),
        (12.0, 0.0),
        (12.0, 8.0),
        (-4.0, 8.0),
        (-4.0, 3.0),
        (-1.0, 3.0),
    ];
    becomes(&old, &west, &[1, 3], &[4, 5], [15.5, 19.58, 37.0]);
    let big = [
        (0.0, 0.0),
        (20.0, 0.0),
        (20.0, 7.5),
        (17.0, 7.5),
        (17.0, 10.0),
        (0.0, 10.0),
    ];
    let old = house(BIG, &[1, 3]);
    becomes(&old, &big, &[1, 5], &[2, 3], [19.75, 25.46, 44.5]);
}

// --------------------------------------- D3: corners written to centimetres

/// OUTA-04: a gable bent in an outline written to centimetres, over corners
/// that lie up to 1 cm off: the piece from the old corner keeps the gable.
#[test]
fn a_wall_bent_in_an_outline_to_the_centimetre_keeps_its_roof() {
    let points = [
        (0.0, 0.0),
        (15.0, 0.0),
        (15.8, 6.0),
        (15.0, 10.0),
        (0.0, 10.0),
    ];
    let near = |d: f64| {
        let x = 15.0 + d;
        house(&[(0.0, 0.0), (x, 0.0), (x, 10.0), (0.0, 10.0)], &[1, 3])
    };
    for d in [0.0, 0.0015, 0.003, 0.006, 0.01, -0.01] {
        becomes(&near(d), &points, &[1, 4], &[2], [11.4, 14.36, 36.42]);
    }
    // Farther off it is no old corner.
    let eave = default_wall(&near(0.0)).unwrap();
    let (_, told) = given(&near(0.012), &points, &eave);
    assert_eq!(told, [(15.0, 0.0), (15.8, 6.0)]);
    let stored = [
        (0.003, -0.003),
        (12.002, 0.002),
        (11.998, 8.003),
        (-0.002, 7.998),
    ];
    let points = [
        (0.0, 0.0),
        (12.0, 0.0),
        (12.6, 4.0),
        (12.0, 8.0),
        (0.0, 8.0),
    ];
    let (got, told) = given(&house(&stored, &[1, 3]), &points, &eave);
    assert_eq!(listed(&got), listed(&house(&points, &[1, 4])));
    assert_eq!(told, [(12.6, 4.0)]);
}

/// NEW-1: a house moved by just 1 cm with a corner put into its gable: the
/// gable lies along its old line, whatever the arithmetic adds to the
/// centimetre, and the longer piece keeps it.
#[test]
fn a_gable_moved_by_a_centimetre_and_cut_stays_on_the_longer_piece() {
    let mut bad = Vec::new();
    for width in 0..120 {
        let wide = mm(10.0 + 0.07 * f64::from(width));
        let old = [(0.0, 0.0), (wide, 0.0), (wide, 9.0), (0.0, 9.0)];
        for by in [0.01, -0.01] {
            let (west, east) = (by, mm(wide + by));
            let points = [
                (west, 0.0),
                (east, 0.0),
                (east, 3.1),
                (east, 9.0),
                (west, 9.0),
            ];
            let (got, told) = given(&unlike(&old), &points, &fresh());
            let pitches: Vec<f64> = got.edges.iter().map(|e| e.pitch_deg).collect();
            if pitches != [30.0, 12.0, 31.0, 32.0, 33.0] || told != points[1..2] {
                bad.push((wide, by, pitches));
            }
        }
    }
    assert!(bad.is_empty(), "{}: {bad:?}", bad.len());
}

/// NEW-3: the corners of a Z stored about 1 cm askew, its outline given to the
/// centimetre without the east wing and with a corner cut off. The gable made
/// longer lies along its old wall where that stood, though a line drawn on
/// past its end is 1.6 cm off.
#[test]
fn a_wall_made_longer_keeps_its_roof_where_the_old_one_was_askew() {
    let old = [
        (-0.004, 0.001),
        (9.51, 0.03),
        (9.501, 4.736),
        (16.873, 4.73),
        (16.835, 12.941),
        (7.4, 12.916),
        (7.392, 8.249),
        (0.013, 8.281),
    ];
    let points = [
        (0.0, 0.0),
        (7.99, 0.03),
        (9.51, 1.55),
        (9.51, 8.28),
        (0.01, 8.28),
    ];
    let old = house(&old, &[1, 5]);
    let eave = default_wall(&old).unwrap();
    for first in 0..points.len() {
        for back in [false, true] {
            let (got, told) = given(&old, &from_corner(&points, first, back), &eave);
            assert_eq!(listed(&got), listed(&house(&points, &[2])));
            assert_eq!(told, points[1..2]);
        }
    }
}

/// NEW-3, farther askew than a centimetre: of the two old walls that ran the
/// way of the east side the one that stood there, 2.7 cm off, is it, though the
/// one of the wing that is gone was longer.
#[test]
fn a_wall_askew_that_stands_keeps_its_roof_beside_a_longer_one_that_is_gone() {
    let old = [
        (-0.025, -0.024),
        (8.518, 0.025),
        (8.545, 3.219),
        (15.067, 3.205),
        (15.138, 8.925),
        (6.635, 8.921),
        (6.65, 5.656),
        (-0.035, 5.618),
    ];
    let points = [
        (-0.03, -0.02),
        (7.23, 0.02),
        (8.52, 1.31),
        (8.52, 5.62),
        (-0.04, 5.62),
    ];
    let old = house(&old, &[1, 5]);
    let (got, told) = given(&old, &points, &default_wall(&old).unwrap());
    assert_eq!(listed(&got), listed(&house(&points, &[2])));
    assert_eq!(told, points[1..2]);
}

/// R2-CODE-001: a house with a bay whose end is a gable made deeper up to
/// about that end: the bay is gone, and its 3 m gable is not the back wall of
/// 12 m. Not where that lies on the line of the gable within 1 cm: it is then
/// read as that wall made longer (`INP-007`, "Open").
#[test]
fn a_bay_that_is_gone_gives_its_gable_to_no_wall_four_times_as_long() {
    let old = house(
        &[
            (0.0, 0.0),
            (12.0, 0.0),
            (12.0, 8.0),
            (8.0, 8.0),
            (8.0, 9.0),
            (5.0, 9.0),
            (5.0, 8.0),
            (0.0, 8.0),
        ],
        &[4],
    );
    let mut bad = Vec::new();
    for cm in (885..=925).filter(|cm| !(899..=901).contains(cm)) {
        let y = f64::from(cm) / 100.0;
        let points = [(0.0, 0.0), (12.0, 0.0), (12.0, y), (0.0, y)];
        let (got, told) = given(&old, &points, &default_wall(&old).unwrap());
        if listed(&got) != listed(&house(&points, &[])) || told != points[2..3] {
            bad.push((y, told));
        }
    }
    assert!(bad.is_empty(), "{bad:?}");
}

/// A wall of two pieces 15 cm apart made one between them: the gable of 7 m is
/// not the whole wall of 14 m.
#[test]
fn a_wall_of_two_pieces_made_one_is_not_the_gable_of_one() {
    let old = [
        (0.0, 0.0),
        (14.0, 0.0),
        (14.0, 8.0),
        (7.0, 8.0),
        (7.0, 8.15),
        (0.0, 8.15),
    ];
    let old = house(&old, &[4]);
    let eave = default_wall(&old).unwrap();
    // Off both old lines by more than 1 cm.
    for cm in 802..=813 {
        let y = f64::from(cm) / 100.0;
        let points = [(0.0, 0.0), (14.0, 0.0), (14.0, y), (0.0, y)];
        let (got, told) = given(&old, &points, &eave);
        assert_eq!(listed(&got), listed(&house(&points, &[])), "{y}");
        assert_eq!(told, points[2..3], "{y}");
    }
}

// ------------------------- D4: neither the first corner nor the way round

/// OUTA-05: a U given as its mirror image in its own place. Its south side
/// stands, so its right leg was made shorter and its left one longer, from
/// every corner: the gable stays on the right leg.
#[test]
fn a_u_mirrored_onto_itself_is_read_in_place_from_every_corner() {
    let points = [
        (0.0, 0.0),
        (16.0, 0.0),
        (16.0, 10.0),
        (12.0, 10.0),
        (12.0, 5.0),
        (5.0, 5.0),
        (5.0, 12.0),
        (0.0, 12.0),
    ];
    becomes(&house(U, &[2]), &points, &[2], &[], [25.5, 6.52, 65.0]);
}

/// Only a building none of whose walls stands was mirrored: the same U on the
/// other side of a line beside it has its gable on the long leg.
#[test]
fn a_u_mirrored_to_another_place_is_read_as_mirrored_from_every_corner() {
    let points: Vec<Xy> = (U.iter().rev())
        .map(|&(x, y)| (47.0 - x, y + 3.0))
        .collect();
    let gable = points.iter().position(|&p| p == (36.0, 15.0)).unwrap();
    becomes(&house(U, &[2]), &points, &[gable], &[], [26.0, 7.84, 64.0]);
}

/// CODE-002: a nearly square house moved and made 20 cm wider. A quarter turn
/// fits it a little better, but it was not turned: both gables stay.
#[test]
fn a_nearly_square_house_moved_and_corrected_is_not_turned() {
    let old = [(0.0, 0.0), (6.9, 0.0), (6.9, 7.0), (0.0, 7.0)];
    for wide in [7.05, 7.1] {
        let east = mm(37.0 + wide);
        let points = [(37.0, 0.0), (east, 0.0), (east, 7.0), (37.0, 7.0)];
        let built = house(&points, &[1, 3]);
        let [_, f, o, t] = figures(&built);
        becomes(&house(&old, &[1, 3]), &points, &[1, 3], &[], [f, o, t]);
    }
}

/// NEW-4: an L given as its mirror image in its own place was not mirrored
/// (`INP-007`, 2): the end of the wing on the other side is a new wall, an eave
/// that is named.
#[test]
fn the_wing_of_an_l_mirrored_in_its_place_is_new_and_named() {
    let points: Vec<Xy> = L.iter().rev().map(|&(x, y)| (14.0 - x, y)).collect();
    let old = house(L, &[1, 4]);
    let eave = default_wall(&old).unwrap();
    for first in 0..points.len() {
        for back in [false, true] {
            let (got, told) = given(&old, &from_corner(&points, first, back), &eave);
            let end = (got.edges.iter())
                .find(|e| e.start == at((14.0, 11.0)))
                .unwrap();
            assert_eq!(end.pitch_deg, 40.0);
            assert!(told.contains(&(14.0, 11.0)), "{told:?}");
        }
    }
}

/// The same house made up to 40 cm wider, also where a quarter turn fits better
/// by a few centimetres: no gable is turned.
#[test]
fn a_nearly_square_house_made_wider_keeps_its_gables() {
    let old = house(&[(0.0, 0.0), (6.9, 0.0), (6.9, 7.0), (0.0, 7.0)], &[1, 3]);
    let eave = default_wall(&old).unwrap();
    let mut bad = Vec::new();
    for step in 0..=80 {
        let wide = mm(6.9 + 0.005 * f64::from(step));
        let east = mm(37.0 + wide);
        let points = [(37.0, 0.0), (east, 0.0), (east, 7.0), (37.0, 7.0)];
        let want = listed(&house(&points, &[1, 3]));
        for first in 0..4 {
            for back in [false, true] {
                let (got, told) = given(&old, &from_corner(&points, first, back), &eave);
                if listed(&got) != want || !told.is_empty() {
                    bad.push((wide, first, back));
                }
            }
        }
    }
    assert!(bad.is_empty(), "{bad:?}");
}

/// A turn or a mirror image that fits exactly is that, though the outline also
/// fits within 10 cm as one that was only corrected: a house nearly square
/// turned by 90 degrees, and a T nearly its own mirror image.
#[test]
fn an_exact_turn_or_mirror_image_is_no_correction() {
    let square = house(&[(0.0, 0.0), (6.9, 0.0), (6.9, 7.0), (0.0, 7.0)], &[1]);
    let lying = [(40.0, 0.0), (47.0, 0.0), (47.0, 6.9), (40.0, 6.9)];
    let tee = [
        (0.0, 0.0),
        (14.0, 0.0),
        (14.0, 6.0),
        (9.58, 6.0),
        (9.58, 11.0),
        (4.58, 11.0),
        (4.58, 6.0),
        (0.0, 6.0),
    ];
    let image: Vec<Xy> = (tee.iter().rev())
        .map(|&(x, y)| (mm(60.0 - x), y))
        .collect();
    // The wall on the other side: of the T the west one, of the house the one
    // a quarter turn on or back.
    let west = image.iter().position(|&p| p == (46.0, 6.0)).unwrap();
    for (old, points, gables) in [
        (square, lying.to_vec(), vec![0, 2]),
        (house(&tee, &[1]), image, vec![west]),
    ] {
        let eave = default_wall(&old).unwrap();
        for first in 0..points.len() {
            for back in [false, true] {
                let (got, told) = given(&old, &from_corner(&points, first, back), &eave);
                let fits = |&g: &usize| listed(&got) == listed(&house(&points, &[g]));
                assert!(
                    gables.iter().any(fits),
                    "{first} {back}: {:?}",
                    listed(&got)
                );
                assert_eq!(told, [], "{first} {back}");
            }
        }
    }
}

fn shapes() -> [(&'static str, &'static [Xy]); 7] {
    [
        ("rectangle", RECT),
        ("square", SQUARE),
        ("L", L),
        ("T", T),
        ("Z", Z),
        ("U", U),
        ("big L", BIG_L),
    ]
}

fn turned(points: &[Xy], deg: f64, by: Xy) -> Vec<Xy> {
    let (s, c) = deg.to_radians().sin_cos();
    (points.iter())
        .map(|&(x, y)| (mm(x * c - y * s + by.0), mm(x * s + y * c + by.1)))
        .collect()
}

/// The way from `a` to `b`, and how far it is.
fn way(a: Xy, b: Xy) -> (Xy, f64) {
    let long = (b.0 - a.0).hypot(b.1 - a.1);
    (((b.0 - a.0) / long, (b.1 - a.1) / long), long)
}

/// `points` with wall `k` pushed `by` out (in where it is negative) along the
/// walls beside it: every wall of the shapes runs along x or y.
fn pushed(points: &[Xy], k: usize, by: f64) -> Vec<Xy> {
    let (n, mut out) = (points.len(), points.to_vec());
    let ((ux, uy), _) = way(points[k], points[(k + 1) % n]);
    for i in [k, (k + 1) % n] {
        out[i] = (mm(out[i].0 + by * uy), mm(out[i].1 - by * ux));
    }
    out
}

/// `points` with the corners `more` put into wall `k`, each (how far along it
/// in shares of its length, how far out in metres).
fn with(points: &[Xy], k: usize, more: &[Xy]) -> Vec<Xy> {
    let a = points[k];
    let ((ux, uy), long) = way(a, points[(k + 1) % points.len()]);
    let mut out = points.to_vec();
    for (i, &(share, off)) in more.iter().enumerate() {
        let along = share * long;
        let p = (
            mm(a.0 + along * ux + off * uy),
            mm(a.1 + along * uy - off * ux),
        );
        out.insert(k + 1 + i, p);
    }
    out
}

/// `points` with a porch cut from corner `k`, where the building turns left.
fn porch(points: &[Xy], k: usize) -> Option<Vec<Xy>> {
    let n = points.len();
    let (a, b, c) = (points[(k + n - 1) % n], points[k], points[(k + 1) % n]);
    let (u, v) = (way(a, b).0, way(b, c).0);
    if u.0 * v.1 - u.1 * v.0 <= 0.0 {
        return None;
    }
    let part = |p: Xy, q: Xy, s: f64| (mm(p.0 + s * (q.0 - p.0)), mm(p.1 + s * (q.1 - p.1)));
    let (from, to) = (part(b, a, 0.2), part(b, c, 0.3));
    let inner = (mm(from.0 + to.0 - b.0), mm(from.1 + to.1 - b.1));
    let mut out = points.to_vec();
    out.splice(k..=k, [from, inner, to]);
    Some(out)
}

/// Every shape changed in place: each wall where it stands or pushed, and cut,
/// bent, with a bay, a recess or a porch at one of its corners.
fn changed() -> Vec<(String, RoofPart, Vec<Xy>)> {
    let bay = |from: f64, to: f64, out: f64| [(from, 0.0), (from, out), (to, out), (to, 0.0)];
    let mut out = Vec::new();
    for (name, shape) in shapes() {
        for k in 0..shape.len() {
            for by in [0.0, 1.0, -0.7] {
                let base = pushed(shape, k, by);
                let mut kinds = vec![
                    ("cut", with(&base, k, &[(0.3, 0.0)])),
                    ("bent", with(&base, k, &[(0.6, 0.8)])),
                    ("bay", with(&base, k, &bay(0.2, 0.5, 0.9))),
                    ("recess", with(&base, k, &bay(0.4, 0.7, -0.9))),
                ];
                // Two in one wall, alike and not.
                for (kind, one, two) in [
                    ("two bays", bay(0.1, 0.35, 0.9), bay(0.6, 0.85, 0.9)),
                    ("two recesses", bay(0.1, 0.35, -0.9), bay(0.6, 0.85, -0.9)),
                    ("unlike recesses", bay(0.1, 0.3, -0.6), bay(0.5, 0.9, -0.9)),
                    ("bay and recess", bay(0.1, 0.3, 0.9), bay(0.5, 0.9, -0.9)),
                ] {
                    kinds.push((kind, with(&base, k, &[one, two].concat())));
                }
                kinds.extend(porch(&base, k).map(|p| ("porch", p)));
                let end = (k + 1) % shape.len();
                kinds.extend(porch(&base, end).map(|p| ("porch after", p)));
                for (kind, points) in kinds {
                    let what = format!("{name}, wall {k} by {by}, {kind}");
                    out.push((what, unlike(shape), points));
                }
            }
        }
        for k in 0..shape.len() {
            for (kind, points) in filled(shape, k) {
                let what = format!("{name}, corner {k} filled, {kind}");
                out.push((what, unlike(shape), points));
            }
        }
    }
    out
}

/// `points` with the inner corner `k` filled up between its two neighbours and
/// cut twice down to the wall that was there: with two recesses, or with one
/// and a porch at the end. The cuts lie between the same old walls.
fn filled(points: &[Xy], k: usize) -> Vec<(&'static str, Vec<Xy>)> {
    let n = points.len();
    let at = |i: usize| points[i % n];
    let (a, inner, b) = (at(k + n - 1), at(k), at(k + 1));
    let left = |i: usize| {
        let (u, v) = (way(at(i + n - 1), at(i)).0, way(at(i), at(i + 1)).0);
        u.0 * v.1 - u.1 * v.0 > 0.0
    };
    if left(k) || !left(k + n - 1) || !left(k + 1) {
        return Vec::new();
    }
    // The wall from the corner before `a` to the outer one.
    let outer = (a.0 + b.0 - inner.0, a.1 + b.1 - inner.1);
    let mut full = from_corner(points, (k + n - 2) % n, false);
    full.splice(1..4, [outer]);
    let down = -way(a, inner).1;
    let recess = |from: f64, to: f64| [(from, 0.0), (from, down), (to, down), (to, 0.0)];
    let two = with(&full, 0, &[recess(0.2, 0.4), recess(0.6, 0.8)].concat());
    let end = [(0.8, 0.0), (0.8, down), (1.0, down)];
    let mut porch = with(&full, 0, &[&recess(0.375, 0.5)[..], &end].concat());
    porch.remove(8);
    vec![("two recesses", two), ("recess and porch", porch)]
}

/// What no wall of [`unlike`] has.
fn fresh() -> EdgeDef {
    plain_edge(at((0.0, 0.0)), 12.0, 3.0, 0.5)
}

/// The same walls and the same names from every corner and both ways round:
/// outlines changed in place, mirrored in their own place and in another, and
/// turned.
#[test]
fn the_first_corner_and_the_way_round_change_nothing() {
    let mut cases = changed();
    for (name, shape) in shapes() {
        let wide = shape.iter().map(|p| p.0).fold(0.0, f64::max);
        for (what, by) in [("in place", 0.0), ("elsewhere", 30.0)] {
            let points = (shape.iter().rev())
                .map(|&(x, y)| (wide + by - x, y))
                .collect();
            cases.push((format!("{name} mirrored {what}"), unlike(shape), points));
        }
        for deg in [3.0, 6.0, 45.0, 90.0, 137.0, 180.0] {
            // Over 5 degrees one that looks the same turned is read in the
            // order of the list (`INP-007`, "Open").
            if deg > 5.0 && ["rectangle", "square", "Z"].contains(&name) {
                continue;
            }
            let points = turned(shape, deg, (40.0, 20.0));
            cases.push((format!("{name} turned by {deg}"), unlike(shape), points));
        }
        // Of another size, where it stands and elsewhere.
        for by in [0.0, 300.0] {
            let points = (shape.iter())
                .map(|&(x, y)| (mm(0.7 * x + by), mm(1.6 * y)))
                .collect();
            let what = format!("{name} narrower and deeper, by {by}");
            cases.push((what, unlike(shape), points));
        }
    }
    let mut bad = Vec::new();
    for (what, old, points) in &cases {
        let answer = |first: usize, back: bool| {
            let (new, told) = given(old, &from_corner(points, first, back), &fresh());
            (listed(&new), sorted(told))
        };
        let want = answer(0, false);
        let differs =
            (0..points.len()).any(|f| [false, true].iter().any(|&back| answer(f, back) != want));
        if differs {
            bad.push(what);
        }
    }
    assert!(bad.is_empty(), "{} of {}: {bad:#?}", bad.len(), cases.len());
}

/// A job's own outline sent again, also with its corners rounded to the
/// centimetre, changes no wall.
#[test]
fn the_outline_sent_again_changes_no_wall() {
    for (name, shape) in shapes() {
        // Every second corner off the centimetre.
        let stored: Vec<Xy> = (shape.iter().enumerate())
            .map(|(i, &(x, y))| match i % 2 {
                0 => (mm(x + 0.004), mm(y - 0.003)),
                _ => (x, y),
            })
            .collect();
        let old = unlike(&stored);
        for points in [&stored[..], shape] {
            for first in 0..points.len() {
                for back in [false, true] {
                    let what = format!("{name} from {first}, back {back}, {points:?}");
                    let (new, told) = given(&old, &from_corner(points, first, back), &fresh());
                    assert_eq!(listed(&new), listed(&unlike(points)), "{what}");
                    assert_eq!(told, [], "{what}");
                    if points == stored {
                        // Nothing is changed, the order of the walls neither.
                        assert_eq!(new.edges, old.edges, "{what}");
                    }
                }
            }
        }
    }
}

/// Every wall without the roof of an old wall is named as new and no other,
/// no two walls have the roof of one, and none has that of a wall that ran
/// another way.
#[test]
fn every_wall_without_an_old_roof_is_named_and_none_runs_another_way() {
    let mut bad = Vec::new();
    let cases = changed();
    for (what, old, points) in &cases {
        let was: Vec<Xy> = old.edges.iter().map(|e| (e.start.x, e.start.y)).collect();
        let runs = |p: &[Xy], i: usize| way(p[i], p[(i + 1) % p.len()]).0;
        let (new, told) = given(old, points, &fresh());
        let mut seen = Vec::new();
        for (k, e) in new.edges.iter().enumerate() {
            let named = told.contains(&points[k]);
            if (e.pitch_deg == 12.0) != named {
                bad.push(format!("{what}: wall {k} named {named}"));
            }
            if e.pitch_deg == 12.0 {
                continue;
            }
            let j = (e.pitch_deg - 30.0) as usize;
            let (a, b) = (runs(&was, j), runs(points, k));
            if seen.contains(&j) || a.0 * b.0 + a.1 * b.1 <= 0.5 {
                bad.push(format!("{what}: wall {k} is the old wall {j}"));
            }
            seen.push(j);
        }
    }
    assert!(bad.is_empty(), "{} of {}: {bad:#?}", bad.len(), cases.len());
}

// ------------------------------------------- the map from new to old walls

/// The old wall `match_walls` says each new one is has its definition, and the
/// walls without one are those that are new: outlines changed, moved, turned,
/// mirrored and sent again, of a building stored either way round.
#[test]
fn the_old_wall_of_each_new_one_is_where_its_definition_went() {
    let mut cases = changed();
    for (name, shape) in shapes() {
        let mirrored = shape.iter().rev().map(|&(x, y)| (40.0 - x, y)).collect();
        let last = from_corner(shape, 2, false);
        for (what, points) in [
            ("moved", turned(shape, 0.0, (30.0, 5.0))),
            ("turned", turned(shape, 20.0, (30.0, 5.0))),
            ("mirrored", mirrored),
            ("sent again", last),
        ] {
            cases.push((format!("{name} {what}"), unlike(shape), points));
        }
    }
    for (what, old, points) in cases {
        // Clockwise, with the same definitions in the other order.
        let mut round = old.clone();
        round.edges.reverse();
        for (i, e) in round.edges.iter_mut().enumerate() {
            e.start = old.edges[(old.edges.len() - i) % old.edges.len()].start;
        }
        for old in [&old, &round] {
            let mut new = anew(&points, &fresh());
            let found = match_walls(old, &mut new, &fresh());
            assert_eq!(found.from.len(), new.edges.len(), "{what}");
            for (k, from) in found.from.iter().enumerate() {
                let want = from.map_or(12.0, |i| old.edges[i].pitch_deg);
                assert_eq!(new.edges[k].pitch_deg, want, "{what}: wall {k}");
                assert_eq!(found.new_walls.contains(&k), from.is_none(), "{what}");
            }
        }
    }
}

/// A gable past which the roof goes on, cut in two in its place: both pieces
/// have its definition and name it, and the shorter is named as new.
#[test]
fn both_pieces_of_a_cut_wall_name_the_old_one() {
    let mut old = house(RECT, &[1, 3]);
    old.edges[1].roof_continues = true;
    let mut new = anew(&with(RECT, 1, &[(0.25, 0.0)]), &fresh());
    let found = match_walls(&old, &mut new, &fresh());
    let walls = [Some(0), Some(1), Some(1), Some(2), Some(3)];
    assert_eq!(found.from, walls);
    assert_eq!(found.new_walls, [1]);
    assert!(new.edges[1].roof_continues && new.edges[2].roof_continues);
}

/// A building only moved, a stored direction change listed as `get_project`
/// lists it, its corner twice: it goes along, from every corner.
#[test]
fn a_listed_direction_change_moves_with_its_building() {
    let mut old = unlike(L);
    let mut change = old.edges[2].clone();
    change.direction_rad = Some(2.0);
    old.edges.insert(2, change);
    let all: Vec<Xy> = old
        .edges
        .iter()
        .map(|e| (e.start.x + 30.0, e.start.y + 5.0))
        .collect();
    for first in 0..all.len() {
        let points = from_corner(&all, first, false);
        let mut new = anew(&points, &fresh());
        let found = match_walls(&old, &mut new, &fresh());
        assert_eq!(new.edges.len(), old.edges.len(), "from {first}");
        assert!(found.new_walls.is_empty(), "from {first}");
        assert_eq!(new.edges[0].start, at(points[0]), "from {first}");
        for (e, from) in new.edges.iter().zip(&found.from) {
            let was = &old.edges[from.unwrap()];
            assert_eq!(e.pitch_deg, was.pitch_deg, "from {first}");
            assert_eq!(e.direction_rad, was.direction_rad, "from {first}");
        }
    }
}

/// NEW-2: the gable past which the roof goes on was the piece (0,0)-(6.447,0)
/// of a straight wall; a corner is put into it, and its end is 3 mm farther.
/// That is no piece of the wall after it: both pieces are the gable's, and the
/// shorter is named.
#[test]
fn of_two_pieces_of_a_continuing_gable_the_shorter_is_named() {
    let mut old = unlike(&[
        (-0.008, -0.009),
        (6.447, 0.018),
        (15.437, 0.044),
        (15.437, 11.267),
        (0.029, 11.357),
    ]);
    old.edges[0].pitch_deg = 90.0;
    old.edges[0].roof_continues = true;
    let points = [
        (-0.01, -0.01),
        (3.99, 0.01),
        (6.45, 0.02),
        (15.44, 11.27),
        (0.03, 11.36),
    ];
    let mut new = anew(&points, &fresh());
    let found = match_walls(&old, &mut new, &fresh());
    assert_eq!(found.from[..2], [Some(0), Some(0)], "{found:?}");
    assert!(found.new_walls.contains(&1), "{found:?}");
    assert!(!found.new_walls.contains(&0), "{found:?}");
}

/// An old wall is one new wall: of several that have its definition all but one
/// are in `new_walls`, and that one is not. Every wall is a gable past which
/// the roof goes on, or one of them alone, so pieces keep the definition.
#[test]
fn no_old_wall_is_two_new_ones() {
    let mut cases = changed();
    for (name, shape) in shapes() {
        for k in 0..shape.len() {
            // As many corners as before, in the same place: a joint moved.
            let joint = |share: f64| with(shape, k, &[(share, 0.0)]);
            let what = format!("{name}, a joint in wall {k} moved");
            cases.push((what, unlike(&joint(0.7)), joint(0.3)));
            // A bay comes down and a joint is put there or into another wall.
            let bay = with(shape, k, &[(0.4, 0.0), (0.4, 1.0), (0.6, 1.0), (0.6, 0.0)]);
            for other in 0..shape.len() {
                let points = with(shape, other, &[(0.4, 0.0)]);
                let what = format!("{name}, a bay of wall {k} gone, a joint in wall {other}");
                cases.push((what, unlike(&bay), points));
            }
        }
    }
    let mut bad = Vec::new();
    for (what, old, points) in cases {
        for alone in 0..=old.edges.len() {
            let mut old = old.clone();
            let all = alone == old.edges.len();
            for (i, e) in old.edges.iter_mut().enumerate() {
                if all || i == alone {
                    e.pitch_deg = 90.0;
                    e.roof_continues = true;
                }
            }
            for first in 0..2 {
                let mut new = anew(&from_corner(&points, first, first == 1), &fresh());
                let found = match_walls(&old, &mut new, &fresh());
                for j in 0..old.edges.len() {
                    let all = (0..found.from.len()).filter(|&k| found.from[k] == Some(j));
                    let (new, is): (Vec<usize>, Vec<usize>) =
                        all.partition(|k| found.new_walls.contains(k));
                    if is.len() > 1 || (is.is_empty() && !new.is_empty()) {
                        bad.push(format!("{what}: {found:?}"));
                    }
                }
            }
        }
    }
    assert!(bad.is_empty(), "{}: {bad:#?}", bad.len());
}

/// R2-CODE-002: the bay of a house comes down and a corner is put into the wall
/// past which the roof goes on. The longer piece is the wall and is not named.
#[test]
fn the_piece_that_is_the_old_wall_is_not_named() {
    let mut old = unlike(&[
        (0.0, 0.0),
        (10.0, 0.0),
        (10.0, 3.0),
        (11.0, 3.0),
        (11.0, 5.0),
        (10.0, 5.0),
        (10.0, 8.0),
        (0.0, 8.0),
    ]);
    old.edges[6].pitch_deg = 90.0;
    old.edges[6].roof_continues = true;
    let points = [(0.0, 0.0), (10.0, 0.0), (10.0, 8.0), (6.0, 8.0), (0.0, 8.0)];
    let mut new = anew(&points, &fresh());
    let found = match_walls(&old, &mut new, &fresh());
    assert_eq!(found.from[2..4], [Some(6), Some(6)], "{found:?}");
    assert_eq!(found.new_walls, [2], "{found:?}");
}
