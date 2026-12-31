//! `INP-007` for flat roofs, towers and hand-drawn items: what no write
//! introduces, and what a job that has it is told.
//!
//! The house is 10 x 8 m with a gable roof of 35 degrees over the long walls,
//! eaves at 3 m, 0.5 m of overhang: its plan with the overhangs is 11 x 9 m,
//! its ridge lies at 3 + 4 tan 35 = 5.801 m (the eave is measured at the
//! overhang line: 6.151 m).

use tectora_core::check::{FAR, FLAT_ROOF, RoofWarning, WarningKind as K, job_warnings};
use tectora_core::commands::{self, RestoredObjects};
use tectora_core::edit::check_written;
use tectora_core::edit::dormers::{DormerKind, build_dormer, default_params};
use tectora_core::edit::height::{set_part_eave_height, set_part_height};
use tectora_core::edit::plain_edge;
use tectora_core::edit::towers::{TowerPreset, preset, set_tower};
use tectora_core::edit::transform::{ItemKind, ItemRef};
use tectora_core::geom::Point2;
use tectora_core::model::{Chimney, ManualFace, ManualLine, Project, RoofPart, RoofWindow};
use tectora_core::quantities::{object_counts, roof_totals};
use tectora_core::tower::{Tower, TowerShape, TowerTier};

const RIDGE: f64 = 6.150_934;

fn building(x: f64, y: f64, w: f64, d: f64, eave: f64, overhang: f64) -> RoofPart {
    let e = |x, y, pitch| plain_edge(Point2::new(x, y), pitch, eave, overhang);
    RoofPart::new(
        "House",
        vec![
            e(x, y, 35.0),
            e(x + w, y, 90.0),
            e(x + w, y + d, 35.0),
            e(x, y + d, 90.0),
        ],
    )
}

fn house() -> Project {
    let mut p = Project::new("House");
    p.parts.push(building(0.0, 0.0, 10.0, 8.0, 3.0, 0.5));
    p
}

fn flat(mut p: Project) -> Project {
    p.flat_roof = true;
    p
}

fn block(x: f64, y: f64, w: f64, d: f64, height: f64) -> Chimney {
    let at = |x, y| Point2::new(x, y);
    Chimney {
        corners: vec![at(x, y), at(x + w, y), at(x + w, y + d), at(x, y + d)],
        height,
    }
}

fn dormer(p: &mut Project, x: f64) {
    let d = default_params(DormerKind::Gable, Point2::new(x, 1.0), 0.0, 5.0);
    p.dormers.push(build_dormer(&d));
}

fn line(a: [f64; 3], b: [f64; 3], code: &str) -> ManualLine {
    ManualLine {
        a,
        b,
        code: code.into(),
        length: None,
        label: String::new(),
        material: 1,
    }
}

fn face(x: f64, y: f64, w: f64, d: f64, pitch_deg: f64) -> ManualFace {
    ManualFace {
        points: block(x, y, w, d, 0.0).corners,
        pitch_deg,
        label: String::new(),
        material: 1,
    }
}

fn tier(rise: f64, top_width: f64) -> TowerTier {
    TowerTier {
        rise,
        top_width,
        bulge: 0.0,
        material: 1,
    }
}

fn tower(x: f64, y: f64, base: f64, tiers: Vec<TowerTier>) -> Tower {
    Tower {
        tiers,
        ..Tower::pyramid(Point2::new(x, y), 2.0, base, 1.0)
    }
}

/// Every warning of the job with its building.
fn warned(p: &Project) -> Vec<(usize, RoofWarning)> {
    let geos = tectora_core::calc::generate_project(p);
    (geos.iter().enumerate())
        .flat_map(|(i, g)| g.warnings.iter().map(move |w| (i, w.clone())))
        .collect()
}

fn kinds(p: &Project) -> Vec<K> {
    warned(p).iter().map(|(_, w)| w.kind).collect()
}

/// The one warning of the job, a tower of unusual size aside.
fn only(p: &Project) -> RoofWarning {
    let mut all = warned(p);
    all.retain(|(_, w)| w.kind != K::UnusualTowerSize);
    assert_eq!(all.len(), 1, "{all:?}");
    all[0].1.clone()
}

fn near(got: f64, want: f64) {
    assert!((got - want).abs() < 0.006, "{got} for {want}");
}

/// The refusal of the change on each of the two routes of the core.
fn refused(before: &Project, after: &Project) -> String {
    let e = check_written(Some(before), after).expect_err("refused");
    assert_eq!(e.code, "not_buildable");
    let save = commands::check_write(Some(before), after).expect_err("the save refuses it too");
    assert_eq!((save.code, &save.detail), (e.code, &e.detail));
    e.detail
}

// Flat roofs.

/// SPEC-01: 11 x 9 m and a building of 10 x 4 m over its corner share
/// 5.5 x 4 m; two beside each other the two overhangs of the wall they share.
#[test]
fn level_flat_roofs_on_each_other_are_told_with_the_plan_they_share() {
    let mut p = flat(house());
    assert_eq!(kinds(&p), []);
    p.parts.push(building(5.0, 2.0, 10.0, 4.0, 3.0, 0.0));
    let w = warned(&p);
    assert_eq!(w.len(), 1, "{w:?}");
    assert_eq!((w[0].0, w[0].1.kind), (1, K::OverlappingFaces));
    near(w[0].1.value, 22.0);
    near(roof_totals(&p).roof_area, 139.0);

    p.parts[1] = p.parts[0].clone();
    near(only(&p).value, 99.0);
    p.parts[1] = building(10.0, 0.0, 6.0, 8.0, 3.0, 0.5);
    near(only(&p).value, 9.0);
    // Without overhangs they touch.
    p.parts = vec![
        building(0.0, 0.0, 10.0, 8.0, 3.0, 0.0),
        building(10.0, 0.0, 6.0, 8.0, 3.0, 0.0),
    ];
    assert_eq!(kinds(&p), []);
}

/// A block standing over a lower flat roof: the roof within its walls is
/// hidden, that under its overhang is real.
#[test]
fn a_flat_roof_that_runs_on_within_a_higher_building_is_told() {
    let mut p = flat(house());
    p.parts.push(building(2.0, 2.0, 4.0, 3.0, 6.0, 0.5));
    let w = warned(&p);
    assert_eq!(w.len(), 1, "{w:?}");
    assert_eq!((w[0].0, w[0].1.kind), (0, K::HiddenUnderNeighbour));
    near(w[0].1.value, 12.0);
}

/// SPEC-03.
#[test]
fn a_flat_roof_of_walls_with_two_coverings_says_which_is_not_used() {
    let mut p = house();
    p.parts[0].edges[2].material = 4;
    assert_eq!(kinds(&p), []);
    let w = only(&flat(p));
    assert_eq!(
        (w.kind, w.edges.as_slice()),
        (K::MergedMaterials, &[0, 2][..])
    );
    assert_eq!(w.code.as_deref(), Some(FLAT_ROOF));
}

