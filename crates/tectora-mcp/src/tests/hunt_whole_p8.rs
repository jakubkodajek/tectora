//! Regression tests of the hunt 2026-12-31-whole-mcp, package P8: the gaps of
//! its test review (TEST-01 to TEST-16). Each test names the wrong behaviour
//! it catches; the figures are closed forms worked out here, never the
//! core's own answer.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::time::{Duration, UNIX_EPOCH};

use serde_json::{Value, json};
use tectora_core::Project;
use tectora_core::store::now_ms;

use super::SETTINGS_FILE;
use super::session::server;
use crate::Server;
use crate::tools::tools;

/// A server on a library of its own and one job in it; the library goes with it.
struct Lab {
    s: Server,
    id: String,
}

impl Drop for Lab {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.s.store.dir);
    }
}

impl Lab {
    /// A job made with `tool`.
    fn new(tool: &str, args: Value) -> Lab {
        let mut lab = Lab {
            s: server(),
            id: String::new(),
        };
        lab.id = lab.make(tool, args);
        lab
    }

    /// One building: `points`, its wall defaults and its walls' own values.
    fn part(points: Value, defaults: Value, edges: Value) -> Lab {
        let part =
            json!({ "name": "Main", "points": points, "defaults": defaults, "edges": edges });
        Lab::new("create_project", json!({ "name": "P8", "parts": [part] }))
    }

    /// Another job in the library; its id.
    #[track_caller]
    fn make(&mut self, tool: &str, mut args: Value) -> String {
        args["summary"] = json!("s");
        let r = self.s.call_tool(tool, &args);
        let r = r.unwrap_or_else(|e| panic!("{tool} {args}: {e}"));
        r["id"].as_str().expect("the new job's id").to_string()
    }

    fn try_call(&mut self, tool: &str, mut args: Value) -> Result<Value, String> {
        if !self.id.is_empty() && args.get("id").is_none() {
            args["id"] = json!(self.id);
        }
        self.s.call_tool(tool, &args)
    }

    #[track_caller]
    fn read(&mut self, tool: &str, args: Value) -> Value {
        self.try_call(tool, args.clone())
            .unwrap_or_else(|e| panic!("{tool} {args}: {e}"))
    }

    #[track_caller]
    fn write(&mut self, tool: &str, mut args: Value) -> Value {
        args["summary"] = json!("s");
        self.read(tool, args)
    }

    /// The call is refused and the job file stays as it is, byte for byte.
    #[track_caller]
    fn refused(&mut self, tool: &str, mut args: Value) -> String {
        args["summary"] = json!("s");
        let was = self.bytes();
        let e = self.try_call(tool, args.clone());
        assert_eq!(self.bytes(), was, "{tool} {args} changed the job");
        e.expect_err(&format!("{tool} {args} was accepted"))
    }

    fn file(&self) -> PathBuf {
        self.s.store.dir.join(format!("{}.tectora", self.id))
    }

    fn bytes(&self) -> Vec<u8> {
        std::fs::read(self.file()).unwrap()
    }

    fn job(&self) -> Project {
        self.s.store.load(&self.id).unwrap()
    }

    /// The walls of building `part`, as `get_project` gives them.
    fn walls(&mut self, part: usize) -> Vec<Value> {
        let p = self.read("get_project", json!({}));
        p["parts"][part]["edges"].as_array().unwrap().clone()
    }

    fn calc(&mut self) -> Value {
        self.read("calc", json!({}))
    }

    fn area(&mut self) -> f64 {
        num(&self.calc()["total"]["roof_area_m2"])
    }
}

#[track_caller]
fn num(v: &Value) -> f64 {
    v.as_f64().unwrap_or_else(|| panic!("no number: {v}"))
}

#[track_caller]
fn near(got: f64, want: f64, within: f64, what: &str) {
    assert!((got - want).abs() <= within, "{what}: {got}, not {want}");
}

fn atan_deg(rise: f64, run: f64) -> f64 {
    (rise / run).atan().to_degrees()
}

fn rect(w: f64, d: f64) -> Value {
    json!([[0, 0], [w, 0], [w, d], [0, d]])
}

fn walls_of(pitch: f64, eave: f64, overhang: f64) -> Value {
    json!({ "pitch_deg": pitch, "eave_height": eave, "overhang": overhang })
}

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// The input schema of each tool.
fn schemas() -> BTreeMap<String, Value> {
    let all = tools();
    let one = |t: &Value| {
        let name = t["name"].as_str().unwrap().to_string();
        (name, t["inputSchema"].clone())
    };
    all.as_array().unwrap().iter().map(one).collect()
}

fn description(tool: &str) -> String {
    let all = tools();
    let t = (all.as_array().unwrap().iter()).find(|t| t["name"] == tool);
    t.unwrap()["description"].as_str().unwrap().to_string()
}

// ------------------------------------------------ TEST-01: roof_helper

/// A gable house 10 x 8 m, eaves (walls 0 and 2) at 3 m and 40 degrees.
fn house(overhang: f64) -> Lab {
    let gable = json!([{}, { "gable": true }, {}, { "gable": true }]);
    Lab::part(rect(10.0, 8.0), walls_of(40.0, 3.0, overhang), gable)
}

/// Calls the helper as a preview (nothing is saved), then with `apply`;
/// returns the preview's answer. Both give the same patches.
#[track_caller]
fn helped(lab: &mut Lab, mut args: Value) -> Value {
    let was = lab.bytes();
    let preview = lab.read("roof_helper", args.clone());
    assert_eq!(preview["saved"], false, "{preview:#}");
    assert_eq!(lab.bytes(), was, "a preview saved something");
    args["apply"] = json!(true);
    let saved = lab.write("roof_helper", args);
    assert_eq!(saved["patches"], preview["patches"]);
    assert_ne!(lab.bytes(), was, "apply saved nothing");
    preview
}

/// The value `key` of wall `wall` in a preview's patches.
#[track_caller]
fn patched(answer: &Value, wall: usize, key: &str) -> f64 {
    let all = answer["patches"].as_array().unwrap();
    let one = all.iter().find(|p| p["edge"] == wall);
    num(&one.unwrap_or_else(|| panic!("no patch of wall {wall}: {answer:#}"))["set"][key])
}

/// Catches: `width`, `rafter` or `ridge` dropped or swapped, the overhang
/// added when the width has it already (or left out when not), a preview that
/// saves, an `apply` that saves another pitch or changes another wall.
#[test]
fn the_triangle_helper_saves_the_pitch_of_the_triangle() {
    // Eave 3 m, ridge 6 m: a rise of 3 over a run of 4 (a span of 8), rafter 5.
    let flush = atan_deg(3.0, 4.0);
    near(flush, 36.8699, 1e-4, "3-4-5");
    for (overhang, args, want) in [
        (0.0, json!({ "width": 4, "ridge": 6 }), flush),
        (0.0, json!({ "width": 4, "rafter": 5 }), flush),
        (0.0, json!({ "rafter": 5, "ridge": 6 }), flush),
        // 0.5 m of overhang: the run is 4.5, unless the width has it already.
        (0.5, json!({ "width": 4, "ridge": 6 }), atan_deg(3.0, 4.5)),
        (
            0.5,
            json!({ "width": 4, "ridge": 6, "width_includes_overhang": true }),
            flush,
        ),
    ] {
        let mut lab = house(overhang);
        let before = lab.walls(0);
        let mut call = args.clone();
        call["edge"] = json!(0);
        call["tool"] = json!("triangle");
        let r = helped(&mut lab, call);
        near(patched(&r, 0, "pitch_deg"), want, 1e-4, &args.to_string());
        let after = lab.walls(0);
        near(num(&after[0]["pitch_deg"]), want, 1e-4, &args.to_string());
        assert_eq!(after[1..], before[1..], "{args}: another wall changed");
        assert_eq!(after[0]["eave_height"], before[0]["eave_height"]);
        assert_eq!(after[0]["overhang"], before[0]["overhang"]);
    }
}

/// Catches: a `target` swapped or ignored, only the first of the `steps`
/// taken, `width_includes_overhang` left at its default, the facing wall not
/// saved, the walls moved the wrong way.
#[test]
fn the_parallel_helper_saves_both_walls_for_each_target() {
    let t40 = 40f64.to_radians().tan();
    let ridge = |v: f64| json!([{ "field": "ridge", "value": v }]);
    let run = |overhang: f64, target: &str, steps: Value, more: Value| {
        let mut lab = house(overhang);
        let mut args = json!({ "edge": 0, "tool": "parallel", "target": target, "steps": steps });
        args.as_object_mut()
            .unwrap()
            .extend(more.as_object().unwrap().clone());
        helped(&mut lab, args);
        (lab.walls(0), lab)
    };
    let both = |walls: &[Value], key: &str, a: f64, b: f64| {
        near(num(&walls[0][key]), a, 1e-3, key);
        near(num(&walls[2][key]), b, 1e-3, key);
    };
    // Ridge at 6 m over the middle: 3 up in 4 along on both sides.
    let (w, _) = run(0.0, "pitch", ridge(6.0), json!({}));
    both(&w, "pitch_deg", atan_deg(3.0, 4.0), atan_deg(3.0, 4.0));
    both(&w, "eave_height", 3.0, 3.0);
    // The ridge 3 m from this wall and 5 m from the facing one.
    let steps = json!([{ "field": "width_a", "value": 3 }, { "field": "ridge", "value": 6 }]);
    let (w, _) = run(0.0, "pitch", steps, json!({}));
    both(&w, "pitch_deg", 45.0, atan_deg(3.0, 5.0));
    // 0.5 m of overhang: a width of 3.5 has it (the default) or has it not.
    let width =
        || json!([{ "field": "width_a", "value": 3.5 }, { "field": "ridge", "value": 6.5 }]);
    let (w, _) = run(0.5, "pitch", width(), json!({}));
    both(&w, "pitch_deg", 45.0, atan_deg(3.5, 5.5));
    let (w, _) = run(
        0.5,
        "pitch",
        width(),
        json!({ "width_includes_overhang": false }),
    );
    both(&w, "pitch_deg", atan_deg(3.5, 4.0), atan_deg(3.5, 5.0));
    // Pitch 40 kept, ridge at 7 m: the eaves, the overhangs or the walls follow.
    let (w, _) = run(0.0, "eave", ridge(7.0), json!({}));
    both(&w, "eave_height", 7.0 - 4.0 * t40, 7.0 - 4.0 * t40);
    both(&w, "pitch_deg", 40.0, 40.0);
    let out = 4.0 / t40 - 4.0;
    let (w, _) = run(0.0, "overhang", ridge(7.0), json!({}));
    both(&w, "overhang", out, out);
    let (w, lab) = run(0.0, "position", ridge(7.0), json!({}));
    both(&w, "pitch_deg", 40.0, 40.0);
    let ys: Vec<f64> = lab.job().parts[0].edges.iter().map(|e| e.start.y).collect();
    for (y, want) in ys.iter().zip([-out, -out, 8.0 + out, 8.0 + out]) {
        near(*y, want, 1e-3, "a corner moved outward");
    }
}

