//! Hand-drawn lines beside the calculated ones (`GEO-012`, `INP-007`): a line
//! counted twice is told as long as it is, a line lies on the calculated line
//! of its kind, and a tower that goes names the lines it leaves behind.

use serde_json::{Value, json};
use tectora_core::calc::generate_project;
use tectora_core::check::WarningKind as K;
use tectora_core::commands::item_geometry;
use tectora_core::edit::height::set_part_height;
use tectora_core::edit::plain_edge;
use tectora_core::edit::probe::{calculated_lines, face_on_roof};
use tectora_core::geom::Point2;
use tectora_core::model::{ManualFace, ManualLine};
use tectora_core::tower::Tower;
use tectora_core::{Project, RoofPart};

/// 10 x 8 m, gables on the short sides, eave 3 m, overhang 0.5 m.
fn house(pitch: f64) -> Project {
    let e = |x, y, p| plain_edge(Point2::new(x, y), p, 3.0, 0.5);
    let walls = vec![
        e(0.0, 0.0, pitch),
        e(10.0, 0.0, 90.0),
        e(10.0, 8.0, pitch),
        e(0.0, 8.0, 90.0),
    ];
    let mut p = Project::new("House");
    p.parts.push(RoofPart::new("House", walls));
    p
}

fn with_tower(pitch: f64, y: f64, base: f64, overhang: f64) -> Project {
    let mut p = house(pitch);
    let mut t = Tower::pyramid(Point2::new(5.0, y), 2.0, base, 2.0);
    t.overhang = overhang;
    p.towers.push(t);
    p
}

fn line(code: &str, a: [f64; 3], b: [f64; 3]) -> ManualLine {
    ManualLine {
        a,
        b,
        code: code.into(),
        length: None,
        label: String::new(),
        material: 1,
    }
}

/// How much of its first hand-drawn line the job tells as counted twice, m.
fn doubled(p: &Project) -> f64 {
    let geos = generate_project(p);
    let all = geos.iter().flat_map(|g| &g.warnings);
    all.filter(|w| w.kind == K::DoubledLine && w.line == Some(0))
        .map(|w| w.value)
        .sum()
}

fn near(got: f64, want: f64) {
    assert!((got - want).abs() < 0.011, "{got} for {want}");
}

fn ask(request: Value) -> Value {
    item_geometry(&serde_json::from_value(request).unwrap()).unwrap()
}

fn tan(deg: f64) -> f64 {
    deg.to_radians().tan()
}

/// R2-UI-01: the ridge drawn by hand on a roof of 35 degrees is counted twice
/// whatever is done to the pitch or the eaves afterwards.
#[test]
fn a_doubled_line_is_told_after_the_roof_changed_under_it() {
    let ridge = |pitch: f64| 3.0 + 4.5 * tan(pitch);
    let mut p = house(35.0);
    p.manual_lines = vec![line("F", [0.0, 4.0, ridge(35.0)], [10.0, 4.0, ridge(35.0)])];
    near(doubled(&p), 10.0);
    for pitch in [28.0, 34.0, 36.0, 38.0, 40.0, 60.0] {
        let mut q = house(pitch);
        q.manual_lines = p.manual_lines.clone();
        near(doubled(&q), 10.0);
    }
    for by in [-0.9, -0.2, 0.2, 0.5, 5.0] {
        let mut q = p.clone();
        for e in &mut q.parts[0].edges {
            e.eave_height += by;
        }
        near(doubled(&q), 10.0);
    }
}

/// R2-UI-05: a line drawn before lines had heights goes up with its building.
#[test]
fn a_line_at_height_0_is_told_when_its_building_is_raised() {
    let mut p = house(35.0);
    p.manual_lines = vec![line("F", [0.0, 4.0, 0.0], [10.0, 4.0, 0.0])];
    near(doubled(&p), 10.0);
    p.parts[0].height = Some(3.0);
    for height in [4.0, 3.0, 5.5] {
        set_part_height(&mut p, 0, height).unwrap();
        near(doubled(&p), 10.0);
    }
}

