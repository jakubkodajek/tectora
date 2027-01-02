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
use tectora_core::model::{Chimney, PitchBreak};
use tectora_core::tower::Tower;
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

/// The house of 12 x 8 m without overhangs, 40 degrees from 3 m: `96 / cos 40`
/// m², `T` 24, `F` 12 on `y = 4` and four verges of `4 / cos 40`.
fn bare_house() -> Project {
    let (e, g) = ((40.0, 3.0, 0.0), (G, 3.0, 0.0));
    job(vec![block("House", 0.0, 0.0, 12.0, 8.0, [e, g, e, g])])
}

/// The bare house with a chimney of 1 x 1 m from `(x, y)` on.
fn with_chimney(x: f64, y: f64) -> Project {
    let mut p = bare_house();
    p.chimneys.push(square(x, y, 1.0, 1.0, 9.0));
    p
}

/// MODEL-018, MODEL-019 (hunt MATH-01): a chimney of 1 x 1 m flush with a line
/// of the roof takes that line along its side, with no strip between them,
/// however its corners are rounded. It takes 1 m² of plan: `95 / cos 40` =
/// 124.0137 m². On a side along the slope it has `s = 1 / cos 40` of `WS`.
///
/// Flush with the eave: `T` 24 - 1, `WH` 1 above it, `WS` 2s, no `WV`. Flush
/// with the ridge, from the south: `F` 12 - 1, `WV` 1 south of it and 1 where the
/// north slope ends on it, no `WH`. Flush with the west verge: the verges lose
/// s, `WV` and `WH` 1, `WS` s. In the corner of eave and verge: `T` 23, the verges
/// less s, `WH` 1, `WS` s. Turned and stored to the millimetre the eave was 24 m
/// with 1 m of `WV` in 25 of 89 poses and something between in 15.
#[test]
fn a_chimney_flush_with_a_line_of_the_roof_takes_it_in_every_pose() {
    let s = 1.0 / cos(40.0);
    let area = 95.0 * s;
    assert!((area - 124.013692).abs() < 1e-6);
    let verges = 16.0 * s;
    for (what, x, y, want) in [
        (
            "eave",
            5.0,
            0.0,
            vec![
                ("T", 23.0),
                ("F", 12.0),
                ("O", verges),
                ("WH", 1.0),
                ("WS", 2.0 * s),
            ],
        ),
        (
            "ridge",
            5.0,
            3.0,
            vec![
                ("T", 24.0),
                ("F", 11.0),
                ("O", verges),
                ("WV", 2.0),
                ("WS", 2.0 * s),
            ],
        ),
        (
            "verge",
            0.0,
            1.5,
            vec![
                ("T", 24.0),
                ("F", 12.0),
                ("O", verges - s),
                ("WV", 1.0),
                ("WH", 1.0),
                ("WS", s),
            ],
        ),
        (
            "corner",
            0.0,
            0.0,
            vec![
                ("T", 23.0),
                ("F", 12.0),
                ("O", verges - s),
                ("WH", 1.0),
                ("WS", s),
            ],
        ),
    ] {
        in_every_pose(what, &with_chimney(x, y), area, &want);
    }
}

/// The same chimney a little beside the line. Up to `DRAWN_EPS` from it, here
/// 0.05 to 4 mm, it is flush: the strip of `d` by 1 m between them is no roof
/// (`d / cos 40` m² less) and has no lines. 6 mm from it the strip is built: the
/// whole eave and `WV` 1 below the chimney, the whole ridge and `WH` 1, the whole
/// verge and `WS` s more. Over the line by `d` the chimney takes that much less of
/// an edge's roof, and of a ridge's as much on its other side, where its two sides
/// there are no lines while they are no longer than `DRAWN_EPS` (MODEL-025).
#[test]
fn a_chimney_is_flush_with_a_line_up_to_drawn_eps_beside_it() {
    let s = 1.0 / cos(40.0);
    for d in [
        0.006, 0.004, 0.003, 0.001, 0.0002, 0.00005, -0.001, -0.004, -0.006,
    ] {
        let flush = d < 0.005;
        let on = |yes: bool| if yes { 1.0 } else { 0.0 };
        // Of the chimney's 1 m across the line: on the roof, and lost beside it.
        let (over, strip) = (
            f64::max(-d, 0.0),
            if flush { f64::max(d, 0.0) } else { 0.0 },
        );
        let edge = (96.0 - (1.0 - over) - strip) * s;
        let (free, whole) = (on(flush), on(!flush));
        let short = if over * s <= 0.005 { over } else { 0.0 };
        let cases = [
            (
                "eave",
                with_chimney(5.0, d),
                edge,
                vec![
                    ("T", 24.0 - free),
                    ("F", 12.0),
                    ("O", 16.0 * s),
                    ("WV", whole),
                    ("WH", 1.0),
                    ("WS", 2.0 * (1.0 - over) * s),
                ],
            ),
            (
                "ridge",
                with_chimney(5.0, 3.0 - d),
                (95.0 - strip) * s,
                vec![
                    ("T", 24.0),
                    ("F", 12.0 - free),
                    ("O", 16.0 * s),
                    ("WV", 1.0 + free),
                    ("WH", whole),
                    ("WS", 2.0 * (1.0 - short) * s),
                ],
            ),
            (
                "verge",
                with_chimney(d, 1.5),
                edge,
                vec![
                    ("T", 24.0),
                    ("F", 12.0),
                    ("O", (16.0 - free) * s),
                    ("WV", 1.0 - over),
                    ("WH", 1.0 - over),
                    ("WS", (1.0 + whole) * s),
                ],
            ),
        ];
        for (what, p, area, want) in cases {
            figures_in(
                exact_poses(&p),
                &format!("{what}, {d} m"),
                area,
                &want,
                2e-4,
            );
            // What the faces lose is what the chimney is listed with (GEO-009).
            let geo = &generate_project(&p)[0];
            let lost: f64 = geo.faces.iter().map(|f| f.deducted).sum();
            let listed: f64 = geo.openings.iter().map(|o| o.area).sum();
            assert!(
                (lost - listed).abs() < 1e-9,
                "{what}, {d} m: {lost}, {listed}"
            );
        }
    }
}

