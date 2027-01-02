//! Hunt 2026-12-31-whole-mcp, round 3, package rest: the roof plans on which
//! walls at the roof edge were not told, an overhang misread beside right
//! walls, and a reading put right by reading it again.

use serde_json::{Value, json};
use tectora_core::Project as Job;
use tectora_core::checksession::{
    AnswerResult, CHECKLIST, CheckFile, ChecklistAnswer, ChecklistItem, Counted, Dimension,
    FinishInput, RecheckAnswer, Reread,
};
use tectora_core::commands;
use tectora_core::edit::plain_edge;
use tectora_core::geom::Point2;
use tectora_core::model::{Project, RoofPart};
use tectora_core::roofcheck::{DrawnLines, SheetFit, SheetLines, run};

/// The sheet point (mm) of the plan's (0, 0).
const ZERO: [f64; 2] = [60.0, 200.0];

type Seg = ((f64, f64), (f64, f64));

/// Drawn lines in metres, y up, at 1:`scale`. As on a real sheet, only a
/// line that runs the same way counts.
struct Plan {
    scale: f64,
    lines: Vec<Seg>,
}

impl DrawnLines for Plan {
    fn share(&self, a: [f64; 2], b: [f64; 2], tol_mm: f64) -> f64 {
        const N: usize = 200;
        let k = 1000.0 / self.scale;
        let model = |p: [f64; 2]| ((p[0] - ZERO[0]) / k, (ZERO[1] - p[1]) / k);
        let (a, b) = (model(a), model(b));
        let (ux, uy) = (b.0 - a.0, b.1 - a.1);
        let len = ux.hypot(uy);
        let on = |x: f64, y: f64| {
            self.lines.iter().any(|&((ax, ay), (bx, by))| {
                let (dx, dy) = (bx - ax, by - ay);
                let l = dx.hypot(dy);
                let t = ((x - ax) * dx + (y - ay) * dy) / (l * l);
                let off = ((x - ax) * dy - (y - ay) * dx).abs() / l;
                (ux * dy - uy * dx).abs() <= 0.026 * len * l
                    && (0.0..=1.0).contains(&t)
                    && off * k <= tol_mm
            })
        };
        let hits = (0..N).filter(|i| {
            let t = (*i as f64 + 0.5) / N as f64;
            on(a.0 + t * ux, a.1 + t * uy)
        });
        hits.count() as f64 / N as f64
    }
}

fn rect(x0: f64, y0: f64, x1: f64, y1: f64) -> Vec<Seg> {
    let c = [(x0, y0), (x1, y0), (x1, y1), (x0, y1)];
    (0..4).map(|i| (c[i], c[(i + 1) % 4])).collect()
}

/// A building of four walls: pitch and overhang of the walls below and
/// above, then of those at the sides (90: a gable).
#[derive(Clone, Copy)]
struct House {
    long: (f64, f64),
    side: (f64, f64),
}

impl House {
    /// Entered with its lower left corner at `at` and the size `size`.
    fn job(self, at: (f64, f64), size: (f64, f64)) -> Project {
        let (w, d) = size;
        let edges = [
            (0.0, 0.0, self.long),
            (w, 0.0, self.side),
            (w, d, self.long),
            (0.0, d, self.side),
        ]
        .map(|(x, y, (pitch, over))| plain_edge(Point2::new(at.0 + x, at.1 + y), pitch, 3.0, over));
        let mut p = Project::new("House");
        p.parts.push(RoofPart::new("House", edges.to_vec()));
        p
    }

    /// Right on a roof edge of `w` x `d` m.
    fn right(self, w: f64, d: f64) -> Project {
        let (s, l) = (self.side.1, self.long.1);
        self.job((s, l), (w - 2.0 * s, d - 2.0 * l))
    }

    /// Entered at that roof edge, the overhangs added again.
    fn wrong(self, w: f64, d: f64) -> Project {
        self.job((0.0, 0.0), (w, d))
    }

    /// The roof edge and the lines of the right roof.
    fn plan(self, scale: f64, w: f64, d: f64) -> Plan {
        let mut lines = rect(0.0, 0.0, w, d);
        let roofs = commands::generate(&self.right(w, d)).unwrap();
        lines.extend(
            (roofs.iter().flat_map(|r| &r.lines)).map(|l| ((l.a[0], l.a[1]), (l.b[0], l.b[1]))),
        );
        Plan { scale, lines }
    }
}

