//! MODEL-018, MODEL-019, MODEL-012: a roof line that lies on the wall of
//! another building, on the side of a chimney or within `DRAWN_EPS` of it.
//! Every figure is derived by hand in the test's comment and asked of the roof
//! as drawn, with its buildings in the other order, mirrored, turned by 30 and
//! 33.7 degrees and by every 5 degrees with its corners stored to the
//! millimetre, as the editor stores them.

mod support;
use support::buildings::*;
use support::*;
use tectora_core::geom::Point2;
use tectora_core::model::PitchBreak;
use tectora_core::{Project, RoofPart};

/// What the corners rounded to millimetres may change of a total, m or m²: a
/// corner moves up to 0.7 mm, a line has two ends and a code several lines.
const ROUNDED: f64 = 1.2e-2;
/// The same of a roof that is only turned: rounding of the numbers.
const EXACT: f64 = 1e-5;

/// Every corner of `p` where `to` puts it.
fn moved(p: &Project, to: impl Fn(Point2) -> Point2) -> Project {
    let mut p = p.clone();
    for e in p.parts.iter_mut().flat_map(|part| &mut part.edges) {
        e.start = to(e.start);
    }
    let blocks = p.chimneys.iter_mut().chain(&mut p.roof_openings);
    for c in blocks.flat_map(|b| &mut b.corners) {
        *c = to(*c);
    }
    for t in &mut p.towers {
        t.center = to(t.center);
    }
    p
}

fn turned(p: &Project, deg: f64) -> Project {
    let (s, c) = deg.to_radians().sin_cos();
    let mut q = moved(p, |v| Point2::new(v.x * c - v.y * s, v.x * s + v.y * c));
    for t in &mut q.towers {
        t.rotation_deg += deg;
    }
    q
}

fn in_millimetres(p: &Project) -> Project {
    let mm = |v: f64| (v * 1000.0).round() / 1000.0;
    moved(p, |v| Point2::new(mm(v.x), mm(v.y)))
}

/// `p` mirrored in `x = 0`, its walls still the way round with the building on
/// their left.
fn mirrored(p: &Project) -> Project {
    let mut q = moved(p, |v| Point2::new(-v.x, v.y));
    for part in &mut q.parts {
        let n = part.edges.len();
        let of = part.edges.clone();
        for (i, e) in part.edges.iter_mut().enumerate() {
            *e = of[n - 1 - i].clone();
            e.start = of[(n - i) % n].start;
        }
    }
    q
}

/// The poses that keep every length, with the other order of the buildings.
fn exact_poses(p: &Project) -> Vec<(String, Project)> {
    let mut back = p.clone();
    back.parts.reverse();
    vec![
        ("as drawn".into(), p.clone()),
        ("other order".into(), back.clone()),
        ("mirrored".into(), mirrored(p)),
        ("mirrored, other order".into(), mirrored(&back)),
        ("turned 30".into(), turned(p, 30.0)),
        ("turned 33.7".into(), turned(p, 33.7)),
        ("turned 33.7, other order".into(), turned(&back, 33.7)),
    ]
}

/// The poses stored to the millimetre, in both orders of the buildings.
fn stored_poses(p: &Project) -> Vec<(String, Project)> {
    let mut back = p.clone();
    back.parts.reverse();
    (0..72)
        .map(|k| 5.0 * f64::from(k))
        .flat_map(|deg| {
            [
                (format!("{deg} in mm"), in_millimetres(&turned(p, deg))),
                (
                    format!("{deg} in mm, other order"),
                    in_millimetres(&turned(&back, deg)),
                ),
            ]
        })
        .collect()
}

