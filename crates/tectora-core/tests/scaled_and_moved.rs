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
        roof_continues: false,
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

/// How far inside the line of wall `i` of `walls` a point lies.
fn inside(walls: &[Wall5], i: usize, (x, y): (f64, f64)) -> f64 {
    let (a, b) = (walls[i], walls[(i + 1) % walls.len()]);
    let len = (b.0 - a.0).hypot(b.1 - a.1);
    ((b.0 - a.0) * (y - a.1) - (b.1 - a.1) * (x - a.0)) / len
}

/// The height of the plane of wall `i` over a point.
fn plane(walls: &[Wall5], i: usize, at: (f64, f64)) -> f64 {
    let (_, _, pitch, eave, overhang) = walls[i];
    eave + (inside(walls, i, at) + overhang) * pitch.to_radians().tan()
}

/// What of the convex plan `of` lies where the linear `f` is not negative.
fn cut(of: &[(f64, f64)], f: impl Fn((f64, f64)) -> f64) -> Vec<(f64, f64)> {
    let mut out = Vec::new();
    for (i, &p) in of.iter().enumerate() {
        let q = of[(i + 1) % of.len()];
        let (a, b) = (f(p), f(q));
        if a >= 0.0 {
            out.push(p);
        }
        if a * b < 0.0 {
            let t = a / (a - b);
            out.push((p.0 + (q.0 - p.0) * t, p.1 + (q.1 - p.1) * t));
        }
    }
    out
}

/// The roof over the convex `plan` whose every point is on the lowest of the
/// planes of the walls `of`, by the areas of its faces.
fn lowest(walls: &[Wall5], of: &[usize], plan: &[(f64, f64)]) -> f64 {
    let area = |p: &[(f64, f64)]| {
        let cross = |i: usize| {
            let (a, b) = (p[i], p[(i + 1) % p.len()]);
            a.0 * b.1 - a.1 * b.0
        };
        (0..p.len()).map(cross).sum::<f64>() / 2.0
    };
    let face = |&i: &usize| {
        let over =
            |face: Vec<_>, &j: &usize| cut(&face, |at| plane(walls, j, at) - plane(walls, i, at));
        area(&of.iter().fold(plan.to_vec(), over)) / walls[i].2.to_radians().cos()
    };
    of.iter().map(face).sum()
}

/// The convex plan the eave lines of `walls` bound.
fn eave_outline(walls: &[Wall5]) -> Vec<(f64, f64)> {
    let far = vec![(-1e3, -1e3), (1e3, -1e3), (1e3, 1e3), (-1e3, 1e3)];
    (0..walls.len()).fold(far, |plan, i| {
        cut(&plan, |at| inside(walls, i, at) + walls[i].4)
    })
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
        // The back of the recess, wall 2, is neither made one plane with a
        // house wall nor told of as a wing over it: its face lies over none.
        for w in &geos[0].warnings {
            assert_ne!(w.kind, WarningKind::MergedPlanes, "{k}: {w:?}");
            let over = w.kind == WarningKind::PlaneOverWall;
            assert!(!over || w.edges[0] != 2, "{k}: {w:?}");
        }
    }
}

/// A wall raised above the roof, its strip cut by the lower eave line of the
/// neighbour round a corner wider than a right angle. What lies beyond that
/// line has no roof, and the roof is refused where it is wider than
/// `DRAWN_EPS` (5 mm, a length: it does not scale; MODEL-012, MODEL-017
/// scope, MODEL-024). By hand it is a right triangle: with `a` the turn round
/// the corner, `o` and `n` the overhangs of wall and neighbour, its legs are `h
/// = o - n / cos a` and `h cot a`, and the widest circle in it is
/// `h (1 + cot a - 1 / sin a)`, 6.8 mm as drawn: 5 mm at the scale 0.7311.
#[test]
fn a_piece_beyond_a_lower_eave_line_is_missed_from_five_millimetres_on() {
    let walls: [Wall5; 5] = [
        (
            7.342543546012076,
            4.124003554654443,
            49.946434579991596,
            2.0,
            0.3436770293570568,
        ),
        (
            -0.42754960306900935,
            9.394668835474985,
            10.0,
            2.0,
            0.5789459588143684,
        ),
        (
            -8.068750210984708,
            1.4716668617945938,
            10.0,
            2.0,
            1.0324131881705287,
        ),
        (
            -3.0602842064933307,
            -8.722539200079744,
            10.0,
            2.0,
            0.6591122677426535,
        ),
        (
            4.916424438204773,
            -7.513212734078521,
            30.0,
            5.6048325398644865,
            0.923584796909722,
        ),
    ];
    let way = |i: usize| {
        let (a, b) = (walls[i], walls[(i + 1) % 5]);
        (b.1 - a.1).atan2(b.0 - a.0)
    };
    let a = way(0) - way(4);
    let h = walls[4].4 - walls[0].4 / a.cos();
    let wide = h * (1.0 + 1.0 / a.tan() - 1.0 / a.sin());
    let five = 0.005 / wide;
    assert!((five - 0.7311).abs() < 1e-4, "{five}");
    let at = |k: f64| generate_project(&scaled(&walls, k));
    let drawn = |k: f64| area(&at(k)) / (k * k);
    let small = 0.5445761991068546;
    assert!(at(small)[0].error.is_none() && at(five * 0.999)[0].error.is_none());
    // The raised wall has no roof of its own: the four others' planes over all of
    // the eave outline.
    let by_hand = lowest(&walls, &[0, 1, 2, 3], &eave_outline(&walls));
    assert!((by_hand - 228.58354).abs() < 1e-5, "{by_hand}");
    for k in [small, five * 0.999] {
        assert!((drawn(k) - by_hand).abs() < 1e-5, "{k}: {}", drawn(k));
    }
    for k in [five * 1.001, 1.0, 3.0] {
        let why = at(k)[0].error.clone().expect("refused").message;
        assert!(why.contains("a piece of an overhang without roof"), "{why}");
    }
}

