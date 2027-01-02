//! Hunt 2026-12-31-whole-mcp, round 3, package check: walls entered at the
//! roof edge, areas of one building, places a reading's kind does not read,
//! and whether a finding's target changed.

use serde_json::{Value, json};
use tectora_core::checksession::{
    AnswerResult, CHECKLIST, CheckFile, CheckRead, ChecklistAnswer, ChecklistItem, Counted,
    Dimension, FindingTarget, FinishInput, NewFinding, ObjectKind, ObjectTarget, Reread, Severity,
    TargetState, status,
};
use tectora_core::edit::plain_edge;
use tectora_core::geom::Point2;
use tectora_core::model::{Chimney, HalfHip, Project, RoofPart, RoofWindow};
use tectora_core::roofcheck::{DrawnLines, SheetFit, SheetLines, run};
use tectora_core::{Project as Job, commands};

const T0: u64 = 1_800_000_000_000;
/// The sheet point of the drawn roof edge's lower left corner.
const EDGE: [f64; 2] = [60.0, 160.0];

type Seg = ((f64, f64), (f64, f64));

/// Drawn lines in metres from [`EDGE`], y up, at 1:100.
struct Plan(Vec<Seg>);

impl DrawnLines for Plan {
    fn share(&self, a: [f64; 2], b: [f64; 2], tol_mm: f64) -> f64 {
        const N: usize = 400;
        let model = |p: [f64; 2]| ((p[0] - EDGE[0]) / 10.0, (EDGE[1] - p[1]) / 10.0);
        let near = |(x, y): (f64, f64), &((ax, ay), (bx, by)): &Seg| {
            let (dx, dy) = (bx - ax, by - ay);
            let t = (((x - ax) * dx + (y - ay) * dy) / (dx * dx + dy * dy)).clamp(0.0, 1.0);
            (x - ax - t * dx).hypot(y - ay - t * dy) * 10.0 <= tol_mm
        };
        let on = (0..N).filter(|i| {
            let t = (*i as f64 + 0.5) / N as f64;
            let p = model([a[0] + t * (b[0] - a[0]), a[1] + t * (b[1] - a[1])]);
            self.0.iter().any(|s| near(p, s))
        });
        on.count() as f64 / N as f64
    }
}

fn rect(x0: f64, y0: f64, x1: f64, y1: f64) -> Vec<Seg> {
    let c = [(x0, y0), (x1, y0), (x1, y1), (x0, y1)];
    (0..4).map(|i| (c[i], c[(i + 1) % 4])).collect()
}

/// The hall's roof plan: the roof edge 15 x 9 m and the ridge.
fn hall_plan() -> Plan {
    let mut lines = rect(0.0, 0.0, 15.0, 9.0);
    lines.push(((0.0, 4.5), (15.0, 4.5)));
    Plan(lines)
}

/// A gable hall, its lower left wall corner at (0, 0): eaves below and
/// above with `eave` of overhang, gables with `gable`.
fn hall(size: (f64, f64), eave: f64, gable: f64) -> Project {
    let (w, d) = size;
    let edges = [
        (0.0, 0.0, 30.0, eave),
        (w, 0.0, 90.0, gable),
        (w, d, 30.0, eave),
        (0.0, d, 90.0, gable),
    ]
    .map(|(x, y, pitch, over)| plain_edge(Point2::new(x, y), pitch, 4.5, over));
    let mut p = Project::new("Hall");
    p.parts.push(RoofPart::new("Hall", edges.to_vec()));
    p
}

fn with_evidence(p: &Project, sheets: Value, readings: Value) -> Project {
    let mut v = serde_json::to_value(p).unwrap();
    v["evidence"] = json!({ "sheets": sheets, "readings": readings, "next_reading_id": 50 });
    Job::from_json(&v.to_string()).unwrap()
}

/// The check of `p` with its (0, 0) at `at` (m from [`EDGE`]), on a sheet
/// registered as `role`.
fn checked(p: &Project, at: (f64, f64), plan: &Plan, role: &str) -> Value {
    let origin = [EDGE[0] + at.0 * 10.0, EDGE[1] - at.1 * 10.0];
    let sheet = json!({ "file": "roof.pdf", "page": 0, "role": role, "title": "",
                        "scale": 100.0, "origin_sheet_mm": origin });
    let p = with_evidence(p, json!([sheet]), json!([]));
    let fit = SheetFit {
        scale: 100.0,
        origin_sheet_mm: origin,
    };
    let sheets = [(0, fit, SheetLines::Lines(plan))];
    serde_json::to_value(run(&p, &commands::generate(&p), &[], &sheets)).unwrap()
}