/// A tower of 2 x 2 m flush with the eave and with the ridge, as the chimney:
/// `92 / cos 40` m²; `T` 22, `WH` 2, `WS` `4 / cos 40`; `F` 10, `WV` 4, the same `WS`.
#[test]
fn a_tower_flush_with_the_eave_or_the_ridge_takes_it_in_every_pose() {
    let s = 1.0 / cos(40.0);
    for (what, y, want) in [
        (
            "eave",
            1.0,
            vec![
                ("T", 22.0),
                ("F", 12.0),
                ("O", 16.0 * s),
                ("WH", 2.0),
                ("WS", 4.0 * s),
            ],
        ),
        (
            "ridge",
            3.0,
            vec![
                ("T", 24.0),
                ("F", 10.0),
                ("O", 16.0 * s),
                ("WV", 4.0),
                ("WS", 4.0 * s),
            ],
        ),
    ] {
        let mut p = bare_house();
        p.towers
            .push(Tower::pyramid(Point2::new(5.5, y), 2.0, 9.0, 2.0));
        in_every_pose(what, &p, 92.0 * s, &want);
    }
}

/// A square through `(x, x)` and `(x + 1, x + 1)` with its other side half a metre
/// down to the south-east: 1 m² of plan, one side of it on the line `y = x`.
fn on_the_diagonal(x: f64) -> Chimney {
    let at = [
        (x, x),
        (x + 0.5, x - 0.5),
        (x + 1.5, x + 0.5),
        (x + 1.0, x + 1.0),
    ];
    Chimney {
        corners: at.map(|(x, y)| Point2::new(x, y)).to_vec(),
        height: 9.0,
    }
}

/// A chimney flush with a hip, on the south slope of a hipped house of 12 x 8 m,
/// 40 degrees without overhangs: `T` 40, `F` 4, four hips of `4q` with
/// `q = sqrt(2 + tan² 40)` per metre of plan across. The hip loses `q`, and the
/// west slope ends on the chimney there: `WS` `q`, another `q` on the side down the
/// slope and `sqrt(0.5 + 0.25 tan² 40)` on each of the other two.
///
/// An opening there has edges of the roof instead, each oblique to its plane's
/// eave: `OS` of the same length.
#[test]
fn a_chimney_or_an_opening_flush_with_a_hip_takes_it_in_every_pose() {
    let t = tan(40.0);
    let q = (2.0 + t * t).sqrt();
    let sides = 2.0 * q + 2.0 * (0.5 + 0.25 * t * t).sqrt();
    let house = job(vec![block(
        "House",
        0.0,
        0.0,
        12.0,
        8.0,
        [(40.0, 3.0, 0.0); 4],
    )]);
    for (what, code) in [("chimney", "WS"), ("opening", "OS")] {
        let mut p = house.clone();
        let blocks = if code == "WS" {
            &mut p.chimneys
        } else {
            &mut p.roof_openings
        };
        blocks.push(on_the_diagonal(2.0));
        let want = [("T", 40.0), ("F", 4.0), ("G", 15.0 * q), (code, sides)];
        in_every_pose(what, &p, 95.0 / cos(40.0), &want);
    }
}

/// A chimney flush with a valley. An L of two wings 6 m wide and 12 m long,
/// hipped, 40 degrees without overhangs: 108 m² of plan, `T` 48, `F` 6 + 6, five hips
/// of `3q` and a valley of `3q` from (6, 6) to (3, 3). The valley loses `q` and the
/// slope beyond it ends on the chimney. So too where the wings are two buildings
/// and the valley is the join's.
#[test]
fn a_chimney_flush_with_a_valley_takes_it_in_every_pose() {
    let t = tan(40.0);
    let q = (2.0 + t * t).sqrt();
    let sides = 2.0 * q + 2.0 * (0.5 + 0.25 * t * t).sqrt();
    let l = [
        (0.0, 0.0),
        (12.0, 0.0),
        (12.0, 6.0),
        (6.0, 6.0),
        (6.0, 12.0),
        (0.0, 12.0),
    ];
    let wing = |w: f64, d: f64| block("Wing", 0.0, 0.0, w, d, [(40.0, 3.0, 0.0); 4]);
    for (what, mut p) in [
        ("one building", uniform(&l, 40.0, 3.0, 0.0)),
        ("two buildings", job(vec![wing(12.0, 6.0), wing(6.0, 12.0)])),
    ] {
        p.chimneys.push(on_the_diagonal(4.0));
        let want = [
            ("T", 48.0),
            ("F", 12.0),
            ("G", 15.0 * q),
            ("K", 2.0 * q),
            ("WS", sides),
        ];
        in_every_pose(what, &p, 107.0 / cos(40.0), &want);
    }
}

