//! Round 2 of hunt 2026-12-31-whole-mcp, package draw.

use std::path::{Path, PathBuf};

use serde_json::{Value, json};
use tectora_core::settings::Settings;

use super::SETTINGS_FILE;
use super::check::{hip_job, pdf};
use super::session::{call, cleanup, refused, server};
use crate::Server;

type Line = ([f64; 2], [f64; 2]);

/// `lines`, all of one pen, as an A4 sheet in the jobs folder; its path.
fn sheet(s: &Server, name: &str, lines: &[Line]) -> String {
    let path = s.store.dir.join(name);
    std::fs::write(&path, pdf(lines)).unwrap();
    path.display().to_string()
}

/// The published description of tool `name`, its arguments' included.
fn described(name: &str) -> String {
    let tools = crate::tools::tools();
    let t = (tools.as_array().unwrap().iter()).find(|t| t["name"] == name);
    t.unwrap_or_else(|| panic!("{name}")).to_string()
}

fn dimensions(s: &mut Server, path: &str) -> Value {
    call(
        s,
        "drawing_dimensions",
        json!({ "path": path, "scale": 100 }),
    )
}

fn note(r: &Value) -> &str {
    r["note"].as_str().unwrap_or_else(|| panic!("{r:#}"))
}

/// The real lengths of every chain, top to bottom.
fn real(r: &Value) -> Vec<Vec<f64>> {
    let list = |v: &Value| v.as_array().unwrap().clone();
    (list(&r["chains"]).iter())
        .map(|c| {
            (list(&c["dimensions"]).iter())
                .map(|d| d["real_mm"].as_f64().unwrap())
                .collect()
        })
        .collect()
}

/// A dimension line over 60 to 160 mm at `y`, its extension lines from
/// `below` mm under it to `above` mm over it.
fn dimension(y: f64, above: f64, below: f64) -> Vec<Line> {
    let mark = |x: f64| ([x, y - above], [x, y + below]);
    vec![([60.0, y], [160.0, y]), mark(60.0), mark(160.0)]
}

/// CODE-001: with five and more dimension lines over one another no chain
/// was found, or the mark they share was lost.
#[test]
fn stacked_dimensions_are_all_listed() {
    let mut s = server();
    let stack = |widen: f64| -> Vec<Line> {
        (0..5)
            .flat_map(|i| {
                let (y, out) = (100.0 - 7.0 * i as f64, widen * i as f64);
                let (a, b) = (60.0 - out, 160.0 + out);
                let mark = |x: f64| ([x, y - 1.0], [x, y + 3.5]);
                [([a, y], [b, y]), mark(a), mark(100.0), mark(b)]
            })
            .collect()
    };
    let same = sheet(&s, "b.pdf", &stack(0.0));
    let r = dimensions(&mut s, &same);
    assert_eq!(real(&r), vec![vec![4000.0, 6000.0]; 5], "{r:#}");
    let wider = sheet(&s, "e.pdf", &stack(2.0));
    let r = dimensions(&mut s, &wider);
    let want: Vec<Vec<f64>> = (0..5)
        .rev()
        .map(|i| vec![4000.0 + 200.0 * i as f64, 6000.0 + 200.0 * i as f64])
        .collect();
    assert_eq!(real(&r), want, "{r:#}");
    cleanup(&s);
}

/// CODE-002: this dimension was dropped as the side of a box.
#[test]
fn a_dimension_that_can_be_a_box_side_is_listed_and_named() {
    let mut s = server();
    let mut lines = dimension(85.0, 0.0, 15.0);
    lines.push(([60.0, 100.0], [160.0, 100.0]));
    let path = sheet(&s, "a.pdf", &lines);
    let r = dimensions(&mut s, &path);
    assert_eq!(real(&r)[0], [10000.0], "{r:#}");
    assert_eq!(r["chains"][0]["possible_box_side"], true, "{r:#}");
    assert!(note(&r).contains("`possible_box_side`"), "{r:#}");
    let path = sheet(&s, "a2.pdf", &dimension(85.0, 1.5, 15.0));
    let r = dimensions(&mut s, &path);
    assert!(r["chains"][0].get("possible_box_side").is_none(), "{r:#}");
    assert!(!note(&r).contains("possible_box_side"), "{r:#}");
    assert!(described("drawing_dimensions").contains("`possible_box_side: true`"));
    cleanup(&s);
}