fn with_code(v: &Value, code: &str) -> Vec<Value> {
    let items = v["items"].as_array().unwrap().iter();
    items.filter(|i| i["code"] == code).cloned().collect()
}

#[track_caller]
fn told(v: &Value, walls: &[usize]) {
    let items = with_code(v, "walls_on_roof_edge");
    assert_eq!(items.len(), 1, "{v:#}");
    let i = &items[0];
    assert_eq!(i["status"], "warning", "{i}");
    assert_eq!(i["group"], "drawing", "{i}");
    assert_eq!(i["target"]["part"], 0, "{i}");
    assert_eq!(i["target"]["sheet"], 0, "{i}");
    assert_eq!(i["target"]["walls"], json!(walls), "{i}");
    let why = i["detail"].as_str().unwrap();
    assert!(why.contains("the outer drawn line is the roof edge"), "{i}");
    assert!(why.contains("bigger by the overhang"), "{i}");
    assert_eq!(v["status"], "warning", "{v:#}");
}

#[track_caller]
fn silent(v: &Value) {
    assert!(with_code(v, "walls_on_roof_edge").is_empty(), "{v:#}");
}

/// N-01: the hall's roof edge entered as its walls, the overhangs added
/// again: 15.6 x 9.8 / cos 30° = 176.53 m² for 15 x 9 / cos 30° = 155.88.
#[test]
fn walls_entered_at_the_roof_edge_are_told() {
    let wrong = hall((15.0, 9.0), 0.4, 0.3);
    told(
        &checked(&wrong, (0.0, 0.0), &hall_plan(), "roof_plan"),
        &[0, 1, 2, 3],
    );
    // Only the length was read at the roof edge: those two walls.
    let length = hall((15.0, 8.2), 0.4, 0.3);
    told(
        &checked(&length, (0.0, 0.4), &hall_plan(), "roof_plan"),
        &[1, 3],
    );
    // A dimension line 0.4 m outside one eave is no second outline.
    let mut plan = hall_plan();
    plan.0.push(((-0.3, -0.4), (15.3, -0.4)));
    told(&checked(&wrong, (0.0, 0.0), &plan, "roof_plan"), &[1, 2, 3]);
}

#[test]
fn walls_at_their_place_are_not_called_walls_on_the_roof_edge() {
    let right = hall((14.4, 8.2), 0.4, 0.3);
    let at = (0.3, 0.4);
    let v = checked(&right, at, &hall_plan(), "roof_plan");
    silent(&v);
    let items = v["items"].as_array().unwrap();
    let mut drawn = items.iter().filter(|i| i["group"] == "drawing");
    assert!(drawn.all(|i| i["status"] == "ok"), "{v:#}");
    // The plan draws the walls under the roof as well.
    let mut both = hall_plan();
    both.0.extend(rect(0.3, 0.4, 14.7, 8.6));
    silent(&checked(&right, at, &both, "roof_plan"));
    // The roof edge modelled with no overhang, as the guide says for a plan
    // without one, and with one that cannot be told apart on the sheet.
    for overhang in [0.0, 0.05] {
        let flush = hall((15.0, 9.0), overhang, overhang);
        silent(&checked(&flush, (0.0, 0.0), &hall_plan(), "roof_plan"));
    }
}

/// On a floor plan the outer line is the wall, whatever it is registered as.
#[test]
fn a_floor_plan_is_not_taken_for_a_roof_plan() {
    let house = hall((15.0, 9.0), 0.4, 0.3);
    silent(&checked(&house, (0.0, 0.0), &hall_plan(), "plan"));
    // Registered as a roof plan, but it draws no ridge.
    let walls = Plan(rect(0.0, 0.0, 15.0, 9.0));
    silent(&checked(&house, (0.0, 0.0), &walls, "roof_plan"));
}