/// SPEC-02: a face drawn over the roof, and a tower that starts under it.
#[test]
fn a_flat_roof_has_the_warnings_of_what_lies_on_it() {
    let mut p = flat(house());
    p.manual_faces.push(face(0.0, 0.0, 10.0, 8.0, 0.0));
    let w = only(&p);
    assert_eq!(w.kind, K::ManualFaceOverRoof);
    near(w.value, 80.0);
    p.manual_faces.clear();
    p.towers.push(tower(5.0, 4.0, 0.0, vec![tier(2.0, 0.0)]));
    let w = only(&p);
    assert_eq!((w.kind, w.value), (K::TowerBaseBelowRoof, 3.0));
    p.towers[0].base_height = 3.0;
    assert_eq!(kinds(&p), []);
    // A window larger than the roof is named, once.
    p.towers.clear();
    p.windows.push(RoofWindow {
        x: 1.0,
        y: 1.0,
        width: 20.0,
        height: 20.0,
    });
    let over: Vec<_> = (warned(&p).into_iter())
        .filter(|(_, w)| w.kind == K::CutExceedsFace)
        .collect();
    assert_eq!(over.len(), 1, "{over:?}");
    assert_eq!(over[0].1.item, Some(0));
    near(over[0].1.value, 400.0 - 99.0);
}

fn window(x: f64, y: f64, width: f64, height: f64) -> RoofWindow {
    RoofWindow {
        x,
        y,
        width,
        height,
    }
}

/// The area and the abutments (`WV`) of `p`, which the breakdown gives too.
fn figures(p: &Project) -> (f64, f64) {
    let geos = tectora_core::calc::generate_project(p);
    let t = roof_totals(p);
    let b = tectora_core::breakdown::breakdown(p);
    near(b.roof_area, t.roof_area);
    let took: f64 = geos[0].openings.iter().map(|o| o.area).sum();
    near(b.parts[0].deducted, took);
    near(b.parts[0].roof_area, 99.0 - took);
    (t.roof_area, wv(p))
}

/// The abutments (`WV`) of `p`, m.
fn wv(p: &Project) -> f64 {
    let geos = tectora_core::calc::generate_project(p);
    let lines = tectora_core::quantities::dacad_line_totals_of(&geos, p);
    lines.get("WV").copied().unwrap_or(0.0)
}

/// MATH-001 (`GEO-005`, `MODEL-019`): the roof is 11 x 9 = 99 m2, from
/// (-0.5, -0.5) to (10.5, 8.5). A window of 20 x 20 m at (1, 1) lies on
/// 9.5 x 7.5 = 71.25 m2 of it, one of 2 x 2 m at (9.5, 7.5) on 1 m2.
#[test]
fn a_window_takes_off_a_flat_roof_what_lies_on_it() {
    let with = |w: &[RoofWindow]| {
        let mut p = flat(house());
        p.windows = w.to_vec();
        p
    };
    near(figures(&with(&[window(1.0, 1.0, 20.0, 20.0)])).0, 27.75);
    let p = with(&[window(9.5, 7.5, 2.0, 2.0)]);
    near(figures(&p).0, 98.0);
    let cut = &tectora_core::calc::generate_project(&p)[0].window_cuts[0];
    assert_eq!((cut.width, cut.height), (2.0, 2.0));
    near(cut.taken, 1.0);
    // Two that share 1 m2 each take their own, as on a pitched roof.
    let two = with(&[window(1.0, 1.0, 2.0, 2.0), window(2.0, 2.0, 2.0, 2.0)]);
    near(figures(&two).0, 91.0);
    // Two that together take more than there is leave nothing, not less.
    let two = with(&[window(-0.5, -0.5, 20.0, 20.0), window(1.0, 1.0, 20.0, 20.0)]);
    near(figures(&two).0, 0.0);
    let over = |(_, w): &(usize, RoofWarning)| (w.kind == K::CutExceedsFace).then_some(w.value);
    near(warned(&two).iter().find_map(over).unwrap(), 800.0 - 99.0);
}

/// MATH-001: only what lies beside the chimneys and openings is taken off for
/// a window: 2 x 2 m of which a chimney has 1 m2.
#[test]
fn a_window_in_a_chimney_is_not_taken_off_a_flat_roof_twice() {
    let mut p = flat(house());
    p.windows.push(window(2.0, 2.0, 2.0, 2.0));
    p.chimneys.push(block(3.0, 3.0, 2.0, 2.0, 5.0));
    assert_eq!(figures(&p), (99.0 - 7.0, 8.0));
    p.roof_openings.push(block(1.0, 1.0, 4.0, 4.0, 0.0));
    near(figures(&p).0, 99.0 - 16.0);
}

/// `GEO-009`: the list books the window whole, and the chimney on the same
/// roof with its own size, whatever of the window lies beside the roof.
#[test]
fn the_list_of_a_flat_roof_books_a_window_whole_and_the_chimney_as_it_is() {
    let mut p = flat(house());
    p.chimneys.push(block(2.0, 2.0, 1.0, 1.0, 5.0));
    p.windows.push(window(9.5, 7.5, 2.0, 2.0));
    let opts = tectora_core::export::ListOptions::new("", "");
    let list = tectora_core::export::dacad_list(&p, &opts);
    for row in [
        "Z1.01 0,00° 99,000m",
        ":1 0,00° -1,000m",
        "/2 0,00° -4,000m",
    ] {
        assert!(list.contains(row), "{row}: {list}");
    }
    let geos = tectora_core::calc::generate_project(&p);
    let own = tectora_core::export::cutout_deductions(&p, &geos);
    near(own[0].unwrap(), 1.0);
}

/// MATH-002 (`MODEL-019`): chimneys that overlap are one, and an opening
/// takes nothing off where a chimney did.
#[test]
fn objects_on_each_other_are_taken_off_a_flat_roof_once() {
    let with = |c: &[Chimney], o: &[Chimney]| {
        let mut p = flat(house());
        p.chimneys = c.to_vec();
        p.roof_openings = o.to_vec();
        figures(&p)
    };
    let c = |x, y| block(x, y, 2.0, 2.0, 5.0);
    // 3 x 2 m together.
    let (area, wv) = with(&[c(2.0, 2.0), c(3.0, 2.0)], &[]);
    near(area, 93.0);
    near(wv, 10.0);
    let (area, wv) = with(&[c(2.0, 2.0), c(2.0, 2.0)], &[]);
    near(area, 95.0);
    near(wv, 8.0);
    // Side by side, drawn 1 mm apart: no abutment between them.
    let (area, wv) = with(&[c(2.0, 2.0), c(4.001, 2.0)], &[]);
    near(area, 91.0);
    assert!((wv - 12.0).abs() < 0.011, "{wv}");
    // Four round a court of 1 x 1 m: the roof in it ends on them too.
    let ring = [
        block(1.0, 1.0, 3.0, 1.0, 5.0),
        block(1.0, 3.0, 3.0, 1.0, 5.0),
        block(1.0, 1.0, 1.0, 3.0, 5.0),
        block(3.0, 1.0, 1.0, 3.0, 5.0),
    ];
    let (area, wv) = with(&ring, &[]);
    near(area, 91.0);
    near(wv, 16.0);
    // An opening half in a chimney gives no lines of its own.
    let (area, wv) = with(&[c(2.0, 2.0)], &[c(3.0, 2.0)]);
    near(area, 93.0);
    near(wv, 8.0);
}