/// Every line of the examples, drawn over by hand, turned and upright, after
/// 3 degrees more on the eaves and after eaves 0.5 m higher.
#[test]
fn every_line_drawn_over_is_told_after_an_edit() {
    let plan = |q: [f64; 3]| Point2::new(q[0], q[1]);
    let mut looked = 0;
    for example in tectora_core::examples::EXAMPLES.iter() {
        let was = example.project();
        for (code, (a, b)) in calculated_lines(&was, &generate_project(&was)) {
            if plan(a).distance(plan(b)) < 0.8 {
                continue;
            }
            for steeper in [true, false] {
                let mut p = was.clone();
                for e in p.parts.iter_mut().flat_map(|q| &mut q.edges) {
                    if !steeper {
                        e.eave_height += 0.5;
                    } else if e.pitch_deg < 80.0 {
                        e.pitch_deg += 3.0;
                    }
                }
                let now = calculated_lines(&p, &generate_project(&p));
                let on = |q: [f64; 3], (c, d): ([f64; 3], [f64; 3])| {
                    let (x, y) = (d[0] - c[0], d[1] - c[1]);
                    let long = x.hypot(y);
                    let s = ((q[0] - c[0]) * x + (q[1] - c[1]) * y) / long;
                    let off = ((q[0] - c[0]) * y - (q[1] - c[1]) * x) / long;
                    long > 0.1 && s > -0.05 && s < long + 0.05 && off.abs() < 0.04
                };
                if !(now.iter()).any(|(c, l)| *c == code && on(a, *l) && on(b, *l)) {
                    continue;
                }
                p.manual_lines = vec![line(code, a, b)];
                let told = doubled(&p);
                let name = &example.id;
                assert!(told > 0.5, "{name:?} {steeper}: {code} {a:?} {b:?} {told}");
                looked += 1;
            }
        }
    }
    assert!(looked > 60, "{looked}");
}

/// A line that lies on another roof at its heights is a line of its own, and so
/// is one a metre or more above the calculated line.
#[test]
fn a_line_on_another_roof_over_or_under_a_line_is_not_doubled() {
    // Far over the ridge, at heights that were typed.
    let mut p = house(35.0);
    p.manual_lines = vec![line("F", [0.0, 4.0, 9.0], [10.0, 4.0, 9.0])];
    near(doubled(&p), 0.0);
    // On the wide flat top of a tower, over the ridge of the house beside it.
    let mut p = with_tower(35.0, 4.0, 6.5, 0.0);
    p.towers[0].tiers[0].top_width = 6.0;
    p.towers[0].tiers[0].rise = 0.0;
    p.manual_lines = vec![line("F", [2.1, 4.0, 6.5], [3.9, 4.0, 6.5])];
    near(doubled(&p), 0.0);
    // 1 m under that top it lies on nothing: the ridge once more.
    p.manual_lines = vec![line("F", [2.1, 4.0, 5.5], [3.9, 4.0, 5.5])];
    near(doubled(&p), 1.8);
}

/// The ends the core gives a line of `code` between two plan points, given
/// exactly and clicked.
fn laid(p: &Project, code: &str, a: [f64; 2], b: [f64; 2]) -> [Vec<[f64; 3]>; 2] {
    let at = [a, b].map(|q| json!({ "x": q[0], "y": q[1] }));
    [json!([]), json!(at)].map(|clicked| {
        let v = ask(json!({
            "op": "line_ends", "project": p, "points": at, "clicked": clicked, "code": code,
        }));
        serde_json::from_value(v["ends"].clone()).unwrap()
    })
}