/// Dimension lines `off` m outside the sides `b`, `t`, `l`, `r` of a roof of
/// `w` x `d` m: they run 2 mm past the corners, and their extension lines
/// begin 1 mm outside the roof and end 1 mm past them.
fn dimensions(plan: &mut Plan, sides: &str, off: f64, w: f64, d: f64) {
    let mm = plan.scale / 1000.0;
    let (over, near, far) = (2.0 * mm, mm, off + mm);
    for s in sides.chars() {
        plan.lines.extend(match s {
            'b' => [
                ((-over, -off), (w + over, -off)),
                ((0.0, -near), (0.0, -far)),
                ((w, -near), (w, -far)),
            ],
            't' => [
                ((-over, d + off), (w + over, d + off)),
                ((0.0, d + near), (0.0, d + far)),
                ((w, d + near), (w, d + far)),
            ],
            'l' => [
                ((-off, -over), (-off, d + over)),
                ((-near, 0.0), (-far, 0.0)),
                ((-near, d), (-far, d)),
            ],
            _ => [
                ((w + off, -over), (w + off, d + over)),
                ((w + near, 0.0), (w + far, 0.0)),
                ((w + near, d), (w + far, d)),
            ],
        });
    }
}

/// The items of `code` in the check of `p` against `plan`.
fn told(p: &Project, plan: &Plan, code: &str) -> Vec<Value> {
    let sheet = json!({ "file": "roof.pdf", "page": 0, "role": "roof_plan", "title": "",
                        "scale": plan.scale, "origin_sheet_mm": ZERO });
    let mut v = serde_json::to_value(p).unwrap();
    v["evidence"] = json!({ "sheets": [sheet], "readings": [], "next_reading_id": 1 });
    let p = Job::from_json(&v.to_string()).unwrap();
    let fit = SheetFit {
        scale: plan.scale,
        origin_sheet_mm: ZERO,
    };
    let sheets = [(0, fit, SheetLines::Lines(plan))];
    let v = serde_json::to_value(run(&p, &commands::generate(&p), &[], &sheets)).unwrap();
    let items = v["items"].as_array().unwrap().iter();
    items.filter(|i| i["code"] == code).cloned().collect()
}

const EDGE: &str = "walls_on_roof_edge";
const OVERHANG: &str = "overhang_off_drawing";

/// The wrong job is told for all four walls, the right one is not.
#[track_caller]
fn judged(h: House, plan: &Plan, w: f64, d: f64) {
    let wrong = told(&h.wrong(w, d), plan, EDGE);
    assert_eq!(wrong.len(), 1, "{wrong:?}");
    assert_eq!(wrong[0]["target"]["walls"], json!([0, 1, 2, 3]));
    for code in [EDGE, OVERHANG] {
        let right = told(&h.right(w, d), plan, code);
        assert!(right.is_empty(), "{right:?}");
    }
    assert!(told(&h.wrong(w, d), plan, OVERHANG).is_empty());
}

/// R3-NAIVE-01 (a), plans 15, 16 and 17: dimension lines at the distance of
/// the overhang were taken for the drawn eave lines.
#[test]
fn dimension_lines_at_the_overhang_do_not_hide_walls_at_the_roof_edge() {
    let hip = |o: f64| House {
        long: (35.0, o),
        side: (35.0, o),
    };
    let gable = |o: f64| House {
        long: (30.0, o),
        side: (90.0, o),
    };
    for (h, scale, sides, off, w, d) in [
        (hip(0.5), 50.0, "bl", 0.5, 11.0, 8.0),
        (gable(0.4), 50.0, "bl", 0.4, 12.0, 8.0),
        (gable(0.6), 100.0, "bltr", 0.6, 12.0, 8.0),
        (gable(0.6), 100.0, "bt", 0.6, 12.0, 8.0),
    ] {
        let mut plan = h.plan(scale, w, d);
        dimensions(&mut plan, sides, off, w, d);
        judged(h, &plan, w, d);
        // The walls drawn under the roof as well, as a right job has them.
        let (s, l) = (h.side.1, h.long.1);
        plan.lines.extend(rect(s, l, w - s, d - l));
        judged(h, &plan, w, d);
    }
}

/// R3-NAIVE-01 (b), plans 05, 09, 22 and a gable of two pitches: the wrong
/// walls push the hips or the ridge off the drawn ones.
#[test]
fn hips_pushed_off_by_the_mistake_do_not_hide_it() {
    for (long, side) in [
        ((35.0, 0.6), (35.0, 0.3)),
        ((30.0, 0.5), (45.0, 0.5)),
        ((35.0, 0.5), (60.0, 0.5)),
        ((35.0, 0.5), (35.0, 0.4)),
    ] {
        let h = House { long, side };
        judged(h, &h.plan(100.0, 13.0, 9.0), 13.0, 9.0);
    }
}