/// What is wrong with the figures of `p`: its area and every code of `want`,
/// left and right verges together as `O` (a mirrored roof swaps them), and no
/// code that is not in `want`.
fn wrong(p: &Project, area: f64, want: &[(&str, f64)], tol: f64) -> Option<String> {
    let roof = calc(p);
    assert!(roof.geos.iter().all(|g| g.error.is_none()));
    let mut got: std::collections::BTreeMap<&str, f64> = Default::default();
    for (code, len) in &roof.lines {
        let code = match code.as_str() {
            "OL" | "OR" => "O",
            c => c,
        };
        *got.entry(code).or_default() += len;
    }
    let mut out = Vec::new();
    if (roof.area - area).abs() > tol {
        out.push(format!("area {:.4} want {area:.4}", roof.area));
    }
    for (code, w) in want {
        let g = got.remove(code).unwrap_or(0.0);
        if (g - w).abs() > tol {
            out.push(format!("{code} {g:.4} want {w:.4}"));
        }
    }
    for (code, g) in got {
        if g.abs() > tol {
            out.push(format!("{code} {g:.4} want none"));
        }
    }
    (!out.is_empty()).then(|| out.join(", "))
}

/// The figures of `p` in every one of `poses`; all that is wrong in one message.
fn figures_in(
    poses: Vec<(String, Project)>,
    what: &str,
    area: f64,
    want: &[(&str, f64)],
    tol: f64,
) {
    let n = poses.len();
    let bad: Vec<String> = poses
        .iter()
        .filter_map(|(pose, q)| Some(format!("{pose}: {}", wrong(q, area, want, tol)?)))
        .collect();
    assert!(
        bad.is_empty(),
        "{what}: {} of {n} poses:\n{}",
        bad.len(),
        bad[..bad.len().min(8)].join("\n")
    );
}

fn in_every_pose(what: &str, p: &Project, area: f64, want: &[(&str, f64)]) {
    figures_in(exact_poses(p), what, area, want, EXACT);
    figures_in(stored_poses(p), what, area, want, ROUNDED);
}

/// The house of 12 x 8 m with eaves of 40 degrees on its long walls at
/// `eave`, gables on the short ones and 0.5 m of overhang: `13 x 9` of plan,
/// `T` 26, `F` 13 and four verges of `4.5 / cos 40`.
fn house(eave: f64) -> RoofPart {
    gable("House", 0.0, 0.0, 12.0, 8.0, 40.0, eave)
}

/// The house with its ridge on `y = 4`, 3 m eaves, and a building of 8 x 8 m
/// from `y = at` on over x 2 to 10, eaves of 40 degrees at 6 m on its west and
/// east walls, gables south and north, no overhang: its south gable stands on
/// or beside the ridge.
fn wall_by_the_ridge(at: f64) -> Project {
    let (e, g) = ((40.0, 6.0, 0.0), (G, 6.0, 0.0));
    job(vec![
        house(3.0),
        block("High", 2.0, at, 8.0, 8.0, [g, e, g, e]),
    ])
}

/// MODEL-018 (hunt JOIN-R1-03): a higher building whose wall stands on the
/// ridge of a lower house. The ridge lies at `3 + 4.5 tan 40` = 6.776 m; the
/// higher roof passes that height `a = 0.776 / tan 40` = 0.9247 m in from each
/// side, so its wall covers `w = 8 - 2a` = 6.1505 m of the ridge: the front
/// slope ends on the wall there, `WV` w, and the ridge keeps `13 - w`, with the
/// other building's 8 m `F` 14.8495. It was `F` 21.0 and no abutment.
///
/// All of it: at 40 degrees every plane meets where the plan distances are as
/// one, so the back slope lies above the higher roof over two right triangles
/// of legs `a` at the wall's ends. The plan is the house's 117 less 8 x 4.5
/// behind the wall, with the 64 of the higher roof (each triangle is once the
/// one, once the other): `145 / cos 40`. `T`: 13 south, 13 - 8 north, 16 - 2a
/// of the higher one. Verges: the house's `18 / cos 40`, the higher one's
/// `(16 - 2a) / cos 40`, the foot of each front one inside the house. `K`:
/// each triangle's long side, `a` in x and y and `a tan 40` up. `WS`: the back
/// slope on the two side walls from `4 + a` to its eave at 8.5.
#[test]
fn a_wall_on_the_ridge_of_a_lower_house_is_an_abutment_in_every_pose() {
    let (t, c) = (tan(40.0), cos(40.0));
    let a = (3.0 + 4.5 * t - 6.0) / t;
    let w = 8.0 - 2.0 * a;
    assert!((w - 6.1505).abs() < 1e-4);
    let want = [
        ("T", 18.0 + 16.0 - 2.0 * a),
        ("F", 13.0 - w + 8.0),
        ("O", (18.0 + 16.0 - 2.0 * a) / c),
        ("K", 2.0 * a * (2.0 + t * t).sqrt()),
        ("WS", 2.0 * (4.5 - a) / c),
        ("WV", w),
    ];
    in_every_pose("on the ridge", &wall_by_the_ridge(4.0), 145.0 / c, &want);
}