/// R2-UI-02: at a tower without overhang its foot and its eave are one line in
/// plan. An abutment lies on the foot, an eave on the eave, whatever the
/// overhang and the roof; what lies there already is told.
#[test]
fn a_line_lies_on_the_line_of_its_kind() {
    for flat in [false, true] {
        for y in [4.0, 2.0] {
            let mut p = with_tower(35.0, y, 8.0, 0.0);
            p.flat_roof = flat;
            let lines = calculated_lines(&p, &generate_project(&p));
            let mut looked = 0;
            for (code, (a, b)) in lines {
                let long = (0..3).map(|k| (a[k] - b[k]).powi(2)).sum::<f64>().sqrt();
                let run = (a[0] - b[0]).hypot(a[1] - b[1]);
                let inside = |q: [f64; 3]| (q[0] - 5.0).abs() < 1.01 && (q[1] - y).abs() < 1.01;
                if run < 0.9 || !inside(a) || !inside(b) {
                    continue;
                }
                looked += 1;
                for ends in laid(&p, code, [a[0], a[1]], [b[0], b[1]]) {
                    for (got, want) in ends.iter().zip([a, b]) {
                        assert!((got[2] - want[2]).abs() < 0.011, "{code} {want:?} {got:?}");
                    }
                    let mut q = p.clone();
                    q.manual_lines = vec![line(code, ends[0], ends[1])];
                    near(q.manual_lines[0].length(), long);
                    near(doubled(&q), long);
                }
            }
            assert!(looked >= 8, "{looked}");
        }
    }
}

/// The side of a tower over a ridge has a foot that goes up and down again: an
/// abutment along it has its ends on that foot, not on the eave above, drawn so
/// or made an abutment afterwards, and is told.
#[test]
fn a_side_abutment_over_a_ridge_lies_on_the_foot() {
    let foot = 3.0 + 3.5 * tan(35.0);
    for overhang in [0.0, 0.1, 0.3] {
        let mut p = with_tower(35.0, 4.0, 8.0, overhang);
        for ends in laid(&p, "WS", [4.0, 3.0], [4.0, 5.0]) {
            near(ends[0][2], foot);
            near(ends[1][2], foot);
            p.manual_lines = vec![line("WS", ends[0], ends[1])];
            near(doubled(&p), 2.0);
        }
    }
    let p = with_tower(35.0, 4.0, 8.0, 0.0);
    let drawn = line("M", [4.0, 3.0, 8.0], [4.0, 5.0, 8.0]);
    let v = ask(json!({ "op": "ends_for_code", "project": p, "line": drawn, "code": "WS" }));
    near(v["ends"][0][2].as_f64().unwrap(), foot);
    near(v["ends"][1][2].as_f64().unwrap(), foot);
}

/// Of kinds that fit alike the higher line counts, as before; an abutment of
/// another side is nearer in kind than an eave.
#[test]
fn a_line_of_no_kind_lies_on_the_higher_line() {
    let p = with_tower(35.0, 2.0, 8.0, 0.0);
    let foot = 3.0 + 1.5 * tan(35.0);
    let height = |code: &str| laid(&p, code, [4.0, 1.0], [6.0, 1.0]).map(|e| e[0][2]);
    for (code, want) in [
        ("M", 8.0),
        ("X", 8.0),
        ("G", 8.0),
        ("T", 8.0),
        ("c", 8.0),
        ("WV", foot),
        ("WH", foot),
        ("WS", foot),
    ] {
        for got in height(code) {
            near(got, want);
        }
    }
}