/// A recess the overhangs close: its walls are drawn under the roof, its
/// eave lines nowhere. The rest of the plan shows that walls are drawn.
#[test]
fn a_recess_under_the_roof_is_no_wall_on_the_roof_edge() {
    let mut p = hall((14.4, 8.2), 0.4, 0.3);
    let recess = [(5.0, 0.0), (5.0, 0.6), (5.5, 0.6), (5.5, 0.0)];
    let walls = recess.map(|(x, y)| plain_edge(Point2::new(x, y), 30.0, 4.5, 0.4));
    p.parts[0].edges.splice(1..1, walls);
    let mut plan = hall_plan();
    plan.0.extend(rect(0.3, 0.4, 14.7, 8.6));
    let (x, y) = (0.3, 0.4);
    for (a, b) in [(0, 1), (1, 2), (2, 3)] {
        let at = |i: usize| (recess[i].0 + x, recess[i].1 + y);
        plan.0.push((at(a), at(b)));
    }
    silent(&checked(&p, (x, y), &plan, "roof_plan"));
}

/// Two halls of their own, 15 x 9 and 6 x 5 m at the roof edge.
fn two_halls() -> Project {
    let mut p = hall((14.4, 8.2), 0.4, 0.3);
    let mut small = hall((5.4, 4.2), 0.4, 0.3).parts.remove(0);
    for e in &mut small.edges {
        e.start.x += 30.0;
    }
    p.parts.push(small);
    p
}

fn readings_of(p: &Project, readings: Value) -> Vec<Value> {
    let p = with_evidence(p, json!([]), readings);
    let v = run(&p, &commands::generate(&p), &[], &[]);
    with_code(&serde_json::to_value(v).unwrap(), "evidence_reading")
}

/// R3-TOOLS-04: the area of one building was compared with the whole job's.
#[test]
fn an_area_read_for_one_building_is_compared_with_it() {
    let cos = 30f64.to_radians().cos();
    let (big, small): (f64, f64) = (15.0 * 9.0, 6.0 * 5.0);
    let items = readings_of(
        &two_halls(),
        json!([
            { "id": 1, "kind": "roof_area", "value": big / cos, "part": 0 },
            { "id": 2, "kind": "roof_area", "value": small / cos, "part": 1 },
            { "id": 3, "kind": "roof_area", "value": (big + small) / cos },
            { "id": 4, "kind": "plan_area", "value": big, "part": 0 },
            { "id": 5, "kind": "plan_area", "value": small, "part": 1 },
            { "id": 6, "kind": "plan_area", "value": big + small },
        ]),
    );
    assert_eq!(items.len(), 6);
    for i in &items {
        assert_eq!(i["status"], "ok", "{i}");
        assert!(i["difference"].as_f64().unwrap().abs() < 0.02, "{i}");
    }
}

/// One building without a roof leaves the other one's area comparable; a
/// roof window is in its building's plan area and not in its roof area.
#[test]
fn an_area_of_one_building_needs_only_that_building() {
    let mut p = two_halls();
    p.windows.push(RoofWindow {
        x: 32.0,
        y: 1.0,
        width: 1.0,
        height: 1.0,
    });
    for w in [0, 2] {
        p.parts[0].edges[w].pitch_deg = 90.0;
    }
    let items = readings_of(
        &p,
        json!([
            { "id": 1, "kind": "roof_area", "value": 30.0, "part": 1 },
            { "id": 2, "kind": "plan_area", "value": 30.0, "part": 1 },
            { "id": 3, "kind": "plan_area", "value": 135.0, "part": 0 },
            { "id": 4, "kind": "plan_area", "value": 165.0 },
        ]),
    );
    let area = 30.0 / 30f64.to_radians().cos() - 1.0;
    assert!(
        (items[0]["actual"].as_f64().unwrap() - area).abs() < 0.02,
        "{}",
        items[0]
    );
    assert!(
        (items[1]["actual"].as_f64().unwrap() - 30.0).abs() < 0.02,
        "{}",
        items[1]
    );
    for i in &items[2..] {
        assert_eq!(i["reason"], "not_calculated", "{i}");
    }
}