/// R2-D4: seven of nine dimensions were left out without a word.
#[test]
fn dimensions_left_out_beside_a_found_one_are_told() {
    let mut s = server();
    let mut lines = dimension(85.0, 2.0, 2.0);
    let path = sheet(&s, "one.pdf", &lines);
    let r = dimensions(&mut s, &path);
    assert!(!note(&r).contains("not listed"), "nothing left out: {r:#}");
    for y in [150.0, 200.0] {
        // Extension lines that stop 2 mm short of the line.
        lines.extend(dimension(y, -2.0, 5.0));
    }
    let path = sheet(&s, "mix.pdf", &lines);
    let r = dimensions(&mut s, &path);
    assert_eq!(real(&r), [[10000.0]], "{r:#}");
    assert!(
        note(&r).contains("2 more dimension-like lines have fewer than two marks"),
        "{r:#}"
    );
    assert!(note(&r).contains("measure_drawing"), "{r:#}");
    let d = described("drawing_dimensions");
    assert!(!d.contains("Every dimension chain"), "{d}");
    assert!(d.contains("`note` says how many"), "{d}");
    cleanup(&s);
}

/// R2-D3: a wall and its extension line in one pen came as one line without
/// a word.
#[test]
fn a_line_that_runs_on_over_a_corner_names_it() {
    let mut s = server();
    let path = sheet(
        &s,
        "pen.pdf",
        &[
            ([60.0, 100.0], [60.0, 180.0]),
            ([60.0, 100.0], [160.0, 100.0]),
            ([60.0, 100.0], [60.0, 90.0]),
        ],
    );
    let args = json!({ "path": path, "region": [0, 0, 210, 297] });
    let r = call(&mut s, "drawing_lines", args);
    let lines = r["lines"].as_array().unwrap();
    assert_eq!(lines[1]["length_mm"], 90.0, "{r:#}");
    assert_eq!(lines[1]["joined_over"], json!([[60.0, 100.0]]), "{r:#}");
    assert!(lines[0].get("joined_over").is_none(), "{r:#}");
    let d = described("drawing_lines");
    assert!(!d.contains("their exact ends"), "{d}");
    assert!(
        d.contains("`joined_over` names the points where it may really end"),
        "{d}"
    );
    // A line cut at many crossings keeps the answer short and says so.
    let mut cut: Vec<Line> = (0..40)
        .map(|i| 20.0 + 4.0 * i as f64)
        .map(|x| ([x, 50.0], [x + 4.0, 50.0]))
        .collect();
    cut.extend((1..40).map(|i| {
        let x = 20.0 + 4.0 * i as f64;
        ([x, 45.0], [x, 55.0])
    }));
    let path = sheet(&s, "cut.pdf", &cut);
    let args = json!({ "path": path, "region": [0, 0, 210, 297], "limit": 1 });
    let r = call(&mut s, "drawing_lines", args);
    let l = &r["lines"][0];
    assert_eq!(l["length_mm"], 160.0, "{r:#}");
    assert_eq!(l["joined_over"].as_array().unwrap().len(), 20, "{r:#}");
    assert_eq!(l["joined_over_total"], 39, "{r:#}");
    cleanup(&s);
}

/// RES-17: a narrow crop has a shorter edge under 200 px, as the texts of
/// `max_px` and `dpi` now say.
#[test]
fn the_image_limits_say_when_the_shorter_edge_is_smaller() {
    let mut s = server();
    let path = sheet(&s, "a.pdf", &dimension(85.0, 2.0, 2.0));
    let args = json!({ "path": path, "region": [100, 80, 1, 200], "grid": false });
    let r = call(&mut s, "view_drawing", args).to_string();
    let edge = |px: &str| r.split_whitespace().collect::<String>().contains(px);
    assert!(edge("4096]") || edge("4096\\n]"), "{r}");
    let d = described("view_drawing");
    let says = "unless the longer edge would pass 4096 px; then the shorter edge may be smaller";
    assert_eq!(d.matches(says).count(), 2, "{d}");
    cleanup(&s);
}

/// R2-D6: the picture was made with a roof 1e13 mm wide on the sheet.
#[test]
fn an_overlay_scale_that_fits_no_sheet_is_refused() {
    let mut s = server();
    let id = hip_job(&mut s);
    let path = sheet(&s, "a.pdf", &dimension(85.0, 2.0, 2.0));
    let args = |scale: f64| json!({ "path": path, "overlay": { "id": id, "scale": scale, "origin": [60, 200] } });
    for scale in [1e-9, 0.001] {
        let e = refused(&mut s, "view_drawing", args(scale));
        assert!(e.contains(" is too small"), "{e}");
        assert!(e.contains("e.g. 50 for 1:50"), "{e}");
    }
    call(&mut s, "view_drawing", args(100.0));
    cleanup(&s);
}