/// An opening flush with the eave or the ridge: its sides are edges of the roof
/// (MODEL-019). At the eave the roof above it begins with 1 m of eave for the 1 m
/// it takes, `T` 24; at the ridge both slopes end in a shed top along it, `P` 2, `F`
/// 11. Two verges of `1 / cos 40` beside it.
#[test]
fn an_opening_flush_with_the_eave_or_the_ridge_has_no_strip_in_every_pose() {
    let s = 1.0 / cos(40.0);
    for (what, y, want) in [
        ("eave", 0.0, vec![("T", 24.0), ("F", 12.0), ("O", 18.0 * s)]),
        (
            "ridge",
            3.0,
            vec![("T", 24.0), ("F", 11.0), ("O", 18.0 * s), ("P", 2.0)],
        ),
    ] {
        let mut p = bare_house();
        p.roof_openings.push(square(5.0, y, 1.0, 1.0, 9.0));
        in_every_pose(what, &p, 95.0 * s, &want);
    }
}

/// A chimney beside the seam of one roof in two buildings keeps its side there:
/// the roof goes on in one plane past the seam, so what lies between is no strip.
/// The bare house cut at x = 6, a chimney of 1 x 1 m whose east side is 3 mm
/// before the cut: `WV` and `WH` 1, `WS` 2s, everything else as without the cut.
#[test]
fn a_chimney_beside_a_seam_in_one_plane_keeps_its_side() {
    let (e, g, s) = ((40.0, 3.0, 0.0), (G, 3.0, 0.0), 1.0 / cos(40.0));
    let half = |x: f64| block("Half", x, 0.0, 6.0, 8.0, [e, g, e, g]);
    let mut p = job(vec![half(0.0), half(6.0)]);
    p.chimneys.push(square(4.997, 1.5, 1.0, 1.0, 9.0));
    let want = [
        ("T", 24.0),
        ("F", 12.0),
        ("O", 16.0 * s),
        ("WV", 1.0),
        ("WH", 1.0),
        ("WS", 2.0 * s),
    ];
    figures_in(exact_poses(&p), "seam", 95.0 * s, &want, EXACT);
}

/// A chimney 3 mm before the wall a roof ends on: the slot between the two is no
/// roof and carries no abutment (MODEL-018). A lean-to of 20 degrees runs 5 cm
/// into the 5 m wall of a house without overhangs, `WV` 7 along it; a chimney of 1 x 1 m before the
/// wall takes 1 m of that, and the roof below it ends on its front, `WV` 1:
/// 7 in all, no `WH`, and `WS` `2 / cos 20` beside it.
#[test]
fn a_chimney_before_the_wall_a_roof_ends_on_leaves_no_abutment_between() {
    let g = |ov: f64| (G, 2.5, ov);
    let (e, v) = ((40.0, 5.0, 0.0), (G, 5.0, 0.0));
    let high = block("House", 0.0, 0.0, 12.0, 8.0, [e, v, e, v]);
    let shed = block(
        "Shed",
        2.0,
        -3.0,
        6.0,
        3.05,
        [(20.0, 2.5, 0.5), g(0.5), g(0.0), g(0.5)],
    );
    for (gap, want) in [
        (0.0, [7.0, 0.0, 2.0]),
        (0.003, [7.0, 0.0, 2.0]),
        (0.006, [8.0, 1.0, 2.0]),
    ] {
        let mut p = job(vec![high.clone(), shed.clone()]);
        p.chimneys.push(square(4.0, -1.0 - gap, 1.0, 1.0, 9.0));
        for (pose, q) in exact_poses(&p) {
            let roof = calc(&q);
            for (code, want) in [
                ("WV", want[0]),
                ("WH", want[1]),
                ("WS", want[2] / cos(20.0)),
            ] {
                near(
                    &format!("{gap}, {pose}: {code}"),
                    roof.line(code),
                    want,
                    EXACT,
                );
            }
        }
    }
}

/// A shed of `w` x 4 m in front of the house's south slope, from `(x, 1)` on, its
/// plane of 15 degrees falling north from its south wall to its eave, `h` high, 0.3 m of
/// overhang all round.
fn shed_in_the_slope(x: f64, h: f64) -> Project {
    let g = (G, h, 0.3);
    let shed = block("Shed", x, 1.0, 5.0, 4.0, [g, g, (15.0, h, 0.3), g]);
    job(vec![house(3.0), shed])
}

/// MODEL-018 (hunt JOIN-R1-04): two roofs that meet less than `DRAWN_EPS` above
/// the wall of one of them meet in one line. The house's slope is at
/// `3 + (y + 0.5) tan 40`, the shed's plane at `h + (5.3 - y) tan 15`; with `h` =
/// 3.108 m they are level with each other at `y0` = 1.00138, 1.4 mm behind the
/// shed's south wall. Both rise away from that line: one gutter over the shed's
/// width, `S` `5 + 2 · 0.3` = 5.6. The house's slope goes on behind it, so nothing
/// ends on the wall, where the shed stands 1.5 mm above it: `c` 0. `h` from 3.1066
/// to 3.1104 puts `y0` up to 3.6 mm behind the wall, 3.1055 puts it before it.
///
/// The rest: the shed keeps what lies before `y0`, `P` 5.6 at its top and verges of
/// `y0 - 0.7`; the house loses the `5 x (y0 - 1)` the shed stands on. It was `S` 5.6
/// and `c` 5.0, and with the buildings in the other order `S` 0.6.
#[test]
fn roofs_that_meet_just_above_a_common_wall_have_one_gutter_in_every_pose() {
    let (s40, s15) = (1.0 / cos(40.0), 1.0 / cos(15.0));
    for h in [3.1055, 3.1066, 3.108, 3.1104] {
        let y0 = (h - 3.0 + 5.3 * tan(15.0) - 0.5 * tan(40.0)) / (tan(40.0) + tan(15.0));
        let lost = f64::max(y0 - 1.0, 0.0);
        let want = [
            ("T", 26.0),
            ("F", 13.0),
            ("O", 18.0 * s40 + 2.0 * (y0 - 0.7) * s15),
            ("P", 5.6),
            ("S", 5.6),
        ];
        let area = (117.0 - 5.0 * lost) * s40 + 5.6 * (y0 - 0.7) * s15;
        in_every_pose(
            &format!("shed at {h}"),
            &shed_in_the_slope(3.0, h),
            area,
            &want,
        );
    }
}