/// GAP-MATH-006 (`MODEL-019`): a chimney or an opening that reaches past the
/// roof takes off what of it lies on the roof, with abutments only there.
#[test]
fn an_object_past_the_edge_of_a_flat_roof_is_cut_to_it() {
    let chimney = |x, y, w, d| {
        let mut p = flat(house());
        p.chimneys.push(block(x, y, w, d, 5.0));
        figures(&p)
    };
    // 1 x 2 m of it on the roof, over the east eave at x = 10.5.
    let (area, wv) = chimney(9.5, 2.0, 2.0, 2.0);
    near(area, 97.0);
    near(wv, 4.0);
    // Over the corner: 1 x 1 m.
    let (area, wv) = chimney(9.5, 7.5, 2.0, 2.0);
    near(area, 98.0);
    near(wv, 2.0);
    // A side on the eave itself, inside and outside the roof.
    let (area, wv) = chimney(8.5, 2.0, 2.0, 2.0);
    near(area, 95.0);
    near(wv, 6.0);
    assert_eq!(chimney(10.5, 2.0, 2.0, 2.0), (99.0, 0.0));
    // Over the whole roof.
    let (area, wv) = chimney(-2.0, -2.0, 20.0, 20.0);
    near(area, 0.0);
    near(wv, 0.0);
    let mut p = flat(house());
    p.roof_openings.push(block(9.5, 2.0, 2.0, 2.0, 0.0));
    assert_eq!(figures(&p), (97.0, 0.0));
}

/// The end of a notch lies on the side of a chimney whose corners are all away
/// from the edge: a U of 10 x 8 m with a notch from x = 4 to 6 down to y = 4,
/// 72 m2. The chimney from (3, 2) to (7, 4) has 12 m of sides, 2 of them along
/// the notch, where no roof is beside it.
#[test]
fn a_chimney_at_the_end_of_a_notch_has_no_abutment_along_it() {
    let mut p = flat(house());
    let e = |x, y| plain_edge(Point2::new(x, y), 45.0, 3.0, 0.0);
    p.parts[0].edges = vec![
        e(0.0, 0.0),
        e(10.0, 0.0),
        e(10.0, 8.0),
        e(6.0, 8.0),
        e(6.0, 4.0),
        e(4.0, 4.0),
        e(4.0, 8.0),
        e(0.0, 8.0),
    ];
    p.chimneys.push(block(3.0, 2.0, 4.0, 2.0, 5.0));
    near(roof_totals(&p).roof_area, 64.0);
    near(wv(&p), 10.0);
}

/// `MODEL-019`: a tower's shaft is cut out of a flat roof as a chimney is, also
/// where it reaches over the edge; the roof is 99 m2 up to (10.5, 8.5).
#[test]
fn a_tower_shaft_over_the_edge_of_a_flat_roof_is_cut_to_it() {
    let roof = |p: &Project| {
        let geos = tectora_core::calc::generate_project(p);
        (geos[0].faces[0].area, wv(p))
    };
    let with = |x, y| {
        let mut p = flat(house());
        p.towers.push(tower(x, y, 6.0, vec![tier(2.0, 0.0)]));
        p
    };
    let is = |p: &Project, area: f64, sides: f64| {
        let got = roof(p);
        near(got.0, area);
        near(got.1, sides);
    };
    // 2 x 2 m round the corner of the roof: 1 x 1 m of it.
    let corner = with(10.5, 8.5);
    is(&corner, 98.0, 2.0);
    let opts = tectora_core::export::ListOptions::new("", "");
    let list = tectora_core::export::dacad_list(&corner, &opts);
    assert!(list.contains("Z1.01:1 0,00° -1,000m"), "{list}");
    // Over the east eave with 1.5 x 2 m on the roof.
    is(&with(10.0, 4.0), 96.0, 5.0);
    // Half on a chimney of 2 x 2 m: 3 x 2 m together.
    let mut on_chimney = with(6.0, 4.0);
    on_chimney.chimneys.push(block(4.0, 3.0, 2.0, 2.0, 5.0));
    is(&on_chimney, 93.0, 10.0);
    // A round one of 1 m radius, half on the roof: half a circle, its outline
    // the polygon of the same area.
    let mut round = with(10.5, 4.0);
    round.towers[0].shape = TowerShape::Circle;
    is(&round, 99.0 - std::f64::consts::FRAC_PI_2, 3.1466);
}

/// `MODEL-012`: turned with its building and rounded to millimetres, a chimney
/// with a side on the eave, two that touch and one over the edge keep their
/// area and their abutments but for that rounding.
#[test]
fn chimneys_on_a_flat_roof_do_not_depend_on_its_direction() {
    let mut p = flat(house());
    p.chimneys = vec![
        block(8.5, 2.0, 2.0, 2.0, 5.0),
        block(2.0, 2.0, 2.0, 2.0, 5.0),
        block(4.0, 2.0, 1.0, 2.0, 5.0),
        block(6.0, 7.5, 2.0, 2.0, 5.0),
    ];
    // 4 + 6 + 2 m2; 6 m, round 3 x 2 m, and 2 + 1 + 1 m.
    assert_eq!(figures(&p), (87.0, 20.0));
    for step in 1..72 {
        let (sin, cos) = (f64::from(step) * 5.0).to_radians().sin_cos();
        let round = |v: f64| (v * 1000.0).round() / 1000.0;
        let turned = |q: &mut Point2| {
            let (x, y) = (q.x, q.y);
            *q = Point2::new(round(cos * x - sin * y), round(sin * x + cos * y));
        };
        let mut t = p.clone();
        t.parts[0]
            .edges
            .iter_mut()
            .for_each(|e| turned(&mut e.start));
        (t.chimneys.iter_mut().flat_map(|c| &mut c.corners)).for_each(turned);
        let (area, sides) = (roof_totals(&t).roof_area, wv(&t));
        assert!((area - 87.0).abs() < 0.03, "{step}: {area}");
        assert!((sides - 20.0).abs() < 0.03, "{step}: {sides}");
    }
}