/// In the editor the type is chosen after the line is drawn: then it lies on
/// the line of its kind. A line at heights of its own stays.
#[test]
fn a_line_given_its_type_moves_to_the_line_of_its_kind() {
    let p = with_tower(35.0, 2.0, 8.0, 0.0);
    let foot = 3.0 + 1.5 * tan(35.0);
    let ends = |l: &ManualLine, code: &str| {
        let v = ask(json!({ "op": "ends_for_code", "project": p, "line": l, "code": code }));
        serde_json::from_value::<Option<[[f64; 3]; 2]>>(v["ends"].clone()).unwrap()
    };
    let at = |z: f64| line("M", [4.0, 1.0, z], [6.0, 1.0, z]);
    let on_foot = ends(&at(8.0), "WV").unwrap();
    near(on_foot[0][2], foot);
    near(on_foot[1][2], foot);
    let on_eave = ends(&line("WV", on_foot[0], on_foot[1]), "T").unwrap();
    assert_eq!(on_eave, [[4.0, 1.0, 8.0], [6.0, 1.0, 8.0]]);
    assert_eq!(ends(&at(8.0), "T"), None);
    assert_eq!(ends(&at(8.0), "K"), None);
    assert_eq!(ends(&at(12.0), "WV"), None);
    assert_eq!(
        ends(&line("M", [1.0, 1.0, 4.0], [2.0, 1.0, 4.0]), "WV"),
        None
    );
}

/// The lines the edit from `was` to `p` took the roof away from.
fn off_roof(was: &Project, p: &Project) -> Vec<Value> {
    let v = ask(json!({ "op": "lines_off_roof", "before": was, "project": p }));
    v["lines"].as_array().unwrap().clone()
}

/// R2-UI-03: a tower deleted, moved or raised leaves the line of its eave.
#[test]
fn a_line_a_tower_leaves_behind_is_told() {
    let was = {
        let mut p = with_tower(35.0, 4.0, 7.0, 0.3);
        let [ends, _] = laid(&p, "T", [3.7, 2.7], [6.3, 2.7]);
        p.manual_lines = vec![
            line("T", ends[0], ends[1]),
            // On the house, which stays.
            line("F", [0.0, 4.0, 6.151], [3.0, 4.0, 6.151]),
        ];
        p
    };
    assert_eq!(off_roof(&was, &was), Vec::<Value>::new());
    let mut gone = was.clone();
    gone.towers.clear();
    let told = off_roof(&was, &gone);
    assert_eq!(told.len(), 1, "{told:?}");
    assert_eq!(told[0]["line"], 0);
    let eave = was.manual_lines[0].a[2];
    near(
        told[0]["value"].as_f64().unwrap(),
        eave - (3.0 + 3.2 * tan(35.0)),
    );
    let mut moved = was.clone();
    moved.towers[0].center.x += 2.0;
    assert_eq!(off_roof(&was, &moved).len(), 1);
    let mut raised = was.clone();
    raised.towers[0].base_height += 0.5;
    let told = off_roof(&was, &raised);
    near(told[0]["value"].as_f64().unwrap(), 0.5);
    // Its colour changed: it stands where it stood.
    let mut same = was.clone();
    same.towers[0].tiers[0].material = 1;
    assert_eq!(off_roof(&was, &same), Vec::<Value>::new());
}

/// A line on the roof of a tower beside the house lies on no roof at all once
/// the tower is gone, and is told so.
#[test]
fn a_line_left_beside_every_roof_by_a_tower_is_told() {
    let mut was = with_tower(35.0, -4.0, 7.0, 0.3);
    let [ends, _] = laid(&was, "T", [3.7, -5.3], [6.3, -5.3]);
    was.manual_lines = vec![line("T", ends[0], ends[1])];
    near(doubled(&was), 2.6);
    let mut gone = was.clone();
    gone.towers.clear();
    let told = off_roof(&was, &gone);
    assert_eq!(told.len(), 1, "{told:?}");
    assert_eq!(told[0]["beside_roof"], true);
}

/// R2-UI-11: beside the foot of a tower a click is laid on it on a flat roof
/// as on a pitched one.
#[test]
fn a_click_beside_a_towers_foot_lies_on_it_on_a_flat_roof_too() {
    for flat in [true, false] {
        let mut p = with_tower(35.0, 4.0, 8.0, 0.3);
        p.flat_roof = flat;
        for y in [3.05, 3.1, 3.2] {
            let [given, clicked] = laid(&p, "WV", [4.4, y], [5.5, y]);
            assert!(
                clicked.iter().all(|q| (q[1] - 3.0).abs() < 1e-6),
                "{clicked:?}"
            );
            let mut q = p.clone();
            q.manual_lines = vec![line("WV", clicked[0], clicked[1])];
            near(doubled(&q), 1.1);
            // Given exactly it is laid from 5 cm only.
            let on = given.iter().all(|q| (q[1] - 3.0).abs() < 1e-6);
            assert_eq!(on, y < 3.06, "{flat} {given:?}");
        }
    }
}