/// The same shed across the house's east gable, x 9 to 14, so that neither stands in
/// the other: the gutter runs from the shed's west verge, x = 8.7, to the house's
/// verge at 12.5, `S` 3.8, and no `c`. Behind it the shed runs on under the
/// house's verge overhang to the gable wall x = 12: `WS` `(5.3 - y0) / cos 15`, and its
/// eave from there to 14.3, `T` 26 + 2.3.
#[test]
fn a_shed_across_a_gable_has_one_gutter_in_every_pose() {
    let (s40, s15) = (1.0 / cos(40.0), 1.0 / cos(15.0));
    let y0 = (0.108 + 5.3 * tan(15.0) - 0.5 * tan(40.0)) / (tan(40.0) + tan(15.0));
    let want = [
        ("T", 28.3),
        ("F", 13.0),
        ("O", (18.0 - (y0 - 1.0)) * s40 + (y0 - 0.7 + 4.6) * s15),
        ("P", 5.6),
        ("S", 3.8),
        ("WS", (5.3 - y0) * s15),
    ];
    let area = (117.0 - 3.5 * (y0 - 1.0)) * s40 + (3.3 * (y0 - 0.7) + 2.3 * 4.6) * s15;
    in_every_pose(
        "across the gable",
        &shed_in_the_slope(9.0, 3.108),
        area,
        &want,
    );
}

/// The shed turned round: its plane rises north from its eave line y = 0.7 at 15
/// degrees, flatter than the house's. With the eave at 4.1791 m it passes the
/// house's slope at `y0` = 1.0014: there the house's goes on rising where the
/// shed's ends, one break, `c` 5.6, and none on the wall 1.4 mm before it. The shed
/// has its eave, `T` 26 + 5.6, and no gutter.
#[test]
fn a_shed_that_rises_into_a_slope_just_above_its_wall_has_one_break_in_every_pose() {
    let (s40, s15) = (1.0 / cos(40.0), 1.0 / cos(15.0));
    let h = 4.1791;
    let y0 = (h - 3.0 - 0.7 * tan(15.0) - 0.5 * tan(40.0)) / (tan(40.0) - tan(15.0));
    assert!(y0 > 1.001 && y0 < 1.002, "{y0}");
    let g = (G, h, 0.3);
    let shed = block("Shed", 3.0, 1.0, 5.0, 4.0, [(15.0, h, 0.3), g, g, g]);
    let want = [
        ("T", 31.6),
        ("F", 13.0),
        ("O", 18.0 * s40 + 2.0 * (y0 - 0.7) * s15),
        ("c", 5.6),
    ];
    let area = (117.0 - 5.0 * (y0 - 1.0)) * s40 + 5.6 * (y0 - 0.7) * s15;
    in_every_pose("rising", &job(vec![house(3.0), shed]), area, &want);
}

/// The two sides of `DRAWN_EPS` of that shed. 5.5 mm above the house's slope on its wall
/// (`h` = 3.112) the wall shows: the house's plane ends on it, `WV` 5, and at its
/// two ends, `WS` `(y0 - 1) / cos 40` each, before the gutter. Without an overhang the
/// shed of 3.108 is over the slope for 1.4 mm only and is no roof: the house alone.
#[test]
fn a_wall_shows_where_the_roofs_meet_further_behind_it_than_drawn() {
    let (s40, s15) = (1.0 / cos(40.0), 1.0 / cos(15.0));
    let y0 = (0.112 + 5.3 * tan(15.0) - 0.5 * tan(40.0)) / (tan(40.0) + tan(15.0));
    let want = [
        ("T", 26.0),
        ("F", 13.0),
        ("O", 18.0 * s40 + 2.0 * (y0 - 0.7) * s15),
        ("P", 5.6),
        ("S", 5.6),
        ("WV", 5.0),
        ("WS", 2.0 * (y0 - 1.0) * s40),
    ];
    let area = (117.0 - 5.0 * (y0 - 1.0)) * s40 + 5.6 * (y0 - 0.7) * s15;
    let shed = shed_in_the_slope(3.0, 3.112);
    figures_in(exact_poses(&shed), "the wall shows", area, &want, EXACT);

    let g = (G, 3.108, 0.0);
    let shed = block("Shed", 3.0, 1.0, 5.0, 4.0, [g, g, (15.0, 3.108, 0.0), g]);
    let want = [("T", 26.0), ("F", 13.0), ("O", 18.0 * s40)];
    let bare = job(vec![house(3.0), shed]);
    in_every_pose("no overhang", &bare, 117.0 * s40, &want);
}

