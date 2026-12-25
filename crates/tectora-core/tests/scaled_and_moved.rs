//! MODEL-002, MODEL-012, MODEL-017, MODEL-020, MODEL-027: roofs `properties.rs`
//! failed on with 20,000 cases (seed 20261103 and others), each as drawn, with
//! figures by hand.

use tectora_core::Project;
use tectora_core::calc::generate_project;
use tectora_core::check::WarningKind;
use tectora_core::geom::Point2;
use tectora_core::model::{DEFAULT_MATERIAL, EdgeDef, RoofPart};
use tectora_core::roof::RoofGeometry;

/// A wall from its first corner: `x`, `y`, pitch, eave height, overhang.
type Wall5 = (f64, f64, f64, f64, f64);

fn edge((x, y, pitch_deg, eave_height, overhang): Wall5, direction_rad: Option<f64>) -> EdgeDef {
    EdgeDef {
        start: Point2::new(x, y),
        pitch_deg,
        eave_height,
        overhang,
        half_hip: None,
        breaks: Vec::new(),
        priority: 0,
        direction_rad,
        clad: false,
        source: None,
        material: DEFAULT_MATERIAL,
    }
}

/// The building of `walls`, plan and heights `k` times as large.
fn scaled(walls: &[Wall5], k: f64) -> Project {
    let mut p = Project::new("scaled");
    p.parts.push(RoofPart {
        name: "P".into(),
        height: None,
        drawn_to: 0.0,
        edges: walls
            .iter()
            .map(|&(x, y, pitch, h, o)| edge((x * k, y * k, pitch, h * k, o * k), None))
            .collect(),
    });
    p
}

fn area(geos: &[RoofGeometry]) -> f64 {
    geos.iter().flat_map(|g| &g.faces).map(|f| f.area).sum()
}

/// A house with two recesses in its south side, 1.6 and 1.8 deep, whose backs
/// (30 degrees, eaves at one height) have planes `0.2 tan 30 = 0.1155` apart;
/// the first stands between two gables. The back of a recess is no front of a
/// wing (MODEL-027), so it stays as drawn at every scale, also where the two
/// planes are less than 10 cm apart (0.0747 at the scale 0.6469, where its
/// eave was put 7.5 cm lower and its plane ran on under the verges beside it:
/// 86.505251 m² for 84.400822).
///
/// By hand, `h` the overhang, all eaves level: one roof over every point, so
/// the plan is the eave outline, the rectangle `a x b` less the two recesses
/// (gables' overhangs reach into the first from both sides, eave walls' into
/// the second). At 45 degrees are three faces, all else is at 30.
/// - East, `x` up to its eave line `e`: up to the ridge with the plane of the
///   second recess's east side, `m` from both eave lines, and north of that
///   recess to the valley with its back's plane: at `t` from the back's eave
///   line `t tan 30` in from `e`.
/// - That side: from its eave line to the ridge, from the south eave line to
///   the valley `t = d / tan 30`, `d` in from its eave line.
/// - The south wall between the recesses: `s` long between a gable's verge and
///   the hip with the plane of 30 degrees beside it, a triangle `s tan 30` high.
#[test]
fn the_back_of_a_recess_between_gables_is_no_wing_at_any_scale() {
    const Z: f64 = 4.302999340284748;
    const H: f64 = 0.34663173688698384;
    const X: [f64; 8] = [
        0.0,
        4.455829780908273,
        7.10028214844555,
        11.16023852939583,
        17.40220444668682,
        18.640831492841553,
        1.6,
        1.8,
    ];
    const NORTH: f64 = 8.690913046763576;
    let walls = [
        (X[0], 0.0, 30.0, Z, H),
        (X[1], 0.0, 90.0, Z, H),
        (X[1], X[6], 30.0, Z, H),
        (X[2], X[6], 90.0, Z, H),
        (X[2], 0.0, 45.0, Z, H),
        (X[3], 0.0, 30.0, Z, H),
        (X[3], X[7], 30.0, Z, H),
        (X[4], X[7], 45.0, Z, H),
        (X[4], 0.0, 90.0, Z, H),
        (X[5], 0.0, 45.0, Z, H),
        (X[5], NORTH, 90.0, Z, H),
        (X[0], NORTH, 90.0, Z, H),
    ];
    let t30 = 30f64.to_radians().tan();
    let (a, b) = (X[5] + 2.0 * H, NORTH + 2.0 * H);
    let plan = a * b - (X[2] - X[1] - 2.0 * H) * X[6] - (X[4] - X[3] - 2.0 * H) * X[7];
    // From the second recess's east side to the ridge.
    let m = (X[5] + H - (X[4] - H)) / 2.0;
    let side = m * X[7] + m * m / t30 / 2.0;
    // North of the point where ridge and valley meet.
    let deep = b - X[7];
    let east = m * (X[7] + m / t30) + (deep * deep - (m / t30) * (m / t30)) * t30 / 2.0;
    let s = X[3] + H - (X[2] - H);
    let at_45 = side + east + s * s * t30 / 2.0;
    let by_hand = (plan - at_45) / 30f64.to_radians().cos() + at_45 * 2f64.sqrt();
    assert!((by_hand - 201.688438).abs() < 1e-6, "{by_hand}");
    // 0.6469: as found; 0.866 and 0.8661: the planes 10 cm apart, about.
    for k in [1.0, 0.8661, 0.866, 0.6468935760018779, 0.1] {
        let geos = generate_project(&scaled(&walls, k));
        assert!(geos[0].error.is_none(), "{k}: {:?}", geos[0].error);
        let got = area(&geos) / (k * k);
        assert!((got - by_hand).abs() < 1e-5, "{k}: {got} by hand {by_hand}");
        let merged =
            |g: &RoofGeometry| (g.warnings.iter()).any(|w| w.kind == WarningKind::MergedPlanes);
        assert!(!geos.iter().any(merged), "{k}: a recess taken for a wing");
    }
}