/// R2-D7: 1e300 was refused with the largest number of a type.
#[test]
fn a_limit_above_the_largest_counts_as_the_largest() {
    let mut s = server();
    let path = sheet(&s, "a.pdf", &dimension(85.0, 2.0, 2.0));
    for n in [json!(1e300), json!(u64::MAX), json!(1e20)] {
        let args = json!({ "path": path, "region": [0, 0, 210, 297], "limit": n, "text_limit": n });
        let r = call(&mut s, "drawing_lines", args);
        assert_eq!(r["lines"].as_array().unwrap().len(), 3, "{n}: {r:#}");
        call(
            &mut s,
            "view_drawing",
            json!({ "path": path, "region": [50, 80, 20, 20], "max_px": n }),
        );
    }
    for key in ["limit", "max_px"] {
        let tool = ["drawing_lines", "view_drawing"][usize::from(key == "max_px")];
        let mut args = json!({ "path": path, "region": [0, 0, 210, 297] });
        args[key] = json!(2000.5);
        let e = refused(&mut s, tool, args.clone());
        assert!(e.contains("must be a whole number, not 2000.5"), "{e}");
        args[key] = json!(-1e300);
        let e = refused(&mut s, tool, args);
        assert!(e.contains("must be a whole number from 0"), "{e}");
    }
    cleanup(&s);
}

/// A scratch inbox in the settings; the caller holds [`SETTINGS_FILE`].
struct Scratch(PathBuf);

impl Scratch {
    fn new(tag: &str) -> Scratch {
        let name = format!(
            "tectora-mcp-r2-draw-{tag}-{}-{}",
            tectora_core::store::now_ms(),
            std::process::id()
        );
        let base = std::env::temp_dir().join(name);
        std::fs::create_dir_all(base.join("inbox")).unwrap();
        // SAFETY: every test that reads or writes the settings holds SETTINGS_FILE.
        unsafe { std::env::set_var("TECTORA_CONFIG_DIR", base.join("cfg")) };
        Settings::update_over_damaged(&base, |s| {
            s.patched(&json!({ "projects_dir": base.join("lib").to_string_lossy(),
                "drawings_dir": base.join("inbox").to_string_lossy() }))
        })
        .unwrap();
        Scratch(base)
    }

    fn inbox(&self) -> PathBuf {
        self.0.join("inbox")
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn listed() -> Value {
    crate::tools::drawings::list_drawings().unwrap()
}

/// R2-D8: with nothing but PDFs in folders too deep the promised `inbox`
/// was missing.
#[test]
fn an_inbox_with_pdfs_only_too_deep_says_that_nothing_is_listed() {
    let _settings = SETTINGS_FILE.lock().unwrap_or_else(|e| e.into_inner());
    let base = Scratch::new("deep");
    let deep = base.inbox().join("a/b/c/d");
    std::fs::create_dir_all(&deep).unwrap();
    std::fs::write(deep.join("four.pdf"), b"x").unwrap();
    let r = listed();
    assert_eq!(r["files"], json!([]), "{r:#}");
    assert_eq!(r["inbox"], "nothing_listed", "{r:#}");
    assert_eq!(r["skipped_deeper"], 1, "{r:#}");
    std::fs::write(base.inbox().join("a/b/c/three.pdf"), b"x").unwrap();
    assert!(listed().get("inbox").is_none());
    assert!(described("list_drawings").contains("`nothing_listed`"));
}

/// R2-D8: links were left out and the inbox was called empty.
#[cfg(unix)]
#[test]
fn links_in_the_inbox_are_told() {
    use std::os::unix::fs::symlink;
    let _settings = SETTINGS_FILE.lock().unwrap_or_else(|e| e.into_inner());
    let base = Scratch::new("links");
    let (inbox, other) = (base.inbox(), base.0.join("other"));
    std::fs::create_dir_all(&other).unwrap();
    std::fs::write(other.join("plan.pdf"), b"x").unwrap();
    std::fs::write(other.join("notes.txt"), b"x").unwrap();
    let link = |to: &Path, name: &str| symlink(to, inbox.join(name)).unwrap();
    link(&other.join("notes.txt"), "notes.txt");
    assert_eq!(listed()["inbox"], "empty", "a link to no drawing");
    link(&other.join("plan.pdf"), "plan.pdf");
    link(&other, "folder");
    link(&other.join("gone.pdf"), "gone.pdf");
    let r = listed();
    assert_eq!(r["files"], json!([]), "{r:#}");
    assert_eq!(r["skipped_links"], 3, "{r:#}");
    assert_eq!(r["inbox"], "nothing_listed", "{r:#}");
    assert!(note(&r).contains("Links in the inbox"), "{r:#}");
    std::fs::write(inbox.join("a.pdf"), b"x").unwrap();
    let r = listed();
    assert_eq!(r["files"].as_array().unwrap().len(), 1);
    assert_eq!(r["skipped_links"], 3, "{r:#}");
    assert!(r.get("inbox").is_none(), "{r:#}");
    assert!(described("list_drawings").contains("`skipped_links`"));
}

/// A wall in section is left out as the side of a box, and the note says so.
#[test]
fn the_note_counts_the_box_sides_left_out() {
    let search = tectora_drawing::DimensionSearch {
        box_sides: 2,
        ..Default::default()
    };
    let told = crate::tools::drawings::left_out(&search, &[]);
    assert!(told.contains("2 lines are sides of closed boxes"), "{told}");
    let none = crate::tools::drawings::left_out(&Default::default(), &[]);
    assert_eq!(none, "");
}