/// The house with its west gable on `x = 0` and a wing of 5 m before it, its gables
/// south and north and its west wall in line with that gable, from `y = -5` to
/// `y = depth`: `pitch` degrees on its long walls, eaves at `eave`.
fn flush_wing(depth: f64, pitch: f64, eave: f64) -> Project {
    let (e, g) = ((pitch, eave, 0.5), (G, eave, 0.5));
    let wing = block("Wing", 0.0, -5.0, 5.0, 5.0 + depth, [g, e, g, e]);
    job(vec![house(3.0), wing])
}

/// The poses of [`exact_poses`] and the one turned by 37.3 degrees.
fn exact_poses_and_37(p: &Project) -> Vec<(String, Project)> {
    let mut poses = exact_poses(p);
    poses.push(("turned 37.3".into(), turned(p, 37.3)));
    poses
}

/// MODEL-018 (hunt JOIN-R1-01): a level wing on the corner of a house, drawn to any
/// depth into it. Every plane is at 40 degrees, so the area is the plan over
/// `cos 40`. The roof of the two is that of the one building with their common
/// outline wherever nothing of the wing comes out of the house's roof again: the
/// house's `13 x 9` and the wing's `6 x 5` before the house's eave line, `147 /
/// cos 40` = 191.895. `T` 13 north, 7 south, 2 x 5 of the wing; `F` 13 and from
/// `y = -5.5` to where the wing's ridge meets the slope, `y = 2.5`, 8; two valleys
/// of 3 m in `x` and in `y`, `3 k` with `k = sqrt(2 + tan² 40)`; verges `18 / cos 40`
/// of the house and `6 / cos 40` of the wing.
///
/// The wing's own north gable is drawn too, and where it stands out of a slope its
/// verge overhang, `d` to `d + 0.5`, lies over the slope and both are roof
/// (MODEL-018: a roof under an overhang stays as far as the other's wall): over
/// `5 - 2y` of the front slope for `y` under 2.5, over `2 (y - 5.5)` of the back one
/// from 5.5 to the wall at 8. The lines go with it: where the gable stands over
/// the front slope valleys and ridge end at `d + 0.5`, and the slope ends on its
/// wall, `WH` `5 - 2d`; past the house's ridge the wing has its two more valleys,
/// verges and ridge as far as it comes out, and the slope `WV` `2 (d - 5.5)` at its
/// wall. From 7.5 on the verge lies over the house's eave overhang as well: that one
/// ends on it, `WV` `2 (d - 5)`. Through the house (8 m) the eave of 6 m between
/// the verges is gone.
///
/// It was the house's figures and a strip 0.5 m wide under the west verge, `y = 4` to
/// `d + 0.5`: at 5 m 192.874 m², `T` 31.5, `WV` 1.5, and up to 2.6 m² of it at 7.5 m.
#[test]
fn a_level_wing_flush_with_a_gable_has_no_strip_under_the_verge_at_any_depth() {
    let (c, k) = (cos(40.0), (2.0 + tan(40.0).powi(2)).sqrt());
    for step in 0..=32 {
        let d = 0.25 * f64::from(step);
        // The plan of the verge overhang over a slope: the whole of the integral
        // of its width up to `y`.
        let front = |y: f64| 5.0 * y.min(2.5) - y.min(2.5).powi(2);
        let back = |y: f64| f64::max(y.min(8.0) - 5.5, 0.0).powi(2);
        let twice = front(d + 0.5) - front(d) + back(d + 0.5) - back(d);
        // How far the wing's ridge runs in the front slope, and out of the back one.
        let (inner, out) = (f64::min(d + 0.5, 2.5), f64::max(d - 5.0, 0.0));
        let through = d == 8.0;
        let at_wall = if through { 0.0 } else { f64::max(d - 5.5, 0.0) };
        let at_verge = if d > 7.5 && !through { d - 5.0 } else { 0.0 };
        let want = [
            ("T", if through { 24.0 } else { 30.0 }),
            ("F", 13.0 + 5.5 + inner + out),
            ("K", 2.0 * k * (inner + 0.5 + out)),
            ("O", (18.0 + 6.0 + 2.0 * (2.5 - inner) + 2.0 * out) / c),
            ("WH", f64::max(5.0 - 2.0 * d, 0.0)),
            ("WV", 2.0 * (at_wall + at_verge)),
        ];
        let (what, p) = (format!("{d} m deep"), flush_wing(d, 40.0, 3.0));
        let area = (147.0 + twice) / c;
        if (2.5..=5.0).contains(&d) || through {
            assert!((area - 191.895).abs() < 1e-3);
        }
        figures_in(exact_poses_and_37(&p), &what, area, &want, EXACT);
        if [3.5, 3.75, 5.0, 7.0, 7.75, 8.0].contains(&d) {
            figures_in(stored_poses(&p), &what, area, &want, ROUNDED);
        }
    }
}

/// The same wing against the one building with the outline of the two, an L: the
/// same area at every depth at which the wing ends under the house's roof. (The
/// lines are not compared: the L has no eave wall of the house's west of the wing, so
/// its west corner is a wall in line, half eave and half gable, and has no valley.)
#[test]
fn a_level_wing_under_the_roof_of_the_house_has_the_area_of_one_outline() {
    let (e, g) = ((40.0, 3.0, 0.5), (G, 3.0, 0.5));
    let corners = [
        (0.0, -5.0, g),
        (5.0, -5.0, e),
        (5.0, 0.0, e),
        (12.0, 0.0, g),
        (12.0, 8.0, e),
        (0.0, 8.0, g),
        (0.0, 0.0, e),
    ];
    let mut one = house(3.0);
    one.edges = corners
        .iter()
        .map(|&(x, y, (p, h, o))| edge(x, y, p, h, o))
        .collect();
    let want = calc(&job(vec![one])).area;
    for step in 10..=20 {
        let d = 0.25 * f64::from(step);
        for (pose, p) in exact_poses_and_37(&flush_wing(d, 40.0, 3.0)) {
            near(&format!("{d} m deep, {pose}"), calc(&p).area, want, 1e-6);
        }
    }
}