/// The hall with a chimney, a window, a sheet and a reading.
fn rich_job() -> Project {
    let mut p = hall((14.4, 8.2), 0.4, 0.3);
    p.chimneys.push(Chimney {
        corners: [(3.0, 2.0), (3.6, 2.0), (3.6, 2.6), (3.0, 2.6)]
            .map(|(x, y)| Point2::new(x, y))
            .to_vec(),
        height: 8.0,
    });
    p.windows.push(RoofWindow {
        x: 8.0,
        y: 1.0,
        width: 0.78,
        height: 1.18,
    });
    with_evidence(
        &p,
        json!([{ "file": "roof.pdf", "page": 0, "role": "roof_plan", "title": "", "scale": 100.0 }]),
        json!([{ "id": 1, "kind": "area_by_pitch", "value": 155.9, "pitch_deg": 30.0 }]),
    )
}

fn finding(target: FindingTarget) -> NewFinding {
    NewFinding {
        severity: Severity::Error,
        checklist: ChecklistItem::RoofForm,
        summary: "It differs".into(),
        detail: String::new(),
        about: None,
        target,
        drawing: None,
        expected: None,
        actual: None,
        unit: None,
    }
}

fn answers(f: &CheckFile, p: &Project, item: Option<ChecklistItem>) -> FinishInput {
    let checklist = CHECKLIST
        .iter()
        .map(|&i| ChecklistAnswer {
            item: i,
            result: if Some(i) == item {
                AnswerResult::Finding
            } else {
                AnswerResult::Ok
            },
            note: "looked at".into(),
            sheet: None,
            dimensions: match i {
                ChecklistItem::Scale => vec![
                    Dimension {
                        written_m: 10.0,
                        sheet_mm: 100.0
                    };
                    2
                ],
                _ => vec![],
            },
            counted: (i == ChecklistItem::Counts).then_some(Counted {
                dormers: p.dormers.len() as u32,
                windows: p.windows.len() as u32,
                chimneys: p.chimneys.len() as u32,
            }),
        })
        .collect();
    let ev = p.evidence.as_ref().unwrap();
    FinishInput {
        summary: "Checked".into(),
        checklist,
        readings: (ev.readings.iter())
            .map(|r| Reread {
                id: r.id,
                value: Some(r.value),
                text: String::new(),
                cannot_read: false,
                note: String::new(),
            })
            .collect(),
        rechecked: (f.earlier_findings().iter())
            .map(|e| tectora_core::checksession::RecheckAnswer {
                finding: e.id,
                resolved: true,
                note: "fixed".into(),
            })
            .collect(),
    }
}

/// A check of `p` that ends with one finding on `target`.
fn found(p: &Project, target: FindingTarget) -> CheckFile {
    let mut f = CheckFile::default();
    let digest = tectora_core::snapshot::input_digest(p);
    let o = f
        .start("job", T0, "Claude (check)", "c", digest, "e".into())
        .unwrap();
    f.report(T0, &o.check_id, finding(target), p).unwrap();
    let a = answers(&f, p, Some(ChecklistItem::RoofForm));
    let out = f.finish(T0, &o.check_id, a, p, false).unwrap();
    assert_eq!(out.result, "findings");
    f
}

fn state_of(f: &CheckFile, p: &Project) -> TargetState {
    // As the store reads it back.
    let CheckRead::File(read) = CheckRead::File(Box::new(f.clone())) else {
        unreachable!()
    };
    let bytes = read.to_json().unwrap();
    let read = CheckFile::from_bytes(bytes.as_bytes());
    assert!(matches!(read, CheckRead::File(_)), "{read:?}");
    status("job", read, Some(p), T0 + 1).findings[0].target_state
}

