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