/// R2-UI-09: strips along the eave of a house, upright and turned, that end
/// before its corner or run on past it: none is folded, neither given by its
/// corners nor clicked.
#[test]
fn a_strip_past_a_house_corner_keeps_its_corners() {
    let area = |points: &[Point2]| tectora_core::geom::signed_area(points).abs();
    let mut looked = 0;
    for deg in [0.0f64, 30.0] {
        let (sin, cos) = deg.to_radians().sin_cos();
        let turn = |x: f64, y: f64| Point2::new(cos * x - sin * y, sin * x + cos * y);
        let mut p = house(35.0);
        for e in &mut p.parts[0].edges {
            e.start = turn(e.start.x, e.start.y);
        }
        let geos = generate_project(&p);
        for x in [-3.0, -0.5, 2.0, 8.0] {
            for w in [1.0, 2.0, 3.0, 6.0, 11.0, 14.0] {
                for y in [-0.5, -0.55, -0.6] {
                    for d in [0.15, 0.2, 0.24, 0.3, 0.4, 0.6] {
                        let points = vec![
                            turn(x, y - d),
                            turn(x + w, y - d),
                            turn(x + w, y),
                            turn(x, y),
                        ];
                        let given = ManualFace {
                            points: points.clone(),
                            pitch_deg: 0.0,
                            label: String::new(),
                            material: 1,
                        };
                        let clicked = ask(json!({
                            "op": "face_corners", "project": p, "points": points, "clicked": points,
                        }));
                        let clicked: Vec<Point2> =
                            serde_json::from_value(clicked["points"].clone()).unwrap();
                        let laid = face_on_roof(&geos, given, &[]).points;
                        assert_eq!(laid, clicked);
                        let name = format!("{deg} {x} {w} {y} {d}: {laid:?}");
                        let (was, is) = (area(&points), area(&laid));
                        assert!(is >= 0.75 * was && is <= 2.0 * was, "{name}");
                        for i in 0..4 {
                            assert!(laid[i].distance(laid[(i + 1) % 4]) > 0.05, "{name}");
                        }
                        looked += 1;
                    }
                }
            }
        }
    }
    assert_eq!(looked, 864);
    // The strip found: 14 x 0.24 m along the eave and 5.5 m past its end.
    let at = |x, y| Point2::new(x, y);
    let strip = ManualFace {
        points: vec![
            at(2.0, -0.74),
            at(16.0, -0.74),
            at(16.0, -0.5),
            at(2.0, -0.5),
        ],
        pitch_deg: 0.0,
        label: String::new(),
        material: 1,
    };
    let geos = generate_project(&house(35.0));
    assert_eq!(face_on_roof(&geos, strip.clone(), &[]), strip);
}

/// The editor closes a face with one question: `check_face` with the job lays
/// the corners as `face_corners` does and judges the face so laid.
#[test]
fn a_face_is_laid_and_judged_in_one_answer() {
    let p = house(35.0);
    let bow = json!([{"x": 2, "y": 1}, {"x": 6, "y": 3}, {"x": 6, "y": 1}, {"x": 2, "y": 3}]);
    let off_line = json!([{"x": 2, "y": -0.4}, {"x": 6, "y": -0.4}, {"x": 6, "y": 3}]);
    for (points, refused) in [(off_line, json!(null)), (bow, json!("face_crosses"))] {
        let corners = ask(json!({
            "op": "face_corners", "project": p, "points": points, "clicked": points,
        }));
        let judged = ask(json!({
            "op": "check_face", "face": { "points": points, "pitch_deg": 30 },
            "project": p, "clicked": points,
        }));
        assert_eq!(judged["points"], corners["points"]);
        assert_eq!(judged["refused"], refused);
        if refused.is_null() {
            // The two corners 10 cm from the eave lie on it.
            assert_eq!(judged["points"][0]["y"], -0.5, "{judged}");
        }
    }
}