/// A chimney in the inner corner of an L has all its corners on the roof or
/// its sides; one across the notch loses what lies in the notch. 10 x 8 m
/// without its 5 x 4 m corner: 60 m2.
#[test]
fn a_chimney_across_the_notch_of_an_l_is_cut_to_the_flat_roof() {
    let mut p = flat(house());
    let e = |x, y| plain_edge(Point2::new(x, y), 35.0, 3.0, 0.0);
    p.parts[0].edges = vec![
        e(0.0, 0.0),
        e(10.0, 0.0),
        e(10.0, 4.0),
        e(5.0, 4.0),
        e(5.0, 8.0),
        e(0.0, 8.0),
    ];
    // Its east side goes on the line of the notch's west wall.
    p.chimneys.push(block(3.0, 3.0, 2.0, 3.0, 5.0));
    let t = roof_totals(&p);
    near(t.roof_area, 54.0);
    // 2 + 3 + 2 and the metre of the east side below the notch.
    near(wv(&p), 8.0);
    // Triangle with its corners on both arms: the hypotenuse from (9, 3)
    // to (4, 7) crosses the notch.
    let at = |x, y| Point2::new(x, y);
    p.chimneys[0].corners = vec![at(4.0, 3.0), at(9.0, 3.0), at(4.0, 7.0)];
    let t = roof_totals(&p);
    // Its 10 m2 less the triangle in the notch: at x = 5 the side is at
    // y = 6.2, at y = 4 at x = 7.75.
    near(t.roof_area, 60.0 - 10.0 + 2.75 * 2.2 / 2.0);
}

/// SEQ-11 and OBJ-13: what lies beside a flat roof, and its dormers.
#[test]
fn objects_beside_a_flat_roof_and_its_dormers_do_not_count_as_on_it() {
    let mut p = flat(house());
    dormer(&mut p, 4.0);
    p.windows.push(RoofWindow {
        x: 19.0,
        y: 2.0,
        width: 0.8,
        height: 1.4,
    });
    p.chimneys.push(block(19.0, 5.0, 0.6, 0.6, 5.0));
    p.chimneys.push(block(4.0, 5.0, 0.6, 0.6, 5.0));
    p.roof_openings.push(block(17.0, 5.0, 0.6, 0.6, 0.0));
    let off = [
        K::WindowOffRoof,
        K::ChimneyOffRoof,
        K::OpeningOffRoof,
        K::FlatRoofDormer,
    ];
    assert_eq!(kinds(&p), off);
    let c = object_counts(&p, &tectora_core::calc::generate_project(&p));
    assert_eq!(
        (c.dormers.on_roof, c.dormers.left_out.as_slice()),
        (0, &[0][..])
    );
    assert_eq!(
        (c.windows.on_roof, c.windows.off_roof.as_slice()),
        (0, &[0][..])
    );
    assert_eq!(
        (c.chimneys.on_roof, c.chimneys.off_roof.as_slice()),
        (1, &[0][..])
    );
    assert_eq!(c.roof_openings.on_roof, 0);
    // One without an area is left out by its own problem, and the others
    // keep their numbers.
    p.chimneys.insert(0, block(1.0, 1.0, 0.0, 1.0, 5.0));
    let chimney = |(_, w): &(usize, RoofWarning)| (w.kind == K::ChimneyOffRoof).then_some(w.item);
    assert_eq!(warned(&p).iter().find_map(chimney), Some(Some(1)));
}

/// OBJ-13: refused where the write adds it, not where the job becomes flat,
/// is edited, or has its building copied.
#[test]
fn no_write_puts_a_dormer_on_a_flat_roof() {
    let was = flat(house());
    let mut with = was.clone();
    dormer(&mut with, 4.0);
    assert!(refused(&was, &with).starts_with("flat_roof_dormer: dormer 0: "));
    let pitched = Project {
        flat_roof: false,
        ..with.clone()
    };
    assert_eq!(check_written(Some(&pitched), &with), Ok(()));
    let mut moved = with.clone();
    moved.dormers.clear();
    dormer(&mut moved, 5.0);
    assert_eq!(check_written(Some(&with), &moved), Ok(()));
    let mut two = with.clone();
    dormer(&mut two, 1.0);
    assert!(refused(&with, &two).starts_with("flat_roof_dormer: dormer 1: "));
    two.parts.push(building(30.0, 0.0, 10.0, 8.0, 3.0, 0.5));
    assert_eq!(check_written(Some(&with), &two), Ok(()));
    // A building beside another dormer is no copy of it.
    let d = default_params(DormerKind::Hip, Point2::new(1.0, 1.0), 0.0, 5.0);
    two.dormers[1] = build_dormer(&d);
    assert!(refused(&with, &two).starts_with("flat_roof_dormer: dormer 1: "));
    // Undo of its deletion.
    let own = RestoredObjects {
        dormers: with.dormers.clone(),
        ..Default::default()
    };
    commands::check_write_restoring(Some(&was), &with, &own).unwrap();
}

// Towers.

/// SPEC-04: 20 m beyond the shaft and no more, whatever the way there.
#[test]
fn no_write_makes_a_tower_far_wider_than_its_shaft() {
    let was = house();
    let with = |t: Tower| Project {
        towers: vec![t],
        ..was.clone()
    };
    let wide = |w: f64| tower(5.0, 4.0, 7.0, vec![tier(1.0, w)]);
    assert_eq!(check_written(Some(&was), &with(wide(42.0))), Ok(()));
    for t in [
        wide(42.1),
        wide(200.0),
        tower(5.0, 4.0, 7.0, vec![tier(0.0, 100.0), tier(0.001, 0.0)]),
        // The longer side of a shaft grows by as many times: 1 x 9 m to 5 x 45.
        Tower {
            width: 1.0,
            depth: Some(9.5),
            ..wide(5.5)
        },
    ] {
        let e = refused(&was, &with(t.clone()));
        assert!(e.starts_with("tower_tier_size: tower 0: "), "{e}");
        let e = set_tower(&mut was.clone(), None, t).unwrap_err();
        assert!(e.ends_with("(tower_tier_size)"), "{e}");
    }
    // A stored one calculates, moves, comes back and gets narrower.
    let stored = with(wide(200.0));
    assert!(roof_totals(&stored).roof_area > 40_000.0);
    let mut moved = stored.clone();
    moved.towers[0].center.x += 1.0;
    assert_eq!(check_written(Some(&stored), &moved), Ok(()));
    set_tower(&mut moved, Some(0), wide(150.0)).unwrap();
    assert_eq!(check_written(Some(&stored), &moved), Ok(()));
    set_tower(&mut moved, Some(0), wide(180.0)).unwrap_err();
    let own = RestoredObjects {
        towers: stored.towers.clone(),
        ..Default::default()
    };
    commands::check_write_restoring(Some(&was), &stored, &own).unwrap();
}

