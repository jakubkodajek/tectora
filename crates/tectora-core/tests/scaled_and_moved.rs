//! MODEL-002, MODEL-012, MODEL-017, MODEL-020, MODEL-027: roofs `properties.rs`
//! failed on with 20,000 cases (seed 20261103 and others), each as drawn, with
//! figures by hand.

use std::f64::consts::PI;

use tectora_core::Project;
use tectora_core::calc::generate_project;
use tectora_core::check::WarningKind;
use tectora_core::geom::Point2;
use tectora_core::model::{DEFAULT_MATERIAL, Dormer, EdgeDef, RoofPart};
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

/// Total length of the lines `code`.
fn total(geos: &[RoofGeometry], code: &str) -> f64 {
    (geos.iter().flat_map(|g| &g.lines))
        .filter(|l| l.dacad_code() == code)
        .map(|l| l.length())
        .sum()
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

/// What the figures of `walls` are per `k²`: the area, or `None` where refused.
fn per_k2(walls: &[Wall5], k: f64) -> Option<f64> {
    let geos = generate_project(&scaled(walls, k));
    let refused = geos.iter().any(|g| g.error.is_some());
    (!refused).then(|| area(&geos) / (k * k))
}

/// A recess between eaves at 2.0 and 4.287 whose overhangs pass each other by
/// 9.56 mm. The higher one's strip is roof down to its eave line, over the lower
/// one's plane, where they pass each other by more than `DRAWN_EPS` (MODEL-017, a
/// recess closed over a lower roof; MODEL-002). Until 2026-12-25 it took twice
/// that, as each of the two was looked at so much shorter, and the strip was left
/// out: 23.759760 m². By hand: every plane is at 10 degrees and the whole
/// outline of the house without the recess is roofed, and twice where the strips
/// pass each other, less the corner outside the hip of 45 degrees between the
/// lower one's plane and the front's.
#[test]
fn overhangs_that_pass_each_other_by_a_centimetre_close_a_recess() {
    const EAST: f64 = 6.033593978857123;
    let walls: [Wall5; 8] = [
        (0.0, 0.0, 10.0, 2.0, 0.0),
        (1.200088970802993, 0.0, 10.0, 2.0, 0.6368374241252319),
        (1.200088970802993, 0.8, 10.0, 3.727029286028158, 0.0),
        (
            2.756399856104947,
            0.8,
            10.0,
            4.287050999756967,
            0.9290296805299113,
        ),
        (2.756399856104947, 0.0, 10.0, 2.0, 0.0),
        (EAST, 0.0, 10.0, 2.0, 0.0),
        (EAST, 4.0, 10.0, 2.0, 0.0),
        (0.0, 4.0, 10.0, 2.0, 0.0),
    ];
    let past = walls[1].4 + walls[3].4 - (walls[3].0 - walls[1].0);
    let by_hand = (EAST * 4.0 + past * 0.8 - past * past / 2.0) / 10f64.to_radians().cos();
    assert!((by_hand - 24.514404).abs() < 1e-5, "{by_hand}");
    for k in [0.6, 1.0, 1.04, 1.05, 1.567807472848452, 3.0] {
        let got = per_k2(&walls, k).expect("built");
        assert!((got - by_hand).abs() < 1e-5, "{k}: {got} by hand {by_hand}");
    }
}

/// An overhang of a tenth of a millimetre or less is none (MODEL-002): from
/// 0.1 µm on it had left the roof undecided and given it to the sweep, which
/// took the east plane out over the raised west wall: 26.996607 m². By hand
/// (MODEL-017, an overhang whose own plane is no roof): the north and east planes,
/// both at 30 degrees, meet in the hip from the corner of their eave lines; the
/// east one rises to the west wall and ends on it, the north one goes on over
/// its overhang.
#[test]
fn an_overhang_of_a_tenth_of_a_millimetre_is_none() {
    let (north, west) = (0.8737338427804938, 0.8052187310833935);
    let by_hand = (4.0 * (4.0 + north) + west * 4.0) / 30f64.to_radians().cos();
    for o in [0.0, 2e-7, 6.821876496565757e-5, 1e-4] {
        let walls: [Wall5; 4] = [
            (0.0, 0.0, 90.0, 2.0, 0.0),
            (4.0, 0.0, 30.0, 2.0, o),
            (4.0, 4.0, 30.0, 2.0, north),
            (0.0, 4.0, 10.0, 4.392577902634316, west),
        ];
        let got = per_k2(&walls, 1.0).expect("built");
        assert!((got - by_hand).abs() < 1e-5, "{o}: {got} by hand {by_hand}");
    }
}

/// A gable dormer turned on the west side of a hip house, whose north valley
/// ends where its line comes to the house's hip: past it the dormer's end
/// stands over the south side. A break of the reading 7 µm past the hip put
/// that stretch on the west side as well (0.204707820 m where the job was drawn
/// a metre further east, 0.204698813 where it was found).
///
/// By hand: the west side is `z = 3 + x tan p`, the hip `y = x`. The dormer's
/// north side rises at 55.38 degrees from its cheek's line, through `f` along
/// the cheek's direction. Its valley starts at the eave's height, on the cheek's line,
/// and ends at `(c, c)` where both planes are at one height.
#[test]
fn a_dormer_valley_ends_on_the_hip_wherever_the_job_lies() {
    const P: f64 = 37.520450679775124;
    const Q: f64 = 55.384953742733984;
    const Z: f64 = 5.985018335693939;
    const CHEEK: f64 = 0.3136444166304653;
    const EAST: f64 = 13.777801835854648;
    const NORTH: f64 = 8.65069678685581;
    let (f, g) = ((3.147, 3.844), (3.408, 3.039));
    let job = |dx: f64, dy: f64| {
        let corners = [(0.0, 0.0), (EAST, 0.0), (EAST, NORTH), (0.0, NORTH)];
        let mut p = scaled(&corners.map(|(x, y)| (x + dx, y + dy, P, 3.0, 0.0)), 1.0);
        let wall = |(x, y): (f64, f64), pitch, dir| edge((x + dx, y + dy, pitch, Z, 0.0), dir);
        p.dormers.push(Dormer {
            edges: vec![
                wall(f, Q, Some(CHEEK + PI)),
                wall(f, 90.0, None),
                wall(g, Q, Some(CHEEK)),
            ],
            end: Point2::new(g.0 + dx, g.1 + dy),
            host_wall: None,
        });
        generate_project(&p)
    };
    let (sp, sq) = (P.to_radians().tan(), Q.to_radians().tan());
    // Up its north side, square to the cheek's line.
    let (ux, uy) = (CHEEK.sin(), -CHEEK.cos());
    // Z + sq ((c - fx) ux + (c - fy) uy) = 3 + sp c
    let c = (3.0 - Z + sq * (f.0 * ux + f.1 * uy)) / (sq * (ux + uy) - sp);
    let x0 = (Z - 3.0) / sp;
    let y0 = f.1 - (x0 - f.0) * ux / uy;
    let by_hand = (c - x0).hypot(c - y0).hypot(sp * (c - x0));
    assert!((by_hand - 0.204698813).abs() < 1e-9, "{by_hand}");
    for (dx, dy) in [
        (0.0, 0.0),
        (1.0, 0.0),
        (1e-9, 0.0),
        (0.0, 1.0),
        (-7.3, 41.9),
    ] {
        let geos = job(dx, dy);
        assert!(geos.iter().all(|g| g.error.is_none()));
        let got = total(&geos, "K");
        assert!(
            (got - by_hand).abs() < 1e-7,
            "moved by ({dx}, {dy}): valley {got:.9}, by hand {by_hand:.9}"
        );
    }
}
