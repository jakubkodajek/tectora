//! Hostile jobs inside every limit that ran the port for seconds or asked
//! it for gigabytes (INP-004, review of the port of 2026-12-18), by
//! Tectora's own roof core: each ends in a roof or in an error named by
//! rule (MODEL-015), well under the work bound, with no other engine called
//! in. Its own test binary, so that a failed allocation, which aborts the
//! process, fails these tests only.

use tectora_core::calc::{Engine, generate_project_with};
use tectora_core::geom::Point2;
use tectora_core::model::{DEFAULT_MATERIAL, EdgeDef, Project, RoofPart};
use tectora_core::own::OwnError;
use tectora_core::result::{CalcErrorKind, RoofGeometry};
use tectora_core::work::{LIMIT, bounded_by};

/// The job's roofs by the own core and the steps they took.
fn calculated(p: &Project) -> (Vec<RoofGeometry>, u64) {
    p.check_limits().expect("inside every limit");
    let (r, used) = bounded_by(LIMIT, || generate_project_with(p, Engine::Own));
    let geos = r.unwrap_or_else(|_| panic!("{}: too complex", p.name));
    assert!(
        geos.iter().all(|g| g.calculated_by == Engine::Own),
        "{}: another engine",
        p.name
    );
    (geos, used)
}

fn area(g: &RoofGeometry) -> f64 {
    g.faces.iter().map(|f| f.area).sum()
}

/// An 86 km triangle and, inside it, a building of 13 walls a metre long
/// with pitches of 2 and 135 degrees, whose roof the port put thousands of
/// kilometres away (its plan checks then asked for gigabytes). The own core
/// names the walls that lean out and leaves the triangle its roof.
#[test]
fn a_building_whose_planes_run_out_of_sight_is_refused_by_name() {
    let p = Project::from_json(include_str!("support/far_faces.json")).unwrap();
    let alone = tectora_core::own::generate_project(&p);
    assert!(
        matches!(alone, Err(OwnError::NotCovered(_))),
        "{:?}",
        alone.err()
    );
    let (geos, used) = calculated(&p);
    assert_eq!(geos.len(), 2);
    assert!(geos[0].error.is_none(), "{:?}", geos[0].error);
    let e = geos[1].error.as_ref().expect("a named error");
    assert_eq!(e.kind, CalcErrorKind::NotCovered, "{e:?}");
    assert!(geos[1].faces.is_empty());
    assert!(used < LIMIT / 1000, "{used} steps");
}

/// A 7 x 8 m house between gables, overhang 0.5: the 17-degree plane from
/// the north eave at 2 m is at `2 + 9 tan 17 = 4.75` over the south eave
/// line, below the south plane's eave at 5, so it covers the whole eave
/// outline alone: `8 x 9 / cos 17` m². (The port ran it 35 m past the walls,
/// 490 m².)
#[test]
fn a_low_plane_under_the_other_eave_ends_at_the_eave_outline() {
    let p = Project::from_json(include_str!("support/far_low_face.json")).unwrap();
    let (geos, _) = calculated(&p);
    assert!(geos[0].error.is_none(), "{:?}", geos[0].error);
    let want = 8.0 * 9.0 / 17f64.to_radians().cos();
    assert!((area(&geos[0]) - want).abs() < 1e-6, "{}", area(&geos[0]));
}

/// A comb: a 5 m deep building with `teeth` wings of 1 x 3 m on its north,
/// 1 m apart, `4 teeth + 2` walls, standing at `y`.
fn comb(teeth: usize, y: f64) -> RoofPart {
    let w = teeth as f64 * 2.0;
    let mut pts = vec![(0.0, y), (w, y)];
    for t in 0..teeth {
        let x = w - 2.0 * t as f64;
        pts.extend([
            (x, y + 8.0),
            (x - 1.0, y + 8.0),
            (x - 1.0, y + 5.0),
            (x - 2.0, y + 5.0),
        ]);
    }
    let edges = pts.into_iter().map(|(x, y)| EdgeDef {
        start: Point2::new(x, y),
        pitch_deg: 35.0,
        eave_height: 3.0,
        overhang: 0.5,
        half_hip: None,
        breaks: Vec::new(),
        priority: 0,
        direction_rad: None,
        clad: false,
        source: None,
        material: DEFAULT_MATERIAL,
    });
    RoofPart::new(format!("C{y}"), edges.collect())
}

/// Combs of many walls calculate within a tenth of the bound. The overhangs
/// of the teeth close the 1 m between them, so the eave outline of a comb of
/// `t` teeth is `2t + 1` by 6 m and, from the first tooth's west side on,
/// `2t` by 3 m more, all at 35 degrees: `(18t + 6) / cos 35` m².
#[test]
fn combs_of_hundreds_of_walls_calculate_well_under_the_bound() {
    for (n, teeth) in [(4, 60), (1, 124)] {
        let mut p = Project::new("combs");
        p.parts = (0..n).map(|i| comb(teeth, i as f64 * 20.0)).collect();
        let (geos, used) = calculated(&p);
        assert_eq!(geos.len(), n);
        let want = (18.0 * teeth as f64 + 6.0) / 35f64.to_radians().cos();
        for g in &geos {
            assert!(g.error.is_none(), "{:?}", g.error);
            assert!((area(g) - want).abs() < 1e-6, "{}, by hand {want}", area(g));
        }
        assert!(used < LIMIT / 10, "{used} steps");
    }
}

/// The comb of 124 teeth with an overhang of 300 m and every eave 1 cm above
/// the one before: each overhang comes to every wall, 137,268 pairs, each a
/// recess that may close over a lower roof (`MODEL-017`). The question
/// whether it does compares no pair with every other and counts its steps, so
/// the job ends at a tenth of the bound in about the time that takes
/// (a second or two unoptimised; comparing them took minutes that no bound
/// saw, 9 s optimised).
#[test]
fn a_comb_with_stepped_eaves_and_overhangs_past_every_wall_stops_at_the_bound() {
    let mut part = comb(124, 0.0);
    for (i, e) in part.edges.iter_mut().enumerate() {
        e.eave_height = 3.0 + 0.01 * i as f64;
        e.overhang = 300.0;
    }
    let mut p = Project::new("stepped comb");
    p.parts = vec![part];
    p.check_limits().expect("inside every limit");
    let start = std::time::Instant::now();
    let (r, used) = bounded_by(LIMIT / 10, || generate_project_with(&p, Engine::Own));
    let took = start.elapsed();
    assert!(r.is_err(), "it calculates within {used} steps");
    assert!(took < std::time::Duration::from_secs(20), "{took:?}");
}