/// SPEC-16: the 1 m wide pyramid upside down on a spire's tip calculates and
/// stands on nothing; a knob or a spike on the tip is a finial.
#[test]
fn a_wide_tier_on_a_point_is_a_notice_and_a_finial_is_not() {
    let mut p = house();
    p.towers
        .push(tower(5.0, 4.0, 7.0, vec![tier(2.0, 0.0), tier(1.0, 1.0)]));
    assert_eq!(check_written(Some(&house()), &p), Ok(()));
    let w = only(&p);
    assert_eq!(
        (w.kind, w.towers.as_slice()),
        (K::TowerTierOnPoint, &[0][..])
    );
    near(w.value, 1.0);
    assert!(w.kind.is_notice());
    for fine in [
        // A diamond of 0.4 m, a ball of 0.3 m, a spike, and no point at all.
        vec![tier(2.0, 0.0), tier(0.2, 0.4), tier(0.2, 0.0)],
        vec![
            tier(2.0, 0.0),
            TowerTier {
                bulge: 0.15,
                ..tier(0.3, 0.0)
            },
        ],
        vec![tier(2.0, 0.0), tier(1.0, 0.0)],
        vec![tier(2.0, 1.0), tier(1.0, 0.0)],
    ] {
        p.towers[0].tiers = fine;
        assert!(p.towers[0].problems().is_empty());
        assert_eq!(kinds(&p), []);
    }
}

/// No preset comes near the two rules, at any width a tower may have.
#[test]
fn every_preset_keeps_the_rules_of_a_tower() {
    use TowerPreset::*;
    for kind in [Pyramid, Octagon, Cone, Helm, Onion, Baroque] {
        for w in [0.5, 2.0, 6.0, 30.0] {
            let t = preset(kind, Point2::new(5.0, 4.0), w, 9.0);
            if t.problems().is_empty() {
                let r = set_tower(&mut house(), None, t);
                assert!(r.is_ok(), "{kind:?} {w}: {r:?}");
            }
        }
    }
}

/// SPEC-10, repro A: the second tower's eave, 2 m out and 1 m lower per metre,
/// lies over the first one's shaft and 2 m under its top.
#[test]
fn a_tower_roof_in_another_towers_shaft_is_told() {
    let mut p = house();
    p.towers.push(tower(2.0, 4.0, 9.0, vec![tier(1.0, 0.0)]));
    p.towers.push(tower(4.2, 4.0, 9.0, vec![tier(1.0, 0.0)]));
    assert_eq!(kinds(&p), []);
    p.towers[1].overhang = 2.0;
    let w = only(&p);
    assert_eq!(
        (w.kind, w.towers.as_slice()),
        (K::TowerRoofBlocked, &[1, 0][..])
    );
    near(w.value, 2.0);
    // Where the other one ends below that eave it is free.
    p.towers[0].base_height = 7.0;
    assert_eq!(kinds(&p), []);
}

/// SPEC-10, repro B: a tower beside the house whose roof opens to 20 m at a
/// height of 2 m.
#[test]
fn a_tower_roof_through_the_house_beside_it_is_told() {
    let mut p = house();
    let bowl = vec![tier(1.0, 20.0), tier(1.0, 0.0)];
    p.towers.push(tower(-1.6, 4.0, 1.0, bowl));
    let w = only(&p);
    assert_eq!(
        (w.kind, w.towers.as_slice()),
        (K::TowerRoofBlocked, &[0][..])
    );
    near(w.value, RIDGE - 2.0);
    // Above the house, and beside it with a roof of its own size.
    p.towers[0].base_height = 7.0;
    assert_eq!(kinds(&p), [K::UnusualTowerSize]);
    p.towers[0] = tower(-1.6, 4.0, 1.0, vec![tier(1.0, 0.0)]);
    assert_eq!(kinds(&p), []);
}

/// SPEC-09: a base as an eave, over 30 m, or a roof as tall.
#[test]
fn an_unusually_high_tower_is_a_notice() {
    let mut p = house();
    p.towers.push(tower(5.0, 4.0, 30.0, vec![tier(3.0, 0.0)]));
    assert_eq!(kinds(&p), []);
    p.towers[0].base_height = 500.0;
    let w = only(&p);
    assert_eq!((w.kind, w.value), (K::UnusualTowerHeight, 500.0));
    assert!(w.kind.is_notice());
    p.towers[0] = tower(5.0, 4.0, 9.0, vec![tier(20.0, 1.0), tier(20.0, 0.0)]);
    assert_eq!(only(&p).value, 40.0);
}

/// SPEC-11: each object that would go under the ground is named and the job
/// stays as it was.
#[test]
fn lowering_a_building_puts_nothing_under_the_ground() {
    let refused = |p: &Project, what: &str| {
        for f in [set_part_height, set_part_eave_height] {
            let mut q = p.clone();
            let e = f(&mut q, 0, 0.0).unwrap_err();
            assert!(e.contains(what), "{e}");
            assert_eq!(&q, p);
        }
    };
    let mut p = house();
    p.towers.push(tower(5.0, 4.0, 1.0, vec![tier(2.0, 0.0)]));
    refused(&p, "tower index 0");
    p.towers.clear();
    p.chimneys.push(block(4.0, 2.0, 0.6, 0.6, 2.0));
    refused(&p, "chimney index 0");
    p.chimneys.clear();
    p.manual_lines
        .push(line([2.0, 2.0, 1.0], [4.0, 2.0, 1.0], "F"));
    refused(&p, "line index 0");
    // One drawn in plan has no height to lose: it refuses nothing.
    p.manual_lines[0] = line([2.0, 2.0, 0.0], [4.0, 2.0, 0.0], "F");
    assert!(set_part_height(&mut p, 0, 0.0).unwrap());
    // Down and up again is where it was.
    p.towers.push(tower(5.0, 4.0, 5.0, vec![tier(2.0, 0.0)]));
    p.chimneys.push(block(2.0, 2.0, 0.6, 0.6, 5.0));
    let low = p.clone();
    assert!(set_part_height(&mut p, 0, 3.0).unwrap());
    assert!(set_part_height(&mut p, 0, 0.0).unwrap());
    assert_eq!(p, low);
}

/// SPEC-07: the lengths are squared, so -6 passed as 6.
#[test]
fn the_hip_helper_takes_no_negative_hip() {
    use tectora_core::edit::calc::{hip_pitches, hip_pitches_from_eaves};
    let mut p = house();
    for e in &mut p.parts[0].edges {
        e.pitch_deg = 35.0;
    }
    let edges = &p.parts[0].edges;
    assert!(hip_pitches(edges, 0, 1, 6.0, 5.0, 5.0).is_some());
    assert!(hip_pitches(edges, 0, 1, -6.0, 5.0, 5.0).is_none());
    assert!(hip_pitches_from_eaves(edges, 0, 1, 9.0, 5.0, 5.0).is_some());
    assert!(hip_pitches_from_eaves(edges, 0, 1, -9.0, 5.0, 5.0).is_none());
}

// Hand-drawn faces and lines.

