//! Hand-drawn lines beside the calculated ones (`GEO-012`, `INP-007`): a line
//! counted twice is told as long as it is, a line lies on the calculated line
//! of its kind, and a tower that goes names the lines it leaves behind.

use tectora_core::calc::generate_project;
use tectora_core::check::WarningKind as K;
use tectora_core::edit::height::set_part_height;
use tectora_core::edit::plain_edge;
use tectora_core::edit::probe::calculated_lines;
use tectora_core::geom::Point2;
use tectora_core::model::ManualLine;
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