/// A kind of fix and what it does to the job.
type Fix = (&'static str, fn(&mut Project));

fn wall(part: usize, wall: usize) -> FindingTarget {
    FindingTarget {
        part: Some(part),
        wall: Some(wall),
        ..Default::default()
    }
}

fn object(kind: ObjectKind) -> FindingTarget {
    FindingTarget {
        object: Some(ObjectTarget { kind, index: 0 }),
        ..Default::default()
    }
}

/// R3-TOOLS-05: only a wall's ends, pitch, eave height, overhang and gable
/// and an object's place were compared.
#[test]
fn a_finding_sees_every_change_of_what_it_is_about() {
    let edge: [Fix; 6] = [
        ("half-hip", |p| {
            p.parts[0].edges[1].half_hip = Some(HalfHip {
                height: 6.0,
                pitch_deg: 60.0,
            });
        }),
        ("covering", |p| p.parts[0].edges[1].material = 2),
        ("cladding", |p| p.parts[0].edges[1].clad = true),
        ("roof goes on", |p| {
            p.parts[0].edges[1].roof_continues = true
        }),
        ("priority", |p| p.parts[0].edges[1].priority = 1),
        ("pitch", |p| p.parts[0].edges[1].pitch_deg = 50.0),
    ];
    let cases: Vec<(FindingTarget, Fix)> = (edge.into_iter().map(|f| (wall(0, 1), f)))
        .chain([
            (
                object(ObjectKind::Chimney),
                (
                    "chimney height",
                    (|p| p.chimneys[0].height = 9.0) as fn(&mut Project),
                ),
            ),
            (
                object(ObjectKind::Window),
                ("window width", |p| p.windows[0].width = 0.9),
            ),
            (
                FindingTarget {
                    part: Some(0),
                    ..Default::default()
                },
                ("building height", |p| p.parts[0].height = Some(4.0)),
            ),
            (
                FindingTarget {
                    sheet: Some(0),
                    ..Default::default()
                },
                ("sheet scale", |p| {
                    p.evidence.as_mut().unwrap().sheets[0].scale = Some(50.0);
                }),
            ),
            (
                FindingTarget {
                    reading: Some(1),
                    ..Default::default()
                },
                ("pitch group", |p| {
                    p.evidence.as_mut().unwrap().readings[0].pitch_deg = Some(35.0);
                }),
            ),
        ])
        .collect();
    let p = rich_job();
    for (target, (what, fix)) in cases {
        let f = found(&p, target);
        assert_eq!(state_of(&f, &p), TargetState::Same, "{what}: untouched");
        // Another wall is another matter.
        if what != "building height" {
            let mut other = p.clone();
            other.parts[0].edges[3].material = 2;
            assert_eq!(state_of(&f, &other), TargetState::Same, "{what}: wall 3");
        }
        let mut fixed = p.clone();
        fix(&mut fixed);
        assert_eq!(state_of(&f, &fixed), TargetState::Changed, "{what}");
    }
}

/// A check file of an earlier Tectora has no digests: its findings are
/// compared by what they keep, never called changed for that.
#[test]
fn a_finding_of_an_older_check_file_is_compared_by_its_snapshot() {
    let p = rich_job();
    let f = found(&p, wall(0, 1));
    let mut v: Value = serde_json::from_str(&f.to_json().unwrap()).unwrap();
    v.as_object_mut().unwrap().remove("target_digests");
    let read = || CheckFile::from_bytes(v.to_string().as_bytes());
    let state = |p: &Project| status("job", read(), Some(p), T0 + 1).findings[0].target_state;
    assert_eq!(state(&p), TargetState::Same);
    let mut pitch = p.clone();
    pitch.parts[0].edges[1].overhang = 0.5;
    assert_eq!(state(&pitch), TargetState::Changed);
}

/// The derived finding of a check in which reading 1 (`kind`, `value`) was
/// re-read as `read`.
fn mismatch(kind: &str, value: f64, read: f64) -> String {
    let p = with_evidence(
        &hall((14.4, 8.2), 0.4, 0.3),
        json!([{ "file": "roof.pdf", "page": 0, "role": "roof_plan", "title": "", "scale": 100.0 }]),
        json!([{ "id": 1, "kind": kind, "value": value, "part": 0 }]),
    );
    let mut f = CheckFile::default();
    let o = f
        .start("job", T0, "Claude (check)", "c", "d".into(), "e".into())
        .unwrap();
    let mut a = answers(&f, &p, None);
    a.readings[0].value = Some(read);
    let out = f.finish(T0, &o.check_id, a, &p, false).unwrap();
    assert_eq!(out.derived.len(), 1, "{out:?}");
    out.derived[0].summary.clone()
}

/// N-02: the roof edge re-read for the wall line sent the builder to move
/// right walls out to it.
#[test]
fn a_mismatch_of_exactly_the_overhangs_says_which_value_is_the_roof_edge() {
    for (kind, value, read) in [("extent_x", 14.4, 15.0), ("extent_y", 8.2, 9.0)] {
        let s = mismatch(kind, value, read);
        assert!(s.contains("The difference is exactly the overhangs"), "{s}");
        assert!(s.contains("Do not move the walls"), "{s}");
        let tolerance = format!("(tolerance {})", (value * 10.0).round() / 1000.0);
        assert!(s.contains(&tolerance), "{tolerance}: {s}");
        assert!(s.ends_with("say so in `text`."), "cut: {s}");
        // The other way round the job holds the roof edge.
        let s = mismatch(kind, read, value);
        assert!(s.contains("entered at the roof edge"), "{s}");
        assert!(!s.contains("Do not move the walls"), "{s}");
        // Any other difference is only a difference.
        let s = mismatch(kind, value, read + 0.5);
        assert!(!s.contains("overhangs"), "{s}");
    }
}

/// A building of walls `corners`, each an eave of 35° or a gable, all with
/// `overhang`.
fn building(corners: &[(f64, f64, bool)], overhang: f64) -> RoofPart {
    let edge = |&(x, y, gable): &(f64, f64, bool)| {
        let pitch = if gable { 90.0 } else { 35.0 };
        plain_edge(Point2::new(x, y), pitch, 3.0, overhang)
    };
    RoofPart::new("B", corners.iter().map(edge).collect())
}

/// Right jobs against the plan of their own roof, every calculated line
/// drawn, with and without the walls: an L, a T of two joined buildings, a
/// shed beside a house.
#[test]
fn a_right_job_on_the_plan_of_its_own_roof_is_never_warned_of() {
    let (e, g) = (false, true);
    let jobs: [Vec<RoofPart>; 4] = [
        vec![building(
            &[
                (0.0, 0.0, e),
                (7.0, 0.0, e),
                (7.0, 5.0, e),
                (12.0, 5.0, e),
                (12.0, 13.0, e),
                (0.0, 13.0, e),
            ],
            0.5,
        )],
        vec![
            building(
                &[(0.0, 0.0, e), (12.0, 0.0, g), (12.0, 8.0, e), (0.0, 8.0, g)],
                0.5,
            ),
            building(
                &[(4.0, -5.0, g), (8.0, -5.0, e), (8.0, 3.0, g), (4.0, 3.0, e)],
                0.5,
            ),
        ],
        vec![
            building(
                &[(0.0, 0.0, e), (9.0, 0.0, e), (9.0, 7.0, e), (0.0, 7.0, e)],
                0.8,
            ),
            building(
                &[
                    (20.0, 0.0, e),
                    (26.0, 0.0, g),
                    (26.0, 4.0, g),
                    (20.0, 4.0, g),
                ],
                0.3,
            ),
        ],
        vec![building(
            &[
                (0.0, 0.0, e),
                (6.0, 0.0, e),
                (6.3, 0.0, e),
                (6.3, 1.0, e),
                (12.0, 1.0, g),
                (12.0, 9.0, e),
                (0.0, 9.0, g),
            ],
            0.6,
        )],
    ];
    for (n, parts) in jobs.into_iter().enumerate() {
        let mut p = Project::new("Right");
        p.parts = parts;
        let roofs = commands::generate(&p).unwrap();
        let mut lines: Vec<Seg> = (roofs.iter().flat_map(|r| &r.lines))
            .map(|l| ((l.a[0], l.a[1]), (l.b[0], l.b[1])))
            .filter(|(a, b)| (a.0 - b.0).hypot(a.1 - b.1) > 0.01)
            .collect();
        for walls in [false, true] {
            if walls {
                for part in &p.parts {
                    let at = |i: usize| {
                        let s = part.edges[i % part.edges.len()].start;
                        (s.x, s.y)
                    };
                    lines.extend((0..part.edges.len()).map(|i| (at(i), at(i + 1))));
                }
            }
            let v = checked(&p, (0.0, 0.0), &Plan(lines.clone()), "roof_plan");
            assert!(
                with_code(&v, "walls_on_roof_edge").is_empty(),
                "job {n}, walls {walls}: {v:#}"
            );
            let outline = with_code(&v, "outline_on_drawing");
            assert!(!outline.is_empty(), "job {n}: {v:#}");
        }
    }
}