/// SPEC-05.
#[test]
fn a_hand_drawn_face_of_unusual_size_place_or_pitch_is_a_notice() {
    let with = |f: ManualFace| Project {
        manual_faces: vec![f],
        ..house()
    };
    let told = |f| {
        let w = only(&with(f));
        assert!(w.kind.is_notice());
        assert_eq!(w.face, Some(0));
        (w.kind, w.value, w.code)
    };
    assert_eq!(kinds(&with(face(20.0, 0.0, 100.0, 100.0, 0.0))), []);
    let (kind, value, code) = told(face(20.0, 0.0, 1000.0, 1000.0, 0.0));
    assert_eq!((kind, value, code), (K::UnusualFaceSize, 1e6, None));
    let (kind, value, code) = told(face(1510.0, 0.0, 5.0, 5.0, 0.0));
    assert_eq!((kind, value), (K::UnusualFaceSize, 1500.0));
    assert_eq!(code.as_deref(), Some(FAR));
    assert_eq!(kinds(&with(face(11.0, 0.0, 2.0, 2.0, 75.0))), []);
    let (kind, value, _) = told(face(11.0, 0.0, 2.0, 2.0, 89.9));
    assert_eq!((kind, value), (K::UnusualFacePitch, 89.9));
    // A job without a building has them of its own.
    let mut alone = with(face(0.0, 0.0, 2.0, 2.0, 89.9));
    alone.parts.clear();
    let w = job_warnings(&alone, &[]);
    assert_eq!(w.len(), 2, "{w:?}");
    assert_eq!(w[0].kind, K::UnusualFacePitch);
    // And that no building is there (`PROD-011`).
    assert_eq!(
        serde_json::to_value(&w[1]).unwrap(),
        serde_json::json!({ "kind": "manual_only", "value": 1.0, "face": 0 })
    );
}

/// SPEC-06: on the ridge of 11 m; once more for each line; in plan where it
/// has no height; and not for another code or another height.
#[test]
fn a_hand_drawn_line_on_another_line_is_told_with_its_length() {
    let ridge = |code| line([0.0, 4.0, RIDGE], [10.0, 4.0, RIDGE], code);
    let with = |lines: Vec<ManualLine>| Project {
        manual_lines: lines,
        ..house()
    };
    let w = only(&with(vec![ridge("F")]));
    assert_eq!((w.kind, w.line), (K::DoubledLine, Some(0)));
    assert!(!w.kind.is_notice());
    near(w.value, 10.0);
    let three = warned(&with(vec![ridge("F"), ridge("F"), ridge("F")]));
    let lines: Vec<_> = three
        .iter()
        .map(|(_, w)| (w.line, w.value.round()))
        .collect();
    assert_eq!(lines, [(Some(0), 10.0), (Some(1), 10.0), (Some(2), 10.0)]);
    // Half of it, past the end of the roof's.
    let half = line([5.5, 4.0, 0.0], [15.5, 4.0, 0.0], "F");
    near(only(&with(vec![half.clone()])).value, 5.0);
    // Its typed length is what counts twice.
    let typed = ManualLine {
        length: Some(8.0),
        ..half
    };
    near(only(&with(vec![typed.clone()])).value, 4.0);
    let nothing = ManualLine {
        length: Some(0.0),
        ..typed
    };
    assert_eq!(kinds(&with(vec![nothing])), []);
    assert_eq!(kinds(&with(vec![ridge("K")])), []);
    assert_eq!(kinds(&with(vec![ridge("M"), ridge("M")])), []);
    let above = line([0.0, 4.0, 9.0], [10.0, 4.0, 9.0], "F");
    assert_eq!(kinds(&with(vec![above])), []);
    let across = line([5.0, 0.0, 0.0], [5.0, 8.0, 0.0], "F");
    assert_eq!(kinds(&with(vec![across])), []);
}

/// SPEC-12.
#[test]
fn a_hand_drawn_line_that_cannot_be_true_is_a_notice() {
    let told = |l: ManualLine| {
        let p = Project {
            manual_lines: vec![l],
            ..house()
        };
        let all = warned(&p);
        assert!(
            all.iter()
                .all(|(_, w)| w.kind.is_notice() && w.line == Some(0))
        );
        all.iter()
            .map(|(_, w)| (w.kind, w.value))
            .collect::<Vec<_>>()
    };
    let at = |z0, z1, code| line([2.0, 1.0, z0], [4.0, 1.0, z1], code);
    assert_eq!(
        told(line([2.0, 1.0, 0.0], [2.0, 1.0, 30.0], "T")),
        [(K::LineNotLevel, 30.0)]
    );
    assert_eq!(told(at(3.0, 4.0, "F")), [(K::LineNotLevel, 1.0)]);
    assert_eq!(told(at(3.0, 4.0, "G")), []);
    assert_eq!(told(at(3.0, 3.1, "F")), []);
    assert_eq!(told(at(3.0, 3.5, "F")), []);
    assert_eq!(told(at(-50.0, -50.0, "T")), [(K::LineBelowGround, -50.0)]);
    let typed = |length| ManualLine {
        length: Some(length),
        ..at(3.0, 3.0, "T")
    };
    assert_eq!(told(typed(20.0)), []);
    assert_eq!(told(typed(150.0)), [(K::LineTypedLength, 150.0)]);
    // Over 200 m it has its input notice.
    assert_eq!(told(typed(250.0)), []);
}

/// NEW-SPEC-01: down to the ground and up again a sloping line is as long as
/// it was, and stands where it stood.
#[test]
fn a_line_goes_down_and_up_with_its_building() {
    let mut p = house();
    p.manual_lines = vec![
        line([2.0, 0.0, 3.0], [6.0, 4.0, 6.0], "K"),
        line([2.0, 1.0, 0.0], [6.0, 1.0, 0.0], "K"),
        line([2.0, 1.0, 0.0], [6.0, 4.0, 5.0], "K"),
    ];
    let was = p.clone();
    let long = |p: &Project| -> Vec<f64> { p.manual_lines.iter().map(|l| l.length()).collect() };
    for f in [set_part_height, set_part_eave_height] {
        assert!(f(&mut p, 0, 0.0).unwrap());
        for (now, then) in long(&p).iter().zip(long(&was)) {
            assert!((now - then).abs() < 1e-9, "{now} for {then}");
        }
        assert!(f(&mut p, 0, 3.0).unwrap());
        assert_eq!(p.manual_lines, was.manual_lines);
    }
}