/// Eaves 1 mm apart are level (`DRAWN_EPS`): the figures of one building, whichever is
/// the lower, in every pose. 6 mm apart they are not and nothing is cut: the wing's
/// west strip runs under the house's verge to its north verge, `6 x 0.5` of plan
/// more, and the two front overhangs over each other at the east corner, `0.5 x 0.5`:
/// `150.25 / cos 40`; `T` 6 + 0.5 of the wing and 2 x 0.5 of the house more; the valleys
/// are those inside the walls, `5 k`; the strip ends at the gable wall in `WV`
/// 5.5 and has a verge of `0.5 / cos 40`, and the strips before the house's wall end
/// there and at the wing's in `WS`, three of that length.
#[test]
fn a_flush_wing_is_level_a_millimetre_off_and_not_six() {
    let (c, k) = (cos(40.0), (2.0 + tan(40.0).powi(2)).sqrt());
    let level = [("T", 30.0), ("F", 21.0), ("K", 6.0 * k), ("O", 24.0 / c)];
    let apart = [
        ("T", 37.5),
        ("F", 21.0),
        ("K", 5.0 * k),
        ("O", 24.5 / c),
        ("WV", 5.5),
        ("WS", 1.5 / c),
    ];
    // A height a few millimetres off moves the end of a line by up to twice as much.
    let tol = ROUNDED + 0.01;
    for eave in [3.001, 2.999] {
        let (what, p) = (format!("eave {eave}"), flush_wing(5.0, 40.0, eave));
        figures_in(exact_poses_and_37(&p), &what, 147.0 / c, &level, tol);
        figures_in(stored_poses(&p), &what, 147.0 / c, &level, tol);
    }
    for eave in [3.006, 2.994] {
        let (what, p) = (format!("eave {eave}"), flush_wing(5.0, 40.0, eave));
        figures_in(exact_poses_and_37(&p), &what, 150.25 / c, &apart, 2.0 * tol);
        figures_in(stored_poses(&p), &what, 150.25 / c, &apart, 2.0 * tol);
    }
}

/// Two pitches are no one pitch: a wing of 35 degrees keeps its valleys with the house and
/// its strip under the house's verge behind the ridge. 5 m deep it has, for 3 m, the
/// strip from `y = 4` to 5.5 more: `1.5 x 0.5 / cos 35`, `T` and `WV` 1.5 and a verge of
/// `0.5 / cos 35`, with the same valleys.
#[test]
fn a_flush_wing_of_another_pitch_keeps_its_strip_and_its_valleys() {
    let (near, deep) = (flush_wing(3.0, 35.0, 3.0), flush_wing(5.0, 35.0, 3.0));
    let s = 1.0 / cos(35.0);
    for ((pose, a), (_, b)) in exact_poses_and_37(&near)
        .into_iter()
        .zip(exact_poses_and_37(&deep))
    {
        let (a, b) = (calc(&a), calc(&b));
        let verges = |r: &Roof| r.line("OL") + r.line("OR");
        let k = (2.0 * 2.0f64.sqrt(), 20.0);
        assert!(a.line("K") > k.0 && a.line("K") < k.1, "{pose}");
        for (what, more, want) in [
            ("area", b.area - a.area, 0.75 * s),
            ("T", b.line("T") - a.line("T"), 1.5),
            ("WV", b.line("WV") - a.line("WV"), 1.5),
            ("O", verges(&b) - verges(&a), 0.5 * s),
            ("K", b.line("K") - a.line("K"), 0.0),
        ] {
            near_as_calculated(&format!("{pose}: {what}"), more, want);
        }
    }
}

fn near_as_calculated(what: &str, got: f64, want: f64) {
    near(what, got, want, EXACT);
}

/// A hipped house of 11 x 7 m, 25 degrees, and a garage of 7 x 4 m, 30 degrees, 1 m
/// beside it with its gable towards it, eaves level, 0.8 m of overhang.
fn garage_gable_to_the_house() -> Project {
    let (h, e, g) = ((25.0, 3.0, 0.8), (30.0, 3.0, 0.8), (G, 3.0, 0.8));
    job(vec![
        block("House", 0.0, 0.0, 11.0, 7.0, [h; 4]),
        block("Garage", 12.0, 2.0, 7.0, 4.0, [e, e, e, g]),
    ])
}

