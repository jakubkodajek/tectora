//! MODEL-027 on a house that stands low: a step the merge puts into the
//! house's plane takes the eave of the front wall down by the height between
//! the two planes, under 0 where the eaves are lower than that. The roof is the
//! one the house has 3 m up.

mod support;

use support::*;
use tectora_core::Project;
use tectora_core::check::WarningKind;
use tectora_core::geom::Point2;
use tectora_core::own::{self, OwnError};

/// The eave heights the houses are drawn with. The planes of the gable house
/// are `0.3 tan 15 = 0.08038` apart, those of the hipped one `tan 5 = 0.08749`.
const EAVES: [f64; 6] = [0.0, 0.05, 0.0803, 0.0805, 0.5, 3.0];

/// The figures of a house by hand: the area, the ridge over the eaves, and
/// the lengths by line code.
struct Meant {
    area: f64,
    ridge: f64,
    lines: Vec<(&'static str, f64)>,
}

fn walls(defs: &[(f64, f64, f64)], eave: f64) -> Project {
    project(
        defs.iter()
            .map(|&(x, y, pitch)| edge(x, y, pitch, eave, 0.5))
            .collect(),
    )
}

/// 12 x 8 m between two gables at 15 degrees, the front 4 m wide and beside
/// it 8 m of wall 0.3 m further back, whose plane is the front's too. The
/// eave outline is `13 · 9 - 8 · 0.3 = 114.6`, the front plane rises from
/// `y = -0.2`, the back one from 8.5, so the ridge is `8.7 / 2` in.
fn gable_house(eave: f64) -> Project {
    let defs = [
        (0.0, 0.0, 15.0),
        (4.0, 0.0, G),
        (4.0, 0.3, 15.0),
        (12.0, 0.3, G),
        (12.0, 8.0, 15.0),
        (0.0, 8.0, G),
    ];
    walls(&defs, eave)
}

fn gable_house_by_hand() -> Meant {
    Meant {
        area: 114.6 / cos(15.0),
        ridge: 8.7 / 2.0 * tan(15.0),
        lines: vec![("F", 13.0), ("T", 13.0 + 5.0 + 8.0)],
    }
}

/// The house of the finding: a gable in the south, the north and the west at
/// 30 degrees and the east at 5, 2.4 m of it 1 m further out. The eave outline
/// is `10 · 8 + 1 · 3.4 = 83.4`. The planes of the east and the west meet `s`
/// from the west eave, `s tan 30 = (10 - s) tan 5`; the north one has the
/// triangle of 10 by `s`, the west one the strip `8 s` less its corner.
fn hipped_house(eave: f64) -> Project {
    let defs = [
        (0.0, 0.0, G),
        (10.0, 0.0, 5.0),
        (10.0, 2.4, G),
        (9.0, 2.4, 5.0),
        (9.0, 7.0, 30.0),
        (0.0, 7.0, 30.0),
    ];
    walls(&defs, eave)
}

fn hipped_house_by_hand() -> Meant {
    let s = 10.0 * tan(5.0) / (tan(5.0) + tan(30.0));
    let steep = 10.0 * s / 2.0 + 8.0 * s - s * s / 2.0;
    let ridge = s * tan(30.0);
    let hips = slant(s.hypot(s), ridge) + slant((10.0 - s).hypot(s), ridge);
    Meant {
        area: steep / cos(30.0) + (83.4 - steep) / cos(5.0),
        ridge,
        lines: vec![("F", 8.0 - s), ("G", hips), ("T", 10.0 + 8.0 + 4.6 + 3.4)],
    }
}

/// `p` with every corner where `to` puts it.
fn put(p: &Project, to: impl Fn(f64, f64) -> (f64, f64)) -> Project {
    let mut out = p.clone();
    for e in out.parts.iter_mut().flat_map(|q| &mut q.edges) {
        let (x, y) = to(e.start.x, e.start.y);
        e.start = Point2::new(x, y);
    }
    out
}

/// `p` as drawn, moved, turned by 90 degrees and by 37.3 degrees stored to
/// the millimetre, and mirrored, drawn clockwise and counter-clockwise.
fn poses(p: &Project) -> Vec<(&'static str, Project)> {
    let (sin, cos) = 37.3f64.to_radians().sin_cos();
    let mm = |v: f64| (v * 1000.0).round() / 1000.0;
    let mirrored = put(p, |x, y| (-x, y));
    let mut other_way = mirrored.clone();
    other_way.parts[0].normalize_ccw();
    vec![
        ("as drawn", p.clone()),
        ("moved", put(p, |x, y| (x + 1234.56, y - 987.65))),
        ("turned 90", put(p, |x, y| (-y, x))),
        (
            "turned 37.3",
            put(p, |x, y| (mm(x * cos - y * sin), mm(x * sin + y * cos))),
        ),
        ("mirrored, clockwise", mirrored),
        ("mirrored", other_way),
    ]
}

/// That `low` is the roof `high` standing `by` lower: the same area, lengths,
/// notices, faces and lines, each corner `by` lower.
fn same_but_lower(what: &str, low: &Roof, high: &Roof, by: f64) {
    for (a, b) in low.geos.iter().zip(&high.geos) {
        assert!(a.error.is_none(), "{what}: {:?}", a.error);
        assert_eq!(a.faces.len(), b.faces.len(), "{what}: faces");
        assert_eq!(a.lines.len(), b.lines.len(), "{what}: lines");
        let corners = |g: &tectora_core::roof::RoofGeometry| -> Vec<[f64; 3]> {
            let ends = g.lines.iter().flat_map(|l| [l.a, l.b]);
            let faces = g.faces.iter().flat_map(|f| f.polygon.clone());
            faces.chain(ends).collect()
        };
        let (at, up) = (corners(a), corners(b));
        assert_eq!(at.len(), up.len(), "{what}: corners");
        for (p, q) in at.iter().zip(&up) {
            assert!(
                norm(sub(*p, [q[0], q[1], q[2] - by])) < 1e-6,
                "{what}: {p:?} {q:?}"
            );
        }
    }
    assert_eq!(low.geos.len(), high.geos.len(), "{what}");
    for part in 0..low.geos.len() {
        assert_eq!(kinds(low, part), kinds(high, part), "{what}");
    }
    assert!(
        (low.area - high.area).abs() < 1e-6,
        "{what}: {} {}",
        low.area,
        high.area
    );
    let codes = |r: &Roof| r.lines.keys().cloned().collect::<Vec<_>>();
    assert_eq!(codes(low), codes(high), "{what}");
    for (code, length) in &low.lines {
        assert!(
            (length - high.line(code)).abs() < 1e-6,
            "{what}: {code} {length}"
        );
    }
}

/// The figures of `house` at every height of [`EAVES`] and in every pose are
/// the ones by hand, its ridge as far over its eaves as they say.
fn is_the_roof_by_hand(house: fn(f64) -> Project, meant: &Meant) {
    for (k, (pose, up)) in poses(&house(3.0)).into_iter().enumerate() {
        let high = calc(&up);
        for eave in EAVES {
            let low = calc(&poses(&house(eave))[k].1);
            let what = format!("{pose}, eave {eave}");
            assert!(
                low.geos[0].error.is_none(),
                "{what}: {:?}",
                low.geos[0].error
            );
            assert_eq!(kinds(&low, 0), [WarningKind::MergedPlanes], "{what}");
            near(&what, low.area, meant.area, 1e-6);
            near(&what, low.max_z() - eave, meant.ridge, 1e-6);
            for &(code, length) in &meant.lines {
                near(&format!("{what}, {code}"), low.line(code), length, 1e-6);
            }
            same_but_lower(&what, &low, &high, 3.0 - eave);
        }
    }
}

fn near(what: &str, got: f64, want: f64, tol: f64) {
    assert!((got - want).abs() <= tol, "{what}: {got} for {want}");
}

#[test]
fn a_gable_house_with_a_step_has_its_roof_at_every_eave_height() {
    is_the_roof_by_hand(gable_house, &gable_house_by_hand());
}

#[test]
fn a_hipped_house_with_a_step_has_its_roof_at_every_eave_height() {
    is_the_roof_by_hand(hipped_house, &hipped_house_by_hand());
}

/// Beside another building and with a chimney the roof is joined; two rooms
/// that meet at a corner are calculated room by room.
#[test]
fn a_low_house_with_a_step_is_joined_as_one_higher_up() {
    let joined = |eave: f64| {
        let mut p = gable_house(eave);
        p.parts.push(
            put(&hipped_house(eave), |x, y| (x + 12.0, y + 0.5))
                .parts
                .remove(0),
        );
        p.chimneys.push(tectora_core::model::Chimney {
            corners: [(6.0, 2.0), (6.6, 2.0), (6.6, 2.6), (6.0, 2.6)]
                .map(|(x, y)| Point2::new(x, y))
                .to_vec(),
            height: 0.0,
        });
        p
    };
    let rooms = |eave: f64| {
        // The gable house from its corner (12, 8) on, and there a second room.
        let mut p = gable_house(eave);
        let edges = &mut p.parts[0].edges;
        edges.rotate_left(4);
        for (x, y) in [(12.0, 8.0), (16.0, 8.0), (16.0, 12.0), (12.0, 12.0)]
            .into_iter()
            .rev()
        {
            edges.insert(0, edge(x, y, 15.0, eave, 0.5));
        }
        p
    };
    for (name, job) in [
        ("joined", &joined as &dyn Fn(f64) -> Project),
        ("rooms", &rooms),
    ] {
        let high = calc(&job(3.0));
        assert!(high.geos.iter().all(|g| g.error.is_none()), "{name}");
        let merged = |g: &tectora_core::roof::RoofGeometry| {
            g.warnings
                .iter()
                .any(|w| w.kind == WarningKind::MergedPlanes)
        };
        assert!(high.geos.iter().all(merged), "{name}");
        for eave in EAVES {
            let what = format!("{name}, eave {eave}");
            same_but_lower(&what, &calc(&job(eave)), &high, 3.0 - eave);
        }
    }
}

/// An eave the user puts under 0 is still no roof, though the merge would put
/// a front wall no lower than that itself, or lift it to 0 and above.
#[test]
fn an_eave_drawn_under_zero_is_refused_also_where_planes_are_merged() {
    let refused = |what: &str, p: &Project| {
        let not_valid = matches!(own::generate_project(p), Err(OwnError::NotCovered(_)));
        assert!(not_valid, "{what}");
        let roof = calc(p);
        assert!(roof.geos[0].faces.is_empty(), "{what}");
        let codes: Vec<_> = p.problems().iter().map(|p| p.code).collect();
        assert!(codes.contains(&"eave_negative"), "{what}: {codes:?}");
    };
    for house in [gable_house, hipped_house] {
        for eave in [-0.001, -0.05, -0.5] {
            refused(&format!("all at {eave}"), &house(eave));
            for k in 0..6 {
                let mut p = house(0.0);
                p.parts[0].edges[k].eave_height = eave;
                refused(&format!("wall {k} at {eave}"), &p);
            }
        }
    }
    // The front plane 9 cm under the house's: the merge lifts its eave.
    let mut p = gable_house(0.09);
    p.parts[0].edges[0].eave_height = -0.05;
    refused("lifted", &p);
}