/// A square of 4 m whose south wall is raised above the roof: the south end is
/// roofed by the planes of its two neighbours and of the north wall, which
/// rises to the south wall and ends on it. A plane goes on over the south wall's
/// overhang, and with it the neighbour's corner beside it, where it stands at
/// the wall over more than `DRAWN_EPS` (5 mm, a length: it does not scale;
/// MODEL-012, MODEL-017). By hand: the neighbour, `n` its eave, `o` its
/// overhang, `p` its pitch, is level with the north plane `s` from the
/// corner, `n + (o + s) tan p = z`, `z` the north plane's height at the wall;
/// so the area is greater by `(o + s) v / cos p` where it goes on, `v`
/// the south wall's overhang. 3.30 mm (goes on from the scale 1.515) and
/// 5.95 mm (from 0.840) as drawn.
#[test]
fn a_plane_goes_on_over_a_raised_wall_from_five_millimetres_on() {
    let west: [Wall5; 4] = [
        (0.0, 0.0, 10.0, 4.552120477912131, 0.3768525605284027),
        (4.0, 0.0, 10.0, 3.579068808502543, 0.0),
        (
            4.0,
            4.0,
            10.688358568055286,
            3.3109889898759746,
            0.7546750112861201,
        ),
        (
            0.0,
            4.0,
            52.97260172589972,
            3.6028517653580887,
            0.45346061796426057,
        ),
    ];
    let east: [Wall5; 4] = [
        (
            0.0,
            0.0,
            43.65010883655614,
            4.840152584088084,
            1.0732366820494188,
        ),
        (
            4.0,
            0.0,
            67.87991473043476,
            3.6529087481999793,
            0.5610893555506002,
        ),
        (4.0, 4.0, 30.0, 2.5575699333266995, 0.31350331291797867),
        (0.0, 4.0, 31.596071293929533, 3.917830079394376, 0.0),
    ];
    for (walls, side, from) in [(west, 3, 1.515), (east, 1, 0.840)] {
        let (_, _, p, n, o) = walls[side];
        let (_, _, q, north, back) = walls[2];
        let tan = |deg: f64| deg.to_radians().tan();
        let z = north + (4.0 + back) * tan(q);
        let s = (z - n) / tan(p) - o;
        let five = 0.005 / s;
        assert!((five - from).abs() < 1e-3, "{five}");
        let drawn = |k: f64| {
            let geos = generate_project(&scaled(&walls, k));
            assert!(geos[0].error.is_none(), "{k}: {:?}", geos[0].error);
            area(&geos) / (k * k)
        };
        let more = (o + s) * walls[0].4 / p.to_radians().cos();
        let (without, with) = (drawn(five * 0.999), drawn(five * 1.001));
        assert!((with - without - more).abs() < 1e-6, "{with} {without}");
        assert!((drawn(five * 0.5) - without).abs() < 1e-6);
        assert!((drawn(five * 2.0) - with).abs() < 1e-6);
    }
}

/// A square of 4 m with its east wall raised above the roof and a gable in the
/// north. The south wall carries its own plane at its line only beside the
/// raised wall, 3.27 mm as drawn. Up to `DRAWN_EPS` that is no stretch: the
/// roof is one the definition leaves undecided and the sweep builds it
/// (MODEL-017 (b)), over all of the eave outline; above (from the scale
/// 1.531) the wall carries its plane and the raised wall has no overhang. By
/// hand, west, south and east planes lowest over every point: `xa` where the
/// hip of west and south starts on the south eave line, `xr` the ridge.
#[test]
fn a_wall_carries_its_plane_from_five_millimetres_on() {
    let walls: [Wall5; 4] = [
        (
            0.0,
            0.0,
            57.88961866683013,
            3.8527036377015316,
            1.0043781542580397,
        ),
        (
            4.0,
            0.0,
            42.25812189701502,
            5.307015094867436,
            0.7789822495853989,
        ),
        (4.0, 4.0, 90.0, 2.0, 0.0),
        (
            0.0,
            4.0,
            28.62129077466422,
            2.982988049074941,
            0.5299066514682466,
        ),
    ];
    let slope = |i: usize| walls[i].2.to_radians().tan();
    let true_area = |plan: f64, i: usize| plan / walls[i].2.to_radians().cos();
    let (south, east, west) = (-walls[0].4, 4.0 + walls[1].4, -walls[3].4);
    let (t0, t1, t3) = (slope(0), slope(1), slope(3));
    let (e0, e1, e3) = (walls[0].3, walls[1].3, walls[3].3);
    // The south wall's plane is level with the west one on its line.
    let s = 4.0 - (west + (e0 - south * t0 - e3) / t3);
    let five = 0.005 / s;
    assert!((five - 1.531).abs() < 1e-3, "{five}");
    let deep = 4.0 - south;
    let xa = west + (e0 - e3) / t3;
    let xr = (e1 - e3 + east * t1 + west * t3) / (t1 + t3);
    // How far in from the south eave line the south plane reaches at `x`.
    let under_west = |x: f64| (x - xa) * t3 / t0;
    let under_east = |x: f64| (e1 + (east - x) * t1 - e0) / t0;
    let a = (xr - xa) * under_west(xr) / 2.0;
    let b = (east - xr) * (under_east(xr) + under_east(east)) / 2.0;
    let whole = true_area(a + b, 0)
        + true_area((east - xr) * deep - b, 1)
        + true_area((xr - west) * deep - a, 3);
    let c = (4.0 - xa) * under_west(4.0) / 2.0;
    let without = true_area(c, 0) + true_area((4.0 - west) * deep - c, 3);
    for (k, by_hand) in [
        (five * 0.5, whole),
        (five * 0.999, whole),
        (five * 1.001, without),
        (five * 2.0, without),
    ] {
        let geos = generate_project(&scaled(&walls, k));
        assert!(geos[0].error.is_none(), "{k}: {:?}", geos[0].error);
        let got = area(&geos) / (k * k);
        assert!((got - by_hand).abs() < 1e-5, "{k}: {got} by hand {by_hand}");
    }
}

