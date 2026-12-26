//! `GEO-010`: a roof that is wrong is said to be. The core gives no roof
//! with these faults, so each one is put into a roof written out by hand
//! here, not calculated, and the check must name it with its size.

mod support;
use support::buildings::*;
use support::*;
use tectora_core::RoofPart;
use tectora_core::check::{RoofWarning, WarningKind, check, negative_lines};
use tectora_core::roof::{LineKind, RoofFace, RoofGeometry, RoofLine, VergeSide};

/// Sloped length of 1 m of plan at 45°.
const SLOPE: f64 = std::f64::consts::SQRT_2;

fn face(edge: usize, polygon: Vec<[f64; 3]>, area: f64) -> RoofFace {
    RoofFace {
        edge,
        pitch_deg: 45.0,
        polygon,
        area,
        deducted: 0.0,
        material: tectora_core::model::DEFAULT_MATERIAL,
    }
}

fn line(kind: LineKind, a: [f64; 3], b: [f64; 3]) -> RoofLine {
    let side = (kind == LineKind::Verge).then_some(VergeSide::Left);
    RoofLine { kind, a, b, side }
}

/// A house 10 × 8 m from `x0` on without overhangs, eaves at `eave`, 45°,
/// its ends gables, and its roof by hand: the ridge runs along the middle,
/// 4 m above the eaves, and each side is 10 × 4 m in plan.
fn house(x0: f64, eave: f64) -> (RoofPart, RoofGeometry) {
    let (e, g) = ((45.0, eave, 0.0), (G, eave, 0.0));
    let part = block("house", x0, 0.0, 10.0, 8.0, [e, g, e, g]);
    let (x1, top) = (x0 + 10.0, eave + 4.0);
    let (a, b) = ([x0, 0.0, eave], [x1, 0.0, eave]);
    let (c, d) = ([x1, 8.0, eave], [x0, 8.0, eave]);
    let (r0, r1) = ([x0, 4.0, top], [x1, 4.0, top]);
    let geo = RoofGeometry {
        faces: vec![
            face(0, vec![a, b, r1, r0], 40.0 * SLOPE),
            face(2, vec![c, d, r0, r1], 40.0 * SLOPE),
        ],
        lines: vec![
            line(LineKind::Eave, a, b),
            line(LineKind::Eave, c, d),
            line(LineKind::Ridge, r0, r1),
            line(LineKind::Verge, r0, a),
            line(LineKind::Verge, d, r0),
            line(LineKind::Verge, b, r1),
            line(LineKind::Verge, r1, c),
        ],
        ..Default::default()
    };
    (part, geo)
}

/// The warnings of each house of a job.
fn checked(houses: &[(RoofPart, RoofGeometry)]) -> Vec<Vec<RoofWarning>> {
    let (parts, geos): (Vec<_>, Vec<_>) = houses.iter().cloned().unzip();
    check(&parts, &geos)
}

/// `got` is one warning, of `kind`, with `value` but for rounding.
fn only(got: &[RoofWarning], kind: WarningKind, value: f64) {
    assert_eq!(got.len(), 1, "{got:?}");
    assert_eq!(got[0].kind, kind);
    near("value", got[0].value, value, 1e-6);
}

#[test]
fn a_sound_roof_is_not_warned_about() {
    assert_eq!(checked(&[house(0.0, 3.0)]), [[]]);
    // Two houses apart, and two in a row with their eaves 2 m apart in
    // height.
    assert_eq!(checked(&[house(0.0, 3.0), house(12.0, 3.0)]), [[], []]);
    assert_eq!(checked(&[house(0.0, 5.0), house(10.0, 3.0)]), [[], []]);
    assert_eq!(negative_lines(&house(0.0, 3.0).1), []);
}

/// The front face drawn 30 cm past the gable wall.
#[test]
fn a_corner_outside_the_eave_outline_is_named_with_its_distance() {
    let (part, mut geo) = house(0.0, 3.0);
    let front = &mut geo.faces[0];
    front.polygon[1][0] = 10.3;
    front.polygon[2][0] = 10.3;
    front.area = 10.3 * 4.0 * SLOPE;
    only(
        &checked(&[(part, geo)])[0],
        WarningKind::OutsideOutline,
        0.3,
    );
}