/// R2-UI-08: a dormer made pointed has its eave on the roof it stands on, not
/// on its own.
#[test]
fn a_dormer_made_pointed_has_its_eave_on_the_house() {
    use tectora_core::edit::dormers::{DormerKind, build_dormer, default_params};
    for kind in [DormerKind::Shed, DormerKind::Hip, DormerKind::Round] {
        let mut p = house(40.0);
        let mut d = default_params(kind, Point2::new(5.0, 1.0), 0.0, 5.2);
        if kind == DormerKind::Shed {
            d.front_pitch_deg = 15.0;
        }
        p.dormers.push(build_dormer(&d));
        let mut eave = |kind| {
            d.kind = kind;
            ask(json!({ "op": "dormer_kind_eave", "project": p, "params": d }))["eave_height"]
                .as_f64()
        };
        near(eave(DormerKind::Pointed).unwrap(), 3.0 + 1.5 * tan(40.0));
        assert_eq!(eave(DormerKind::Gable), None);
        d.start = Point2::new(50.0, 1.0);
        let v = ask(json!({ "op": "dormer_kind_eave", "project": p, "params": d }));
        assert!(v["eave_height"].is_null(), "{v}");
    }
}

/// R3-UI-02: every line of the examples drawn over by hand, also a grid step
/// beside it, after the eaves went up or down by a little more or less than the
/// 10 cm two heights are one within, and by exactly that.
#[test]
fn a_doubled_line_is_told_at_every_height() {
    let plan = |q: [f64; 3]| Point2::new(q[0], q[1]);
    let spelled = [
        0.05,
        0.09,
        0.1,
        0.30000000000000004 - 0.2,
        0.1 - 1e-12,
        0.1 + 1e-12,
    ];
    let by: Vec<f64> = (spelled.iter().chain(&[0.11, 0.12, 0.14, 0.2]))
        .flat_map(|d| [*d, -*d])
        .collect();
    let mut looked = 0;
    for example in tectora_core::examples::EXAMPLES.iter() {
        let was = example.project();
        let mut p = was.clone();
        let lines = calculated_lines(&was, &generate_project(&was));
        for (code, (a, b)) in &lines {
            let run = plan(*a).distance(plan(*b));
            if run < 0.8 {
                continue;
            }
            let (x, y) = ((b[1] - a[1]) / run * 0.04, (a[0] - b[0]) / run * 0.04);
            for side in [0.0, 1.0, -1.0] {
                let to = |q: [f64; 3]| [q[0] + side * x, q[1] + side * y, q[2]];
                p.manual_lines = vec![line(code, to(*a), to(*b))];
                // One beside a sloped line lies there on the roof.
                if doubled(&p) < run - 0.1 {
                    continue;
                }
                for d in &by {
                    let mut q = p.clone();
                    let edges = q.parts.iter_mut().flat_map(|r| &mut r.edges);
                    for e in edges {
                        e.eave_height += d;
                        e.breaks.iter_mut().for_each(|k| k.height += d);
                        e.half_hip.iter_mut().for_each(|k| k.height += d);
                    }
                    let same = |(c, (g, h)): &(&str, ([f64; 3], [f64; 3]))| {
                        c == code
                            && plan(*g).distance(plan(*a)) < 0.01
                            && plan(*h).distance(plan(*b)) < 0.01
                    };
                    if !calculated_lines(&q, &generate_project(&q)).iter().any(same) {
                        continue;
                    }
                    looked += 1;
                    let told = doubled(&q);
                    let name = &example.id;
                    assert!(
                        told > run - 0.1,
                        "{name:?} {code} {a:?} {b:?} {side} {d}: {told}"
                    );
                }
            }
        }
    }
    assert!(looked > 2000, "{looked}");
}