/// What the figures of `walls` are per `k²`: the area, or `None` where refused.
fn per_k2(walls: &[Wall5], k: f64) -> Option<f64> {
    let geos = generate_project(&scaled(walls, k));
    let refused = geos.iter().any(|g| g.error.is_some());
    (!refused).then(|| area(&geos) / (k * k))
}

/// Asserts that the figures of `walls` are the same at every scale up to
/// `switch` and at every one from it on, and others there, each side looked at
/// `close` (a share) to it and at twice or half of it.
fn assert_switches_at(walls: &[Wall5], switch: f64, close: f64) {
    let same = |a: Option<f64>, b: Option<f64>| match (a, b) {
        (Some(a), Some(b)) => (a - b).abs() < 1e-4,
        (a, b) => a == b,
    };
    let of = |x: f64| per_k2(walls, switch * x);
    let (below, above) = (of(1.0 - close), of(1.0 + close));
    assert!(!same(below, above), "{below:?} on both sides of {switch}");
    assert!(same(of(0.6), below), "{:?} and {below:?}", of(0.6));
    assert!(same(of(1.6), above), "{:?} and {above:?}", of(1.6));
}

/// Asserts that the area of `walls` drawn `k` times as large is `by_hand` as
/// drawn.
fn assert_area(walls: &[Wall5], k: f64, by_hand: f64) {
    let got = per_k2(walls, k).expect("a roof");
    assert!((got - by_hand).abs() < 1e-5, "{k}: {got} by hand {by_hand}");
}