/// Catches: `point` read in another order, a `target` ignored.
#[test]
fn the_point_helper_lays_the_plane_through_the_point() {
    // The point lies 3 m inside wall 0 and 3 m above its eave.
    let run = 3.0 / 40f64.to_radians().tan();
    for (target, key, want) in [
        ("pitch", "pitch_deg", 45.0),
        ("eave", "eave_height", 6.0 - 3.0 * 40f64.to_radians().tan()),
        ("overhang", "overhang", run - 3.0),
    ] {
        let mut lab = house(0.0);
        let before = lab.walls(0);
        let args = json!({ "edge": 0, "tool": "point", "target": target, "point": [5, 3, 6] });
        let r = helped(&mut lab, args);
        near(patched(&r, 0, key), want, 1e-3, target);
        let after = lab.walls(0);
        near(num(&after[0][key]), want, 1e-3, target);
        assert_eq!(after[2], before[2], "{target}: the facing wall changed");
    }
    let mut lab = house(0.0);
    let args = json!({ "edge": 0, "tool": "point", "target": "position", "point": [5, 3, 6] });
    helped(&mut lab, args);
    let p = lab.job();
    near(p.parts[0].edges[0].start.y, 3.0 - run, 2e-3, "wall 0");
    near(p.parts[0].edges[2].start.y, 8.0, 1e-9, "wall 2");
}

/// Catches: `point_index` ignored (always the first corner), counted in
/// another list than the one the helper answers with, or never refused.
#[test]
fn the_point_helper_takes_the_roof_corner_of_its_index() {
    let mut lab = house(0.0);
    // Another, taller building, so that the corners are not all of one plane.
    let part = json!({ "name": "B", "points": [[20, 0], [26, 0], [26, 6], [20, 6]],
        "defaults": walls_of(45.0, 5.0, 0.0),
        "edges": [{}, { "gable": true }, {}, { "gable": true }] });
    lab.write("add_part", json!({ "part": part }));
    let ask = json!({ "edge": 0, "tool": "point", "target": "pitch" });
    let listed = lab.read("roof_helper", ask.clone());
    let points = listed["roof_points"].as_array().unwrap().clone();
    assert_eq!(
        points.len(),
        listed["roof_point_kinds"].as_array().unwrap().len()
    );
    let mut pitches = BTreeSet::new();
    for (i, q) in points.iter().enumerate() {
        let mut args = ask.clone();
        args["point_index"] = json!(i);
        let (run, rise) = (num(&q[1]), num(&q[2]) - 3.0);
        if run < 1e-6 || rise < 1e-6 {
            lab.refused("roof_helper", args);
            continue;
        }
        let r = lab.read("roof_helper", args);
        let want = atan_deg(rise, run);
        if r["unchanged"] == true {
            near(want, 40.0, 1e-3, "the plane it has already");
        } else {
            near(patched(&r, 0, "pitch_deg"), want, 1e-3, &q.to_string());
        }
        pitches.insert((want * 100.0).round() as i64);
    }
    // The own ridge (40) and the other's, 8 m high and 3 m in: atan(5 / 3).
    let other = (atan_deg(5.0, 3.0) * 100.0).round() as i64;
    assert!(pitches.contains(&4000) && pitches.contains(&other));
    let mut args = ask;
    args["point_index"] = json!(points.len());
    lab.refused("roof_helper", args.clone());
    let at = points.iter().position(|q| (num(&q[2]) - 8.0).abs() < 1e-6);
    args["point_index"] = json!(at.expect("the other ridge"));
    helped(&mut lab, args);
    near(
        num(&lab.walls(0)[0]["pitch_deg"]),
        atan_deg(5.0, 3.0),
        1e-3,
        "saved",
    );
}

/// Catches: `mode`, `value` or `segments` dropped (the default arc saved for
/// "radius 5 m"), the modes swapped, only one of the two walls saved, the
/// arc's `eave_height` or `overhang` ignored.
#[test]
fn the_round_roof_helper_saves_the_arc_of_its_mode() {
    let (r60, deg60) = (4.0 / 60f64.to_radians().sin(), 120f64.to_radians());
    // (what is asked, eave, overhang, the arc's radius)
    for (args, eave, overhang, radius) in [
        // 45 degrees to each side.
        (json!({}), 3.0, 0.0, 4.0 * 2f64.sqrt()),
        (json!({ "mode": "default" }), 3.0, 0.0, 4.0 * 2f64.sqrt()),
        (json!({ "mode": "radius", "value": 5 }), 3.0, 0.0, 5.0),
        // 3 m of rise over a half chord of 4: (16 + 9) / 6.
        (json!({ "mode": "ridge", "value": 6 }), 3.0, 0.0, 25.0 / 6.0),
        // The length of an arc of 60 degrees to each side.
        (
            json!({ "mode": "length", "value": r60 * deg60 }),
            3.0,
            0.0,
            r60,
        ),
        (
            json!({ "mode": "radius", "value": 5, "eave_height": 3.4, "overhang": 0.5 }),
            3.4,
            0.5,
            5.0,
        ),
    ] {
        for n in [3usize, 5] {
            let what = format!("{args} in {n} segments");
            let mut lab = house(0.0);
            let mut call = args.clone();
            call["edge"] = json!(0);
            call["tool"] = json!("round_roof");
            call["segments"] = json!(n);
            let r = helped(&mut lab, call);
            let chord: f64 = 4.0 + overhang;
            let half = (chord / radius).asin();
            let centre = eave - (radius * radius - chord * chord).sqrt();
            near(num(&r["arc"]["radius"]), radius, 1e-3, &what);
            near(num(&r["arc"]["ridge"]), centre + radius, 1e-3, &what);
            // Segment k leans by the middle of its piece of the arc and starts
            // on the arc.
            let at = |k: usize| half * (1.0 - k as f64 / n as f64);
            let lean = |k: usize| ((at(k) + at(k + 1)) / 2.0).to_degrees();
            let p = lab.job();
            for wall in [0, 2] {
                let e = &p.parts[0].edges[wall];
                near(e.pitch_deg, lean(0), 1e-3, &what);
                near(e.eave_height, eave, 1e-9, &what);
                near(e.overhang, overhang, 1e-9, &what);
                assert_eq!(e.breaks.len(), n - 1, "{what}");
                for (b, k) in e.breaks.iter().zip(1..) {
                    near(b.pitch_deg, lean(k), 1e-3, &what);
                    near(b.height, centre + radius * at(k).cos(), 1e-3, &what);
                }
            }
            // The roof is the polygon of 2 n chords over the 10 m of the house.
            let piece = 2.0 * radius * (half / n as f64 / 2.0).sin();
            let want = 2.0 * n as f64 * piece * 10.0;
            near(lab.area(), want, 0.03, &what);
        }
    }
    // Under half the span there is no arc.
    let mut lab = house(0.0);
    let small =
        json!({ "edge": 0, "tool": "round_roof", "mode": "radius", "value": 3.9, "apply": true });
    lab.refused("roof_helper", small);
}

// ------------------------------------------ TEST-03: values of new walls

/// Every wall of building `part` has these values, and the roof the area of
/// its plan with the overhang over the cosine of the pitch.
#[track_caller]
fn built(lab: &mut Lab, part: usize, pitch: f64, eave: f64, overhang: f64, plan: f64) {
    for (i, e) in lab.walls(part).iter().enumerate() {
        near(num(&e["pitch_deg"]), pitch, 1e-9, &format!("pitch {i}"));
        near(num(&e["eave_height"]), eave, 1e-9, &format!("eave {i}"));
        near(
            num(&e["overhang"]),
            overhang,
            1e-9,
            &format!("overhang {i}"),
        );
    }
    near(
        lab.area(),
        plan / pitch.to_radians().cos(),
        0.011,
        "the roof's area",
    );
}

/// Catches: `eave_height`, `overhang` or `pitch_deg` ignored, so that the
/// building gets the user's defaults (40 degrees, 3 m, 0.5 m).
#[test]
fn a_face_made_a_building_has_the_pitch_eave_and_overhang_asked_for() {
    let mut lab = Lab::new("create_project", json!({ "name": "Face", "parts": [] }));
    lab.write(
        "set_manual",
        json!({ "faces": [{ "points": rect(10.0, 8.0) }] }),
    );
    let args = json!({ "index": 0, "pitch_deg": 28, "eave_height": 4.2, "overhang": 0.3 });
    lab.write("face_to_part", args);
    assert!(lab.job().manual_faces.is_empty(), "the face stays");
    built(&mut lab, 0, 28.0, 4.2, 0.3, 10.6 * 8.6);
}