/// MODEL-018 (hunt GAP-JOIN-R1-01): the house's level overhang ends below the edge of the
/// garage's verge overhang, `x = 11.2`, where the garage's roof is the higher one. There the
/// house's plane is at `3 + 0.6 tan 25` = 3.2798, and the garage's verge passes that
/// height `a = 0.6 tan 25 / tan 30` in from each of its eaves, 5.6 m apart: the edge is
/// `5.6 - 2a` = 4.6308 m long, level at the bottom of the plane, `WH`. It had no line.
/// On each side of it the two roofs meet in a valley to the corner of the
/// eave lines, `a` in `y` and 0.6 in `x`. The house's eave is gone over those 5.6 m.
#[test]
fn a_level_overhang_ends_below_the_verge_over_it_in_an_abutment() {
    let (rise, t30) = (0.6 * tan(25.0), tan(30.0));
    let a = rise / t30;
    assert!((5.6 - 2.0 * a - 4.6308).abs() < 1e-3);
    let p = garage_gable_to_the_house();
    let valley = (0.36 + a * a + rise * rise).sqrt();
    // The house: 12.6 x 8.6, ridge 4, hips of 4.3 in x and y; what it loses is the
    // trapezium before the valleys. The garage: 8.6 x 5.6, one hipped end.
    let lost = 0.5 * 0.6 * (5.6 + 5.6 - 2.0 * a);
    let hips = |w: f64, deg: f64| w * (2.0 + tan(deg).powi(2)).sqrt();
    let cut = 0.6 * a;
    let area = (12.6 * 8.6 - lost) / cos(25.0) + (8.6 * 5.6 - cut) / cos(30.0);
    let want = [
        ("WH", 5.6 - 2.0 * a),
        ("K", 2.0 * valley),
        ("T", 2.0 * (12.6 + 8.6) - 5.6 + 2.0 * (8.6 - 0.6) + 5.6),
        ("F", 4.0 + 5.8),
        ("G", 4.0 * hips(4.3, 25.0) + 2.0 * hips(2.8, 30.0)),
        ("O", 2.0 * (2.8 - a) / cos(30.0)),
    ];
    in_every_pose("garage", &p, area, &want);
}

/// What of the edges of the faces of `p` carries no line: lengths with their places. An
/// edge is asked every 5 cm. It needs none where the roof goes on in its plane, and where
/// the other building's roof lies above the face up to that edge: that edge lies in
/// the roof and no one sees it.
fn edges_without_a_line(p: &Project) -> Vec<String> {
    let roof = calc(p);
    let faces: Vec<(usize, &[[f64; 3]])> = (roof.geos.iter().enumerate())
        .flat_map(|(k, g)| g.faces.iter().map(move |f| (k, f.polygon.as_slice())))
        .collect();
    let lines: Vec<([f64; 3], [f64; 3])> = (roof.geos.iter())
        .flat_map(|g| g.lines.iter().map(|l| (l.a, l.b)))
        .collect();
    // The plane of a face, from its three corners farthest from one line.
    let plane = |f: &[[f64; 3]]| -> (f64, f64, f64) {
        let (mut n, m) = ([0.0; 3], f.len());
        for i in 0..m {
            let (a, b) = (f[i], f[(i + 1) % m]);
            n[0] += (a[1] - b[1]) * (a[2] + b[2]);
            n[1] += (a[2] - b[2]) * (a[0] + b[0]);
            n[2] += (a[0] - b[0]) * (a[1] + b[1]);
        }
        let (x, y) = (-n[0] / n[2], -n[1] / n[2]);
        (x, y, f[0][2] - x * f[0][0] - y * f[0][1])
    };
    let planes: Vec<(f64, f64, f64)> = faces.iter().map(|(_, f)| plane(f)).collect();
    let inside = |f: &[[f64; 3]], x: f64, y: f64| {
        let m = f.len();
        (0..m).fold(false, |odd, i| {
            let (a, b) = (f[i], f[(i + 1) % m]);
            let cuts =
                (a[1] > y) != (b[1] > y) && x < a[0] + (y - a[1]) * (b[0] - a[0]) / (b[1] - a[1]);
            odd != cuts
        })
    };
    let to_line = |p: [f64; 3], (a, b): ([f64; 3], [f64; 3])| {
        let d = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
        let dot = |u: [f64; 3], v: [f64; 3]| u[0] * v[0] + u[1] * v[1] + u[2] * v[2];
        let t = (dot([p[0] - a[0], p[1] - a[1], p[2] - a[2]], d) / dot(d, d).max(1e-12))
            .clamp(0.0, 1.0);
        let v = [0, 1, 2].map(|i| p[i] - a[i] - t * d[i]);
        dot(v, v).sqrt()
    };
    let mut out = Vec::new();
    for (i, (part, f)) in faces.iter().enumerate() {
        for c in 0..f.len() {
            let (a, b) = (f[c], f[(c + 1) % f.len()]);
            let len = (b[0] - a[0]).hypot(b[1] - a[1]);
            let n = ((len / 0.05) as usize).max(2);
            let mut bare = 0;
            for s in 0..n {
                let t = (s as f64 + 0.5) / n as f64;
                let p = [0, 1, 2].map(|i| a[i] + t * (b[i] - a[i]));
                if len < 0.02 || lines.iter().any(|l| to_line(p, *l) < 2e-3) {
                    continue;
                }
                // 2 mm out of the face, and into it.
                let (nx, ny) = (2e-3 * (b[1] - a[1]) / len, -2e-3 * (b[0] - a[0]) / len);
                let goes_on = (faces.iter().zip(&planes).enumerate()).any(|(j, ((_, g), q))| {
                    j != i
                        && (q.0 - planes[i].0).hypot(q.1 - planes[i].1) < 1e-2
                        && (q.0 * p[0] + q.1 * p[1] + q.2 - p[2]).abs() < 7e-3
                        && inside(g, p[0] + nx, p[1] + ny)
                });
                let (x, y) = (p[0] - nx, p[1] - ny);
                let under = (faces.iter().zip(&planes)).any(|((k, g), q)| {
                    k != part && inside(g, x, y) && q.0 * x + q.1 * y + q.2 > p[2]
                });
                bare += usize::from(!goes_on && !under);
            }
            // One point in twenty may fall into the corner where two edges end.
            if bare > n / 20 + 1 {
                out.push(format!(
                    "part {part}: {:.2} m of {a:?} to {b:?}",
                    bare as f64 * len / n as f64
                ));
            }
        }
    }
    out
}