/// REV-2: the walls and the roof edge drawn, the overhang misread.
#[test]
fn a_misread_overhang_is_not_told_as_walls_at_the_roof_edge() {
    for (drawn, job) in [
        (0.6, 0.5),
        (0.5, 0.4),
        (0.4, 0.8),
        (1.0, 0.5),
        // REV2-2: 7 cm apart; then the ends of what is looked for.
        (0.55, 0.62),
        (0.25, 0.5),
        (2.0, 0.5),
    ] {
        for side in [90.0, 30.0] {
            let h = |o: f64| House {
                long: (30.0, o),
                side: (side, o),
            };
            let (w, d) = (14.0 + 2.0 * drawn, 8.0 + 2.0 * drawn);
            let mut plan = h(drawn).plan(100.0, w, d);
            plan.lines.extend(rect(drawn, drawn, w - drawn, d - drawn));
            let p = h(job).job((drawn, drawn), (14.0, 8.0));
            let case = format!("drawn {drawn}, job {job}, side {side}");
            assert!(told(&p, &plan, EDGE).is_empty(), "{case}");
            let t = told(&p, &plan, OVERHANG);
            assert_eq!(t.len(), 1, "{case}");
            assert_eq!(t[0]["status"], "warning");
            assert_eq!(t[0]["target"]["walls"], json!([0, 1, 2, 3]), "{case}");
            let why = t[0]["detail"].as_str().unwrap();
            assert!(why.contains("check the overhang"), "{why}");
            assert!(why.contains(&format!("overhang {job:.2} m")), "{why}");
            // The band it names holds the drawn distance.
            let band = why.split("the edge ").nth(1).unwrap();
            let n: Vec<f64> = (band.split(' ').filter_map(|t| t.parse().ok()).take(2)).collect();
            assert!(n[0] <= drawn + 0.006 && drawn <= n[1] + 0.006, "{why}");
            // The right job on the same sheet.
            for code in [EDGE, OVERHANG] {
                assert!(
                    told(&h(drawn).right(w, d), &plan, code).is_empty(),
                    "{case}"
                );
            }
        }
    }
}

/// A gutter drawn outside the roof edge is no roof edge.
#[test]
fn a_gutter_line_does_not_hide_walls_at_the_roof_edge() {
    let h = House {
        long: (30.0, 0.5),
        side: (30.0, 0.5),
    };
    let mut plan = h.plan(100.0, 12.0, 10.0);
    plan.lines.extend(rect(-0.15, -0.15, 12.15, 10.15));
    judged(h, &plan, 12.0, 10.0);
}

/// z1, New 1: a line farther out on which no roof line ends was taken for
/// the roof edge, and the advice was to keep the walls. N09, N12, N27, and N06
/// and N13 with the line just at the overhang.
#[test]
fn a_line_outside_on_which_no_roof_line_ends_is_no_roof_edge() {
    let hip = |o: f64| House {
        long: (35.0, o),
        side: (35.0, o),
    };
    let gable = |o: f64| House {
        long: (35.0, o),
        side: (90.0, o),
    };
    for (what, h, scale, (w, d), dims, ring) in [
        ("N06", hip(0.8), 200.0, (24.0, 14.0), Some(0.8), None),
        ("N09", gable(0.5), 100.0, (13.0, 9.0), Some(1.0), None),
        ("N12", hip(0.5), 100.0, (13.0, 9.0), None, Some(1.0)),
        ("N12 gable", gable(0.5), 100.0, (13.0, 9.0), None, Some(1.0)),
        ("N13", gable(0.5), 100.0, (13.0, 9.0), None, Some(0.5)),
        ("N13 hip", hip(0.5), 100.0, (13.0, 9.0), None, Some(0.5)),
        ("N27", hip(0.5), 100.0, (13.0, 9.0), None, Some(0.28)),
    ] {
        let mut plan = h.plan(scale, w, d);
        if let Some(off) = dims {
            dimensions(&mut plan, "bltr", off, w, d);
        }
        if let Some(o) = ring {
            plan.lines.extend(rect(-o, -o, w + o, d + o));
        }
        judged(h, &plan, w, d);
        let t = told(&h.wrong(w, d), &plan, EDGE);
        let why = t[0]["detail"].as_str().unwrap();
        assert!(why.contains("hips or valleys end on this line"), "{why}");
        assert!(!why.contains("Nothing is drawn along"), "{what}: {why}");
    }
}