/// Catches: `overhang`, `eave_height` or `pitch_deg` of a standard shape or
/// of a polygon ignored (the user's defaults saved).
#[test]
fn a_shape_has_the_pitch_eave_and_overhang_asked_for() {
    let empty = || Lab::new("create_project", json!({ "name": "Shape", "parts": [] }));
    let mut lab = empty();
    let args = json!({ "shape": "hip", "length": 9, "width": 6,
                       "pitch_deg": 33, "eave_height": 3.7, "overhang": 0.35 });
    lab.write("add_shape_part", args);
    built(&mut lab, 0, 33.0, 3.7, 0.35, 9.7 * 6.7);

    // A regular hexagon: its area is 2 sqrt(3) a^2, a from the middle to a side.
    let mut lab = empty();
    let args = json!({ "shape": "regular_polygon", "sides": 6, "side": 4,
                       "pitch_deg": 52, "eave_height": 2.6, "overhang": 0.25 });
    lab.write("add_shape_part", args);
    let a = 4.0 * 3f64.sqrt() / 2.0 + 0.25;
    built(&mut lab, 0, 52.0, 2.6, 0.25, 2.0 * 3f64.sqrt() * a * a);
}

// ------------------------------------------------ TEST-02: dimensions

/// A PDF of one A4 page with `content` (points, y up).
fn pdf(content: &str) -> Vec<u8> {
    let page = format!(
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {} {}] /Contents 4 0 R /Resources << >> >>",
        210.0 * MM,
        297.0 * MM
    );
    let stream = format!(
        "<< /Length {} >>\nstream\n{content}\nendstream",
        content.len()
    );
    let mut out = String::from("%PDF-1.4\n");
    let mut xref = String::from("xref\n0 5\n0000000000 65535 f \n");
    for (i, o) in [
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        &page,
        &stream,
    ]
    .iter()
    .enumerate()
    {
        xref += &format!("{:010} 00000 n \n", out.len());
        out += &format!("{} 0 obj\n{o}\nendobj\n", i + 1);
    }
    let at = out.len();
    out += &format!("{xref}trailer\n<< /Size 5 /Root 1 0 R >>\nstartxref\n{at}\n%%EOF\n");
    out.into_bytes()
}

const MM: f64 = 72.0 / 25.4;

/// A line of `width` mm from `a` to `b`, sheet mm (y down).
fn stroke(width: f64, a: [f64; 2], b: [f64; 2]) -> String {
    let [ax, ay, bx, by] = [a[0], 297.0 - a[1], b[0], 297.0 - b[1]].map(|v| v * MM);
    format!("{} w {ax} {ay} m {bx} {by} l S ", width * MM)
}

/// The wall along y = 60 from x = 20 to 120.
fn wall() -> String {
    stroke(0.7, [20.0, 60.0], [120.0, 60.0])
}

/// The wall with a chain above it: extension lines of 4 mm, 1 mm off the wall,
/// at x = 20, 50 and 120, each with a slash on the dimension line (y = 56).
fn wall_with_dimensions() -> String {
    let mut c = wall() + &stroke(0.18, [18.0, 56.0], [122.0, 56.0]);
    for x in [20.0, 50.0, 120.0] {
        c += &stroke(0.18, [x, 55.0], [x, 59.0]);
        c += &stroke(0.35, [x - 1.0, 57.0], [x + 1.0, 55.0]);
    }
    c
}

/// Catches: `drawing_dimensions` that always answers an empty list, a
/// `real_mm` divided by the scale (or in metres), a sum in place of the parts,
/// `min_length_mm` or `region` ignored, and walls told as dimensions.
#[test]
fn the_dimensions_of_a_drawing_have_their_drawn_and_real_lengths() {
    let mut lab = Lab {
        s: server(),
        id: String::new(),
    };
    let dir = lab.s.store.dir.clone();
    let put = |name: &str, content: &str| {
        let path = dir.join(name);
        std::fs::write(&path, pdf(content)).unwrap();
        path.display().to_string()
    };
    let (sheet, bare) = (
        put("dims.pdf", &wall_with_dimensions()),
        put("bare.pdf", &wall()),
    );
    let mut ask = |path: &str, more: Value| {
        let mut args = more;
        args["path"] = json!(path);
        lab.read("drawing_dimensions", args)["chains"].clone()
    };
    let lengths = |chain: &Value, key: &str| -> Vec<f64> {
        let all = chain["dimensions"].as_array().unwrap();
        all.iter().map(|d| num(&d[key]).round()).collect()
    };

    let plain = ask(&sheet, json!({}));
    assert_eq!(plain.as_array().unwrap().len(), 1, "{plain:#}");
    let c = &plain[0];
    near(num(&c["sheet_mm"]), 100.0, 0.05, "the chain");
    assert_eq!(lengths(c, "sheet_mm"), [30.0, 70.0]);
    near(
        num(&c["dimensions"][0]["sheet_mm"]),
        30.0,
        0.05,
        "the first",
    );
    near(num(&c["dimensions"][0]["mid"][0]), 35.0, 0.05, "its middle");
    near(num(&c["dimensions"][0]["mid"][1]), 56.0, 0.05, "its middle");
    assert!(!plain.to_string().contains("real_mm"), "{plain:#}");

    let scaled = ask(&sheet, json!({ "scale": 50 }));
    near(num(&scaled[0]["real_mm"]), 5000.0, 2.0, "the chain at 1:50");
    near(num(&scaled[0]["sheet_mm"]), 100.0, 0.05, "the chain");
    for (d, want) in [(0, 1500.0), (1, 3500.0)] {
        let real = num(&scaled[0]["dimensions"][d]["real_mm"]);
        near(real, want, 2.0, "a dimension at 1:50");
    }

    let long = ask(&sheet, json!({ "min_length_mm": 40 }));
    assert_eq!(lengths(&long[0], "sheet_mm"), [70.0]);
    let below = json!({ "region": [0, 100, 200, 100] });
    assert_eq!(ask(&sheet, below), json!([]));
    assert_eq!(ask(&bare, json!({ "scale": 50 })), json!([]));
}

// ------------------------------------------ TEST-10: overlay and inbox

/// The parts of a tool's answer as a client gets it, and whether it failed.
fn content(s: &mut Server, tool: &str, args: Value) -> (Vec<Value>, bool) {
    let request = json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call",
                          "params": { "name": tool, "arguments": args } });
    let r = s.handle(&request).unwrap()["result"].clone();
    (
        r["content"].as_array().unwrap().clone(),
        r["isError"] == true,
    )
}

/// Catches: `view_drawing` that ignores its `overlay`, draws it mirrored, at
/// another scale or off its origin, or gives the plain page for a job without
/// a roof.
#[test]
fn view_drawing_draws_the_roof_of_the_overlay_or_refuses_it() {
    let hip = Lab::part(rect(10.0, 8.0), walls_of(40.0, 3.0, 0.0), json!([]));
    let mut lab = hip;
    let path = lab.s.store.dir.join("plan.pdf");
    std::fs::write(&path, pdf(&wall())).unwrap();
    let region = json!([10, 30, 120, 100]);
    let view = |overlay: Option<Value>| {
        let mut args = json!({ "path": path.display().to_string(), "region": region });
        if let Some(o) = overlay {
            args["overlay"] = o;
        }
        args
    };
    let over = |id: &str| json!({ "id": id, "scale": 100, "origin": [20, 117] });
    let id = lab.id.clone();
    let (plain, failed) = content(&mut lab.s, "view_drawing", view(None));
    assert!(!failed && plain[0]["type"] == "image", "the plain page");
    let (drawn, failed) = content(&mut lab.s, "view_drawing", view(Some(over(&id))));
    assert!(!failed, "{drawn:?}");
    assert_eq!(drawn[0]["type"], "image");
    assert_eq!(drawn[0]["mimeType"], "image/png");
    assert_ne!(drawn[0]["data"], plain[0]["data"], "no roof is drawn");
    // 10 x 8 m at 1:100 is 100 x 80 mm, up from the origin (y runs down).
    let info: Value = serde_json::from_str(drawn[1]["text"].as_str().unwrap()).unwrap();
    let extent = info["overlay"]["roof_extent_mm"].as_array().unwrap();
    for (got, want) in extent.iter().zip([20.0, 37.0, 100.0, 80.0]) {
        near(num(got), want, 0.11, "roof_extent_mm");
    }
    assert_eq!(extent.len(), 4);
    assert_eq!(info["overlay"]["faces"], 4, "{info:#}");

    // A job without a building: a refusal and no picture.
    let empty = lab.make("create_project", json!({ "name": "Empty", "parts": [] }));
    let (said, failed) = content(&mut lab.s, "view_drawing", view(Some(over(&empty))));
    assert!(failed, "{said:?}");
    assert!(said.iter().all(|c| c["type"] == "text"), "a picture too");
    let text = said[0]["text"].as_str().unwrap();
    assert!(text.starts_with("no_roof_to_draw: "), "{text}");
}

/// A scratch folder with the settings in it (`TECTORA_CONFIG_DIR`); the
/// caller holds SETTINGS_FILE.
struct Scratch(PathBuf);