/// Three differences by which the figures step at `DRAWN_EPS`, a length that
/// does not scale (MODEL-012), each worked out by hand from the drawing.
#[test]
fn a_roof_steps_with_the_scale_where_a_drawn_difference_passes_five_millimetres() {
    // MODEL-002: an overhang 4.80 mm short of the wall it faces, 1.1766 m off,
    // meets it. From the scale 1.042 on it does not.
    let notch: [Wall5; 8] = [
        (0.0, 0.0, 10.0, 2.0, 0.5456632623055016),
        (3.3415812113919063, 0.0, 10.0, 2.0, 1.1717850650342065),
        (3.3415812113919063, 0.7, 30.0, 3.715280300478065, 0.0),
        (
            4.518165316007455,
            0.7,
            10.0,
            2.602738644611845,
            0.8732175283210218,
        ),
        (4.518165316007455, 0.0, 10.0, 2.0, 0.0),
        (6.284716641403467, 0.0, 10.0, 2.0, 0.0),
        (6.284716641403467, 4.0, 10.0, 2.0, 0.0),
        (0.0, 4.0, 10.0, 2.0, 0.0),
    ];
    let short = notch[3].0 - notch[1].0 - notch[1].4;
    assert_switches_at(&notch, 0.005 / short, 1e-3);
    // Every plane of a face is at 10 degrees. Up to that scale the recess is
    // roofed over: the rectangle, and in front of it the south strip up to the
    // east wall's eave line. From there on the recess has its own roof, and that
    // of its west side lies over its east one's from the eave line to the hip of 45 degrees.
    let (e, o) = (notch[1].0 + notch[1].4, notch[0].4);
    let once = notch[5].0 * 4.0 + e * o;
    let twice = 0.7 * 0.7 / 2.0;
    let cos = 10f64.to_radians().cos();
    assert_area(&notch, 1.0, once / cos);
    assert_area(&notch, 1.1, (once + twice) / cos);

    // MODEL-017: the plane of the first wall is 3.48 mm above the top of the
    // second over that one's far end. From the scale 1.435 on they are apart.
    let recess: [Wall5; 8] = [
        (
            0.0,
            0.0,
            38.24158784580472,
            2.102783820388291,
            0.4565413717636659,
        ),
        (
            4.500984801331529,
            0.0,
            22.98909876901899,
            3.1580899209251325,
            0.4122228459592396,
        ),
        (4.500984801331529, 1.1, 90.0, 2.0, 0.3363286260915298),
        (5.7554443671322115, 1.1, 10.0, 2.0, 0.0),
        (5.7554443671322115, 0.0, 10.0, 3.508797425393134, 0.0),
        (8.599845738946685, 0.0, 10.0, 2.658180345642875, 0.0),
        (8.599845738946685, 4.0, 32.037233600820514, 2.0, 0.0),
        (0.0, 4.0, 10.0, 2.893243990923603, 0.0),
    ];
    let tan = |w: &Wall5| w.2.to_radians().tan();
    let top = |w: &Wall5| w.3 + w.4 * tan(w);
    let far = recess[0].3 + (recess[2].1 + recess[0].4) * tan(&recess[0]);
    let apart = (far - top(&recess[1])).abs();
    assert_switches_at(&recess, 0.005 / apart, 1e-3);
    // Up to there it is refused. From there on the second wall stands above the
    // roof without its overhang: the planes of the first, sixth, seventh and
    // eighth wall over the house behind the gable's verge and over the west part
    // before it, that of the fourth over the east part.
    let (verge, west, deep) = (1.1 - recess[2].4, recess[1].0, recess[0].4);
    let rect = |x0, x1, y0, y1| [(x0, y0), (x1, y0), (x1, y1), (x0, y1)];
    let all = [0, 5, 6, 7];
    let by_hand = lowest(&recess, &all, &rect(0.0, recess[5].0, verge, 4.0))
        + lowest(&recess, &all, &rect(0.0, west, -deep, verge))
        + lowest(&recess, &[3], &rect(recess[4].0, recess[5].0, 0.0, verge));
    assert!(per_k2(&recess, 1.0).is_none());
    assert_area(&recess, 1.5, by_hand);

    // MODEL-017, the bound by a wall's own plane: the plane of the third wall is
    // 5.80 mm above the top of the second over their far corner and falls along
    // it with 0.952. It is asked from 5 mm off the corner on: there it is 5 mm
    // above from the scale 1.682 on, and the roof that lacks the second wall's plane
    // is refused.
    let kite: [Wall5; 4] = [
        (
            1.075103848635901,
            2.8007412794916053,
            69.21642584941681,
            3.9829631617518224,
            0.9244252989550997,
        ),
        (
            -2.9630650217854133,
            -0.4693033951206922,
            27.529539817183323,
            5.396093998203534,
            0.5604962428004666,
        ),
        (
            -2.598076211353316,
            -1.5000000000000004,
            58.60958518632525,
            4.0840541654537175,
            0.3474214184026145,
        ),
        (-0.520944533000791, -2.954423259036624, 90.0, 2.0, 0.0),
    ];
    let (a, b, c) = (kite[1], kite[2], kite[3]);
    let len = (b.0 - a.0).hypot(b.1 - a.1);
    let next = (c.0 - b.0).hypot(c.1 - b.1);
    let turn = ((b.0 - a.0) * (c.1 - b.1) - (b.1 - a.1) * (c.0 - b.0)) / (len * next);
    let falls = turn * tan(&b);
    let above = top(&b) + len * falls - top(&a);
    let from = 0.005 * (1.0 + falls) / above;
    assert!((from - 1.6818).abs() < 1e-4, "{from}");
    assert!(per_k2(&kite, 2.0).is_none());
    assert_switches_at(&kite, from, 2e-2);
    // Before, the two other eave walls' planes over all of the eave outline.
    assert_area(&kite, 1.0, lowest(&kite, &[0, 2], &eave_outline(&kite)));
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

/// The point where three planes `z = a x + b y + c` meet.
fn meet([p, q, r]: [[f64; 3]; 3]) -> [f64; 3] {
    let ((a, b, c), (d, e, f)) = (
        (p[0] - q[0], p[1] - q[1], q[2] - p[2]),
        (p[0] - r[0], p[1] - r[1], r[2] - p[2]),
    );
    let (x, y) = (
        (c * e - b * f) / (a * e - b * d),
        (a * f - c * d) / (a * e - b * d),
    );
    [x, y, p[0] * x + p[1] * y + p[2]]
}

/// A dormer turned on the east side of a hip house, whose south valley ends on the
/// house's hip and goes on as the free end of its side. Its line lies in the plane
/// of a face beside it, which "crosses" it wherever rounding says, once 0.51 µm
/// off the hip; the valley ended there and was 0.6 µm longer in the job moved by
/// a nanometre (MODEL-012, MODEL-020).
///
/// By hand, the valleys run from the hip of the house (its east and south planes)
/// along the dormer's south side and its front plane to its north side, on the
/// east one.
#[test]
fn a_dormer_valley_is_cut_where_the_roof_under_it_changes_and_nowhere_else() {
    const P: f64 = 48.273984055783956;
    const Q: f64 = 59.2022257512409;
    const Z: f64 = 6.697015841429671;
    const CHEEKS: [f64; 2] = [2.570468858903939, 5.712061512493732];
    const EAST: f64 = 8.932778247848116;
    const NORTH: f64 = 8.870540948462775;
    let (f, g) = ((5.63, 5.019), (4.825, 3.767));
    let tan = |deg: f64| deg.to_radians().tan();
    // The plane that rises at `pitch` to the left of `way` through `at`, `Z` up there.
    let rises = |at: (f64, f64), way: f64, pitch: f64| {
        let (a, b) = (-way.sin() * tan(pitch), way.cos() * tan(pitch));
        [a, b, Z - a * at.0 - b * at.1]
    };
    let (sides, front) = (
        [rises(f, CHEEKS[0], Q), rises(g, CHEEKS[1], Q)],
        rises(f, (g.1 - f.1).atan2(g.0 - f.0), 15.0),
    );
    let (east, south) = ([-tan(P), 0.0, 3.0 + EAST * tan(P)], [0.0, tan(P), 3.0]);
    let ends = [
        meet([sides[1], east, south]),
        meet([sides[1], front, east]),
        meet([sides[0], front, east]),
    ];
    let long = |a: [f64; 3], b: [f64; 3]| (a[0] - b[0]).hypot(a[1] - b[1]).hypot(a[2] - b[2]);
    let by_hand = long(ends[0], ends[1]) + long(ends[1], ends[2]);
    assert!((by_hand - 1.653186972).abs() < 1e-9, "{by_hand}");
    for dx in [0.0, 1.0, 1e-9, 3e-9, 1e-6] {
        let corners = [(0.0, 0.0), (EAST, 0.0), (EAST, NORTH), (0.0, NORTH)];
        let mut p = scaled(&corners.map(|(x, y)| (x + dx, y, P, 3.0, 0.0)), 1.0);
        let wall = |(x, y): (f64, f64), pitch, dir| edge((x + dx, y, pitch, Z, 0.0), dir);
        p.dormers.push(Dormer {
            edges: vec![
                wall(f, Q, Some(CHEEKS[0])),
                wall(f, 15.0, None),
                wall(g, Q, Some(CHEEKS[1])),
            ],
            end: Point2::new(g.0 + dx, g.1),
            host_wall: None,
        });
        let geos = generate_project(&p);
        assert!(geos.iter().all(|g| g.error.is_none()));
        let got = total(&geos, "K");
        assert!(
            (got - by_hand).abs() < 1e-7,
            "moved by {dx}: valley {got:.9}, by hand {by_hand:.9}"
        );
    }
}

/// The four smallest roofs the scaling property failed on with the seeds 1, 2, 4
/// and 6 that step where a drawn width passes `DRAWN_EPS` (MODEL-012, Open), by
/// hand from the drawing. That they step there is all this pins: which of the
/// two roofs is meant no rule decides.
#[test]
fn a_roof_steps_with_the_scale_where_a_drawn_width_passes_five_millimetres() {
    /// Where between the points `a` and `b` two planes are at one height, as a
    /// share of the way.
    fn level(w: &[Wall5], (i, j): (usize, usize), a: (f64, f64), b: (f64, f64)) -> f64 {
        let d = |at| plane(w, i, at) - plane(w, j, at);
        d(a) / (d(a) - d(b))
    }

    // The plane of the fourth wall stands at the line of the gable `y = 4`
    // over 4.74 mm: from where it is level with the third's (they meet at an
    // inside corner) to where it is with the sixth's (MODEL-017, a plane goes on in front of
    // a gable).
    let w: [Wall5; 8] = [
        (0.0, 0.0, 10.0, 4.238354007214393, 0.0),
        (9.268145749608271, 0.0, 10.0, 2.0, 0.0),
        (
            9.268145749608271,
            1.7,
            20.66266782828758,
            5.787814838884935,
            0.5897519747776248,
        ),
        (
            16.369800361864808,
            1.7,
            60.0,
            4.811485794965377,
            0.8240549796865468,
        ),
        (16.369800361864808, 0.0, 90.0, 2.0, 0.0),
        (
            19.685928792391294,
            0.0,
            45.0,
            3.479039266251835,
            0.4642045748846752,
        ),
        (19.685928792391294, 4.0, 90.0, 2.0, 1.1474491047233206),
        (
            0.0,
            4.0,
            15.500961788693944,
            2.5745596721842783,
            0.9752499849390439,
        ),
    ];
    let (a, b) = ((16.0, 4.0), (17.0, 4.0));
    let wide = level(&w, (3, 5), a, b) - level(&w, (3, 2), a, b);
    assert_switches_at(&w, 0.005 / wide, 1e-6);

    // The plane of the fifth wall takes over from the fourth's on the line
    // of the sixth, 4.98 mm before the line of the back of the recess
    // goes on to there.
    let w: [Wall5; 8] = [
        (0.0, 0.0, 10.0, 3.7916946810330843, 0.7272163385649704),
        (4.500984801331529, 0.0, 10.0, 5.610933198474914, 0.0),
        (4.500984801331529, 1.1, 10.0, 5.253240022175117, 0.0),
        (
            5.7554443671322115,
            1.1,
            10.79476497136051,
            3.285853332487518,
            0.34389376691343443,
        ),
        (
            5.7554443671322115,
            0.0,
            50.45145913289916,
            2.3385422170650383,
            0.18921122609539406,
        ),
        (
            8.599845738946685,
            0.0,
            56.929271469126775,
            5.001952510043492,
            1.1330468415746935,
        ),
        (8.599845738946685, 4.0, 10.0, 4.492912953688207, 0.0),
        (0.0, 4.0, 10.0, 5.402572057192107, 0.0),
    ];
    let x = w[5].0;
    let wide = w[2].1 - level(&w, (3, 4), (x, 0.0), (x, 1.0));
    assert_switches_at(&w, 0.005 / wide.abs(), 1e-6);

    // The overhang of the second wall goes on past the inside corner over
    // the line in which two lower planes meet: over a right triangle there one
    // of two roofs over each other is missing. Its legs are the overhang and how
    // far that line runs along the wall under it, and the widest circle in it
    // counts from `DRAWN_EPS` on (MODEL-017).
    let seeds: [([Wall5; 8], (usize, usize)); 2] = [
        (
            [
                (0.0, 0.0, 57.678378395971315, 2.0, 1.1313245761856687),
                (
                    2.3938179747253066,
                    0.0,
                    10.0,
                    5.072123062604684,
                    0.03088212690492461,
                ),
                (2.3938179747253066, 0.6, 66.14823616277394, 2.0, 0.0),
                (5.017536160182202, 0.6, 10.0, 4.587020134131321, 0.0),
                (5.017536160182202, 0.0, 10.0, 5.612723495436092, 0.0),
                (9.72163289087281, 0.0, 10.0, 2.0, 0.0),
                (9.72163289087281, 4.0, 10.0, 5.491254081432448, 0.0),
                (0.0, 4.0, 90.0, 2.0, 0.8126746238762705),
            ],
            (2, 3),
        ),
        (
            [
                (0.0, 0.0, 10.0, 5.022542200974337, 0.0),
                (
                    1.7020712473096076,
                    0.0,
                    30.0,
                    5.02953793340392,
                    0.005112910063547685,
                ),
                (1.7020712473096076, 0.4, 10.0, 3.8643980487329985, 0.0),
                (2.8767246632595143, 0.4, 10.0, 2.0, 0.0),
                (2.8767246632595143, 0.0, 10.0, 3.3489233318647997, 0.0),
                (4.0, 0.0, 30.0, 2.5561343669937893, 0.0),
                (4.0, 4.0, 10.0, 5.006103185539362, 0.019176698143833402),
                (0.0, 4.0, 10.0, 5.168199598211083, 0.6613598061093425),
            ],
            (0, 5),
        ),
    ];
    for (w, (i, j)) in seeds {
        let ((x, y), o) = ((w[2].0, w[2].1), w[1].4);
        let at = |x| 10.0 * level(&w, (i, j), (x, y), (x, y + 10.0));
        let along = (at(x + o) - at(x)).abs();
        let wide = o + along - o.hypot(along);
        assert_switches_at(&w, 0.005 / wide, 1e-2);
    }
}

/// `walls` with the plan mirrored, the walls the other way round again.
fn mirrored(walls: &[Wall5]) -> Vec<Wall5> {
    let n = walls.len();
    (0..n)
        .rev()
        .map(|i| (-walls[(i + 1) % n].0, walls[(i + 1) % n].1, walls[i]))
        .map(|(x, y, (_, _, pitch, eave, overhang))| (x, y, pitch, eave, overhang))
        .collect()
}

/// The west plane of a house ends on the line of the wall between its two
/// south walls, free over the lower south plane inside the walls and over the
/// overhang of the front wall outside them. It is one eave line (MODEL-010), in
/// both hands (MODEL-012): until 2026-12-25 its 0.4 m along that wall were given
/// twice as drawn, 28.833151 m of eaves for the house.
///
/// By hand, the eaves in turn: the west and the east wall; the first south wall
/// from the west eave line to the wall between; the west plane's free edge there,
/// from the hip with that south plane to the front wall's eave line; the front
/// wall's from the hip with the west plane, and its plane's level end over the
/// last south wall's roof up to the valley with the plane of the wall before it; that
/// wall's own; the last south wall's between its hips with the planes beside it.
#[test]
fn an_edge_over_a_lower_roof_is_one_eave_line_in_both_hands() {
    const X: [f64; 3] = [1.879677162048974, 3.7593543240979486, 18.796771620489743];
    let walls: [Wall5; 8] = [
        (0.0, 0.0, 39.8964346356365, 2.0, 0.0),
        (X[0], 0.0, 30.0, 5.716875918772687, 0.0),
        (
            X[0],
            0.4,
            66.8360332802656,
            4.715404381427459,
            0.6926068578500061,
        ),
        (X[1], 0.4, 45.7117831051174, 2.0, 0.0),
        (X[1], 0.0, 49.57140164134487, 5.923162439067139, 0.0),
        (X[2], 0.0, 10.0, 5.5653169079462055, 0.0),
        (X[2], 4.0, 90.0, 2.0, 0.0),
        (0.0, 4.0, 45.0, 2.0, 0.6481573673695732),
    ];
    let tan = |i: usize| walls[i].2.to_radians().tan();
    let (e, o) = (|i: usize| walls[i].3, |i: usize| walls[i].4);
    let south = X[0] + o(7);
    // The front wall's eave line, and how far the west plane is up there.
    let front = 0.4 - o(2);
    let hip = (e(2) - e(7)) / tan(7) - o(7);
    let free = south * tan(7) / tan(0) - front;
    // Its plane's height over the last south wall, reached by the third's.
    let level = e(2) - front * tan(2);
    let beside = [
        X[1] - hip,
        (level - e(3)) / tan(3),
        0.4,
        (X[2] - (e(4) - e(5)) / tan(5)) - (X[1] + (e(4) - e(3)) / tan(3)),
    ];
    let by_hand = 4.0 + 4.0 + south + free + beside.iter().sum::<f64>();
    assert!((free - 3.316245).abs() < 1e-6, "{free}");
    assert!((by_hand - 28.433151).abs() < 1e-6, "{by_hand}");
    for walls in [walls.to_vec(), mirrored(&walls)] {
        let geos = generate_project(&scaled(&walls, 1.0));
        assert!(geos[0].error.is_none(), "{:?}", geos[0].error);
        let got = total(&geos, "T");
        assert!((got - by_hand).abs() < 1e-6, "{got} by hand {by_hand}");
        let edge = |l: f64| (l - free).abs() < 1e-6;
        let once = (geos.iter().flat_map(|g| &g.lines)).filter(|l| edge(l.length()));
        assert_eq!(once.count(), 1);
    }
}

/// The front wall at the back of a recess has one eave line, from the plane of the
/// west wall to that of the wall east of it, in both hands (MODEL-010, MODEL-012).
/// The sweep of its height cut its strip along that line into two pieces, one of
/// them 3.3 m long and 31 µm wide, and up to 78 mm from its point the line was
/// taken for both its sides: until 2026-12-25 that much was missing as drawn.
///
/// By hand: where each of the two planes is as high as the front wall's eave.
#[test]
fn an_eave_line_along_a_sliver_is_whole_in_both_hands() {
    const X: [f64; 3] = [1.414572644956822, 3.501506789287585, 6.723975178669157];
    const N: f64 = 13.818386184053278;
    let walls: [Wall5; 8] = [
        (0.0, 0.0, 10.0, 2.63813847616483, 0.0),
        (X[0], 0.0, 10.0, 2.0, 0.0),
        (
            X[0],
            3.5,
            61.777709535430624,
            3.6202151351498784,
            0.04192601094607333,
        ),
        (
            X[1],
            3.5,
            53.55584545118325,
            2.8058531902629604,
            0.7161446441935927,
        ),
        (X[1], 0.0, 10.0, 3.030265540649277, 0.0),
        (
            X[2],
            0.0,
            14.24789558344,
            2.6221222754877704,
            0.5936334744286816,
        ),
        (X[2], N, 10.0, 3.359797535881006, 0.0),
        (0.0, N, 45.0, 2.6993350328554437, 0.8715368887095634),
    ];
    // How far in from its wall line the plane of the wall `i` is that high.
    let up = |i: usize| (walls[2].3 - walls[i].3) / walls[i].2.to_radians().tan() - walls[i].4;
    let by_hand = X[1] + up(3) - up(7);
    assert!((by_hand - 3.337388).abs() < 1e-6, "{by_hand}");
    for walls in [walls.to_vec(), mirrored(&walls)] {
        let geos = generate_project(&scaled(&walls, 1.0));
        assert!(geos[0].error.is_none(), "{:?}", geos[0].error);
        let line = |l: &f64| (l - by_hand).abs() < 1e-6;
        let lengths = (geos.iter().flat_map(|g| &g.lines)).map(|l| l.length());
        assert_eq!(lengths.filter(line).count(), 1);
    }
}

/// In front of a gable a face that narrows to nothing leaves its two neighbours
/// beside each other. Here they are a step apart, 7.44 and 3.82 m high, and go on
/// with the step square to the gable (MODEL-017, in front of a gable), in both
/// hands (MODEL-012). Until 2026-12-25 the line beyond was that of the two before
/// it that comes first along the gable, in the mirrored house the hip of the face
/// that had ended: the west plane went on over the step and the house was refused.
///
/// By hand, the west plane and that of the recess's back at 45 degrees over all
/// of the west part but the face of the wall between them, which ends on the
/// ridge with the one and in the valley with the other; the south plane over the
/// east part, and round its corner as far as the overhang there, but for the
/// east plane's triangle in the gable's corner.
#[test]
fn a_face_that_ends_in_front_of_a_gable_leaves_a_step_in_both_hands() {
    const X: [f64; 3] = [1.414572644956822, 3.501506789287585, 6.723975178669157];
    let walls: [Wall5; 8] = [
        (0.0, 0.0, 10.0, 4.745122566177512, 0.0),
        (X[0], 0.0, 19.790093018864475, 4.424829760883561, 0.0),
        (X[0], 1.0, 45.0, 4.0204172643319716, 0.35134710935572666),
        (X[1], 1.0, 30.0, 5.925860455364101, 1.045916364267982),
        (X[1], 0.0, 19.87156841664151, 2.0, 0.9699477972103006),
        (X[2], 0.0, 22.471002194530378, 3.216251595796126, 0.0),
        (X[2], 4.0, 90.0, 2.0, 1.160229800076964),
        (0.0, 4.0, 45.0, 3.941961289902749, 0.0),
    ];
    let tan = |i: usize| walls[i].2.to_radians().tan();
    let cos = |i: usize| walls[i].2.to_radians().cos();
    let (e, o) = (|i: usize| walls[i].3, |i: usize| walls[i].4);
    let north = 4.0 + o(6);
    // The face of the wall between, as far as the ridge.
    let wide = X[0] - (e(1) + X[0] * tan(1) - e(7)) / (1.0 + tan(1));
    let back = 1.0 - o(2);
    let valley = back + e(1) - e(2);
    let between = wide * (valley + wide * tan(1) / 2.0);
    let west = X[0] * back + X[1] * (north - back) - between;
    // The east plane's triangle, and all of the east part.
    let up = north + o(4) - (e(5) - e(4)) / tan(4);
    let triangle = up * up * tan(4) / tan(5) / 2.0;
    let east = (X[2] - X[1]) * (north + o(4)) + o(3) * (1.0 + o(4)) - triangle;
    let by_hand = west * 2f64.sqrt() + between / cos(1) + east / cos(4) + triangle / cos(5);
    assert!((by_hand - 46.613991).abs() < 1e-6, "{by_hand}");
    assert_area(&walls, 1.0, by_hand);
    assert_area(&mirrored(&walls), 1.0, by_hand);
}

/// No roof is higher than a wall's own plane over its wall line, but by
/// `DRAWN_EPS`, wherever along the wall it is (MODEL-017). Beside a corner of 150
/// and of 139 degrees the neighbour's eave line comes far across the wall's
/// strip, and the wall's own eave line starts 39.5 and 360 mm along it. There the
/// plane of the wall on its other side is 14.8 and 23.7 mm above the wall's own,
/// which has no face, and comes down to it within 30 mm. Until 2026-12-25 the
/// bound was looked at in 65 points, 31 and 43 mm apart, and both were built,
/// 25.6941 and 20.9791 m².
///
/// By hand: `at`, where the two eave lines meet, along the wall; the difference of
/// the two planes there, and the scale at which it is 5 mm. The two sides of that are
/// looked at 5 % off it: the line is asked 0.1 mm inside the wall, where the other
/// plane is up to 0.1 mm higher against the wall's own.
#[test]
fn a_roof_above_a_walls_own_plane_is_refused_wherever_along_the_wall() {
    let first: [Wall5; 5] = [
        (
            1.075103848635901,
            2.8007412794916053,
            59.219065936283826,
            2.636494851276086,
            0.0,
        ),
        (
            -2.9630650217854133,
            -0.4693033951206922,
            35.62450175424726,
            3.766079268037401,
            0.7322744958535707,
        ),
        (
            -2.598076211353316,
            -1.5000000000000004,
            10.843271561682384,
            4.053192032125356,
            0.868381470634686,
        ),
        (
            -1.0751038486359021,
            -2.800741279491605,
            50.17172902117657,
            2.7850280039116937,
            0.3789976842521403,
        ),
        (
            -0.520944533000791,
            -2.954423259036624,
            64.6400313129899,
            2.0,
            0.0,
        ),
    ];
    let second: [Wall5; 4] = [
        (
            -2.264128740668316,
            1.9681770869715218,
            67.14440801580247,
            3.2647574984805074,
            0.5354277557972799,
        ),
        (
            -2.923110194355705,
            0.6748531630315956,
            15.511896846872059,
            4.335766901046769,
            1.0224138655602983,
        ),
        (
            -2.2641287406683164,
            -1.9681770869715212,
            38.71239056383808,
            2.707877785926814,
            0.07666043206073368,
        ),
        (
            2.598076211353315,
            -1.5000000000000013,
            10.0,
            4.852540816426748,
            0.0,
        ),
    ];
    for (walls, i, above, scale) in [
        (&first[..], 2, 0.014809, 0.3376),
        (&second[..], 1, 0.023669, 0.2112),
    ] {
        let (a, b) = (walls[i], walls[i + 1]);
        let len = (b.0 - a.0).hypot(b.1 - a.1);
        let (x, y) = ((b.0 - a.0) / len, (b.1 - a.1) / len);
        // A point `along` the wall, `out` of its line.
        let point = |along: f64, out: f64| (a.0 + x * along + y * out, a.1 + y * along - x * out);
        // How far inside the eave line of the wall before.
        let past = |along: f64| inside(walls, i - 1, point(along, a.4)) + walls[i - 1].4;
        let at = past(0.0) / (past(0.0) - past(1.0));
        let p = point(at, 0.0);
        let over = plane(walls, i + 1, p) - plane(walls, i, p);
        assert!((over - above).abs() < 1e-6, "{over}");
        let from = 0.005 / over;
        assert!((from - scale).abs() < 1e-4, "{from}");
        // Up to there the planes of the others over all of the eave outline.
        let others: Vec<usize> = (0..walls.len()).filter(|&k| k != i).collect();
        let by_hand = lowest(walls, &others, &eave_outline(walls));
        for k in [from * 0.5, from * 0.95] {
            assert_area(walls, k, by_hand);
        }
        for k in [from * 1.05, 0.5, 1.0, 2.0, 3.0] {
            let geos = generate_project(&scaled(walls, k));
            let why = geos[0].error.clone().expect("refused").message;
            assert!(why.contains("above a wall's own plane"), "{k}: {why}");
        }
    }
}

/// The bound by a wall's own plane is not asked where that plane ends on the upright
/// face of an eave wall before it gets to the wall line (MODEL-017). The seventh wall
/// of this house stands up to 5.3856 on its wall line, from the inside corner at its
/// start on past the fifth wall, whose plane is at 4.02 there: the fifth has its plane
/// in front of that line only, and behind it the seventh's is the roof, 0.78 m
/// higher over 11 mm of the fifth wall's line. The house is that of
/// `overhangs.rs::an_overhang_stays_inside_the_eave_outline`.
///
/// By hand, in three parts: behind the seventh wall's line the lowest plane of it and
/// the three north walls; in front of it, in its overhang, the lower one of it and the
/// fifth wall; under both, up to that line, the sixth wall's plane. All of it ends at
/// the lines of the two gables.
#[test]
fn a_plane_that_ends_on_an_upright_face_is_not_asked_behind_it() {
    let walls: [Wall5; 8] = [
        (7.93, 5.41, 60.0, 3.0, 0.5),
        (4.34, 6.73, 45.0, 3.0, 0.0),
        (-2.74, 5.8, 60.0, 3.0, 0.3),
        (-4.8, 2.85, 90.0, 2.0, 0.0),
        (-4.03, -2.68, 38.0, 4.0, 0.8),
        (-2.02, -7.3, 15.0, 3.0, 0.0),
        (1.95, -3.92, 60.0, 4.0, 0.8),
        (6.78, -2.52, 90.0, 2.0, 0.0),
    ];
    // What of the plan lies inside the eave lines of the walls `of`, and in front of
    // the seventh wall's line or not.
    let within = |of: &[usize], front: f64| {
        let all = vec![(-20.0, -20.0), (20.0, -20.0), (20.0, 20.0), (-20.0, 20.0)];
        let plan = (of.iter()).fold(all, |plan, &i| {
            cut(&plan, |p| inside(&walls, i, p) + walls[i].4)
        });
        cut(&plan, |p| -front * inside(&walls, 6, p))
    };
    let by_hand = lowest(&walls, &[0, 1, 2, 6], &within(&[0, 1, 2, 3, 7], -1.0))
        + lowest(&walls, &[4, 6], &within(&[3, 4, 6, 7], 1.0))
        + lowest(&walls, &[5], &within(&[3, 4, 5], 1.0));
    assert!((by_hand - 218.949154).abs() < 1e-6, "{by_hand}");
    assert_area(&walls, 1.0, by_hand);
    assert_area(&mirrored(&walls), 1.0, by_hand);
}

/// It is asked where no upright face stands: the wall line of the second wall of this
/// house crosses the first wall's strip too, but past an outside corner, where a wall
/// ends with its plane. There the second wall's plane is 1.23 m above the first's own
/// on the first wall's line, 0.35 m along it, and that is refused (MODEL-017). A
/// first form of the exception above asked only which face lies on which side of the
/// line, and the house was built with 151.28 m².
///
/// By hand: the corner of the two walls, and the two planes at that point.
#[test]
fn a_plane_above_a_walls_own_past_an_outside_corner_is_refused() {
    let walls: [Wall5; 9] = [
        (6.4, 2.9, 30.0, 3.2, 0.9),
        (3.5, 3.4, 60.0, 3.4, 0.3),
        (0.2, 3.2, 90.0, 3.0, 0.5),
        (-3.2, 4.6, 30.0, 3.9, 0.8),
        (-7.0, -0.8, 40.0, 3.8, 0.4),
        (-5.0, -2.8, 10.0, 4.7, 0.5),
        (-1.5, -2.6, 70.0, 2.7, 0.1),
        (2.4, -6.2, 30.0, 3.4, 0.0),
        (4.2, -1.5, 90.0, 3.0, 0.9),
    ];
    // The walls run anticlockwise: a corner that turns left is an outside one.
    let ([a, b, c], to) = ([walls[0], walls[1], walls[2]], 0.35);
    assert!((b.0 - a.0) * (c.1 - b.1) - (b.1 - a.1) * (c.0 - b.0) > 0.0);
    let share = to / (b.0 - a.0).hypot(b.1 - a.1);
    let at = (a.0 + (b.0 - a.0) * share, a.1 + (b.1 - a.1) * share);
    let above = plane(&walls, 1, at) - plane(&walls, 0, at);
    assert!((above - 1.23).abs() < 0.01, "{above}");
    for walls in [walls.to_vec(), mirrored(&walls)] {
        let geos = generate_project(&scaled(&walls, 1.0));
        let why = geos[0].error.clone().expect("refused").message;
        assert!(why.contains("above a wall's own plane"), "{why}");
    }
}