/// SPEC-06 again: a step of the plan's 5 cm grid off the ridge, on either
/// side, and a line of a tower.
#[test]
fn a_line_a_grid_step_beside_another_is_on_it() {
    let told = |depth: f64, y: f64| {
        let mut p = Project::new("House");
        p.parts.push(building(0.0, 0.0, 10.0, depth, 3.0, 0.5));
        p.manual_lines = vec![line([0.0, y, 0.0], [10.0, y, 0.0], "F")];
        kinds(&p).contains(&K::DoubledLine)
    };
    // The ridge lies in the middle of the depth.
    for (depth, y) in [
        (8.05, 4.0),
        (8.05, 4.05),
        (8.15, 4.05),
        (8.25, 4.15),
        (9.05, 4.5),
        (8.0, 4.05),
        (8.0, 3.95),
    ] {
        assert!(told(depth, y), "{depth} {y}");
    }
    for y in [4.06, 3.94, 4.1, 3.9] {
        assert!(!told(8.0, y), "{y}");
    }
    // Askew past the ends of the ridge: the piece along it.
    let mut p = house();
    p.manual_lines = vec![line([1.0, 4.0, 0.0], [9.0, 4.05, 0.0], "F")];
    near(only(&p).value, 8.0);
    // The eave of a tower of 2 m with 0.3 m of overhang.
    let mut p = house();
    p.towers.push(Tower {
        overhang: 0.3,
        ..tower(5.0, 4.0, 7.0, vec![tier(2.0, 0.0)])
    });
    p.manual_lines = vec![line([3.7, 2.7, 0.0], [6.3, 2.7, 0.0], "T")];
    near(only(&p).value, 2.6);
    p.manual_lines[0].code = "K".into();
    assert_eq!(kinds(&p), []);
    // Its hips, on a flat roof and in a job without a building too.
    p.towers[0].overhang = 0.0;
    p.manual_lines[0] = line([4.0, 3.0, 0.0], [5.0, 4.0, 0.0], "G");
    assert_eq!(kinds(&p), [K::DoubledLine]);
    p.flat_roof = true;
    assert_eq!(kinds(&p), [K::DoubledLine]);
    p.parts.clear();
    let alone = job_warnings(&p, &[]);
    assert!(alone.iter().any(|w| w.kind == K::DoubledLine), "{alone:?}");
}

/// SPEC-04 again: between a tower's usual size and the bound of 20 m.
#[test]
fn an_unusually_wide_tower_is_a_notice() {
    let with = |t: Tower| Project {
        towers: vec![t],
        ..house()
    };
    let wide = |w: f64| tower(5.0, 4.0, 7.0, vec![tier(1.0, w), tier(1.0, 0.0)]);
    let told = |t: Tower| {
        let all = warned(&with(t));
        (all.into_iter().map(|(_, w)| w)).find(|w| w.kind == K::UnusualTowerSize)
    };
    // 2 m wide: 3 m beyond it is 8 m, three times it is 6 m.
    assert_eq!(told(wide(6.0)), None);
    let w = told(wide(6.1)).unwrap();
    assert!(w.kind.is_notice());
    assert_eq!(w.towers, [0]);
    near(w.value, 2.05);
    near(told(wide(41.9)).unwrap().value, 19.95);
    // Stored beyond the bound; a wide shaft; its curve and its overhang.
    near(told(wide(200.0)).unwrap().value, 99.0);
    let shaft = |w: f64, t: Tower| Tower { width: w, ..t };
    assert_eq!(told(shaft(10.0, wide(16.0))), None);
    assert!(told(shaft(10.0, wide(16.1))).is_some());
    let out = |overhang| Tower {
        overhang,
        ..tower(5.0, 4.0, 60.0, vec![tier(1.0, 0.0)])
    };
    assert_eq!(told(out(3.0)), None);
    near(told(out(3.5)).unwrap().value, 3.5);
    // No preset of a usual size.
    use TowerPreset::*;
    for kind in [Pyramid, Octagon, Cone, Helm, Onion, Baroque] {
        for w in [0.5, 1.0, 2.0, 4.0, 8.0] {
            let t = preset(kind, Point2::new(5.0, 4.0), w, 9.0);
            assert_eq!(told(t), None, "{kind:?} {w}");
        }
    }
}

// Windows and objects past the roof.

/// JOB-02: at 5 degrees the 4 m of plan above the window's foot are a slope of
/// 4.02 m, and the window is 4.5 m high; the list still books it whole.
#[test]
fn a_window_that_no_longer_fits_its_face_is_told() {
    let mut p = house();
    p.windows.push(RoofWindow {
        x: 0.2,
        y: 0.0,
        width: 9.0,
        height: 4.5,
    });
    assert_eq!(kinds(&p), []);
    for e in &mut p.parts[0].edges {
        if e.pitch_deg < 90.0 {
            e.pitch_deg = 5.0;
        }
    }
    let w = only(&p);
    assert_eq!((w.kind, w.item), (K::WindowPastFace, Some(0)));
    near(w.value, 9.0 * (4.5 - 4.0 / 5f64.to_radians().cos()));
}

/// SEQ-08: as placed, no wall edit; the second of two alike is the one named.
#[test]
fn a_window_placed_under_the_ridge_is_told_by_its_number() {
    let mut p = house();
    let window = |y| RoofWindow {
        x: 3.0,
        y,
        width: 0.8,
        height: 1.4,
    };
    p.windows = vec![window(1.0), window(3.99)];
    let w = only(&p);
    assert_eq!((w.kind, w.item), (K::WindowPastFace, Some(1)));
    near(w.value, 1.12 - 0.8 * 0.01 / 35f64.to_radians().cos());
}

/// SEQ-08 again: with its foot on the very ridge nothing is deducted for the
/// window, however it came there; the other one of its size is not named.
#[test]
fn a_window_on_the_ridge_is_told_with_its_whole_area() {
    let window = |x, y| RoofWindow {
        x,
        y,
        width: 0.8,
        height: 1.4,
    };
    let bare = roof_totals(&house()).roof_area;
    for others in [vec![], vec![window(6.0, 1.0)], vec![window(6.0, 7.0)]] {
        for first in [true, false] {
            let mut p = house();
            p.windows = others.clone();
            let i = if first { 0 } else { others.len() };
            p.windows.insert(i, window(3.0, 4.0));
            let w = only(&p);
            assert_eq!((w.kind, w.item), (K::WindowPastFace, Some(i)), "{others:?}");
            near(w.value, 1.12);
            near(roof_totals(&p).roof_area, bare - 1.12 * others.len() as f64);
        }
    }
    // The house 10 x 6 m round a window at 3 m.
    let mut p = Project::new("House");
    p.parts.push(building(0.0, 0.0, 10.0, 6.0, 3.0, 0.5));
    p.windows.push(window(3.0, 3.0));
    assert_eq!(only(&p).kind, K::WindowPastFace);
    // Turned with its house by 30 degrees.
    let mut p = house();
    p.windows.push(window(3.0, 4.0));
    let turn = tectora_core::edit::transform::PlanMap::Rotate {
        centre: Point2::new(0.0, 0.0),
        deg: 30.0,
    };
    tectora_core::edit::transform::transform_part(&mut p, 0, turn, 0);
    assert!(kinds(&p).contains(&K::WindowPastFace), "{:?}", kinds(&p));
}