/// z1, New 2, and REV2-1: one wrong overhang of the gables made the eaves,
/// whose line is drawn in full, walls at the roof edge.
#[test]
fn a_misread_overhang_of_the_gables_leaves_the_eaves_alone() {
    for (drawn, entered) in [(0.0, 0.5), (0.1, 0.5), (0.2, 0.5), (0.3, 0.7)] {
        for (w, d, scale) in [(13.0, 9.0, 100.0), (9.0, 13.0, 100.0), (12.0, 8.0, 50.0)] {
            let h = |o: f64| House {
                long: (35.0, 0.5),
                side: (90.0, o),
            };
            let mut plan = h(drawn).plan(scale, w, d);
            let inner = (w - 2.0 * drawn, d - 1.0);
            plan.lines.extend(rect(drawn, 0.5, w - drawn, d - 0.5));
            let p = h(entered).job((drawn, 0.5), inner);
            let case = format!("drawn {drawn}, entered {entered}, {w} x {d}");
            assert!(told(&p, &plan, EDGE).is_empty(), "{case}");
            let t = told(&p, &plan, OVERHANG);
            assert_eq!(t.len(), 1, "{case}");
            assert_eq!(t[0]["target"]["walls"], json!([1, 3]), "{case}");
            let why = t[0]["detail"].as_str().unwrap();
            let band = why.split("the edge ").nth(1).unwrap();
            let n: Vec<f64> = (band.split(' ').filter_map(|t| t.parse().ok()).take(2)).collect();
            assert!(n[0] <= drawn + 0.006 && drawn <= n[1] + 0.006, "{why}");
            for code in [EDGE, OVERHANG] {
                let right = told(&h(drawn).right(w, d), &plan, code);
                assert!(right.is_empty(), "{case}: {right:?}");
            }
        }
    }
}

/// Two overhangs and two pitches: the drawn hips run over no corner of the
/// walls and the entered overhang pushes the calculated ones far off them.
#[test]
fn right_walls_of_a_hip_of_two_pitches_are_never_at_the_roof_edge() {
    for (scale, w, d, long, side, entered) in [
        (50.0, 12.74, 7.46, 0.8, 0.5, 1.17),
        (200.0, 12.59, 12.16, 0.8, 0.4, 1.17),
        (100.0, 13.88, 7.18, 0.3, 0.3, 0.5),
    ] {
        let h = |o: f64| House {
            long: (35.0, o),
            side: (45.0, side),
        };
        let mut plan = h(long).plan(scale, w, d);
        plan.lines.extend(rect(side, long, w - side, d - long));
        let p = h(entered).job((side, long), (w - 2.0 * side, d - 2.0 * long));
        assert!(told(&p, &plan, EDGE).is_empty(), "{long} for {entered}");
        let t = told(&p, &plan, OVERHANG);
        assert_eq!(t[0]["target"]["walls"], json!([0, 2]), "{t:?}");
        judged(h(long), &plan, w, d);
    }
}

/// A shed roof draws no ridge, hip or valley: with a line outside the walls
/// nothing says which of the two is the roof edge, and the text says so.
#[test]
fn a_shed_without_roof_lines_gets_both_readings() {
    let (w, d) = (7.0, 4.0);
    let shed = |at: (f64, f64), (w, d): (f64, f64)| {
        let mut p = House {
            long: (12.0, 0.3),
            side: (90.0, 0.3),
        }
        .job(at, (w, d));
        p.parts[0].edges[2].pitch_deg = 90.0;
        p
    };
    let wrong = shed((0.0, 0.0), (w, d));
    let mut plan = Plan {
        scale: 50.0,
        lines: rect(0.0, 0.0, w, d),
    };
    let why = |plan: &Plan| {
        assert!(told(&wrong, plan, OVERHANG).is_empty());
        let t = told(&wrong, plan, EDGE);
        assert_eq!(t[0]["target"]["walls"], json!([0, 1, 2, 3]));
        t[0]["detail"].as_str().unwrap().to_string()
    };
    assert!(why(&plan).contains("Nothing is drawn along their eave lines"));
    assert!(!why(&plan).contains("another line"));
    dimensions(&mut plan, "bl", 0.6, w, d);
    let both = why(&plan);
    for says in [
        "if that line is the roof edge, the walls are right",
        "if it is a dimension, gutter or pavement line, the walls lie on the roof edge",
    ] {
        assert!(both.contains(says), "{both}");
    }
    assert!(!both.contains("leave the walls where they are"), "{both}");
    let right = shed((0.3, 0.3), (w - 0.6, d - 0.6));
    plan.lines.extend(rect(0.3, 0.3, w - 0.3, d - 0.3));
    for code in [EDGE, OVERHANG] {
        assert!(told(&right, &plan, code).is_empty());
    }
}