/// Every edge of a face carries a line, or lies under the other roof: on that house and
/// garage, and on 200 pairs of level buildings whose overhangs have plan in common,
/// gabled and hipped, of one pitch and of two, as drawn and with one turned.
#[test]
fn every_edge_of_two_level_buildings_carries_a_line() {
    let mut state = 0x9E37_79B9_7F4A_7C15u64;
    let mut next = move || {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        (state >> 11) as f64 / (1u64 << 53) as f64
    };
    let mut bad: Vec<String> = edges_without_a_line(&garage_gable_to_the_house());
    let mut asked = 0;
    while asked < 200 {
        // To the centimetre, off the lines of the house.
        let mut range = |a: f64, b: f64| ((a + (b - a) * next()) * 100.0).round() / 100.0;
        let pitches = [25.0, 30.0, 40.0, 45.0];
        let mut pick = |n: usize| (range(0.0, n as f64 - 0.01) as usize).min(n - 1);
        let (one, p, q) = (pick(2) == 0, pitches[pick(4)], pitches[pick(4)]);
        let over = [0.3, 0.5, 0.8][pick(3)];
        let (kind, kind2) = (pick(4), pick(4));
        let defs = |pitch: f64, kind: usize| {
            let (e, g) = ((pitch, 3.0, over), (G, 3.0, over));
            [[e, g, e, g], [g, e, g, e], [e, e, e, e], [e, e, e, g]][kind]
        };
        let (w, d, w2, d2) = (
            range(6.0, 13.0),
            range(5.0, 10.0),
            range(3.0, 8.0),
            range(3.0, 8.0),
        );
        let (x, y) = (range(-w2 - 1.0, w + 1.0), range(-d2 - 1.0, d + 1.0));
        let out = |x: f64, w2: f64, w: f64| x + w2 + over < -over || x - over > w + over;
        if out(x, w2, w) || out(y, d2, d) {
            continue;
        }
        asked += 1;
        let pair = job(vec![
            block("One", 0.0, 0.0, w, d, defs(p, kind)),
            block("Two", x, y, w2, d2, defs(if one { p } else { q }, kind2)),
        ]);
        for (pose, r) in [("as drawn", pair.clone()), ("turned", turned(&pair, 37.3))] {
            for e in edges_without_a_line(&r) {
                bad.push(format!("pair {asked} {pose}: {e}"));
            }
        }
    }
    assert!(
        bad.is_empty(),
        "{} edges without a line:\n{}",
        bad.len(),
        bad[..bad.len().min(12)].join("\n")
    );
}

/// The valley of two level hips of 30 degrees runs from their common eave corner (-0.5,
/// 1.7) to the verge at (1.7, -0.5): 2.2 m in `x` and in `y`, `2.2 sqrt(2 + tan² 30)` =
/// 3.3606. It lies on the diagonal of the second building's square walls, along which
/// they are cut into triangles for the join; the part of it over the overhangs had no line
/// there (`K` 2.5968, mirrored 1.8330).
#[test]
fn a_valley_on_the_diagonal_of_a_square_building_is_whole() {
    let (e, g) = ((30.0, 3.0, 0.5), (G, 3.0, 0.5));
    let p = job(vec![
        block("House", 0.0, 0.0, 12.3, 6.1, [g, e, e, e]),
        block("Square", 0.0, -4.85, 6.05, 6.05, [e, e, e, g]),
    ]);
    let want = 2.2 * (2.0 + tan(30.0).powi(2)).sqrt();
    for (pose, q) in exact_poses_and_37(&p) {
        near(&pose, calc(&q).line("K"), want, EXACT);
        let bare = edges_without_a_line(&q);
        assert!(bare.is_empty(), "{pose}: {bare:?}");
    }
}

/// An overhang ends under another as a whole only before a wall that stands in
/// the other building. A hipped house and a level building in it whose west gable stands
/// `x` in from the house's west wall, its verge overhang, 0.8 m, over the house's roof and
/// eave overhang: the house's roof goes on under that verge to the gable wall, and its
/// south-west hip with it, from (-0.8, -0.8) to (x, x). So 0.2 m more of `x` is `0.2
/// sqrt(2 + tan² 40)` more of `G` and nothing of the eave, also where the verge passes
/// the house's wall line.
#[test]
fn the_roof_behind_an_overhang_keeps_it_under_the_verge_of_another() {
    let (e, g) = ((40.0, 3.0, 0.8), (G, 3.0, 0.8));
    let pair = |x: f64| {
        job(vec![
            block("House", 0.0, 0.0, 12.0, 8.0, [e; 4]),
            block("In it", x, 0.0, 8.0, 5.0, [e, e, e, g]),
        ])
    };
    let k = (2.0 + tan(40.0).powi(2)).sqrt();
    for ((pose, a), (_, b)) in exact_poses_and_37(&pair(0.65))
        .into_iter()
        .zip(exact_poses_and_37(&pair(0.85)))
    {
        let (a, b) = (calc(&a), calc(&b));
        near(
            &format!("{pose}: G"),
            b.line("G") - a.line("G"),
            0.2 * k,
            EXACT,
        );
        near(&format!("{pose}: T"), b.line("T"), a.line("T"), EXACT);
    }
}