/// GEO-005: on the top edge of a lean-to against a higher gable a window lies
/// on no face either: nothing is deducted for it, and the list has no row.
#[test]
fn a_window_on_the_top_edge_of_a_lean_to_lies_on_no_face() {
    let e = |x, y, pitch| plain_edge(Point2::new(x, y), pitch, 3.0, 0.0);
    let mut p = Project::new("Lean-to");
    p.parts.push(building(0.0, 0.0, 10.0, 8.0, 6.0, 0.0));
    let lean_to = vec![
        e(10.0, 0.0, 90.0),
        e(14.0, 0.0, 15.0),
        e(14.0, 8.0, 90.0),
        e(10.0, 8.0, 90.0),
    ];
    p.parts.push(RoofPart::new("Lean-to", lean_to));
    let bare = p.clone();
    p.windows.push(RoofWindow {
        x: 10.0,
        y: 2.0,
        width: 0.8,
        height: 1.0,
    });
    let w = only(&p);
    assert_eq!((w.kind, w.item), (K::WindowPastFace, Some(0)));
    assert_eq!(w.code.as_deref(), Some("no_face"));
    near(w.value, 0.8);
    near(roof_totals(&p).roof_area, roof_totals(&bare).roof_area);
    let options = tectora_core::export::ListOptions::new("", "21.11.2026 13:00");
    let list = |p: &Project| tectora_core::export::dacad_list(p, &options);
    assert_eq!(list(&p), list(&bare));
}

/// No object on a roof is silently left out of the figures: whatever lies on
/// a grid of 0.5 m, its edges on the eaves and the ridge, is deducted or told.
#[test]
fn what_is_not_deducted_is_told_wherever_it_lies() {
    for base in [house(), flat(house())] {
        let bare = roof_totals(&base).roof_area;
        for i in 0..=26 {
            for j in 0..=22 {
                let (x, y) = (-1.5 + 0.5 * f64::from(i), -1.5 + 0.5 * f64::from(j));
                for kind in [ItemKind::Window, ItemKind::Chimney, ItemKind::RoofOpening] {
                    let mut p = base.clone();
                    match kind {
                        ItemKind::Window => p.windows.push(RoofWindow {
                            x,
                            y,
                            width: 1.0,
                            height: 1.0,
                        }),
                        ItemKind::Chimney => p.chimneys.push(block(x, y, 1.0, 1.0, 7.0)),
                        _ => p.roof_openings.push(block(x, y, 1.0, 1.0, 0.0)),
                    }
                    let off = bare - roof_totals(&p).roof_area;
                    // The plan of 1 m2, or a window as large, is off.
                    let whole = off > 0.99;
                    assert!(
                        whole || !kinds(&p).is_empty(),
                        "{kind:?} at {x} {y}, flat {}: {off} m2 off, silent",
                        p.flat_roof
                    );
                }
            }
        }
    }
}

/// Addendum 4: stored so, or left so by an edit of the walls.
#[test]
fn an_object_partly_off_the_roof_is_told_with_the_plan_beside_it() {
    let object = |kind| ItemRef { kind, index: 0 };
    for p in [house(), flat(house())] {
        // 0.4 of its 1 m lies past the eave line at y = -0.5.
        let mut q = p.clone();
        q.chimneys.push(block(4.0, -0.9, 1.0, 1.0, 9.0));
        let w = only(&q);
        assert_eq!(w.kind, K::ObjectPartlyOffRoof);
        assert_eq!(w.objects, [object(ItemKind::Chimney)]);
        near(w.value, 0.4);
        let mut q = p.clone();
        q.roof_openings.push(block(10.0, 1.0, 1.0, 1.0, 0.0));
        let w = only(&q);
        assert_eq!(w.objects, [object(ItemKind::RoofOpening)]);
        near(w.value, 0.5);
        let mut q = p.clone();
        q.windows.push(RoofWindow {
            x: 10.0,
            y: 1.0,
            width: 1.0,
            height: 1.0,
        });
        let w = only(&q);
        assert_eq!(w.objects, [object(ItemKind::Window)]);
        let cos = if p.flat_roof {
            1.0
        } else {
            35f64.to_radians().cos()
        };
        near(w.value, 0.5 * cos);
        // On the eave line it is on the roof.
        let mut q = p.clone();
        q.chimneys.push(block(4.0, -0.5, 1.0, 1.0, 9.0));
        assert_eq!(kinds(&q), []);
    }
}

/// GEO-012: a line drawn by plan points lies on the roof. A ridge clicked
/// 20 cm beside the ridge is no slope, one clicked from eave to ridge is, and
/// a line along the ridge is told once, as doubled.
#[test]
fn a_line_laid_on_the_roof_is_told_as_it_lies() {
    use tectora_core::edit::probe::line_end_at;
    let p = house();
    let geos = tectora_core::calc::generate_project(&p);
    let told = |a: (f64, f64), b: (f64, f64)| {
        let at = |q: (f64, f64)| line_end_at(&geos, Point2::new(q.0, q.1));
        let mut q = p.clone();
        q.manual_lines = vec![line(at(a), at(b), "F")];
        warned(&q)
            .into_iter()
            .map(|(_, w)| w.kind)
            .collect::<Vec<_>>()
    };
    assert_eq!(told((4.0, 4.0), (5.0, 3.8)), []);
    assert_eq!(told((4.0, 0.5), (4.0, 3.9)), [K::LineNotLevel]);
    assert_eq!(told((4.0, 4.0), (7.5, 4.0)), [K::DoubledLine]);
    // An end beside every roof lies at height 0.
    assert_eq!(told((9.0, 4.0), (12.0, 4.0)), [K::LineNotLevel]);
}

/// GEO-012 and SPEC-11: an end beside every roof lies at height 0 and goes
/// with its line, whose length stays; the notice says where it is.
#[test]
fn the_end_of_a_line_beside_the_roof_moves_with_its_line() {
    let mut p = house();
    p.manual_lines = vec![line([8.0, 4.0, 5.0], [11.0, 4.0, 0.0], "K")];
    let long = p.manual_lines[0].length();
    assert!(set_part_height(&mut p, 0, 2.0).unwrap());
    assert_eq!(p.manual_lines[0].a[2], 4.0);
    assert_eq!(p.manual_lines[0].b[2], -1.0);
    near(p.manual_lines[0].length(), long);
    assert_eq!(kinds(&p), [K::LineBelowGround]);
}

/// SEQ-05 beside JOB-02: one fact about a window is told once.
#[test]
fn a_window_over_a_covered_house_is_told_once() {
    let mut p = Project::new("Covered");
    p.parts.push(building(0.0, 0.0, 16.0, 12.0, 10.0, 0.5));
    p.parts.push(building(5.0, 2.0, 4.0, 3.0, 3.0, 0.0));
    p.windows.push(RoofWindow {
        x: 6.0,
        y: 3.0,
        width: 0.78,
        height: 1.18,
    });
    let geos = tectora_core::calc::generate_project(&p);
    let told: Vec<&str> = (tectora_core::notices::input_notices(&p, &geos).iter())
        .filter(|n| n.object.is_some())
        .map(|n| n.kind)
        .collect();
    assert_eq!(told, ["object_on_taller_building"]);
    let about = |w: &RoofWarning| w.item.is_some() || !w.objects.is_empty();
    assert!(!geos.iter().flat_map(|g| &g.warnings).any(about));
}