/// The hall, its two extents read at the wall lines.
fn hall() -> Project {
    let h = House {
        long: (30.0, 0.4),
        side: (90.0, 0.3),
    };
    let mut v = serde_json::to_value(h.right(15.0, 9.0)).unwrap();
    v["evidence"] = json!({
        "sheets": [{ "file": "roof.pdf", "page": 0, "role": "roof_plan", "title": "", "scale": 100.0 }],
        "readings": [
            { "id": 1, "kind": "extent_x", "value": 14.4, "part": 0 },
            { "id": 2, "kind": "extent_y", "value": 8.2, "part": 0 },
        ],
        "next_reading_id": 3,
    });
    Job::from_json(&v.to_string()).unwrap()
}

/// Every item ok, the extents re-read as `read`, no dormer counted but
/// `dormers`, every earlier finding called resolved.
fn answers(f: &CheckFile, read: [f64; 2], dormers: u32) -> FinishInput {
    let size = Dimension {
        written_m: 10.0,
        sheet_mm: 100.0,
    };
    let checklist = CHECKLIST.iter().map(|&item| ChecklistAnswer {
        item,
        result: AnswerResult::Ok,
        note: "looked at".into(),
        sheet: None,
        dimensions: if item == ChecklistItem::Scale {
            vec![size; 2]
        } else {
            vec![]
        },
        counted: (item == ChecklistItem::Counts).then_some(Counted {
            dormers,
            windows: 0,
            chimneys: 0,
        }),
    });
    let readings = [1, 2].into_iter().zip(read).map(|(id, v)| Reread {
        id,
        value: Some(v),
        text: String::new(),
        cannot_read: false,
        note: String::new(),
    });
    let rechecked = f.earlier_findings().into_iter().map(|e| RecheckAnswer {
        finding: e.id,
        resolved: true,
        note: "read again".into(),
    });
    FinishInput {
        summary: "Checked".into(),
        checklist: checklist.collect(),
        readings: readings.collect(),
        rechecked: rechecked.collect(),
    }
}

/// A check of the unchanged hall: its result, or the code of its refusal.
fn check(f: &mut CheckFile, now: u64, read: [f64; 2], dormers: u32) -> String {
    let p = hall();
    let digest = tectora_core::snapshot::input_digest(&p);
    let seen = tectora_core::checksession::evidence_digest(&p);
    let id = match &f.open {
        Some(o) => o.check_id.clone(),
        None => {
            f.start("job", now, "Claude (check)", "c", digest, seen)
                .unwrap()
                .check_id
        }
    };
    let a = answers(f, read, dormers);
    match f.finish(now, &id, a, &p, false) {
        Ok(out) => out.result.to_string(),
        Err(e) => e.code.to_string(),
    }
}

/// R3-NAIVE-02: the checker who passed the roof edge could never close the
/// finding on a right job.
#[test]
fn a_reading_read_again_closes_its_mismatch_on_an_unchanged_job() {
    let t = 1_800_000_000_000;
    let mut f = CheckFile::default();
    assert_eq!(check(&mut f, t, [15.0, 9.0], 0), "findings");
    // The same value again resolves nothing, nor does one of the two.
    assert_eq!(
        check(&mut f, t + 60_000, [15.0, 9.0], 0),
        "finding_unchanged"
    );
    assert_eq!(
        check(&mut f, t + 60_000, [14.4, 9.0], 0),
        "finding_unchanged"
    );
    assert_eq!(check(&mut f, t + 60_000, [14.4, 8.2], 0), "passed");
}

#[test]
fn a_miscount_is_still_not_resolved_on_an_unchanged_job() {
    let t = 1_800_000_000_000;
    let mut f = CheckFile::default();
    assert_eq!(check(&mut f, t, [14.4, 8.2], 1), "findings");
    assert_eq!(
        check(&mut f, t + 60_000, [14.4, 8.2], 0),
        "finding_unchanged"
    );
}

/// The text cannot know which of the two the dimension measures.
#[test]
fn a_mismatch_of_the_overhangs_names_both_cases() {
    let p = hall();
    let mut f = CheckFile::default();
    let o = f
        .start("job", 1_800_000_000_000, "C", "c", "d".into(), "e".into())
        .unwrap();
    let a = answers(&f, [15.0, 9.0], 0);
    let out = f
        .finish(1_800_000_000_000, &o.check_id, a, &p, false)
        .unwrap();
    for d in &out.derived {
        assert!(
            d.summary
                .contains("if it measures the roof edge, the job is right")
        );
        assert!(
            d.summary
                .contains("measures the walls, the job's walls are short")
        );
    }
}