/// The same wall 1 mm and 4 mm on either side of the ridge, within `DRAWN_EPS`
/// of it: it stands on the ridge, `F` 14.85 and `WV` 6.15 (each within 1 cm: the
/// covered stretch follows the wall by twice that distance). 6 mm before the
/// ridge the front slope ends on it, `WV`; 6 mm behind it a strip of the back
/// slope is built, the ridge is whole there, `F` 21.0, and the strip ends on the
/// wall with `WH` 6.15 and no `WV`.
#[test]
fn a_wall_stands_on_the_ridge_up_to_drawn_eps_beside_it() {
    let w = 8.0 - 2.0 * (3.0 + 4.5 * tan(40.0) - 6.0) / tan(40.0);
    for (off, f, wv, wh) in [
        (-0.006, 21.0 - w, w, 0.0),
        (-0.004, 21.0 - w, w, 0.0),
        (-0.001, 21.0 - w, w, 0.0),
        (0.001, 21.0 - w, w, 0.0),
        (0.004, 21.0 - w, w, 0.0),
        (0.006, 21.0, 0.0, w),
    ] {
        for (pose, q) in exact_poses(&wall_by_the_ridge(4.0 + off)) {
            let roof = calc(&q);
            for (code, want) in [("F", f), ("WV", wv), ("WH", wh)] {
                near(
                    &format!("{off}, {pose}: {code}"),
                    roof.line(code),
                    want,
                    0.013,
                );
            }
        }
    }
}

/// A wall on a pitch break: the house's long walls at 50 degrees from 3 m, at 20
/// degrees from 5 m on, its breaks `2 / tan 50` = 1.678 m in from the eave lines
/// (y = 1.178 on the south side), 13 m each. A building 12 m high without
/// overhangs over x 2 to 10 stands with a wall on the south break. North of it,
/// over the flatter plane up to y = 6, the steep one rises to the wall, and behind it
/// the north slope to its back wall: `WV` 8 + 8; south of it,
/// over the steep one, the flatter falls to the wall: `WH` 8. `c` is 13 - 8 on
/// the south side and, where it does not reach the north one, 13 there.
#[test]
fn a_wall_on_a_pitch_break_is_an_abutment_of_the_plane_that_is_left() {
    let mut low = house(3.0);
    for i in [0, 2] {
        low.edges[i].pitch_deg = 50.0;
        low.edges[i].breaks = vec![PitchBreak {
            height: 5.0,
            pitch_deg: 20.0,
        }];
    }
    let y = 2.0 / tan(50.0) - 0.5;
    let high = |from: f64, to: f64| {
        let (e, g) = ((40.0, 12.0, 0.0), (G, 12.0, 0.0));
        block("High", 2.0, from, 8.0, to - from, [g, e, g, e])
    };
    for (what, part, wv, wh) in [
        ("over the flatter plane", high(y, 6.0), 16.0, 0.0),
        ("over the steep plane", high(-4.0, y), 0.0, 8.0),
    ] {
        let p = job(vec![low.clone(), part]);
        let poses = (exact_poses(&p).into_iter().map(|q| (q, EXACT)))
            .chain(stored_poses(&p).into_iter().map(|q| (q, ROUNDED)));
        for ((pose, q), tol) in poses {
            let roof = calc(&q);
            for (code, want) in [("c", 18.0), ("WV", wv), ("WH", wh)] {
                let got = roof.line(code);
                assert!(
                    (got - want).abs() < tol,
                    "{what}, {pose}: {code} {got}, want {want}"
                );
            }
        }
    }
}