/// A front face given twice covers its 40 m² of plan twice.
#[test]
fn a_face_given_twice_is_named_with_the_plan_it_doubles() {
    let mut first = house(0.0, 3.0);
    first.1.faces.push(first.1.faces[0].clone());
    let got = checked(&[first, house(12.0, 3.0)]);
    only(&got[0], WarningKind::OverlappingFaces, 40.0);
    assert_eq!(got[1], []);
}

/// The front face reports a tenth more than its outline holds: of two equal
/// faces, a twentieth of the roof. Less than a hundredth is not told.
#[test]
fn an_area_that_is_not_the_faces_is_named_with_its_share() {
    let doctored = |share: f64| {
        let (part, mut geo) = house(0.0, 3.0);
        geo.faces[0].area *= 1.0 + share;
        checked(&[(part, geo)]).remove(0)
    };
    only(&doctored(0.1), WarningKind::AreaMismatch, 0.05);
    only(&doctored(-0.1), WarningKind::AreaMismatch, 0.05);
    assert_eq!(doctored(0.019), []);
}

/// A verge reported once more over 3 m of the ridge.
#[test]
fn a_line_lying_on_another_line_is_named_with_its_length() {
    let mut first = house(0.0, 3.0);
    let onto = line(LineKind::Verge, [2.0, 4.0, 7.0], [5.0, 4.0, 7.0]);
    first.1.lines.push(onto);
    let got = checked(&[first, house(12.0, 3.0)]);
    only(&got[0], WarningKind::DoubledLine, 3.0);
    assert_eq!(got[1], []);
}

/// The verge at the wall of the next house belongs to both: 4 m of plan at
/// 45° on either side of the ridge.
#[test]
fn a_line_two_buildings_both_report_is_named_on_both() {
    let got = checked(&[house(0.0, 3.0), house(10.0, 3.0)]);
    for w in &got {
        only(w, WarningKind::DoubledLine, 8.0 * SLOPE);
    }
}

/// The front face of the second house ends 1.5 m short of its gable wall.
#[test]
fn plan_without_a_roof_is_named_with_its_area() {
    let mut second = house(12.0, 3.0);
    let front = &mut second.1.faces[0];
    front.polygon[1][0] = 20.5;
    front.polygon[2][0] = 20.5;
    front.area = 8.5 * 4.0 * SLOPE;
    let got = checked(&[house(0.0, 3.0), second]);
    assert_eq!(got[0], []);
    only(&got[1], WarningKind::UncoveredPlan, 1.5 * 4.0);
}

/// The front face of the lower house runs on 2 m into the higher house
/// beside it, 2 m below that one's roof.
#[test]
fn roof_under_the_neighbours_roof_is_named_with_its_area() {
    let mut low = house(10.0, 3.0);
    let front = &mut low.1.faces[0];
    front.polygon[0][0] = 8.0;
    front.polygon[3][0] = 8.0;
    front.area = 12.0 * 4.0 * SLOPE;
    let got = checked(&[house(0.0, 5.0), low]);
    assert_eq!(got[0], []);
    only(
        &got[1],
        WarningKind::HiddenUnderNeighbour,
        2.0 * 4.0 * SLOPE,
    );
}

/// 10.25 m taken off the 10 m of ridge; what is taken off the 20 m of eaves
/// leaves some, and a total 4 mm below zero shows as 0,00 m.
#[test]
fn a_line_total_below_zero_is_named_with_its_code() {
    let mut geo = house(0.0, 3.0).1;
    geo.minus_lines = vec![("F".into(), 6.0), ("T".into(), 19.0), ("F".into(), 4.25)];
    let got = negative_lines(&geo);
    only(&got, WarningKind::LineLengthNegative, -0.25);
    assert_eq!(got[0].code.as_deref(), Some("F"));
    geo.minus_lines = vec![("F".into(), 10.004)];
    assert_eq!(negative_lines(&geo), []);
}
