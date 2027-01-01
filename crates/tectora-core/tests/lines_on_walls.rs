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

/// A lean-to of 20 degrees, 6 m wide and 3 m deep, its eave at 2.5 m with 0.5 m
/// of overhang, its top edge with none on `y = top`, from `x` on.
fn lean_to(x: f64, top: f64) -> RoofPart {
    let g = |ov: f64| (G, 2.5, ov);
    block(
        "Shed",
        x,
        top - 3.0,
        6.0,
        3.0,
        [(20.0, 2.5, 0.5), g(0.5), g(0.0), g(0.5)],
    )
}

/// MODEL-018 (hunt JOIN-R1-02): the top edge of a lean-to on the wall of a
/// higher house is a wall abutment. The edge is `6 + 2 · 0.5 = 7` m long and
/// lies at `2.5 + 3.5 tan 20` = 3.774 m, under the house's wall of 5 m: `WV` 7.0
/// and no `P`. The house has `117 / cos 40` m², `T` 26, `F` 13 and
/// `4 · 4.5 / cos 40` of verge; the lean-to `7 · 3.5 / cos 20` m², `T` 7 and
/// `2 · 3.5 / cos 20` of verge. It was `P` 7.0 on the wall and in 68 of 72
/// turns stored to the millimetre.
#[test]
fn a_shed_top_on_the_wall_of_a_higher_house_is_an_abutment_in_every_pose() {
    let area = 117.0 / cos(40.0) + 24.5 / cos(20.0);
    let want = [
        ("T", 33.0),
        ("F", 13.0),
        ("O", 18.0 / cos(40.0) + 7.0 / cos(20.0)),
        ("WV", 7.0),
    ];
    let on_the_eave_wall = job(vec![house(5.0), lean_to(2.0, 0.0)]);
    in_every_pose("eave wall", &on_the_eave_wall, area, &want);
    // The same lean-to on the gable wall x = 12, from y = 1 to 7.
    let g = |ov: f64| (G, 2.5, ov);
    let shed = block(
        "Shed",
        12.0,
        1.0,
        3.0,
        6.0,
        [g(0.5), (20.0, 2.5, 0.5), g(0.5), g(0.0)],
    );
    in_every_pose("gable wall", &job(vec![house(5.0), shed]), area, &want);
}

/// The same with the top edge 4 mm short of the wall, within `DRAWN_EPS`, and 6
/// mm short, where it is drawn free: `P` 7.0. 4 and 6 mm inside the wall the
/// roof ends on it, its plan that much shorter.
#[test]
fn a_shed_top_lies_on_the_wall_up_to_drawn_eps_beside_it() {
    for (short, lost, code) in [
        (0.004, 0.0, "WV"),
        (0.006, 0.0, "P"),
        (-0.004, 0.004, "WV"),
        (-0.006, 0.006, "WV"),
    ] {
        let p = job(vec![house(5.0), lean_to(2.0, -short)]);
        let want = [
            ("T", 33.0),
            ("F", 13.0),
            ("O", 18.0 / cos(40.0) + 2.0 * (3.5 - lost) / cos(20.0)),
            (code, 7.0),
        ];
        let area = 117.0 / cos(40.0) + 7.0 * (3.5 - lost) / cos(20.0);
        figures_in(
            exact_poses(&p),
            &format!("{short} m short"),
            area,
            &want,
            EXACT,
        );
    }
}

/// A lean-to that reaches past the house's corner: walls from x = 8 to 14, its
/// top edge from 7.5 to 14.5. The house's wall ends at 12: `WV` 4.5 m, and the
/// 2.5 m beyond it are free, `P`.
#[test]
fn a_shed_top_is_an_abutment_only_as_far_as_the_wall_goes() {
    let p = job(vec![house(5.0), lean_to(8.0, 0.0)]);
    let want = [
        ("T", 33.0),
        ("F", 13.0),
        ("O", 18.0 / cos(40.0) + 7.0 / cos(20.0)),
        ("WV", 4.5),
        ("P", 2.5),
    ];
    let area = 117.0 / cos(40.0) + 24.5 / cos(20.0);
    in_every_pose("past the corner", &p, area, &want);
}

/// PROD-013, MODEL-018: an edge that ends on a wall is no free edge of the
/// drawing. With `roof_continues` on the lean-to's top wall its 7 m stay
/// counted as `WV`, and nothing is left out.
#[test]
fn a_shed_top_on_a_wall_stays_counted_where_the_roof_continues() {
    let mut p = job(vec![house(5.0), lean_to(2.0, 0.0)]);
    p.parts[1].edges[2].roof_continues = true;
    for (pose, q) in exact_poses(&p).into_iter().chain(stored_poses(&p)) {
        let roof = calc(&q);
        assert!(
            (roof.line("WV") - 7.0).abs() < ROUNDED,
            "{pose}: {:?}",
            roof.lines
        );
        let out: f64 = (roof.geos.iter().flat_map(|g| &g.uncounted_lines))
            .map(|l| l.length())
            .sum();
        assert!(out < ROUNDED, "{pose}: {out} m not counted");
    }
}

/// MODEL-018 (hunt JOIN-R1-02, every edge of a roof): a verge on the wall of a
/// higher building is a wall abutment on a slope. Two gable houses 8 m deep
/// wall to wall without overhangs, 40 degrees: the low one of 10 m at 3 m, the
/// high one of 8 m at 5 m. The low one's verge there lies 2 m under the high
/// one's: `WS` `2 · 4 / cos 40`. The other three gables have as much verge each.
#[test]
fn a_verge_on_the_wall_of_a_higher_house_is_an_abutment_in_every_pose() {
    let part = |x: f64, w: f64, h: f64| {
        let (e, g) = ((40.0, h, 0.0), (G, h, 0.0));
        block("House", x, 0.0, w, 8.0, [e, g, e, g])
    };
    let p = job(vec![part(0.0, 10.0, 3.0), part(10.0, 8.0, 5.0)]);
    let pair = 8.0 / cos(40.0);
    let want = [("T", 36.0), ("F", 18.0), ("O", 3.0 * pair), ("WS", pair)];
    in_every_pose("wall to wall", &p, 144.0 / cos(40.0), &want);
}