/// R3-UI-03: along the foot of a tower the grid moves no end, on a pitched and
/// a flat roof, beside a ridge and over it, upright and turned.
#[test]
fn a_click_along_a_towers_foot_stays_where_it_is() {
    for (y, flat, overhang) in [
        (4.0, false, 0.3),
        (4.0, true, 0.3),
        (4.0, false, 0.0),
        (2.0, false, 0.3),
        (2.0, false, 0.0),
    ] {
        let mut p = with_tower(35.0, y, 8.0, overhang);
        p.flat_roof = flat;
        // Along the front and along a side, which crosses the ridge at y = 4.
        let front = |s: f64, off: f64| [5.0 + s, y - 1.0 - off];
        let side = |s: f64, off: f64| [4.0 - off, y + s];
        let sides: [&dyn Fn(f64, f64) -> [f64; 2]; 2] = [&front, &side];
        for (k, at) in sides.into_iter().enumerate() {
            for (from, to) in [(0.6, -0.5), (0.55, -0.6), (-0.6, 0.5)] {
                for off in [0.0, 0.02, 0.1] {
                    let xy = |q: [f64; 2]| json!({ "x": q[0], "y": q[1] });
                    // The magnet of the grid draws both at the corners.
                    let drawn = [at(f64::signum(from), 0.0), at(f64::signum(to), 0.0)];
                    let clicked = [at(from, off), at(to, off)];
                    let v = ask(json!({
                        "op": "line_ends", "project": p, "code": "M",
                        "points": drawn.map(xy), "clicked": clicked.map(xy),
                    }));
                    let ends: Vec<[f64; 3]> = serde_json::from_value(v["ends"].clone()).unwrap();
                    let what = format!("{y} {flat} {overhang} {k} {from} {to} {off}: {ends:?}");
                    for (e, want) in ends.iter().zip([at(from, 0.0), at(to, 0.0)]) {
                        assert!((e[0] - want[0]).hypot(e[1] - want[1]) < 1e-6, "{what}");
                    }
                }
            }
        }
    }
}

/// A click within 25 cm of a corner of the foot takes the corner, as at a roof.
#[test]
fn a_click_at_the_corner_of_a_towers_foot_takes_it() {
    let p = with_tower(35.0, 4.0, 8.0, 0.3);
    let [_, clicked] = laid(&p, "WV", [4.1, 3.0], [5.5, 3.0]);
    assert!((clicked[0][0] - 4.0).abs() < 1e-6, "{clicked:?}");
    assert!((clicked[1][0] - 5.5).abs() < 1e-6, "{clicked:?}");
}

/// A line that lies elsewhere and only points this way does not hide the foot.
#[test]
fn a_line_elsewhere_does_not_hide_the_foot() {
    let mut p = with_tower(35.0, 4.0, 8.0, 0.3);
    // The eave of a second house 20 m away, 10 cm nearer to the clicks.
    let mut far = house(35.0).parts.remove(0);
    for e in &mut far.edges {
        e.start.x += 30.0;
        e.start.y += 3.4;
    }
    p.parts.push(far);
    let xy = |x: f64, y: f64| json!({ "x": x, "y": y });
    let v = ask(json!({
        "op": "line_ends", "project": p, "code": "M",
        "points": [xy(4.0, 3.0), xy(5.5, 3.0)], "clicked": [xy(4.4, 2.9), xy(5.5, 2.9)],
    }));
    let ends: Vec<[f64; 3]> = serde_json::from_value(v["ends"].clone()).unwrap();
    for (e, x) in ends.iter().zip([4.4, 5.5]) {
        assert!(
            (e[0] - x).abs() < 1e-6 && (e[1] - 3.0).abs() < 1e-6,
            "{ends:?}"
        );
    }
}