impl Scratch {
    fn new(tag: &str) -> Scratch {
        let name = format!("tectora-mcp-p8-{tag}-{}-{}", now_ms(), std::process::id());
        let base = std::env::temp_dir().join(name);
        std::fs::create_dir_all(base.join("cfg")).unwrap();
        // SAFETY: every test that reads or writes the settings holds SETTINGS_FILE.
        unsafe { std::env::set_var("TECTORA_CONFIG_DIR", base.join("cfg")) };
        Scratch(base)
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn set_time(path: &Path, ms: u64) {
    let f = std::fs::File::options().write(true).open(path).unwrap();
    f.set_modified(UNIX_EPOCH + Duration::from_millis(ms))
        .unwrap();
}

/// Catches: `list_drawings` that misses the folders in the inbox, lists what
/// is no PDF, or gives the oldest first.
#[test]
fn list_drawings_lists_the_inbox_and_its_folders_newest_first() {
    let _settings = SETTINGS_FILE.lock().unwrap_or_else(|e| e.into_inner());
    let base = Scratch::new("inbox");
    let inbox = base.0.join("inbox");
    std::fs::create_dir_all(inbox.join("Novak/2026")).unwrap();
    tectora_core::settings::Settings::update(|s| {
        s.patched(&json!({ "drawings_dir": inbox.to_string_lossy() }))
    })
    .unwrap();
    let mut lab = Lab {
        s: server(),
        id: String::new(),
    };
    let mut names = || {
        let r = lab.read("list_drawings", json!({}));
        assert_eq!(r["drawings_dir"], json!(inbox.display().to_string()));
        let files = r["files"].as_array().unwrap().clone();
        let one = |f: &Value| {
            let name = f["name"].as_str().unwrap().to_string();
            let folder = f["folder"].as_str().unwrap().replace('\\', "/");
            assert!(Path::new(f["path"].as_str().unwrap()).is_file(), "{f}");
            (folder, name)
        };
        files.iter().map(one).collect::<Vec<_>>()
    };
    let put = |rel: &str, day: u64| {
        std::fs::write(inbox.join(rel), pdf("")).unwrap();
        set_time(&inbox.join(rel), 1_770_000_000_000 + day * 86_400_000);
    };
    let file = |folder: &str, name: &str| (folder.to_string(), name.to_string());
    std::fs::write(inbox.join("notes.txt"), "no drawing").unwrap();
    assert_eq!(names(), []);
    put("Novak/roof.pdf", 2);
    assert_eq!(names(), [file("Novak", "roof.pdf")]);
    // Neither the order of the names nor of the folders is that of the times.
    put("a.pdf", 1);
    put("Novak/2026/Section.PDF", 3);
    let all = [
        file("Novak/2026", "Section.PDF"),
        file("Novak", "roof.pdf"),
        file("", "a.pdf"),
    ];
    assert_eq!(names(), all);
}

// ------------------------------------------ TEST-11: roof_continues

fn codes(v: &Value) -> BTreeMap<String, f64> {
    let all = v.as_object().into_iter().flatten();
    all.filter_map(|(k, v)| Some((k.clone(), v.as_f64()?)))
        .collect()
}

/// Puts the flag on `walls`: counted and uncounted lengths together are the
/// lengths without it, code by code, and no area changes. Returns the
/// uncounted lengths.
#[track_caller]
fn flagged(lab: &mut Lab, walls: &[usize]) -> BTreeMap<String, f64> {
    let before = lab.calc()["total"].clone();
    assert!(before.get("uncounted_lines_m").is_none(), "{before:#}");
    let one = |i: &usize| json!({ "index": i, "roof_continues": true });
    let changes: Vec<Value> = walls.iter().map(one).collect();
    lab.write("update_edges", json!({ "changes": changes }));
    let after = lab.calc()["total"].clone();
    let (was, now) = (
        codes(&before["lines_by_dacad_code_m"]),
        codes(&after["lines_by_dacad_code_m"]),
    );
    let apart = codes(&after["uncounted_lines_m"]["codes"]);
    assert!(!apart.is_empty(), "nothing is left out: {after:#}");
    let every: BTreeSet<&String> = was.keys().chain(now.keys()).chain(apart.keys()).collect();
    for c in every {
        let of = |m: &BTreeMap<String, f64>| m.get(c).copied().unwrap_or(0.0);
        near(of(&now) + of(&apart), of(&was), 0.0101, c);
    }
    let sum: f64 = apart.values().sum();
    near(
        num(&after["uncounted_lines_m"]["total"]),
        sum,
        0.0101,
        "sum",
    );
    assert_eq!(after["roof_area_m2"], before["roof_area_m2"]);
    apart
}

#[track_caller]
fn lengths(got: &BTreeMap<String, f64>, want: &[(&str, f64)]) {
    let names: Vec<&str> = got.keys().map(String::as_str).collect();
    let expected: Vec<&str> = want.iter().map(|w| w.0).collect();
    assert_eq!(names, expected, "{got:?}");
    for (code, l) in want {
        near(got[*code], *l, 0.0101, code);
    }
}

/// Catches: the top edge of a shed (P) counted although the roof goes on past
/// it, or left out without being told.
#[test]
fn the_top_edge_of_a_shed_past_which_the_roof_goes_on_is_given_apart() {
    let args = json!({ "name": "Shed", "type": "shed", "length": 10, "width": 6,
                       "pitch_deg": 20, "eave_height": 3, "overhang": 0 });
    let mut lab = Lab::new("create_standard_roof", args);
    // The shed rises from wall 0 to wall 2, its 10 m long top edge.
    lengths(&flagged(&mut lab, &[2]), &[("P", 10.0)]);
}

/// The house with its east gable in two walls that meet at `y`.
fn two_halves(y: f64, overhangs: [f64; 2]) -> Lab {
    let gable = |o: f64| json!({ "gable": true, "overhang": o });
    let points = json!([[0, 0], [10, 0], [10, y], [10, 8], [0, 8]]);
    let edges = json!([
        {}, gable(overhangs[0]), gable(overhangs[1]), {}, { "gable": true }
    ]);
    Lab::part(points, walls_of(40.0, 3.0, 0.0), edges)
}

/// Catches: the step between two continuing walls counted, or left out where
/// only one of them continues.
#[test]
fn the_step_between_two_continuing_walls_is_left_out_with_their_verges() {
    let verge = 4.0 / 40f64.to_radians().cos();
    // The step lies at y = 3, under the ridge, 0.5 m long and level.
    let mut lab = two_halves(3.0, [0.0, 0.5]);
    let apart = flagged(&mut lab, &[1, 2]);
    lengths(&apart, &[("OL", verge), ("OR", verge), ("T", 0.5)]);
    let mut lab = two_halves(3.0, [0.0, 0.5]);
    let one = flagged(&mut lab, &[1]);
    let part = 3.0 / 40f64.to_radians().cos();
    assert!(!one.contains_key("T"), "{one:?}");
    near(one.values().sum(), part, 0.0101, "the south half alone");
}

/// Catches: the edge a roof opening cuts, also one on the wall's own line,
/// left out as if the roof went on past it, and the verge beside it counted.
#[test]
fn an_opening_on_the_continuing_edge_stays_counted() {
    // (overhang, the hole's west and east side): inside with a side on the
    // roof's edge, and in the overhang, whose cut edge is the wall's line.
    for (over, west, east) in [(0.0, 9.0, 10.0), (0.5, 10.0, 10.5)] {
        let mut lab = house(over);
        // From y = 1 to 2, under the ridge.
        let hole = json!({ "corners": [[west, 1], [east, 1], [east, 2], [west, 2]] });
        lab.write("set_openings", json!({ "roof_openings": [hole] }));
        let (verge, side) = ((4.0 + over) / COS40, 1.0 / COS40);
        let apart = flagged(&mut lab, &[1]);
        lengths(&apart, &[("OL", verge), ("OR", verge - side)]);
        // Counted: the west verges, and of the hole its west side, a top edge
        // below it (P) and an eave above it (T).
        let now = codes(&lab.calc()["total"]["lines_by_dacad_code_m"]);
        let want = [
            ("F", 10.0 + 2.0 * over),
            ("OL", verge),
            ("OR", verge + side),
            ("P", east - west),
            ("T", 2.0 * (10.0 + 2.0 * over) + east - west),
        ];
        lengths(&now, &want);
    }
}

const COS40: f64 = 0.766_044_443_118_978;

// ------------------------------------------ TEST-13: the deciding sentences

/// `text` holds the whole sentence, whatever its line breaks.
#[track_caller]
fn says(what: &str, text: &str, sentence: &str) {
    let flat = text.split_whitespace().collect::<Vec<_>>().join(" ");
    assert!(
        flat.contains(sentence),
        "{what} does not say `{sentence}`: {flat}"
    );
}

/// The one notice `kind` of an answer.
#[track_caller]
fn notice(answer: &Value, kind: &str) -> Value {
    let all = answer["warnings"].as_array().into_iter().flatten();
    let told: Vec<&Value> = all.filter(|w| w["kind"] == kind).collect();
    assert_eq!(told.len(), 1, "{kind}: {:#}", answer["warnings"]);
    told[0].clone()
}

/// Catches: `initialize` that gives buildings as one way among others, or
/// `set_manual` as enough (single words stood in both).
#[test]
fn the_server_says_in_whole_sentences_how_a_roof_is_modelled() {
    let request = json!({ "jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {} });
    let answer = server().handle(&request).unwrap();
    let text = answer["result"]["instructions"].as_str().unwrap();
    says(
        "initialize",
        text,
        "Call tectora_guide first, with no argument",
    );
    says(
        "initialize",
        text,
        "A roof is always modelled as buildings: wall outlines with a roof definition per wall (create_project, add_part), also when the drawing is a roof plan that shows only roof faces; hand-drawn faces and lines (set_manual) calculate no roof and give no 3D model, and are only for additions the model cannot express.",
    );

    let d = description("set_manual");
    let first = "Add lines and faces drawn by hand to a roof that is modelled as buildings: this tool calculates no roof and gives no 3D model, and it is not the way to enter a roof from a drawing";
    assert!(d.starts_with(first), "{d}");
    says(
        "set_manual",
        &d,
        "a job of hand-drawn faces without a building gets the notice `manual_only`.",
    );
    says(
        "set_manual",
        &d,
        "A line counts with its own `material`, tiles by default: give the lines around a face of another covering that face's `material`, or they are told as `manual_line_material`.",
    );

    // Of view_drawing itself, not of any tool.
    let all = schemas();
    let overlay = &all["view_drawing"]["properties"]["overlay"]["description"];
    says(
        "view_drawing's overlay",
        overlay.as_str().unwrap(),
        "Refused with `no_roof_to_draw` on a job without a building or its walls (hand-drawn faces are not drawn).",
    );
}

/// Catches: `calc` of a job of faces alone without the notice, a notice that
/// says a roof is calculated or that such a job is fine, a line of another
/// covering than its face not told, and the delete of the last building that
/// leaves only faces without a word.
#[test]
fn a_job_of_hand_drawn_faces_is_told_what_it_lacks() {
    let mut lab = Lab::new("create_project", json!({ "name": "F", "parts": [] }));
    let drawn = json!({
        "faces": [{ "points": rect(6.0, 4.0), "pitch_deg": 10, "material": 2 }],
        "lines": [{ "a": [0, 0, 0], "b": [6, 0, 0], "code": "T" }],
    });
    lab.write("set_manual", drawn);
    let calc = lab.calc();
    let only = notice(&calc, "manual_only");
    assert_eq!((&only["value"], &only["face"]), (&json!(1.0), &json!(0)));
    let text = only["message"].as_str().unwrap();
    says(
        "manual_only",
        text,
        "The hand-drawn faces calculate no roof and give no 3D model: they only add their area",
    );
    says(
        "manual_only",
        text,
        "To model the roof, build its walls: create_project or add_part with the outline and a roof definition per wall, or face_to_part for a footprint traced as a face",
    );
    says(
        "manual_only",
        text,
        "Keep it so only when the user asked for a flat take-off of areas, and tell the user",
    );
    // 24 m2 at 10 degrees, and nothing that was not drawn.
    let total = &calc["total"];
    let area = 24.0 / 10f64.to_radians().cos();
    near(num(&total["roof_area_m2"]), area, 0.011, "the face");
    lengths(&codes(&total["lines_by_dacad_code_m"]), &[("T", 6.0)]);

    let line = notice(&calc, "manual_line_material");
    assert_eq!(line["lines"], json!([0]), "{line}");
    assert_eq!(line["materials"], json!([1, 2]), "{line}");
    says(
        "manual_line_material",
        line["message"].as_str().unwrap(),
        "run along the outline of hand-drawn face 0 (material 2) but count with material 1: a line counts with its own `material`, not its face's.",
    );

    // The overlay: what is missing and what to do.
    let args = json!({ "id": lab.id, "scale": 100, "origin": [50, 200] });
    let Err(e) = lab.s.roof_overlay(&args) else {
        panic!("an overlay without a roof");
    };
    assert!(e.starts_with("no_roof_to_draw: "), "{e}");
    says(
        "the refusal",
        &e,
        "this job has no building, so there is no calculated roof to draw over the drawing; hand-drawn faces and lines are not drawn in the overlay. Build the walls first (create_project or add_part; face_to_part for a traced footprint)",
    );

    // A building beside the face takes the notice away; its delete brings it back.
    let part = json!({ "name": "B", "points": [[20, 0], [30, 0], [30, 8], [20, 8]],
                       "defaults": walls_of(40.0, 3.0, 0.0) });
    lab.write("add_part", json!({ "part": part }));
    let kinds = lab.calc()["warnings"].to_string();
    assert!(!kinds.contains("manual_only"), "{kinds}");
    let gone = json!({ "items": [{ "kind": "part", "index": 0 }] });
    notice(&lab.write("delete_items", gone), "manual_only");
}

// ------------------------------------------ TEST-14: the library search

/// Catches: a filter whose name the wrapper does not know (every job is
/// listed), bounds that leave out the value itself, `modified_to` that ends
/// at midnight before the day, `desc` and `limit` ignored.
#[test]
fn list_projects_filters_by_area_and_day_and_sorts_and_limits() {
    let mut lab = Lab {
        s: server(),
        id: String::new(),
    };
    // Flat plans of 20, 50, 100 and 200 m2 at 60 degrees: twice as much roof.
    // 10 March 2026 and the 10th of the next months, noon UTC.
    let noon = 1_773_144_000_000u64;
    for (i, (name, l, w)) in [
        ("Beta", 10.0, 5.0),
        ("Delta", 20.0, 10.0),
        ("Alfa", 5.0, 4.0),
        ("Gama", 10.0, 10.0),
    ]
    .iter()
    .enumerate()
    {
        let args = json!({ "name": name, "type": "hip", "length": l, "width": w,
                           "pitch_deg": 60, "eave_height": 3, "overhang": 0 });
        lab.id = lab.make("create_standard_roof", args);
        set_time(&lab.file(), noon + [0, 31, 61, 92][i] * 86_400_000);
    }
    lab.id.clear();
    let mut names = |args: Value| -> Vec<String> {
        let r = lab.read("list_projects", args);
        let all = r["projects"].as_array().unwrap();
        let one = |p: &Value| p["name"].as_str().unwrap().to_string();
        all.iter().map(one).collect()
    };
    // Changed on 10 March, 10 April, 10 May and 10 June.
    assert_eq!(names(json!({})), ["Gama", "Alfa", "Delta", "Beta"]);
    assert_eq!(names(json!({ "min_area": 150 })), ["Gama", "Delta"]);
    assert_eq!(names(json!({ "max_area": 150 })), ["Alfa", "Beta"]);
    let both = json!({ "min_area": 90, "max_area": 210 });
    assert_eq!(names(both), ["Gama", "Beta"]);
    let from = json!({ "modified_from": "2026-05-10" });
    assert_eq!(names(from), ["Gama", "Alfa"]);
    let to = json!({ "modified_to": "2026-04-10" });
    assert_eq!(names(to), ["Delta", "Beta"]);
    let days = json!({ "modified_from": "2026-04-10", "modified_to": "2026-05-10" });
    assert_eq!(names(days), ["Alfa", "Delta"]);
    let none = json!({ "modified_from": "2026-04-11", "modified_to": "2026-05-09" });
    assert_eq!(names(none), [""; 0]);
    let area = json!({ "sort": "area" });
    assert_eq!(names(area), ["Delta", "Gama", "Beta", "Alfa"]);
    let up = json!({ "sort": "area", "desc": false });
    assert_eq!(names(up), ["Alfa", "Beta", "Gama", "Delta"]);
    let down = json!({ "sort": "name", "desc": true, "limit": 3 });
    assert_eq!(names(down), ["Gama", "Delta", "Beta"]);
    assert_eq!(names(json!({ "desc": false, "limit": 1 })), ["Beta"]);
}

// ---------------------------- TEST-08, TEST-12: names of arguments in texts

/// The property names and enum values of a schema, at any depth.
fn words_of(v: &Value, out: &mut BTreeSet<String>) {
    match v {
        Value::Object(m) => {
            if let Some(Value::Object(p)) = m.get("properties") {
                out.extend(p.keys().cloned());
            }
            if let Some(Value::Array(e)) = m.get("enum") {
                out.extend(e.iter().filter_map(|x| x.as_str().map(String::from)));
            }
            m.values().for_each(|x| words_of(x, out));
        }
        Value::Array(a) => a.iter().for_each(|x| words_of(x, out)),
        _ => {}
    }
}

fn is_name(w: &str) -> bool {
    let ok = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_';
    w.starts_with(|c: char| c.is_ascii_lowercase()) && w.chars().all(ok)
}

/// Names with an underscore in the notes of the parity list that are no
/// arguments: fields of answers, codes, and the app's or the core's own names.
const PARITY_OTHER_NAMES: &str = "
    settings_error load_warnings removed_with_parts removed_with_dormer
    removed_with_dormers stays_without_building lines_off_roof last_check
    default_arc min_radius input_notices stored_area_m2 result_differs
    stored_result findings_open drawing_not_read_here overhang_left_out
    walls_near_line layer_left_out dormer_beside_building dormer_without_roof
    dormer_end_above_roof dormer_above_roof check_status check_written
    check_wall_rules towers_removed_by ends_for_code face_corners dormer_shape
    dormer_kind_eave put_in_place_of dormer_angle dormer_front_pitch
    chimney_top host_wall_after carry_dormer item_geometry object_counts
    tectora_core";

/// Catches: an argument renamed in (or never offered by) the tool the parity
/// list names for it, while the list still says that an AI reaches it so.
#[test]
fn the_arguments_the_parity_list_names_are_in_the_tools_schemas() {
    let text = std::fs::read_to_string(root().join("docs/ui-mcp-parity.json")).unwrap();
    let list: Value = serde_json::from_str(&text).unwrap();
    let schemas = schemas();
    let other: BTreeSet<&str> = PARITY_OTHER_NAMES.split_whitespace().collect();
    let words = |tool: &str| {
        let mut out = BTreeSet::new();
        words_of(&schemas[tool], &mut out);
        out
    };
    let note = |e: &Value| e["note"].as_str().unwrap_or("").to_string();
    let split = |note: &str| -> Vec<String> {
        let all = note.split(|c: char| !(c.is_ascii_alphanumeric() || c == '_'));
        all.map(String::from).collect()
    };
    let (mut bad, mut entries, mut arguments) = (Vec::new(), 0, 0);
    for section in ["tauri_commands", "ui"] {
        for (name, e) in list[section].as_object().unwrap() {
            let Some(named) = e["mcp"].as_array() else {
                continue;
            };
            entries += 1;
            let mut known = BTreeSet::new();
            for t in named.iter().map(|t| t.as_str().unwrap()) {
                match schemas.get(t) {
                    Some(_) => known.extend(words(t)),
                    None => bad.push(format!("{name}: no tool `{t}`")),
                }
            }
            for w in split(&note(e)) {
                if !w.contains('_') || schemas.contains_key(&w) || other.contains(w.as_str()) {
                    continue;
                }
                arguments += 1;
                if !known.contains(&w) {
                    bad.push(format!("{name}: no argument `{w}` in {named:?}"));
                }
            }
        }
    }
    assert!(bad.is_empty(), "{bad:#?}");
    assert!(entries > 100 && arguments >= 9, "{entries} {arguments}");
    // The entries that stand on one argument, also of one plain word.
    for (section, name, tool, args) in [
        (
            "tauri_commands",
            "replace_part",
            "add_shape_part",
            "replace_part",
        ),
        (
            "tauri_commands",
            "item_geometry",
            "add_shape_part",
            "replace_part at",
        ),
        ("tauri_commands", "offset_wall", "edit_walls", "shift_wall"),
        ("tauri_commands", "tower_preset", "set_tower", "preset"),
        (
            "tauri_commands",
            "roof_helper_context",
            "roof_helper",
            "tool context",
        ),
        (
            "tauri_commands",
            "round_arc",
            "roof_helper",
            "tool round_roof",
        ),
        (
            "ui",
            "lib/RoundRoofForm.svelte",
            "roof_helper",
            "eave_height overhang",
        ),
        ("ui", "lib/dormershape.ts", "update_dormer", "kind"),
    ] {
        let e = &list[section][name];
        assert!(
            e["mcp"].as_array().unwrap().contains(&json!(tool)),
            "{name}: {e}"
        );
        let said = split(&note(e));
        for a in args.split(' ') {
            assert!(said.iter().any(|w| w == a), "{name} no longer names `{a}`");
            assert!(words(tool).contains(a), "`{tool}` has no `{a}` ({name})");
        }
    }
}

/// Names the skills quote in one sentence with a tool that are no arguments
/// of it: codes, notices and fields of its answer, or (`topic`) an argument
/// of the tool the sentence before names.
const SKILL_OTHER_NAMES: &str = "
    above_roof cannot_check check_open checklist copy_of cycle deducted_m2
    dormer_not_calculated doubled_line error fix_rounds_used incomplete
    input_notices line_groups_m line_length_negative lines_by_material_m
    manual_line_material merged_planes missing_evidence new_walls next
    not_covered not_started on_dormer not_tried not_yours note object_off_roof
    objects_note ok other placements readings removed_with_parts
    removed_with_parts_note review_unread roof_defaults roof_plan sending
    steep_pitch topic tower_base_below_roof tower_eave_below_roof
    tower_roof_blocked towers uncounted_lines_m unusual_size
    unusual_tower_size warnings not_used file_truncated order_turned";

/// Catches: a skill that tells the AI to pass an argument to a tool that does
/// not take it (a tool's argument renamed, or named with the wrong tool).
#[test]
fn the_arguments_the_skills_name_beside_a_tool_are_that_tools() {
    let schemas = schemas();
    let other: BTreeSet<&str> = SKILL_OTHER_NAMES.split_whitespace().collect();
    // The names that are neither, and how many are arguments.
    let scan = |text: &str| {
        let (mut bad, mut arguments) = (Vec::new(), 0);
        let flat = text.split_whitespace().collect::<Vec<_>>().join(" ");
        for sentence in flat.split(". ") {
            let quoted = || sentence.split('`').skip(1).step_by(2);
            let named: Vec<&str> = quoted().filter(|q| schemas.contains_key(*q)).collect();
            let mut known = BTreeSet::new();
            named
                .iter()
                .for_each(|t| words_of(&schemas[*t], &mut known));
            for q in quoted().filter(|_| !named.is_empty()) {
                // `mode`, or with its value as in `role: checker`.
                let w = q.split(':').next().unwrap();
                if !is_name(w) || schemas.contains_key(w) {
                } else if known.contains(w) {
                    arguments += 1;
                } else if !other.contains(w) {
                    bad.push(format!("`{w}` is no argument of {named:?}: {sentence}"));
                }
            }
        }
        (bad, arguments)
    };
    for (skill, least) in [("tectora-roof", 45), ("tectora-roof-check", 9)] {
        let path = root().join(format!("integrations/skills/{skill}/SKILL.md"));
        let (bad, arguments) = scan(&std::fs::read_to_string(path).unwrap());
        assert!(bad.is_empty(), "{skill}: {bad:#?}");
        assert!(arguments >= least, "{skill}: only {arguments} read");
    }
    // The scan can fail: an argument of another tool.
    assert_eq!(
        scan("Call `calc` with `replace_part`. Then `x`.").0.len(),
        1
    );
}

/// The names the code itself writes: a string that is one name (`"steep_pitch"`,
/// a code, a key of an answer), one that starts with a name and a colon
/// (`"check_open: …"`) or ends with a name in parentheses, a public field and a
/// variant of an enum (serde writes both as names). Names that only stand in a
/// sentence, such as a tool's description, and in tests are none of them, so a
/// renamed code is missed here though every text still has the old name.
fn names_the_code_gives(dir: &Path, out: &mut BTreeSet<String>) {
    for e in std::fs::read_dir(dir).unwrap() {
        let path = e.unwrap().path();
        let file = path.file_name().unwrap().to_string_lossy().into_owned();
        if path.is_dir() {
            if file != "tests" {
                names_the_code_gives(&path, out);
            }
            continue;
        }
        if !file.ends_with(".rs") || file.ends_with("tests.rs") {
            continue;
        }
        let text = std::fs::read_to_string(&path).unwrap();
        let code = text.split("#[cfg(test)]").next().unwrap();
        for line in code.lines().map(str::trim_start) {
            if !line.starts_with("//") {
                names_in(line, out);
            }
        }
    }
}

fn names_in(line: &str, out: &mut BTreeSet<String>) {
    let end = |t: &str| t.find(|c: char| !(c.is_ascii_alphanumeric() || c == '_'));
    for (at, c) in line.char_indices().filter(|(_, c)| matches!(c, '"' | '(')) {
        let rest = &line[at + 1..];
        let (name, then) = rest.split_at(end(rest).unwrap_or(rest.len()));
        let whole = if c == '"' {
            then.starts_with('"') || then.starts_with(": ")
        } else {
            then.starts_with(")\"")
        };
        if whole && is_name(name) {
            out.insert(name.to_string());
        }
    }
    let public = line
        .strip_prefix("pub(crate) ")
        .or(line.strip_prefix("pub "));
    let word = public.unwrap_or(line);
    let (word, then) = word.split_at(end(word).unwrap_or(word.len()));
    if public.is_some() && then.starts_with(": ") {
        out.insert(word.to_string());
    }
    let variant = then.is_empty() || [",", "(", " {"].iter().any(|t| then.starts_with(t));
    if public.is_none() && variant && word.starts_with(|c: char| c.is_ascii_uppercase()) {
        let mut name = String::new();
        for c in word.chars() {
            if c.is_ascii_uppercase() && !name.is_empty() {
                name.push('_');
            }
            name.push(c.to_ascii_lowercase());
        }
        out.insert(name);
    }
}

fn given_names() -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    for krate in std::fs::read_dir(root().join("crates")).unwrap() {
        let src = krate.unwrap().path().join("src");
        if src.is_dir() {
            names_the_code_gives(&src, &mut out);
        }
    }
    out
}

/// Catches: a tool, code or field misspelled in a skill also where no other
/// tool stands in its sentence (`check_rooof`), and one the code renamed while
/// the skill and the tools' descriptions keep the old name.
#[test]
fn every_name_a_skill_quotes_alone_is_a_tool_an_argument_or_given_by_the_code() {
    let schemas = schemas();
    let mut known = given_names();
    known.extend(schemas.keys().cloned());
    schemas.values().for_each(|s| words_of(s, &mut known));
    let scan = |text: &str| {
        let (mut bad, mut read) = (Vec::new(), 0);
        for quoted in text.split('`').skip(1).step_by(2) {
            // `mode`, `role: checker`, `shaft.roof_failed`.
            let name = quoted.split(':').next().unwrap();
            for w in name.split('.').filter(|w| is_name(w)) {
                read += 1;
                if !known.contains(w) {
                    bad.push(w.to_string());
                }
            }
        }
        (bad, read)
    };
    for (skill, least) in [("tectora-roof", 250), ("tectora-roof-check", 50)] {
        let path = root().join(format!("integrations/skills/{skill}/SKILL.md"));
        let (bad, read) = scan(&std::fs::read_to_string(path).unwrap());
        assert!(bad.is_empty(), "{skill} names what nothing gives: {bad:?}");
        assert!(read >= least, "{skill}: only {read} names read");
    }
    // The scan can fail: the name alone in its sentence.
    assert_eq!(
        scan("Then run `check_rooof` on the job.").0,
        ["check_rooof"]
    );
}

/// Catches: a code or a field of an answer that the code renamed or dropped
/// while the list of names above, which excuses it in the skills, keeps it.
#[test]
fn the_other_names_of_the_skills_are_given_by_the_code() {
    let given = given_names();
    let schemas = schemas();
    let argument = |w: &str| {
        let mut words = BTreeSet::new();
        schemas.values().for_each(|s| words_of(s, &mut words));
        words.contains(w)
    };
    let gone: Vec<&str> = (SKILL_OTHER_NAMES.split_whitespace())
        .filter(|w| !given.contains(*w) && !argument(w))
        .collect();
    assert!(gone.is_empty(), "nothing gives {gone:?}");
    // What only a description or a test says is not given.
    let mut of_text = BTreeSet::new();
    names_in(
        "\"description\": \"Gives `steep_pitch` (a code) and `x`.\",",
        &mut of_text,
    );
    assert_eq!(of_text, BTreeSet::from(["description".to_string()]));
}

// ------------------------------------------ TEST-16: values of a wrong type

/// Arguments that take a value of a type their schema does not allow, as
/// `tool argument`: findings, each named in the hunt's report. None today.
const KNOWN_ACCEPTED: &[&str] = &[];

fn types_of(schema: &Value) -> Vec<String> {
    match &schema["type"] {
        Value::String(t) => vec![t.clone()],
        Value::Array(ts) => ts.iter().map(|t| t.as_str().unwrap().into()).collect(),
        _ => Vec::new(),
    }
}

/// A value of the right shape for `schema`: only what it requires.
fn sample(key: &str, schema: &Value, id: &str) -> Value {
    if let Some(options) = schema["enum"].as_array() {
        return options[0].clone();
    }
    match types_of(schema)
        .iter()
        .find(|t| *t != "null")
        .unwrap()
        .as_str()
    {
        "string" => json!(if key == "id" { id } else { "s" }),
        "integer" | "number" => json!(schema["minimum"].as_i64().unwrap_or(0)),
        "boolean" => json!(true),
        "array" => {
            let n = schema["minItems"].as_u64().unwrap_or(1).max(1);
            let one = sample("", &schema["items"], id);
            json!(vec![one; n as usize])
        }
        _ => {
            let mut out = json!({});
            for k in schema["required"].as_array().into_iter().flatten() {
                let k = k.as_str().unwrap();
                out[k] = sample(k, &schema["properties"][k], id);
            }
            out
        }
    }
}

/// `(where, value)`: `sample`, with a value of a wrong type at one place, for
/// every place of the schema: once a plain value and once a list or an object.
fn wrong(key: &str, schema: &Value, id: &str, out: &mut Vec<(String, Value)>, top: bool) {
    let types = types_of(schema);
    let of = |name: &str| types.iter().any(|t| t == name);
    if !top {
        assert!(!types.is_empty(), "`{key}` has no type in its schema");
        let number = of("number") || of("integer");
        let mut places = Vec::new();
        for (fits, v) in [
            (of("string"), json!("text")),
            (number, json!(7)),
            (of("boolean"), json!(true)),
            (of("array"), json!([[["text"]]])),
            (of("object"), json!({ "weird": 1 })),
        ] {
            if !fits {
                places.push((String::new(), v));
            }
        }
        // The simplest and the most complex one: each call costs its time.
        out.push(places.swap_remove(0));
        out.extend(places.pop());
    }
    let mut inner = Vec::new();
    if of("array") {
        wrong("", &schema["items"], id, &mut inner, false);
        for (path, v) in inner {
            let mut all = sample(key, schema, id);
            all[0] = v;
            out.push((format!("[]{path}"), all));
        }
    } else if of("object") {
        for (k, s) in schema["properties"].as_object().into_iter().flatten() {
            wrong(k, s, id, &mut inner, false);
            for (path, v) in inner.drain(..) {
                let mut all = sample(key, schema, id);
                all[k] = v;
                out.push((format!(".{k}{path}"), all));
            }
        }
    }
}

/// Catches: a tool that takes a value of another JSON type than its schema
/// says, reads it as left out or as a default, saves something, or stops the
/// server. Every tool of `tools/list` and every argument at any depth, with
/// a plain value and with a list or an object. The settings, the library and the report outbox are
/// scratch folders, so no tool is left out. The calls of a check get an open
/// one, of another library: its clock file changes with each of them.
#[test]
fn every_argument_of_every_tool_refuses_a_value_of_another_type() {
    let _settings = SETTINGS_FILE.lock().unwrap_or_else(|e| e.into_inner());
    let base = Scratch::new("types");
    let mut lab = house(0.0);
    let id = lab.id.clone();
    let mut checked = house(0.0);
    let started = checked.write("start_check", json!({ "mode": "other_chat" }));
    let open = started["check_id"].as_str().unwrap().to_string();
    let checked_was = checked.bytes();
    lab.s.outbox = tectora_core::outbox::Outbox::at(&base.0.join("reports"));
    // Every file of the library and the outbox and the settings, but the app's
    // live state, which reads write too. What else is in the settings' folder
    // (the log, the install id) a test beside this one may write.
    let files = |lab: &Lab| {
        let mut out = BTreeMap::new();
        let mut open = vec![lab.s.store.dir.clone(), base.0.clone()];
        while let Some(dir) = open.pop() {
            for e in std::fs::read_dir(dir).unwrap() {
                let path = e.unwrap().path();
                if path.is_dir() {
                    open.push(path);
                } else {
                    let what = std::fs::read(&path).unwrap();
                    out.insert(path, what);
                }
            }
        }
        out.retain(|p, _| {
            let name = p.to_string_lossy().replace('\\', "/");
            let settings = name.ends_with("/cfg/settings.json");
            (settings || !name.contains("/cfg/")) && !name.contains("live")
        });
        out
    };
    let was = files(&lab);
    assert!(was.contains_key(&lab.file()));
    let (mut calls, mut arguments, mut accepted) = (0, 0, BTreeSet::new());
    let mut unclear = BTreeSet::new();
    for (tool, schema) in schemas() {
        let mut bad = Vec::new();
        wrong("", &schema, &id, &mut bad, true);
        arguments += schema["properties"].as_object().unwrap().len();
        let of_check = tool == "report_finding" || tool == "finish_check";
        for (at, mut args) in bad {
            calls += 1;
            let at = at.trim_start_matches('.');
            if of_check && args["check_id"] == "s" {
                args["check_id"] = json!(open);
            }
            let s = if of_check { &mut checked.s } else { &mut lab.s };
            let (said, failed) = content(s, &tool, args);
            if !failed {
                accepted.insert(format!("{tool} {at}"));
            }
            // It is this argument that is refused, not another one.
            let key = at.split(['.', '[']).next().unwrap();
            let text = said[0]["text"].as_str().unwrap_or("");
            if failed && !text.contains(key) {
                unclear.insert(format!("{tool} {at}: {text}"));
            }
        }
        // The server answers the next call, and nothing was written.
        let (said, failed) = content(&mut lab.s, "get_project", json!({ "id": id }));
        assert!(!failed, "after {tool}: {said:?}");
        let now = files(&lab);
        let names: Vec<_> = now.keys().filter(|k| now.get(*k) != was.get(*k)).collect();
        assert!(names.is_empty(), "{tool} wrote {names:?}");
        assert_eq!(now.len(), was.len(), "{tool} removed a file");
    }
    // The check is open as it was, without a finding.
    let check = checked.read("get_check", json!({}));
    assert_eq!(check["state"], "open", "{check:#}");
    assert_eq!(check["findings"], json!([]), "{check:#}");
    assert_eq!(checked.bytes(), checked_was);
    let known: BTreeSet<String> = KNOWN_ACCEPTED.iter().map(|s| s.to_string()).collect();
    assert_eq!(accepted, known, "accepted with a value of another type");
    assert!(unclear.is_empty(), "{unclear:#?}");
    assert!(arguments > 350 && calls > 900, "{arguments} {calls}");
}

// --------------------- TEST-04, TEST-05: sequences of valid edits of objects

/// SplitMix64, as the edit fuzzer's: the same sequence on every platform.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
    fn below(&mut self, n: usize) -> usize {
        (self.next() % n.max(1) as u64) as usize
    }
    /// In centimetres, as typed.
    fn range(&mut self, lo: f64, hi: f64) -> f64 {
        let unit = (self.next() >> 11) as f64 / (1u64 << 53) as f64;
        ((lo + (hi - lo) * unit) * 100.0).round() / 100.0
    }
    fn pick<T: Clone>(&mut self, items: &[T]) -> T {
        items[self.below(items.len())].clone()
    }
}

/// The writes the edit fuzzer never gets accepted, and those it leaves out.
const OBJECT_AND_JOB_WRITES: [&str; 12] = [
    "add_dormer",
    "set_tower",
    "face_to_part",
    "place_item",
    "transform_items",
    "update_dormer",
    "update_opening",
    "update_job",
    "store_result",
    "restore_offer_result",
    "clear_roof",
    "set_evidence",
];

/// Input problems a write may add: the edit fuzzer's own list.
const PROBLEMS_A_WRITE_MAY_ADD: &[&str] = &["walls_overlap"];

/// A house of 14 x 10 m with a chimney, a roof window, an opening and a dormer.
fn furnished(way: usize) -> Lab {
    let mut lab = if way.is_multiple_of(2) {
        let args = json!({ "name": "Sequence", "type": "gable", "length": 14, "width": 10,
                           "pitch_deg": 40, "eave_height": 3, "overhang": 0.5 });
        Lab::new("create_standard_roof", args)
    } else {
        Lab::part(rect(14.0, 10.0), walls_of(40.0, 3.0, 0.5), json!([]))
    };
    for (kind, x, y) in [
        ("chimney", 9.0, 7.0),
        ("roof_opening", 5.0, 7.0),
        ("window", 9.0, 2.0),
    ] {
        lab.write("add_object", json!({ "kind": kind, "x": x, "y": y }));
    }
    let dormer = json!({ "kind": "gable", "start": [4.5, 1], "width": 2, "pitch_deg": 40 });
    lab.write("add_dormer", dormer);
    lab
}

/// What `tool` needs in the job before it can be called.
fn prepare(rng: &mut Rng, lab: &mut Lab, tool: &str) {
    let p = lab.job();
    if tool == "face_to_part" && p.manual_faces.is_empty() {
        let x = 20.0 + 14.0 * p.parts.len() as f64;
        let (w, d) = (rng.range(4.0, 10.0), rng.range(4.0, 10.0));
        let face = json!([[x, 0], [x + w, 0], [x + w, d], [x, d]]);
        lab.write("set_manual", json!({ "faces": [{ "points": face }] }));
    }
    if tool == "restore_offer_result" {
        // As if an older version had stored the offer 2 m2 off and the app
        // had recalculated it on opening.
        lab.write("update_job", json!({ "status": "offer" }));
        lab.write("store_result", json!({}));
        let mut p = lab.job();
        let r = p.result_snapshot.as_mut().unwrap();
        r.engine_version = "0.0.1".into();
        r.roof_area += 2.0;
        std::fs::write(lab.file(), p.to_json().unwrap()).unwrap();
        let store = &lab.s.store;
        let origins = store.activity_dir().join(format!("{}.result.json", lab.id));
        let text = std::fs::read_to_string(&origins).unwrap();
        let old = text.replace(tectora_core::snapshot::ENGINE_VERSION, "0.0.1");
        std::fs::write(&origins, old).unwrap();
        store.mark_reviewed(&lab.id, now_ms() + 1000).unwrap();
        store.refresh_entry(&lab.id).unwrap().expect("recalculated");
    }
}

/// A valid call of `tool` for the job as it is: an object it has, moved or
/// changed a little.
fn valid_args(rng: &mut Rng, lab: &mut Lab, tool: &str) -> Value {
    let p = lab.job();
    let count = |kind: &str| match kind {
        "chimney" => p.chimneys.len(),
        "roof_opening" => p.roof_openings.len(),
        "window" => p.windows.len(),
        _ => p.dormers.len(),
    };
    let some = |rng: &mut Rng, kinds: &[&'static str]| {
        let kind = rng.pick(kinds);
        (kind, rng.below(count(kind)))
    };
    match tool {
        "face_to_part" => json!({ "index": rng.below(p.manual_faces.len()),
            "pitch_deg": rng.range(15.0, 60.0), "eave_height": rng.range(2.0, 6.0),
            "overhang": rng.range(0.0, 1.0) }),
        "place_item" => {
            let (kind, i) = some(rng, &["chimney", "roof_opening", "window", "dormer"]);
            let at =
                lab.read("get_project", json!({}))["placements"][format!("{kind}s")][i].clone();
            let near_by = |rng: &mut Rng, key: &str| {
                (at[key].as_f64().unwrap_or(1.0) + rng.range(-0.6, 0.6)).max(0.0)
            };
            let mut args = json!({ "kind": kind, "index": i });
            let side = rng.pick(&["from_left", "from_right"]);
            for key in rng.pick(&[vec!["from_eave"], vec![side], vec!["from_eave", side]]) {
                args[key] = json!(near_by(rng, key));
            }
            args
        }
        "transform_items" => {
            let op = rng.pick(&["move", "move", "rotate"]);
            let turned: &[&'static str] = &["chimney", "roof_opening"];
            let all: &[&'static str] = &["chimney", "roof_opening", "window", "dormer"];
            let (kind, i) = some(rng, if op == "rotate" { turned } else { all });
            let mut args = json!({ "items": [{ "kind": kind, "index": i }], "op": op });
            if op == "rotate" {
                args["deg"] = json!(rng.range(-30.0, 30.0));
            } else if rng.below(5) == 0 {
                args["dx"] = json!(rng.pick(&[-3.0, 3.0]));
                args["copies"] = json!(1);
            } else {
                args["dx"] = json!(rng.range(-0.5, 0.5));
                args["dy"] = json!(rng.range(-0.3, 0.3));
                args["follow_roof"] = json!(rng.below(4) != 0);
            }
            args
        }
        "update_dormer" => {
            let mut args = json!({ "index": rng.below(p.dormers.len()) });
            match rng.below(5) {
                0 => args["width"] = json!(rng.range(1.4, 2.4)),
                1 => args["pitch_deg"] = json!(rng.range(25.0, 50.0)),
                2 => args["wall_height"] = json!(rng.range(0.6, 1.4)),
                3 => args["overhang"] = json!(rng.range(0.0, 0.3)),
                _ => {
                    let kinds = ["gable", "hip", "half_hip", "shed", "trapezoid", "pointed"];
                    args["kind"] = json!(rng.pick(&kinds));
                }
            }
            args
        }
        "update_opening" => {
            let (kind, i) = some(rng, &["chimney", "roof_opening", "window"]);
            let mut args = json!({ "kind": kind, "index": i });
            args["width"] = json!(rng.range(0.4, 1.2));
            match (kind, rng.below(3)) {
                (_, 0) => {}
                ("window", _) => args["height"] = json!(rng.range(0.6, 1.4)),
                (_, 1) => args["depth"] = json!(rng.range(0.4, 1.2)),
                _ => args["rotation_deg"] = json!(rng.range(0.0, 90.0)),
            }
            args
        }
        "add_dormer" => {
            let kinds = [
                "gable",
                "hip",
                "half_hip",
                "shed",
                "trapezoid",
                "pointed",
                "round",
            ];
            // The front on the south slope, looking down it.
            let start = [rng.range(0.5, 12.0), rng.range(0.3, 2.5)];
            let mut args = json!({ "kind": rng.pick(&kinds), "start": start,
                                   "width": rng.range(0.8, 1.6) });
            match rng.below(4) {
                0 => args["wall_height"] = json!(rng.range(0.5, 1.2)),
                1 => args["pitch_deg"] = json!(rng.range(25.0, 50.0)),
                2 => args["overhang"] = json!(rng.range(0.0, 0.3)),
                _ => {}
            }
            args
        }
        "set_tower" => {
            let presets = ["pyramid", "octagon", "cone", "helm", "onion", "baroque"];
            if p.towers.is_empty() || rng.below(3) == 0 {
                let center = [rng.range(1.0, 13.0), rng.range(1.0, 9.0)];
                return json!({ "center": center, "width": rng.range(0.8, 1.6),
                               "base_height": rng.range(8.0, 11.0), "preset": rng.pick(&presets) });
            }
            let mut args = json!({ "index": rng.below(p.towers.len()) });
            match rng.below(5) {
                0 => args["width"] = json!(rng.range(0.8, 1.6)),
                1 => args["base_height"] = json!(rng.range(8.0, 11.0)),
                2 => args["rotation_deg"] = json!(rng.range(0.0, 90.0)),
                3 => args["preset"] = json!(rng.pick(&presets)),
                _ => {
                    args["tiers"] = json!([{ "rise": rng.range(0.5, 3.0), "top_width": 0.4 },
                                           { "rise": 1, "top_width": 0 }]);
                }
            }
            args
        }
        "update_job" => match rng.below(3) {
            0 => json!({ "status": rng.pick(&["draft", "offer", "ordered", "done"]) }),
            1 => json!({ "number": format!("P8-{}", rng.below(1000)) }),
            _ => json!({ "notes": format!("Note {}", rng.below(1000)), "customer": "Novak" }),
        },
        "set_evidence" => {
            let value = rng.range(5.0, 300.0);
            json!({ "sheets": [{ "file": "plan.pdf", "role": "roof_plan", "scale": 100,
                                 "origin_sheet_mm": [20, 117] }],
                    "readings": [{ "kind": "roof_area", "value": value, "sheet": 0 },
                                 { "kind": "pitch", "part": 0, "wall": 0, "value": 40 }] })
        }
        _ => json!({}),
    }
}

fn problem_counts(p: &Project) -> BTreeMap<String, usize> {
    let mut out = BTreeMap::new();
    for problem in p.problems() {
        *out.entry(problem.code.to_string()).or_insert(0) += 1;
    }
    out
}

/// The buildings `calc` gives no roof.
fn without_roof(calc: &Value) -> usize {
    let parts = calc["parts"].as_array().into_iter().flatten();
    parts.filter(|p| !p["error"].is_null()).count()
}

/// A job file and its `calc`, so that no job is calculated twice.
type Known = (Vec<u8>, Value);

/// Makes the call and holds it to the rules of the edit fuzzer; whether it
/// changed the job.
fn step(lab: &mut Lab, known: &mut Known, tool: &str, args: Value) -> Result<bool, String> {
    let (before, bytes) = (lab.job(), lab.bytes());
    if known.0 != bytes {
        *known = (bytes.clone(), lab.calc());
    }
    let was = known.1.clone();
    let mut call = args;
    call["summary"] = json!("s");
    let answer = match lab.try_call(tool, call) {
        Ok(answer) => answer,
        Err(e) if e.starts_with("roof calculation failed") || e.starts_with("internal") => {
            return Err(format!("panicked: {e}"));
        }
        Err(e) if lab.bytes() != bytes => {
            return Err(format!("refused ({e}) but the job changed"));
        }
        Err(e) => {
            println!("{tool}: {}", e.chars().take(150).collect::<String>());
            return Ok(false);
        }
    };
    let after = lab.job();
    if after == before {
        return Ok(false);
    }
    if let Err(e) = tectora_core::edit::check_written(Some(&before), &after) {
        return Err(format!(
            "the editor refuses to save it: {} {}",
            e.code, e.detail
        ));
    }
    let (old, new) = (problem_counts(&before), problem_counts(&after));
    for (code, n) in &new {
        let allowed = PROBLEMS_A_WRITE_MAY_ADD.contains(&code.as_str());
        if !allowed && n > old.get(code).unwrap_or(&0) {
            return Err(format!("added the input problem {code}"));
        }
    }
    after
        .check_limits()
        .map_err(|e| format!("over the limits: {e}"))?;
    let now = lab.calc();
    if without_roof(&now) > without_roof(&was) {
        return Err(format!(
            "a building has no roof any more: {:#}",
            now["parts"]
        ));
    }
    // The figures of the answer are the job's own.
    if let Some(q) = answer
        .get("quantities")
        .or(answer["saved"].get("quantities"))
        && q["roof_area_m2"] != now["total"]["roof_area_m2"]
    {
        return Err(format!("answers {q}, calc {}", now["total"]));
    }
    // What is no roof input moves no figure.
    let job_only = [
        "update_job",
        "store_result",
        "restore_offer_result",
        "set_evidence",
    ];
    if job_only.contains(&tool) && now["total"] != was["total"] {
        return Err(format!(
            "changed the roof: {} {}",
            was["total"], now["total"]
        ));
    }
    *known = (lab.bytes(), now);
    Ok(true)
}

/// Catches: a valid edit of an object, of a hand-drawn face or of the job's
/// data that saves what the editor refuses, adds an input problem, takes a
/// building's roof away, answers other figures than `calc`, or a refusal that
/// saves; and these tools refusing (nearly) everything, which hid them from
/// the edit fuzzer.
#[test]
fn valid_edits_of_objects_and_job_data_keep_the_write_rules() {
    let mut taken: BTreeMap<&str, (usize, usize)> = BTreeMap::new();
    for case in 0..10u64 {
        let mut rng = Rng(0x7EC7_0FA8 ^ case.wrapping_mul(0xA24B_AED4_963E_E407));
        let mut lab = furnished(case as usize);
        let mut done: Vec<Value> = Vec::new();
        let mut known = Known::default();
        for _ in 0..2 {
            let mut left = OBJECT_AND_JOB_WRITES.to_vec();
            while !left.is_empty() {
                let tool = left.remove(rng.below(left.len()));
                prepare(&mut rng, &mut lab, tool);
                let args = valid_args(&mut rng, &mut lab, tool);
                done.push(json!({ "tool": tool, "args": args }));
                let before = lab.job();
                let changed = step(&mut lab, &mut known, tool, args)
                    .unwrap_or_else(|why| panic!("case {case}: {tool} {why}\n{}", json!(done)));
                let n = taken.entry(tool).or_default();
                *n = (n.0 + usize::from(changed), n.1 + 1);
                if tool == "clear_roof" {
                    // An empty canvas, and the whole roof back.
                    let p = lab.job();
                    assert!(p.parts.is_empty() && p.dormers.is_empty() && p.chimneys.is_empty());
                    lab.write("revert_last_change", json!({}));
                    assert_eq!(lab.job(), before, "case {case}: {}", json!(done));
                }
            }
        }
    }
    println!("{taken:?}");
    for tool in OBJECT_AND_JOB_WRITES {
        let (ok, all) = taken[tool];
        assert!(all >= 20, "{tool}: {all} steps");
        assert!(ok * 10 >= all * 3, "{tool}: only {ok} of {all} accepted");
    }
}
