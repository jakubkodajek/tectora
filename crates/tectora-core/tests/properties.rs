//! Property-based tests of the roof engine.
//!
//! These check invariants of every roof: the engine never panics, its output is finite, closed-form roofs have their textbook
//! quantities, and the result does not depend on how the same roof is
//! entered (start vertex, orientation, position, rotation, mirroring).
//! DACAD's captured results are compared in `dacad_cases.rs`.

use std::collections::BTreeMap;
use std::f64::consts::PI;
use std::panic::{AssertUnwindSafe, catch_unwind};

mod support;

use proptest::prelude::*;
use tectora_core::calc::generate_project;
use tectora_core::geom::{Point2, signed_area};
use tectora_core::roof::RoofGeometry;
use tectora_core::{Chimney, EdgeDef, Project, RoofPart, RoofWindow};

fn edge(start: Point2, pitch_deg: f64, eave_height: f64, overhang: f64) -> EdgeDef {
    EdgeDef {
        start,
        pitch_deg,
        eave_height,
        overhang,
        half_hip: None,
        breaks: Vec::new(),
        priority: 0,
        direction_rad: None,
        clad: false,
        source: None,
        material: tectora_core::model::DEFAULT_MATERIAL,
    }
}

fn project(edges: Vec<EdgeDef>) -> Project {
    let mut part = RoofPart {
        height: None,
        drawn_to: 0.0,
        name: "P".into(),
        edges,
    };
    part.normalize_ccw();
    let mut p = Project::new("prop");
    p.parts.push(part);
    p
}

/// One line per edge: `(x, y) pitch eave overhang`, plus openings.
fn describe(p: &Project) -> String {
    let mut s = String::new();
    for part in &p.parts {
        for e in &part.edges {
            s += &format!(
                "  ({:?}, {:?}) p={:?} h={:?} o={:?} dir={:?}\n",
                e.start.x, e.start.y, e.pitch_deg, e.eave_height, e.overhang, e.direction_rad
            );
        }
    }
    for c in &p.chimneys {
        s += &format!(
            "  chimney {:?}\n",
            c.corners.iter().map(|v| (v.x, v.y)).collect::<Vec<_>>()
        );
    }
    for w in &p.windows {
        s += &format!("  window {:?}\n", (w.x, w.y, w.width, w.height));
    }
    // A job with dormers whole, to be read back as a job file.
    if !p.dormers.is_empty() {
        s += &format!("  job {}\n", serde_json::to_string(p).unwrap_or_default());
    }
    s
}

/// Runs the engine and turns a panic into an `Err` carrying the input.
fn run(p: &Project) -> Result<Vec<RoofGeometry>, String> {
    catch_unwind(AssertUnwindSafe(|| generate_project(p)))
        .map_err(|_| format!("engine panicked on\n{}", describe(p)))
}

/// Line totals by DACAD code (minus the negative lines) and the roof area.
fn totals(geos: &[RoofGeometry]) -> (BTreeMap<String, f64>, f64) {
    let mut lines: BTreeMap<String, f64> = BTreeMap::new();
    for l in geos.iter().flat_map(|g| &g.lines) {
        *lines.entry(l.dacad_code().to_string()).or_default() += l.length();
    }
    for (code, len) in geos.iter().flat_map(|g| &g.minus_lines) {
        *lines.entry(code.clone()).or_default() -= len;
    }
    lines.retain(|_, v| v.abs() > 1e-9);
    let area = geos
        .iter()
        .map(|g| g.faces.iter().map(|f| f.area).sum::<f64>() + g.clad_area)
        .sum();
    (lines, area)
}

/// Runs the engine and rejects a case it refuses by name (the roof then has
/// no faces or lines): the properties below are about calculated roofs. What
/// is refused, and why, is checked in `own_refusals.rs`.
fn roof(p: &Project) -> Result<Vec<RoofGeometry>, TestCaseError> {
    let geos = run(p).map_err(|e| fail(p, e))?;
    if let Some(e) = geos.iter().find_map(|g| g.error.as_ref()) {
        return Err(TestCaseError::reject(format!("refused: {e}")));
    }
    Ok(geos)
}

/// The roofs of one job in two poses.
type Posed = (Vec<RoofGeometry>, Vec<RoofGeometry>);

/// The roofs of one job in two poses `p` and `q` for a property that
/// compares them. A job refused in both poses has nothing to compare and is
/// rejected (it counts against the global reject limit, so a generator that
/// draws mostly refused jobs fails the run instead of passing it
/// unmeasured), and one refused in one pose and calculated in the other
/// fails, for the figures depend on the pose.
fn poses(p: &Project, q: &Project) -> Result<Posed, TestCaseError> {
    let (a, b) = (
        run(p).map_err(|e| fail(p, e))?,
        run(q).map_err(|e| fail(q, e))?,
    );
    let calculated = |g: &[RoofGeometry]| !g.is_empty() && g.iter().all(|g| g.error.is_none());
    match (calculated(&a), calculated(&b)) {
        (true, true) => Ok((a, b)),
        (false, false) => Err(TestCaseError::reject(
            "the own core refuses the job in both poses",
        )),
        (x, _) => Err(fail(
            p,
            format!(
                "the own core {} the job and {} it in the other pose:\n{}",
                if x { "calculates" } else { "refuses" },
                if x { "refuses" } else { "calculates" },
                describe(q)
            ),
        )),
    }
}

fn fail(p: &Project, e: String) -> TestCaseError {
    TestCaseError::fail(format!("{e}\ninput:\n{}", describe(p)))
}

fn finite(geos: &[RoofGeometry]) -> Result<(), String> {
    for g in geos {
        for f in &g.faces {
            if !f.area.is_finite() || f.polygon.iter().flatten().any(|v| !v.is_finite()) {
                return Err(format!("non-finite face {f:?}"));
            }
        }
        for l in &g.lines {
            if l.a.iter().chain(&l.b).any(|v| !v.is_finite()) {
                return Err(format!("non-finite line {l:?}"));
            }
        }
        if !g.clad_area.is_finite() {
            return Err("non-finite clad area".into());
        }
    }
    Ok(())
}

/// Totals of one roof entered in two ways may differ by DACAD's own
/// resolution: near-simultaneous sweep events within its centimetre
/// tolerances are taken in input order (see core-stress/findings.md).
const LINE_TOL: f64 = 0.011;
const AREA_TOL: f64 = 0.02;

/// Relative tolerance of closed-form quantities: DACAD's core reads the
/// RD2 with four decimals and writes its results as f32.
const CLOSED_TOL: f64 = 3e-4;

/// Compares two totals; `swap` exchanges OL and OR (a mirrored roof).
fn same_totals(
    x: &(BTreeMap<String, f64>, f64),
    y: &(BTreeMap<String, f64>, f64),
    swap: bool,
) -> Result<(), String> {
    if (x.1 - y.1).abs() > AREA_TOL {
        return Err(format!("area {} vs {}", x.1, y.1));
    }
    let map = |c: &str| -> String {
        match (swap, c) {
            (true, "OL") => "OR".into(),
            (true, "OR") => "OL".into(),
            _ => c.into(),
        }
    };
    let ym: BTreeMap<String, f64> = y.0.iter().map(|(k, v)| (map(k), *v)).collect();
    for code in x.0.keys().chain(ym.keys()) {
        let a = x.0.get(code).copied().unwrap_or(0.0);
        let b = ym.get(code).copied().unwrap_or(0.0);
        if (a - b).abs() > LINE_TOL {
            return Err(format!("{code}: {a} vs {b}\n{:?}\n{:?}", x.0, ym));
        }
    }
    Ok(())
}

fn transform(p: &Project, f: impl Fn(Point2) -> Point2, dir: impl Fn(f64) -> f64) -> Project {
    let mut q = p.clone();
    for part in &mut q.parts {
        for e in &mut part.edges {
            e.start = f(e.start);
            e.direction_rad = e.direction_rad.map(&dir);
        }
    }
    for c in q.chimneys.iter_mut().chain(&mut q.roof_openings) {
        for v in &mut c.corners {
            *v = f(*v);
        }
    }
    for w in &mut q.windows {
        let v = f(Point2::new(w.x, w.y));
        (w.x, w.y) = (v.x, v.y);
    }
    for d in &mut q.dormers {
        for e in &mut d.edges {
            e.start = f(e.start);
            e.direction_rad = e.direction_rad.map(&dir);
        }
        d.end = f(d.end);
    }
    q
}

/// Reverses the order of every part's edges and mirrors it in x, which
/// keeps the outline counter-clockwise.
fn mirrored(p: &Project) -> Project {
    let mut q = transform(p, |v| Point2::new(-v.x, v.y), |a| PI - a);
    for part in &mut q.parts {
        let n = part.edges.len();
        let starts: Vec<Point2> = part.edges.iter().map(|e| e.start).collect();
        let mut edges = Vec::with_capacity(n);
        for i in (0..n).rev() {
            let mut e = part.edges[i].clone();
            e.start = starts[(i + 1) % n];
            e.direction_rad = e.direction_rad.map(|a| a + PI);
            edges.push(e);
        }
        part.edges = edges;
    }
    q
}

// ---------------------------------------------------------------- inputs

fn pitch() -> impl Strategy<Value = f64> {
    prop_oneof![
        6 => 10.0..70.0f64,
        2 => Just(90.0),
        1 => prop_oneof![Just(30.0), Just(45.0), Just(60.0)],
    ]
}

/// An orthogonal outline: a rectangle with notches cut into its sides,
/// counter-clockwise, all edges at least `min_edge` long.
fn orthogonal_outline() -> impl Strategy<Value = Vec<Point2>> {
    (
        4.0..20.0f64,
        4.0..16.0f64,
        prop::collection::vec((0.15..0.85f64, 0.1..0.4f64, 0.1..0.45f64), 0..3),
    )
        .prop_map(|(w, h, notches)| {
            // Notches only on the bottom side, left to right, not overlapping.
            let mut pts = vec![Point2::new(0.0, 0.0)];
            let mut x0 = 0.0;
            let mut ns = notches;
            ns.sort_by(|a, b| a.0.total_cmp(&b.0));
            for (c, half, depth) in ns {
                let a = (c - half / 2.0) * w;
                let b = (c + half / 2.0) * w;
                if a < x0 + 1.0 || b > w - 1.0 || b - a < 1.0 {
                    continue;
                }
                // Whole decimetres: notch backs a centimetre apart fall under
                // DACAD's step-snapping rule (core-stress/cases/S04).
                let d = (depth * h * 10.0).round() / 10.0;
                pts.push(Point2::new(a, 0.0));
                pts.push(Point2::new(a, d));
                pts.push(Point2::new(b, d));
                pts.push(Point2::new(b, 0.0));
                x0 = b;
            }
            pts.push(Point2::new(w, 0.0));
            pts.push(Point2::new(w, h));
            pts.push(Point2::new(0.0, h));
            pts
        })
}

/// A convex outline with vertices at random angles on an ellipse.
fn convex_outline() -> impl Strategy<Value = Vec<Point2>> {
    (
        3.0..12.0f64,
        3.0..12.0f64,
        prop::collection::btree_set(0u32..360, 3..9),
    )
        .prop_filter_map("vertices too close", |(rx, ry, angles)| {
            let pts: Vec<Point2> = angles
                .iter()
                .map(|&a| {
                    let t = f64::from(a).to_radians();
                    Point2::new(rx * t.cos(), ry * t.sin())
                })
                .collect();
            let n = pts.len();
            let ok =
                (0..n).all(|i| pts[i].distance(pts[(i + 1) % n]) > 0.5) && signed_area(&pts) > 4.0;
            ok.then_some(pts)
        })
}

/// Any edge definitions on an outline.
fn defs(pts: Vec<Point2>) -> impl Strategy<Value = Vec<EdgeDef>> {
    let n = pts.len();
    prop::collection::vec((pitch(), 2.0..6.0f64, 0.0..1.2f64), n).prop_map(move |d| {
        pts.iter()
            .zip(d)
            .map(|(&p, (pitch, eave, ov))| edge(p, pitch, eave, ov))
            .collect()
    })
}

fn chimney() -> impl Strategy<Value = Chimney> {
    (0.5..10.0f64, 0.5..8.0f64, 0.3..1.5f64, 0.3..1.5f64, 0.0..PI).prop_map(
        |(cx, cy, w, h, rot)| {
            let (s, c) = rot.sin_cos();
            let corners = [(-w, -h), (w, -h), (w, h), (-w, h)]
                .iter()
                .map(|&(x, y)| Point2::new(cx + (x * c - y * s) / 2.0, cy + (x * s + y * c) / 2.0))
                .collect();
            Chimney {
                corners,
                height: 9.0,
            }
        },
    )
}

fn window() -> impl Strategy<Value = RoofWindow> {
    (0.5..10.0f64, 0.5..8.0f64, 0.4..1.6f64, 0.4..1.8f64).prop_map(|(x, y, width, height)| {
        RoofWindow {
            x,
            y,
            width,
            height,
        }
    })
}

/// A general project: orthogonal or convex outline, mixed definitions,
/// optional chimneys and windows.
fn any_project() -> impl Strategy<Value = Project> {
    let outline = prop_oneof![orthogonal_outline(), convex_outline()];
    (
        outline.prop_flat_map(defs),
        prop::collection::vec(chimney(), 0..2),
        prop::collection::vec(window(), 0..2),
    )
        .prop_map(|(edges, chimneys, windows)| {
            let mut p = project(edges);
            p.chimneys = chimneys;
            p.windows = windows;
            p
        })
}

/// Like [`any_project`] with one eave height and overhang, pitches of
/// 30°, 45° or a gable and no openings: no near-simultaneous sweep events.
fn regular_project() -> impl Strategy<Value = Project> {
    (
        any_project(),
        2.0..6.0f64,
        0.0..0.45f64,
        prop::collection::vec(prop_oneof![Just(30.0), Just(45.0), Just(90.0)], 16),
    )
        .prop_map(|(mut p, h, ov, pitches)| {
            p.chimneys.clear();
            p.windows.clear();
            for (e, pitch) in p.parts[0].edges.iter_mut().zip(pitches) {
                e.eave_height = h;
                e.overhang = ov;
                e.pitch_deg = pitch;
            }
            p
        })
}

/// Like [`any_project`] with every eave at one height.
fn level_project() -> impl Strategy<Value = Project> {
    (any_project(), 2.0..6.0f64).prop_map(|(mut p, h)| {
        for e in &mut p.parts[0].edges {
            e.eave_height = h;
        }
        p
    })
}

/// Like [`level_project`] with no overhang reaching past its neighbours:
/// each one at most 0.45 × the shortest of its own and adjacent edges, so
/// overhangs never cross another eave or each other. `uniform` gives every
/// edge one overhang, limited by the shortest edge.
fn tidy_project(uniform: bool) -> impl Strategy<Value = Project> {
    level_project().prop_map(move |mut p| {
        let pts = p.parts[0].outline();
        let n = pts.len();
        let len = |i: usize| pts[i % n].distance(pts[(i + 1) % n]);
        let shortest = (0..n).map(len).fold(f64::MAX, f64::min);
        let first = p.parts[0].edges[0].overhang.min(0.45 * shortest);
        for (i, e) in p.parts[0].edges.iter_mut().enumerate() {
            e.overhang = if uniform {
                first
            } else {
                e.overhang
                    .min(0.45 * len(i + n - 1).min(len(i)).min(len(i + 1)))
            };
        }
        p
    })
}

/// Degenerate input: tiny and near-collinear edges, pitches at the
/// borders, very large overhangs, coordinates far from the origin.
fn degenerate_project() -> impl Strategy<Value = Project> {
    let tiny = prop_oneof![
        Just(0.0),
        1e-9..1e-6f64,
        1e-4..0.03f64,
        Just(0.01),
        Just(0.02),
        Just(0.05)
    ];
    let wild_pitch = prop_oneof![
        Just(0.0),
        0.0..1.0f64,
        Just(89.999),
        Just(89.9989),
        89.99..90.01f64,
        Just(90.0),
        90.0..120.0f64,
        Just(85.0),
        10.0..70.0f64,
    ];
    let off = prop_oneof![Just(0.0), Just(1e3), Just(-2.5e4), Just(1e5)];
    (
        4.0..15.0f64,
        3.0..10.0f64,
        tiny,
        prop::collection::vec((wild_pitch, 0.0..8.0f64, 0.0..6.0f64), 6),
        off.clone(),
        off,
        0usize..6,
    )
        .prop_map(|(w, h, t, d, ox, oy, rot)| {
            // A rectangle with a tiny step and a near-collinear vertex.
            let raw = [
                Point2::new(0.0, 0.0),
                Point2::new(w / 2.0, t),
                Point2::new(w, 0.0),
                Point2::new(w, h),
                Point2::new(w / 2.0 + t, h),
                Point2::new(0.0, h),
            ];
            let mut edges: Vec<EdgeDef> = raw
                .iter()
                .zip(d)
                .map(|(&p, (pitch, eave, ov))| {
                    edge(Point2::new(p.x + ox, p.y + oy), pitch, eave, ov)
                })
                .collect();
            edges.rotate_left(rot);
            project(edges)
        })
}

/// Seed of the property runs (see [`config`]).
const SEED: u64 = 20261103;

fn config(cases: u32) -> ProptestConfig {
    let cases = std::env::var("PROPTEST_CASES")
        .ok()
        .and_then(|c| c.parse().ok())
        .unwrap_or(cases);
    ProptestConfig {
        cases,
        // Inputs DACAD refuses are rejected, not failed; with many cases
        // their count outgrows proptest's default limit of 1024.
        max_global_rejects: cases * 4,
        max_local_rejects: 1 << 20,
        // A fixed seed unless PROPTEST_RNG_SEED is set, so a pull request's
        // checks do not depend on which rare roof a random seed draws (PR
        // #16 drew P16_merged_apex). The nightly run explores new seeds.
        rng_seed: std::env::var("PROPTEST_RNG_SEED")
            .ok()
            .and_then(|s| s.parse().ok())
            .map_or(
                proptest::test_runner::RngSeed::Fixed(SEED),
                proptest::test_runner::RngSeed::Fixed,
            ),
        failure_persistence: None,
        ..ProptestConfig::default()
    }
}

// ---------------------------------------------------------------- properties

proptest! {
    #![proptest_config(config(256))]

    /// Any reasonable roof: no panic, finite output.
    #[test]
    fn never_panics_and_stays_finite(p in any_project()) {
        let geos = run(&p).map_err(|e| fail(&p, e))?;
        finite(&geos).map_err(|e| fail(&p, e))?;
    }

    /// Half-hips and pitch breaks of any pitch (0 to 120 deg) on any wall,
    /// also below the eave (audit TEST-009): no panic, finite output, and
    /// a wall whose definition is out of range is reported as a problem and
    /// its part is not calculated.
    #[test]
    fn half_hips_and_breaks_never_panic_and_bad_ones_are_reported(
        mut p in any_project(),
        extras in prop::collection::vec(
            (
                prop::option::of((
                    -2.0..8.0f64,
                    prop_oneof![Just(0.0), Just(1e-9), Just(1.9), 5.0..85.0f64, Just(90.0), Just(120.0)],
                )),
                prop::collection::vec(
                    (0.0..10.0f64, prop_oneof![Just(0.0), 0.0..95.0f64, Just(90.0)]),
                    0..3,
                ),
            ),
            16,
        ),
    ) {
        for (e, (hh, breaks)) in p.parts[0].edges.iter_mut().zip(extras) {
            e.half_hip = hh.map(|(height, pitch_deg)| tectora_core::HalfHip { height, pitch_deg });
            e.breaks = breaks
                .into_iter()
                .map(|(height, pitch_deg)| tectora_core::PitchBreak { height, pitch_deg })
                .collect();
        }
        let geos = run(&p).map_err(|e| fail(&p, e))?;
        finite(&geos).map_err(|e| fail(&p, e))?;
        if p.parts[0].edges.iter().any(|e| e.problems().next().is_some()) {
            prop_assert!(
                !p.problems().is_empty(),
                "edge problem not listed by Project::problems\n{}",
                describe(&p)
            );
            prop_assert!(
                geos[0].faces.is_empty() && geos[0].lines.is_empty(),
                "part with a problem was calculated\n{}",
                describe(&p)
            );
        }
    }

    /// Openings never take away more than a face holds.
    #[test]
    fn face_areas_are_not_negative(p in any_project()) {
        let geos = run(&p).map_err(|e| fail(&p, e))?;
        for f in geos.iter().flat_map(|g| &g.faces) {
            prop_assert!(f.area >= -1e-9, "negative face area {f:?}\n{}", describe(&p));
        }
    }

    /// Degenerate geometry must not panic or produce NaN either.
    #[test]
    fn degenerate_input_never_panics(p in degenerate_project()) {
        let geos = run(&p).map_err(|e| fail(&p, e))?;
        finite(&geos).map_err(|e| fail(&p, e))?;
    }
}

/// Face geometry checks, for one overhang everywhere or one per edge.
macro_rules! face_tests {
    ($name:ident, uniform: $uniform:expr) => {
        mod $name {
            use super::*;

            proptest! {
                #![proptest_config(config(256))]

            /// Every face is a flat polygon at its own pitch (Newell normal).
            #[test]
            fn faces_are_flat_at_their_pitch(p in tidy_project($uniform)) {
                let geos = roof(&p)?;
                for f in geos.iter().flat_map(|g| &g.faces) {
                    // Collapsed faces (zero area, two points) carry nothing.
                    if f.pitch_deg >= 89.0 || f.area < 1e-3 {
                        continue;
                    }
                    prop_assert!(f.polygon.len() >= 3, "face {} has {} points\n{}", f.edge, f.polygon.len(), describe(&p));
                    let n = newell(&f.polygon);
                    let len = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
                    let c = f.polygon[0];
                    for v in &f.polygon {
                        let d = ((v[0] - c[0]) * n[0] + (v[1] - c[1]) * n[1] + (v[2] - c[2]) * n[2]) / len;
                        prop_assert!(d.abs() < 0.01, "face {} point {v:?} {d} off its plane\n{}", f.edge, describe(&p));
                    }
                    let pitch = n[0].hypot(n[1]).atan2(n[2].abs()).to_degrees();
                    prop_assert!((pitch - f.pitch_deg).abs() < 0.5, "face {} at {pitch}° says {}°\n{}", f.edge, f.pitch_deg, describe(&p));
                }
            }

            /// A face at its edge's pitch lies in the edge's plane
            /// (see [`edge_plane_misfits`]).
            #[test]
            fn faces_lie_in_their_edge_planes(p in tidy_project($uniform)) {
                let geos = roof(&p)?;
                let bad = edge_plane_misfits(&p, &geos);
                prop_assert!(bad.is_empty(), "{}\n{}", bad.join("\n"), describe(&p));
            }
            }
        }
    };
}

/// DACAD's point merge distance in plan (POINT_EPS, 2 cm).
const POINT_EPS: f64 = 0.02;

/// The face corners that are off their edge's plane: through the eave line
/// (the edge pushed out by its overhang) at eave height. DACAD takes events
/// within 1 cm of height as one sweep level and merges points within 2 cm
/// in plan, so where several planes nearly meet in one point a corner may
/// be the merged point of its neighbours, off the face's own plane by up
/// to `slope * POINT_EPS` (case `P16_merged_apex`, SO2 byte-identical to
/// DACAD's). Where overhangs differ, the eave corners between them follow
/// DACAD's own rules, so the tolerance also grows by what the overhang step
/// can lift.
fn edge_plane_misfits(p: &Project, geos: &[RoofGeometry]) -> Vec<String> {
    let edges = &p.parts[0].edges;
    let ovs = edges.iter().map(|e| e.overhang);
    let step = ovs.clone().fold(0.0, f64::max) - ovs.fold(f64::MAX, f64::min);
    let mut bad = Vec::new();
    for f in geos.iter().flat_map(|g| &g.faces) {
        let e = &edges[f.edge];
        if e.pitch_deg >= 89.0
            || (f.pitch_deg - e.pitch_deg).abs() > 1e-6
            || e.half_hip.is_some()
            || !e.breaks.is_empty()
            || e.direction_rad.is_some()
        {
            continue;
        }
        let b = edges[(f.edge + 1) % edges.len()].start;
        let (dx, dy) = (b.x - e.start.x, b.y - e.start.y);
        let len = dx.hypot(dy);
        let slope = e.pitch_deg.to_radians().tan();
        for v in &f.polygon {
            let inward = ((v[0] - e.start.x) * -dy + (v[1] - e.start.y) * dx) / len;
            let z = e.eave_height + slope * (inward + e.overhang);
            let tol = 0.01 + slope * (step + POINT_EPS);
            if (v[2] - z).abs() >= tol {
                bad.push(format!(
                    "face {} point {v:?} off its plane (z {z}, tolerance {tol})",
                    f.edge
                ));
            }
        }
    }
    bad
}

face_tests!(faces_uniform_overhang, uniform: true);
face_tests!(faces_mixed_overhang, uniform: false);

/// Whether scaling `p` by `k` carries a drawn difference across
/// `DRAWN_EPS` and so changes what the drawing means (MODEL-012,
/// MODEL-013): some difference `d` the model decides by with
/// `(d <= DRAWN_EPS) != (k d <= DRAWN_EPS)`. The differences: of two
/// heights (eave, pitch break and half-hip heights), of two overhangs and
/// of an overhang from none, of the lines of two parallel walls, and of
/// the eave lines of two parallel walls (each wall's line moved out by its
/// overhang) and of one's eave line and the other's wall facing it, of the
/// planes of two walls beside each other over their ends
/// ([`heights_at_corners`]); the width of what a neighbour's eave line cuts off
/// a declared overhang ([`bare_beyond_an_eave_line`]) and how long each plane
/// stands at a wall's line ([`stretches_on_wall_lines`]). Nor may another plane
/// come to stand above a wall's own ([`above_own_plane`]) or an overhang come to
/// be one.
fn crosses_a_tolerance(p: &Project, k: f64) -> bool {
    use tectora_roof::predicates::DRAWN_EPS;
    let crosses = |d: f64| {
        let d = d.abs();
        (d <= DRAWN_EPS) != (k * d <= DRAWN_EPS)
    };
    let any_pair = |v: &[f64]| {
        v.iter()
            .enumerate()
            .any(|(i, a)| v[i + 1..].iter().any(|b| crosses(a - b)))
    };
    let edges: Vec<&EdgeDef> = p.parts.iter().flat_map(|q| &q.edges).collect();
    let heights: Vec<f64> = edges
        .iter()
        .flat_map(|e| {
            std::iter::once(e.eave_height)
                .chain(e.breaks.iter().map(|b| b.height))
                .chain(e.half_hip.iter().map(|h| h.height))
        })
        .collect();
    let overhangs: Vec<f64> = edges
        .iter()
        .map(|e| e.overhang)
        .chain(std::iter::once(0.0))
        .collect();
    if any_pair(&heights) || any_pair(&overhangs) {
        return true;
    }
    // An overhang of no more than the last decimal typed is none (MODEL-002).
    let none = |o: f64| o <= 1e-4 + 1e-9;
    if overhangs.iter().any(|&o| none(o) != none(k * o)) {
        return true;
    }
    if (p.parts.iter()).any(|q| bare_beyond_an_eave_line(&q.edges).any(crosses)) {
        return true;
    }
    if (p.parts.iter()).any(|q| stretches_on_wall_lines(&q.edges).into_iter().any(crosses)) {
        return true;
    }
    if (p.parts.iter()).any(|q| heights_at_corners(&q.edges).into_iter().any(crosses)) {
        return true;
    }
    let above = |k: f64| -> Vec<bool> {
        (p.parts.iter())
            .flat_map(|q| above_own_plane(&q.edges, k))
            .collect()
    };
    if above(1.0) != above(k) {
        return true;
    }
    // Each wall as its unit direction, the offset of its line along its
    // left normal and its overhang: two parallel walls lie that far
    // apart, and their eave lines that less their overhangs.
    let lines: Vec<((f64, f64), f64, f64)> = p
        .parts
        .iter()
        .flat_map(|q| {
            let n = q.edges.len();
            (0..n).filter_map(move |i| {
                let (a, b) = (q.edges[i].start, q.edges[(i + 1) % n].start);
                let len = (b.x - a.x).hypot(b.y - a.y);
                (len > 0.0).then(|| {
                    let u = ((b.x - a.x) / len, (b.y - a.y) / len);
                    (u, a.y * u.0 - a.x * u.1, q.edges[i].overhang)
                })
            })
        })
        .collect();
    lines.iter().enumerate().any(|(i, &(u, c, oc))| {
        lines[i + 1..].iter().any(|&(v, d, od)| {
            let cross = u.0 * v.1 - u.1 * v.0;
            let dot = u.0 * v.0 + u.1 * v.1;
            cross.abs() <= 1e-9
                && (crosses(c - d * dot.signum())
                    || crosses((c - oc) - (d - od) * dot.signum())
                    // An overhang and the wall it faces (MODEL-002).
                    || dot < 0.0 && (crosses(c - oc + d) || crosses(c + d - od)))
        })
    })
}

/// How wide the piece is that the eave line of a neighbour round an outside
/// corner wider than a right angle cuts off the strip in front of a wall,
/// where the eaves are not level (MODEL-024: there the piece is missed where
/// it is wider than `DRAWN_EPS`, the widest circle in it): for each such
/// strip. Turned by `a` round the corner, the eave line leaves of the strip a
/// right triangle with the legs `h = o - n / cos a` and `h cot a`, `o` and `n`
/// the overhangs of wall and neighbour; the circle in it is as wide as its
/// legs less its longest side.
fn bare_beyond_an_eave_line(edges: &[EdgeDef]) -> impl Iterator<Item = f64> + '_ {
    let n = edges.len();
    let along = move |i: usize| {
        let (a, b) = (edges[i].start, edges[(i + 1) % n].start);
        let len = (b.x - a.x).hypot(b.y - a.y);
        ((b.x - a.x) / len, (b.y - a.y) / len)
    };
    (0..n).flat_map(move |i| {
        let j = (i + 1) % n;
        let (u, v) = (along(i), along(j));
        let (sin, cos) = (u.0 * v.1 - u.1 * v.0, u.0 * v.0 + u.1 * v.1);
        let (a, b) = (&edges[i], &edges[j]);
        let level = !a.is_gable()
            && !b.is_gable()
            && (a.eave_height - b.eave_height).abs() <= tectora_roof::predicates::DRAWN_EPS;
        [(a.overhang, b.overhang), (b.overhang, a.overhang)]
            .into_iter()
            .filter(move |_| sin > 1e-9 && cos > 1e-9 && !level)
            .map(move |(o, n)| (o - n / cos) * (sin + cos - 1.0) / sin)
            .filter(|w| *w > 0.0)
    })
}

/// The plane of each wall as the height it has `s` along the line of wall
/// `i`, and the length of that line: `at(j, i, s)`, `len[i]`.
fn on_wall_lines(edges: &[EdgeDef]) -> (impl Fn(usize, usize, f64) -> f64 + '_, Vec<f64>) {
    let n = edges.len();
    let lines: Vec<_> = (0..n)
        .map(|i| {
            let (a, b) = (edges[i].start, edges[(i + 1) % n].start);
            let len = (b.x - a.x).hypot(b.y - a.y);
            (a, ((b.x - a.x) / len, (b.y - a.y) / len), len)
        })
        .collect();
    let lens = lines.iter().map(|l| l.2).collect();
    let at = move |j: usize, i: usize, s: f64| {
        let ((a, u, _), (b, v, _)) = (lines[i], lines[j]);
        let (x, y) = (a.x + u.0 * s - b.x, a.y + u.1 * s - b.y);
        let inside = v.0 * y - v.1 * x + edges[j].overhang;
        edges[j].eave_height + inside * edges[j].pitch_deg.to_radians().tan()
    };
    (at, lens)
}

/// Where along the line of wall `i` the lowest of the planes `of` changes, its
/// two ends among them, in order.
fn changes(at: &impl Fn(usize, usize, f64) -> f64, of: &[usize], i: usize, len: f64) -> Vec<f64> {
    let mut ends = vec![0.0, len];
    for (k, &p) in of.iter().enumerate() {
        for &q in &of[k + 1..] {
            let (d0, d1) = (at(p, i, 0.0) - at(q, i, 0.0), at(p, i, len) - at(q, i, len));
            let s = len * d0 / (d0 - d1);
            if d0 * d1 < 0.0 && of.iter().all(|&j| at(p, i, s) <= at(j, i, s) + 1e-9) {
                ends.push(s);
            }
        }
    }
    ends.sort_by(f64::total_cmp);
    ends
}

/// How long each plane stands at the line of each wall: the stretches of the
/// lowest of the walls' planes along it. MODEL-017 asks of them whether they
/// are longer than `DRAWN_EPS`: only then does a wall carry the plane there
/// (its own: else its overhang is that of a wall above the roof, or the roof
/// is undecided, (b), and built by the sweep) and does a plane go on over the
/// overhang of a gable or of a wall above the roof. The planes of all walls,
/// and, as those of far walls end before they come there where the plan has
/// inside corners, of the wall and of two on either side of it.
fn stretches_on_wall_lines(edges: &[EdgeDef]) -> Vec<f64> {
    let n = edges.len();
    let (at, len) = on_wall_lines(edges);
    let mut out = Vec::new();
    for (i, &len) in len.iter().enumerate() {
        let mut near: Vec<usize> = (0..5).map(|k| (i + n + n + k - 2) % n).collect();
        near.sort_unstable();
        near.dedup();
        for of in [(0..n).collect(), near] {
            let of: Vec<usize> = of.into_iter().filter(|&j| !edges[j].is_gable()).collect();
            let ends = changes(&at, &of, i, len);
            out.extend(ends.windows(2).map(|w| w[1] - w[0]));
        }
    }
    out
}

/// Whether, for each eave wall, the lowest of the other walls' planes is more
/// than `DRAWN_EPS` above its own anywhere on its line, the drawing `k` times
/// as large: a roof that lacks its plane there is refused (MODEL-017, "a finished
/// roof is bounded by its walls' own planes"). It is asked as there: at 65 points
/// from `DRAWN_EPS` off one end to as much off the other.
fn above_own_plane(edges: &[EdgeDef], k: f64) -> Vec<bool> {
    let eps = tectora_roof::predicates::DRAWN_EPS / k;
    let n = edges.len();
    let (at, len) = on_wall_lines(edges);
    (0..n)
        .filter(|&i| !edges[i].is_gable())
        .map(|i| {
            let others: Vec<usize> = (0..n).filter(|&j| j != i && !edges[j].is_gable()).collect();
            (0..=64)
                .map(|s| eps + (len[i] - 2.0 * eps) * f64::from(s) / 64.0)
                .any(|s| others.iter().all(|&j| at(j, i, s) > at(i, i, s) + eps))
        })
        .collect()
}

/// How far apart, in height, the plane of each wall and that of the next one are
/// over the two ends of either: within `DRAWN_EPS` they are at one height there
/// (MODEL-017, MODEL-008).
fn heights_at_corners(edges: &[EdgeDef]) -> Vec<f64> {
    let n = edges.len();
    let (at, _) = on_wall_lines(edges);
    (0..n)
        .map(|j| ((j + n - 1) % n, j))
        .filter(|&(i, j)| !edges[i].is_gable() && !edges[j].is_gable())
        .flat_map(|(i, j)| [i, j, (j + 1) % n].map(|c| at(i, c, 0.0) - at(j, c, 0.0)))
        .collect()
}

/// Invariance tests, instantiated for a generator.
macro_rules! invariance_tests {
    ($name:ident, $gen:expr) => {
        mod $name {
            use super::*;

            proptest! {
                #![proptest_config(config(256))]

            /// The same roof entered from another start vertex gives the same totals.
            #[test]
            fn start_vertex_does_not_matter(p in $gen, k in 1usize..12) {
                let mut q = p.clone();
                let n = q.parts[0].edges.len();
                q.parts[0].edges.rotate_left(k % n);
                let (a, b) = poses(&p, &q)?;
                let (a, b) = (totals(&a), totals(&b));
                same_totals(&a, &b, false).map_err(|e| fail(&p, e))?;
            }

            /// Entering the outline clockwise is normalised to the same roof.
            #[test]
            fn orientation_does_not_matter(p in $gen) {
                let mut q = p.clone();
                let part = &mut q.parts[0];
                let n = part.edges.len();
                let starts: Vec<Point2> = part.edges.iter().map(|e| e.start).collect();
                let mut edges = Vec::with_capacity(n);
                for i in (0..n).rev() {
                    let mut e = part.edges[i].clone();
                    e.start = starts[(i + 1) % n];
                    edges.push(e);
                }
                part.edges = edges;
                part.normalize_ccw();
                let (a, b) = poses(&p, &q)?;
                let (a, b) = (totals(&a), totals(&b));
                same_totals(&a, &b, false).map_err(|e| fail(&p, e))?;
            }

            /// Moving the roof changes nothing.
            #[test]
            fn translation_does_not_matter(
                p in $gen,
                dx in -50.0..50.0f64,
                dy in -50.0..50.0f64,
            ) {
                let q = transform(&p, |v| Point2::new(v.x + dx, v.y + dy), |a| a);
                let (a, b) = poses(&p, &q)?;
                let (a, b) = (totals(&a), totals(&b));
                same_totals(&a, &b, false).map_err(|e| fail(&p, e))?;
            }

            /// Turning the roof in plan changes nothing.
            #[test]
            fn rotation_does_not_matter(p in $gen, deg in prop_oneof![Just(90.0), Just(180.0), Just(270.0), 0.0..360.0f64]) {
                let (s, c) = deg.to_radians().sin_cos();
                let q = transform(&p, |v| Point2::new(v.x * c - v.y * s, v.x * s + v.y * c), |a| a + deg.to_radians());
                let (a, b) = poses(&p, &q)?;
                let (a, b) = (totals(&a), totals(&b));
                same_totals(&a, &b, false).map_err(|e| fail(&p, e))?;
            }

            /// A mirrored roof has the same totals with left and right verges swapped.
            #[test]
            fn mirror_swaps_verge_sides(p in $gen) {
                // A window extends from its corner along the eave, so it is not
                // mirror-symmetric; leave windows out.
                let mut p = p;
                p.windows.clear();
                let (a, b) = poses(&p, &mirrored(&p))?;
                let (a, b) = (totals(&a), totals(&b));
                same_totals(&a, &b, true).map_err(|e| fail(&p, e))?;
            }

            /// Scaling plan and heights by k scales the area by k². Line totals
            /// are not compared: the shortest line drawn does not scale. Scaling
            /// holds only when no drawn difference crosses a tolerance
            /// (MODEL-012): a drawing that has one which `k` carries across
            /// `DRAWN_EPS` is rejected, not measured ([`crosses_a_tolerance`]).
            #[test]
            fn scaling(p in $gen, k in 0.5..3.0f64) {
                // Objects do not scale with the tolerances they are drawn to.
                let mut p = p;
                p.chimneys.clear();
                p.windows.clear();
                prop_assume!(
                    !crosses_a_tolerance(&p, k),
                    "a drawn difference the scale carries across DRAWN_EPS"
                );
                let mut q = transform(&p, |v| Point2::new(v.x * k, v.y * k), |a| a);
                for e in q.parts.iter_mut().flat_map(|p| &mut p.edges) {
                    e.eave_height *= k;
                    e.overhang *= k;
                    for b in &mut e.breaks {
                        b.height *= k;
                    }
                    if let Some(h) = &mut e.half_hip {
                        h.height *= k;
                    }
                }
                for w in &mut q.windows {
                    w.width *= k;
                    w.height *= k;
                }
                let (a, b) = poses(&p, &q)?;
                let (a, b) = (totals(&a), totals(&b));
                let want = a.1 * k * k;
                prop_assert!(
                    (b.1 - want).abs() <= AREA_TOL.max(1e-4 * want),
                    "area {} want {want}\n{}",
                    b.1,
                    describe(&p)
                );
            }
            }
        }
    };
}

// One roof entered differently or drawn somewhere else is one roof
// (MODEL-012): the start vertex, the orientation, a mirror, a turn, a move
// and a scale change nothing.
invariance_tests!(regular, regular_project());
invariance_tests!(
    regular_with_openings,
    (
        regular_project(),
        prop::collection::vec(chimney(), 1..3),
        prop::collection::vec(window(), 0..2)
    )
        .prop_map(|(mut p, c, w)| {
            p.chimneys = c;
            p.windows = w;
            p
        })
);
invariance_tests!(level_eaves, level_project());
// Mixed eave heights (raised eaves, walls standing above the roof).
invariance_tests!(mixed_eaves, any_project());

proptest! {
    #![proptest_config(config(256))]

    /// A hip roof with one pitch, eave and overhang on a convex outline:
    /// its plan is the outline pushed out by the overhang (mitred), every
    /// face's area is its plan area / cos(pitch), and the eave runs round
    /// the pushed-out outline.
    #[test]
    fn uniform_hip_on_convex_outline(
        pts in convex_outline(),
        pitch in 15.0..65.0f64,
        eave in 2.0..6.0f64,
        ov in 0.0..1.2f64,
    ) {
        let p = project(pts.iter().map(|&v| edge(v, pitch, eave, ov)).collect());
        let geos = roof(&p)?;
        let (lines, area) = totals(&geos);
        let off = offset(&p.parts[0].outline(), ov);
        let plan = signed_area(&off);
        let want = plan / pitch.to_radians().cos();
        prop_assert!((area - want).abs() < CLOSED_TOL * want.max(1.0), "area {area} want {want}");
        let eave_len: f64 = (0..off.len()).map(|i| off[i].distance(off[(i + 1) % off.len()])).sum();
        let t = lines.get("T").copied().unwrap_or(0.0);
        prop_assert!((t - eave_len).abs() < CLOSED_TOL * eave_len.max(1.0), "T {t} want {eave_len}");
        for code in ["K", "OL", "OR", "OS", "WV", "WH", "WS", "P", "c", "S"] {
            // Pieces below DACAD's line resolution are tolerated.
            let len = lines.get(code).copied().unwrap_or(0.0);
            prop_assert!(len < LINE_TOL, "{code} on a uniform hip roof: {lines:?}");
        }
        // Every face is planar at its pitch and its 3D outline matches its area.
        for f in geos.iter().flat_map(|g| &g.faces) {
            let a3 = area3(&f.polygon);
            prop_assert!((a3 - f.area).abs() < 1e-3, "face {} area {} vs polygon {}", f.edge, f.area, a3);
            for v in &f.polygon {
                prop_assert!(v[2] >= eave - 1e-6 - ov * pitch.to_radians().tan(), "vertex below eave {v:?}");
            }
        }
    }

    /// Orthogonal outline with notches, uniform hip roof: mitred offset area
    /// is A + o·P + 4o² and the eave is P + 8o.
    #[test]
    fn uniform_hip_on_orthogonal_outline(
        pts in orthogonal_outline(),
        pitch in 15.0..65.0f64,
        eave in 2.0..6.0f64,
        // Notches are at least 1 m wide: a larger overhang closes them.
        ov in 0.0..0.45f64,
    ) {
        let p = project(pts.iter().map(|&v| edge(v, pitch, eave, ov)).collect());
        let geos = roof(&p)?;
        let (lines, area) = totals(&geos);
        let outline = p.parts[0].outline();
        let a = signed_area(&outline);
        let per: f64 = (0..outline.len()).map(|i| outline[i].distance(outline[(i + 1) % outline.len()])).sum();
        let plan = a + ov * per + 4.0 * ov * ov;
        let want = plan / pitch.to_radians().cos();
        prop_assert!((area - want).abs() < AREA_TOL, "area {area} want {want}");
        let t = lines.get("T").copied().unwrap_or(0.0);
        prop_assert!((t - (per + 8.0 * ov)).abs() < LINE_TOL, "T {t} want {}", per + 8.0 * ov);
    }

    /// Gable roof on a rectangle: closed forms for every quantity.
    #[test]
    fn gable_rectangle_closed_form(
        w in 2.0..20.0f64,
        d in 2.0..14.0f64,
        pitch in 10.0..70.0f64,
        eave in 2.0..6.0f64,
        ov_eave in 0.0..1.2f64,
        ov_gable in 0.0..1.2f64,
    ) {
        let pts = [(0.0, 0.0), (w, 0.0), (w, d), (0.0, d)];
        let edges = pts.iter().enumerate().map(|(i, &(x, y))| {
            if i % 2 == 0 {
                edge(Point2::new(x, y), pitch, eave, ov_eave)
            } else {
                edge(Point2::new(x, y), 90.0, eave, ov_gable)
            }
        }).collect();
        let p = project(edges);
        let geos = roof(&p)?;
        let (lines, area) = totals(&geos);
        let c = pitch.to_radians().cos();
        let len = w + 2.0 * ov_gable;
        let slope = (d / 2.0 + ov_eave) / c;
        let want_area = 2.0 * len * slope;
        prop_assert!((area - want_area).abs() < CLOSED_TOL * want_area.max(1.0), "area {area} want {want_area}");
        let get = |k: &str| lines.get(k).copied().unwrap_or(0.0);
        prop_assert!((get("F") - len).abs() < CLOSED_TOL * len.max(1.0), "F {} want {len}", get("F"));
        prop_assert!((get("T") - 2.0 * len).abs() < CLOSED_TOL * len.max(1.0), "T {} want {}", get("T"), 2.0 * len);
        let verges = get("OL") + get("OR");
        prop_assert!((verges - 4.0 * slope).abs() < CLOSED_TOL * slope.max(1.0), "verges {verges} want {}", 4.0 * slope);
        prop_assert!((get("OL") - get("OR")).abs() < CLOSED_TOL * slope.max(1.0), "OL {} OR {}", get("OL"), get("OR"));
        prop_assert!(get("G") == 0.0 && get("K") == 0.0, "{lines:?}");
    }

    /// Shed roof on a rectangle (gables on the sides, wall at the top).
    #[test]
    fn shed_rectangle_closed_form(
        w in 2.0..20.0f64,
        d in 2.0..10.0f64,
        pitch in 5.0..60.0f64,
        ov in 0.0..1.0f64,
    ) {
        let edges = vec![
            edge(Point2::new(0.0, 0.0), pitch, 3.0, ov),
            edge(Point2::new(w, 0.0), 90.0, 3.0, ov),
            edge(Point2::new(w, d), 90.0, 3.0, ov),
            edge(Point2::new(0.0, d), 90.0, 3.0, ov),
        ];
        let p = project(edges);
        let geos = roof(&p)?;
        let (lines, area) = totals(&geos);
        let c = pitch.to_radians().cos();
        let len = w + 2.0 * ov;
        let slope = (d + 2.0 * ov) / c;
        prop_assert!((area - len * slope).abs() < CLOSED_TOL * area.max(1.0), "area {area} want {}", len * slope);
        let get = |k: &str| lines.get(k).copied().unwrap_or(0.0);
        prop_assert!((get("T") - len).abs() < CLOSED_TOL * len.max(1.0), "{lines:?}");
        prop_assert!((get("P") - len).abs() < CLOSED_TOL * len.max(1.0), "{lines:?}");
    }

    /// Adding a chimney or window never adds roof area.
    #[test]
    fn openings_only_remove_area(p in any_project()) {
        let mut bare = p.clone();
        bare.chimneys.clear();
        bare.windows.clear();
        let with = totals(&roof(&p)?).1;
        let without = totals(&roof(&bare)?).1;
        prop_assert!(with <= without + 1e-6, "with openings {with} > without {without}");
    }
}

/// A gable house with a gable or shed dormer on its south plane and
/// chimneys, some of them on the dormer.
fn dormer_project() -> impl Strategy<Value = Project> {
    (
        (8.0..14.0f64, 6.0..10.0f64, 25.0..50.0f64),
        (
            0.0..1.0f64,
            1.2..2.5f64,
            30.0..55.0f64,
            0.3..1.5f64,
            any::<bool>(),
        ),
        prop::collection::vec(chimney(), 0..2),
        prop::collection::vec((0.0..1.0f64, 0.0..1.0f64, 0.2..0.6f64), 1..3),
    )
        .prop_map(
            |((w, d, pitch), (at, width, dpitch, lift, shed), chimneys, on)| {
                use tectora_core::edit::dormers::{DormerKind, build_dormer, default_params};
                let mut p = project(vec![
                    edge(Point2::new(0.0, 0.0), pitch, 3.0, 0.0),
                    edge(Point2::new(w, 0.0), 90.0, 3.0, 0.0),
                    edge(Point2::new(w, d), pitch, 3.0, 0.0),
                    edge(Point2::new(0.0, d), 90.0, 3.0, 0.0),
                ]);
                let x = 0.5 + at * (w - width - 1.0);
                let kind = if shed {
                    DormerKind::Shed
                } else {
                    DormerKind::Gable
                };
                let eave = 3.0 + pitch.to_radians().tan() + lift;
                let mut dp = default_params(kind, Point2::new(x, 1.0), 0.0, eave);
                dp.width = width;
                dp.pitch_deg = dpitch;
                p.dormers.push(build_dormer(&dp));
                p.chimneys = chimneys;
                // Chimneys on the dormer's front part.
                for (u, v, side) in on {
                    let (cx, cy) = (x + u * width, 1.0 + 0.2 + v * 1.0);
                    p.chimneys.push(Chimney {
                        corners: [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)]
                            .iter()
                            .map(|&(a, b)| Point2::new(cx + a * side / 2.0, cy + b * side / 2.0))
                            .collect(),
                        height: 20.0,
                    });
                }
                p
            },
        )
}

proptest! {
    #![proptest_config(config(256))]

    /// GEO-009: what the openings list (dormers, chimneys, windows, also
    /// a chimney on a dormer's face) adds up to what the faces lose.
    #[test]
    fn what_the_faces_lose_is_listed(p in dormer_project()) {
        let geos = roof(&p)?;
        let listed: f64 = geos.iter().flat_map(|g| &g.openings).map(|o| o.area).sum();
        let lost: f64 = geos.iter().flat_map(|g| &g.faces).map(|f| f.deducted).sum();
        prop_assert!(
            (listed - lost).abs() <= 1e-6 * lost.max(1.0),
            "listed {listed}, deducted {lost}\n{}",
            describe(&p)
        );
    }
}

/// A gable or hip house with up to two dormers of any kind turned any way,
/// anywhere over it, some of them with their front near or past an eave.
fn turned_dormer_project() -> impl Strategy<Value = Project> {
    (
        (8.0..14.0f64, 6.0..10.0f64, 25.0..50.0f64, any::<bool>()),
        prop::collection::vec(
            (
                (0.05..0.95f64, 0.05..0.95f64, 0.0..std::f64::consts::TAU),
                (0.8..2.5f64, 30.0..60.0f64, 0.2..2.0f64, 0usize..4),
            ),
            1..3,
        ),
    )
        .prop_map(|((w, d, pitch, hip), dormers)| {
            use tectora_core::edit::dormers::{DormerKind, build_dormer, default_params};
            let side = if hip { pitch } else { 90.0 };
            let mut p = project(vec![
                edge(Point2::new(0.0, 0.0), pitch, 3.0, 0.0),
                edge(Point2::new(w, 0.0), side, 3.0, 0.0),
                edge(Point2::new(w, d), pitch, 3.0, 0.0),
                edge(Point2::new(0.0, d), side, 3.0, 0.0),
            ]);
            for ((u, v, angle), (width, dpitch, lift, kind)) in dormers {
                let kind = [
                    DormerKind::Gable,
                    DormerKind::Shed,
                    DormerKind::Hip,
                    DormerKind::Trapezoid,
                ][kind];
                // Millimetres, as drawn.
                let at = Point2::new((u * w * 1e3).round() / 1e3, (v * d * 1e3).round() / 1e3);
                let eave = 3.0 + (d / 2.0).min(w / 2.0) * pitch.to_radians().tan() / 2.0 + lift;
                let mut dp = default_params(kind, at, angle, eave);
                dp.width = width;
                dp.pitch_deg = dpitch;
                p.dormers.push(build_dormer(&dp));
            }
            p
        })
}

proptest! {
    #![proptest_config(config(256))]

    /// MODEL-012 (review own-core-39 MATH-001): a job with dormers moved
    /// by a metre or by a nanometre has the same area and the same total
    /// of every line code, to rounding. Line totals to 0.1 µm since a line in a plane
    /// is no longer cut by the sign of rounding noise (own-core-40
    /// MATH-003: on 71,082 random jobs the largest difference is 0.07 µm).
    #[test]
    fn moving_a_dormer_job_changes_no_total(p in turned_dormer_project()) {
        let (line_tol, area_tol) = (1e-7, 1e-6);
        for dx in [1.0, 1e-9] {
            let q = transform(&p, |v| Point2::new(v.x + dx, v.y), |a| a);
            let (a, b) = poses(&p, &q)?;
            let (a, b) = (totals(&a), totals(&b));
            prop_assert!((a.1 - b.1).abs() <= area_tol, "moved by {dx}: area {} vs {}\n{}", a.1, b.1, describe(&p));
            for code in a.0.keys().chain(b.0.keys()) {
                let (x, y) = (a.0.get(code).copied().unwrap_or(0.0), b.0.get(code).copied().unwrap_or(0.0));
                prop_assert!((x - y).abs() <= line_tol, "moved by {dx}: {code} {x} vs {y}\n{}", describe(&p));
            }
        }
    }
}

/// A gable or hip house with a dormer and copies of it a few millimetres
/// off: beside it, along it, a little higher, or side by side with a gap
/// of up to a few millimetres (the piles of the random jobs of review
/// own-core-41, MATH-004).
fn dormer_copies_project() -> impl Strategy<Value = Project> {
    (
        (8.0..14.0f64, 6.0..10.0f64, 25.0..50.0f64, any::<bool>()),
        (
            (0.2..0.8f64, 0.2..0.8f64, 0usize..4),
            (0.8..2.5f64, 30.0..60.0f64, 0.3..1.5f64, 0usize..4),
        ),
        prop::collection::vec(
            (
                0usize..3,
                prop_oneof![
                    Just(0.0),
                    Just(0.001),
                    Just(-0.001),
                    Just(0.002),
                    Just(0.004)
                ],
                prop_oneof![Just(0.0), Just(0.2), Just(-0.2)],
                prop_oneof![Just(0.0), Just(0.001), Just(0.2)],
            ),
            1..3,
        ),
    )
        .prop_map(|((w, d, pitch, hip), ((u, v, turn), first), copies)| {
            use tectora_core::edit::dormers::{DormerKind, build_dormer, default_params};
            let side = if hip { pitch } else { 90.0 };
            let mut p = project(vec![
                edge(Point2::new(0.0, 0.0), pitch, 3.0, 0.0),
                edge(Point2::new(w, 0.0), side, 3.0, 0.0),
                edge(Point2::new(w, d), pitch, 3.0, 0.0),
                edge(Point2::new(0.0, d), side, 3.0, 0.0),
            ]);
            let (width, dpitch, lift, kind) = first;
            let kind = [
                DormerKind::Gable,
                DormerKind::Shed,
                DormerKind::Hip,
                DormerKind::Trapezoid,
            ][kind];
            let angle = turn as f64 * std::f64::consts::FRAC_PI_2;
            let at = Point2::new((u * w * 1e3).round() / 1e3, (v * d * 1e3).round() / 1e3);
            let eave = 3.0 + (d / 2.0).min(w / 2.0) * pitch.to_radians().tan() / 2.0 + lift;
            let mut dp = default_params(kind, at, angle, eave);
            dp.width = width;
            dp.pitch_deg = dpitch;
            p.dormers.push(build_dormer(&dp));
            let (s, c) = angle.sin_cos();
            for (how, gap, along, up) in copies {
                let mut q = dp.clone();
                // Beside it (square to its front), side by side (along its
                // front, a gap apart) or on it (along and beside).
                let (dx, dy) = match how {
                    0 => (gap, along),
                    1 => (width + gap, 0.0),
                    _ => (along, gap),
                };
                q.start = Point2::new(
                    ((at.x + c * dx - s * dy) * 1e3).round() / 1e3,
                    ((at.y + s * dx + c * dy) * 1e3).round() / 1e3,
                );
                q.eave_height = eave + up;
                p.dormers.push(build_dormer(&q));
            }
            p
        })
}

/// The pairs of lines of `geos` that lie on each other: both ends of one
/// within 10 µm of the line through the other, overlapping by more than
/// 0.1 mm, whatever their codes (MODEL-018: an edge of a roof on a wall
/// abutment too, review own-core-43 GAP-MATH-002).
fn lines_on_each_other(geos: &[RoofGeometry]) -> Vec<String> {
    let lines: Vec<(&str, [f64; 3], [f64; 3])> = geos
        .iter()
        .flat_map(|g| &g.lines)
        .map(|l| (l.dacad_code(), l.a, l.b))
        .collect();
    let mut out = Vec::new();
    for i in 0..lines.len() {
        let (ci, a, b) = lines[i];
        let d = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
        let n = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
        if n < 1e-6 {
            continue;
        }
        let u = [d[0] / n, d[1] / n, d[2] / n];
        for &(cj, p, q) in &lines[..i] {
            let mut ts = [0.0; 2];
            let mut off = 0.0f64;
            for (k, e) in [p, q].iter().enumerate() {
                let v = [e[0] - a[0], e[1] - a[1], e[2] - a[2]];
                let t = v[0] * u[0] + v[1] * u[1] + v[2] * u[2];
                let w = [v[0] - t * u[0], v[1] - t * u[1], v[2] - t * u[2]];
                off = off.max((w[0] * w[0] + w[1] * w[1] + w[2] * w[2]).sqrt());
                ts[k] = t;
            }
            let (lo, hi) = (ts[0].min(ts[1]).max(0.0), ts[0].max(ts[1]).min(n));
            if off <= 1e-5 && hi - lo > 1e-4 {
                out.push(format!(
                    "{ci} {a:?}-{b:?} on {cj} {p:?}-{q:?}, {:.6} m",
                    hi - lo
                ));
            }
        }
    }
    out
}

proptest! {
    #![proptest_config(config(256))]

    /// MODEL-018 (review own-core-41 MATH-004): no two lines of a roof lie
    /// on each other, also where two dormers of one building have them.
    #[test]
    fn no_two_lines_of_a_roof_lie_on_each_other(p in dormer_copies_project()) {
        let geos = run(&p).map_err(|e| fail(&p, e))?;
        if geos.is_empty() || geos.iter().any(|g| g.error.is_some()) {
            return Err(TestCaseError::reject("the own core refuses the job"));
        }
        let on = lines_on_each_other(&geos);
        prop_assert!(on.is_empty(), "{}\n{}", on.join("\n"), describe(&p));
    }
}

/// The pairs of lines of one part of `geos` of one code that lie on one
/// straight line (both ends of one within 1 µm of the line through the
/// other) and share an end (within 1 µm) without overlapping: one line
/// given in pieces.
fn lines_in_pieces(geos: &[RoofGeometry]) -> Vec<String> {
    let mut out = Vec::new();
    for (k, g) in geos.iter().enumerate() {
        let lines: Vec<(&str, [f64; 3], [f64; 3])> =
            g.lines.iter().map(|l| (l.dacad_code(), l.a, l.b)).collect();
        for i in 0..lines.len() {
            let (ci, a, b) = lines[i];
            let d = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
            let n = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
            if n < 1e-6 {
                continue;
            }
            let u = [d[0] / n, d[1] / n, d[2] / n];
            for &(cj, p, q) in &lines[..i] {
                if cj != ci {
                    continue;
                }
                let mut ts = [0.0; 2];
                let mut off = 0.0f64;
                for (m, e) in [p, q].iter().enumerate() {
                    let v = [e[0] - a[0], e[1] - a[1], e[2] - a[2]];
                    let t = v[0] * u[0] + v[1] * u[1] + v[2] * u[2];
                    let w = [v[0] - t * u[0], v[1] - t * u[1], v[2] - t * u[2]];
                    off = off.max((w[0] * w[0] + w[1] * w[1] + w[2] * w[2]).sqrt());
                    ts[m] = t;
                }
                let (lo, hi) = (ts[0].min(ts[1]), ts[0].max(ts[1]));
                let shares = (lo - n).abs() <= 1e-6 || hi.abs() <= 1e-6;
                let len = hi - lo;
                if off <= 1e-6 && shares && len > 1e-6 && (lo >= n - 1e-6 || hi <= 1e-6) {
                    out.push(format!("part {k}: {ci} {a:?}-{b:?} and {p:?}-{q:?}"));
                }
            }
        }
    }
    out
}

proptest! {
    #![proptest_config(config(256))]

    /// MODEL-018, MODEL-025 (end-to-end check of the own core's figures):
    /// in the result a roof line is whole: no two lines of one code in
    /// one part lie on one straight line and share an end.
    #[test]
    fn no_line_of_a_roof_is_given_in_pieces(p in dormer_copies_project()) {
        let geos = run(&p).map_err(|e| fail(&p, e))?;
        if geos.is_empty() || geos.iter().any(|g| g.error.is_some()) {
            return Err(TestCaseError::reject("the own core refuses the job"));
        }
        let pieces = lines_in_pieces(&geos);
        prop_assert!(pieces.is_empty(), "{}\n{}", pieces.join("\n"), describe(&p));
    }
}

/// Pushes a CCW polygon out by `d` with mitred corners.
fn offset(pts: &[Point2], d: f64) -> Vec<Point2> {
    let n = pts.len();
    let line = |i: usize| {
        let (a, b) = (pts[i], pts[(i + 1) % n]);
        let len = a.distance(b);
        let (nx, ny) = ((b.y - a.y) / len, -(b.x - a.x) / len);
        (
            Point2::new(a.x + nx * d, a.y + ny * d),
            Point2::new(b.x - a.x, b.y - a.y),
        )
    };
    (0..n)
        .map(|i| {
            let (p0, d0) = line((i + n - 1) % n);
            let (p1, d1) = line(i);
            let den = d0.x * d1.y - d0.y * d1.x;
            let t = ((p1.x - p0.x) * d1.y - (p1.y - p0.y) * d1.x) / den;
            Point2::new(p0.x + d0.x * t, p0.y + d0.y * t)
        })
        .collect()
}

/// Area of a planar 3D polygon.
fn newell(poly: &[[f64; 3]]) -> [f64; 3] {
    let mut n = [0.0; 3];
    for (i, a) in poly.iter().enumerate() {
        let b = poly[(i + 1) % poly.len()];
        n[0] += (a[1] - b[1]) * (a[2] + b[2]);
        n[1] += (a[2] - b[2]) * (a[0] + b[0]);
        n[2] += (a[0] - b[0]) * (a[1] + b[1]);
    }
    n
}

fn area3(poly: &[[f64; 3]]) -> f64 {
    let n = poly.len();
    let mut s = [0.0; 3];
    for i in 0..n {
        let (a, b) = (poly[i], poly[(i + 1) % n]);
        s[0] += a[1] * b[2] - a[2] * b[1];
        s[1] += a[2] * b[0] - a[0] * b[2];
        s[2] += a[0] * b[1] - a[1] * b[0];
    }
    (s[0] * s[0] + s[1] * s[1] + s[2] * s[2]).sqrt() / 2.0
}

// ------------------------------------------- deductions larger than a face

/// A roof window of up to 6 x 6 m: larger than many faces, so its whole size (`width x height`) can be more than its face has.
fn large_window() -> impl Strategy<Value = RoofWindow> {
    (0.5..10.0f64, 0.5..8.0f64, 0.4..6.0f64, 0.4..6.0f64).prop_map(|(x, y, width, height)| {
        RoofWindow {
            x,
            y,
            width,
            height,
        }
    })
}

/// Like [`any_project`], with windows up to 6 x 6 m.
fn overcut_project() -> impl Strategy<Value = Project> {
    (any_project(), prop::collection::vec(large_window(), 1..4)).prop_map(|(mut p, windows)| {
        p.windows = windows;
        p
    })
}

/// TEST-002: no face is below zero (GEO-005, MODEL-019), whatever the size of
/// its windows, and never silently: the warning `cut_exceeds_face` is there
/// exactly when the windows of a face at their whole size are larger than what
/// the face has beside its other cuts, its value is the area missing and it
/// names the walls of those faces. The run must draw such windows, or it would
/// guard nothing.
#[test]
fn a_negative_face_area_always_carries_cut_exceeds_face() {
    use std::cell::Cell;
    use tectora_core::check::{OVERCUT_TOL, WarningKind};

    let mut runner = proptest::test_runner::TestRunner::new(config(256));
    let short = Cell::new(0usize);
    let result = runner.run(&overcut_project(), |p| {
        let geos = run(&p).map_err(|e| fail(&p, e))?;
        // A window larger than its face takes what lies on the face
        // (MODEL-019): no face goes below zero, and the window is
        // warned about (GEO-005).
        for (i, g) in geos.iter().enumerate() {
            // What the face would have with its windows taken whole.
            let mut left: Vec<f64> = g.faces.iter().map(|f| f.area).collect();
            for w in &g.window_cuts {
                left[w.face] += w.taken - w.width * w.height;
            }
            for (k, f) in g.faces.iter().enumerate() {
                prop_assert!(
                    f.area >= -1e-9,
                    "part {i} face {k}: {}\n{}",
                    f.area,
                    describe(&p)
                );
                let windows: f64 = (g.window_cuts.iter())
                    .filter(|w| w.face == k)
                    .map(|w| w.width * w.height)
                    .sum();
                if windows > f.area + f.deducted + OVERCUT_TOL {
                    short.set(short.get() + 1);
                    prop_assert!(left[k] < -OVERCUT_TOL, "part {i} face {k}: {}", left[k]);
                }
            }
            let missing: f64 = (left.iter().filter(|a| **a < -OVERCUT_TOL))
                .map(|a| -a)
                .sum();
            let warned: Vec<_> = (g.warnings.iter())
                .filter(|w| w.kind == WarningKind::CutExceedsFace)
                .collect();
            prop_assert_eq!(
                warned.len(),
                usize::from(missing > 0.0),
                "part {}: {:?}, {} m2\n{}",
                i,
                g.warnings,
                missing,
                describe(&p)
            );
            for w in warned {
                prop_assert!((w.value - missing).abs() < 1e-9, "{w:?}, {missing}");
                // The walls of those faces and no others.
                let walls: std::collections::BTreeSet<usize> = (g.faces.iter().enumerate())
                    .filter(|(k, f)| left[*k] < -OVERCUT_TOL && f.edge != usize::MAX)
                    .map(|(_, f)| f.edge)
                    .collect();
                prop_assert_eq!(&w.edges, &walls.into_iter().collect::<Vec<_>>());
                // The largest window booked on those faces.
                let largest = (g.window_cuts.iter())
                    .filter(|c| left[c.face] < -OVERCUT_TOL)
                    .map(|c| c.width * c.height)
                    .fold(0.0, f64::max);
                let named = w.item.and_then(|k| p.windows.get(k));
                prop_assert_eq!(named.map(|w| w.width * w.height), Some(largest));
            }
        }

        Ok(())
    });
    if let Err(e) = result {
        panic!("{e}");
    }
    assert!(
        short.get() > 0,
        "no case drew a window larger than its face: the property guards nothing"
    );
}

// ------------------------------------------------------ check session file

/// Plan `check-session`, AC 9: whatever lies in a job's check file
/// (`.activity/<id>.check.json`: arbitrary bytes, or the plan's shape with
/// arbitrary values), an AI save never panics and is refused only with the
/// check session's own codes; a damaged or impossible file never locks the
/// job (fail open), and the job still loads afterwards.
fn check_file_value() -> impl Strategy<Value = serde_json::Value> {
    let num = prop_oneof![
        any::<u64>().prop_map(serde_json::Value::from),
        any::<i64>().prop_map(serde_json::Value::from),
        any::<f64>()
            .prop_filter("finite", |f| f.is_finite())
            .prop_map(serde_json::Value::from),
        Just(serde_json::Value::Null),
        ".{0,40}".prop_map(serde_json::Value::from),
    ];
    (
        num.clone(),
        num.clone(),
        num.clone(),
        num.clone(),
        any::<bool>(),
        any::<bool>(),
        0usize..300,
    )
        .prop_map(|(format, next, started, last, open, handed, findings)| {
            let finding = serde_json::json!({ "id": next, "check": 1, "summary": "x" });
            serde_json::json!({
                "format": format,
                "next_check": next,
                "next_finding": next,
                "cycle": { "checks_finished": next, "extra_rounds": 0, "handed_over": handed, "since_ms": started },
                "open": if open {
                    serde_json::json!({ "seq": next, "check_id": "c1-0123abcd", "actor": "Claude (check)",
                                        "started_ms": started, "last_call_ms": last,
                                        "design_digest": "", "evidence_digest": "", "summary": "s", "roof_check": null })
                } else { serde_json::Value::Null },
                "checks": [],
                "findings": vec![finding; findings],
                "unsure_confirmed": [],
                "events": []
            })
        })
}

fn save_beside_check_file(bytes: &[u8]) -> Result<(), TestCaseError> {
    use tectora_core::store::{CheckedSave, Store};
    static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let n = N.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!(
        "tectora-prop-check-file-{}-{n}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    let store = Store::new(dir.clone()).unwrap();
    let p = tectora_core::examples::find("gable").unwrap().project();
    let id = store.save(None, &p).unwrap();
    std::fs::create_dir_all(store.activity_dir()).unwrap();
    std::fs::write(store.activity_dir().join(format!("{id}.check.json")), bytes).unwrap();
    let mut next = p.clone();
    next.parts[0].edges[0].overhang += 0.1;
    let r = catch_unwind(AssertUnwindSafe(|| {
        store.save_as_checked(&id, &next, "Claude", "Wider overhang", Some(&p))
    }));
    let _ = std::fs::remove_dir_all(&dir);
    match r {
        Err(_) => Err(TestCaseError::fail("the save panicked")),
        Ok(Ok(CheckedSave::Saved { .. })) => Ok(()),
        Ok(Ok(CheckedSave::Conflict { .. })) => Err(TestCaseError::fail("conflict")),
        Ok(Err(e)) if ["check_open", "fix_rounds_used"].contains(&e.code()) => Ok(()),
        Ok(Err(e)) => Err(TestCaseError::fail(format!("refused {}: {e}", e.code()))),
    }
}

proptest! {
    #![proptest_config(config(64))]

    #[test]
    fn any_bytes_as_check_file_never_panic_or_lock_the_job(
        bytes in proptest::collection::vec(any::<u8>(), 0..2048),
    ) {
        save_beside_check_file(&bytes)?;
    }

    #[test]
    fn any_check_file_shaped_json_never_panics_a_save(v in check_file_value()) {
        save_beside_check_file(&serde_json::to_vec(&v).unwrap())?;
    }
}

// ------------------------------------- check session: legal calls at limits

/// One call of the check session, with what it carries.
#[derive(Debug, Clone)]
enum CheckOp {
    Start,
    /// A finding with every text at `chars` characters of `ch`, on a
    /// target of kind `target` (0 none, 1 wall, 2 the out-of-range
    /// reading, 3 the sheet).
    Report {
        chars: usize,
        ch: char,
        target: u8,
        note: bool,
    },
    /// A finish: 0 passes, 1 a scale slip (`sheet_mm` 0.5), 2 every
    /// reading off, 3 counts off, 4 the scale not checked; earlier
    /// findings answered `resolved` when `resolve`.
    Finish {
        how: u8,
        resolve: bool,
        chars: usize,
        ch: char,
    },
    Cancel,
    Accept,
    UserSave,
    AiSave,
}

fn check_op() -> impl Strategy<Value = CheckOp> {
    let ch = prop_oneof![Just('\u{1F3E0}'), Just('"'), Just('ř'), Just('a')];
    prop_oneof![
        3 => Just(CheckOp::Start),
        6 => (0usize..2500, ch.clone(), 0u8..4, any::<bool>())
            .prop_map(|(chars, ch, target, note)| CheckOp::Report { chars, ch, target, note }),
        3 => (0u8..5, any::<bool>(), 0usize..1200, ch)
            .prop_map(|(how, resolve, chars, ch)| CheckOp::Finish { how, resolve, chars, ch }),
        1 => Just(CheckOp::Cancel),
        1 => Just(CheckOp::Accept),
        1 => Just(CheckOp::UserSave),
        1 => Just(CheckOp::AiSave),
    ]
}

/// The job of the property: the gable with a roof plan at 1:100, a reading
/// kept and flagged out of its range (300 000) and 60 more readings.
fn check_property_job() -> Project {
    use tectora_core::model::{Evidence, EvidenceSheet, Reading, ReadingKind, SheetRole};
    let mut p = tectora_core::examples::find("gable").unwrap().project();
    let reading = |id: u32, kind: ReadingKind, value: f64| Reading {
        id,
        kind,
        value,
        text: format!("{value}"),
        sheet: Some(0),
        at_sheet_mm: Some([100.0, 200.0]),
        part: Some(0),
        wall: Some(0),
        pitch_deg: None,
        unsure: false,
        note: String::new(),
    };
    let mut readings = vec![reading(1, ReadingKind::EaveHeight, 300_000.0)];
    readings.extend((2..=61).map(|id| reading(id, ReadingKind::RoofArea, 100.0)));
    p.evidence = Some(Evidence {
        sheets: vec![EvidenceSheet {
            file: "roofplan.pdf".into(),
            page: 0,
            role: SheetRole::RoofPlan,
            title: String::new(),
            scale: Some(100.0),
            origin_sheet_mm: None,
        }],
        readings,
        next_reading_id: 62,
    });
    p
}

fn run_check_ops(ops: &[CheckOp]) -> Result<(), TestCaseError> {
    use tectora_core::checksession::*;
    use tectora_core::store::{Store, now_ms};
    static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let n = N.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dir =
        std::env::temp_dir().join(format!("tectora-prop-check-ops-{}-{n}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let store = Store::new(dir.clone()).unwrap();
    let id = store.save(None, &check_property_job()).unwrap();
    let mut handle: Option<String> = None;
    let mut readings: Vec<u32> = Vec::new();
    let mut result = Ok(());
    for op in ops {
        let ok = match op.clone() {
            CheckOp::Start => store
                .start_check(&id, "Claude (check)", "Checking")
                .map(|s| {
                    readings = s
                        .project
                        .evidence
                        .as_ref()
                        .map(|e| e.readings.iter().map(|r| r.id).collect())
                        .unwrap_or_default();
                    handle = Some(s.check.check_id);
                })
                .is_ok(),
            CheckOp::Report {
                chars,
                ch,
                target,
                note,
            } => {
                let Some(h) = handle.clone() else { continue };
                let text: String = std::iter::repeat_n(ch, chars).collect();
                let mut t = FindingTarget::default();
                match target {
                    1 => {
                        t.part = Some(0);
                        t.wall = Some(0);
                    }
                    2 => t.reading = Some(1),
                    3 => t.sheet = Some(0),
                    _ => {}
                }
                store
                    .report_finding(
                        &h,
                        NewFinding {
                            severity: if note {
                                Severity::Note
                            } else {
                                Severity::Error
                            },
                            checklist: ChecklistItem::Outline,
                            summary: text.clone(),
                            detail: text.clone(),
                            about: Some(text.clone()),
                            target: t,
                            drawing: Some(DrawingRef {
                                file: text.clone(),
                                page: 9999,
                                at_sheet_mm: Some([-99_999.123_456_789, 99_999.987_654_321]),
                            }),
                            expected: Some(-99_999.123_456_789_02),
                            actual: Some(99_999.987_654_321),
                            unit: Some(Unit::M),
                        },
                    )
                    .is_ok()
            }
            CheckOp::Finish {
                how,
                resolve,
                chars,
                ch,
            } => {
                let Some(h) = handle.clone() else { continue };
                let text: String = std::iter::repeat_n(ch, chars.max(1)).collect();
                let file = match store.read_check(&id) {
                    CheckRead::File(f) => *f,
                    _ => continue,
                };
                let reported: Vec<ChecklistItem> = file
                    .findings
                    .iter()
                    .filter(|f| file.open.as_ref().is_some_and(|o| o.seq == f.check))
                    .map(|f| f.checklist)
                    .collect();
                let checklist = CHECKLIST
                    .iter()
                    .map(|&item| ChecklistAnswer {
                        item,
                        result: if reported.contains(&item) {
                            AnswerResult::Finding
                        } else if how == 4 && item == ChecklistItem::Scale {
                            AnswerResult::CannotCheck
                        } else {
                            AnswerResult::Ok
                        },
                        note: text.clone(),
                        sheet: Some(0),
                        dimensions: if how == 1 {
                            vec![
                                Dimension {
                                    written_m: 100.0,
                                    sheet_mm: 0.5,
                                },
                                Dimension {
                                    written_m: 10.0,
                                    sheet_mm: 100.0,
                                },
                            ]
                        } else {
                            vec![
                                Dimension {
                                    written_m: 10.0,
                                    sheet_mm: 100.0,
                                },
                                Dimension {
                                    written_m: 8.0,
                                    sheet_mm: 80.0,
                                },
                            ]
                        },
                        counted: Some(Counted {
                            dormers: if how == 3 { 7 } else { 0 },
                            windows: 0,
                            chimneys: 0,
                        }),
                    })
                    .collect();
                let input = FinishInput {
                    summary: text.clone(),
                    checklist,
                    readings: readings
                        .iter()
                        .map(|&r| Reread {
                            id: r,
                            value: Some(if how == 2 {
                                3.0
                            } else if r == 1 {
                                99_999.0
                            } else {
                                100.0
                            }),
                            text: text.clone(),
                            cannot_read: false,
                            note: text.clone(),
                        })
                        .collect(),
                    rechecked: file
                        .earlier_findings()
                        .iter()
                        .map(|f| RecheckAnswer {
                            finding: f.id,
                            resolved: resolve,
                            note: text.clone(),
                        })
                        .collect(),
                };
                store
                    .finish_check(&h, input)
                    .map(|o| {
                        let stored = store
                            .read_check(&id)
                            .file()
                            .map(|f| f.open_findings().count());
                        assert_eq!(
                            stored,
                            Some(o.outcome.findings_open),
                            "findings_open is what is stored"
                        );
                    })
                    .is_ok()
            }
            CheckOp::Cancel => store.cancel_check(&id, "Codex", "chat closed").is_ok(),
            CheckOp::Accept => store.mark_reviewed(&id, now_ms()).is_ok(),
            CheckOp::UserSave => {
                let base = store.load(&id).unwrap();
                let mut next = base.clone();
                next.parts[0].edges[1].overhang += 0.01;
                store.save_checked(&id, &next, &base).is_ok()
            }
            CheckOp::AiSave => {
                let base = store.load(&id).unwrap();
                let mut next = base.clone();
                next.parts[0].edges[0].overhang += 0.01;
                store
                    .save_as_checked(&id, &next, "Claude", "Wider overhang", Some(&base))
                    .is_ok()
            }
        };
        let read = store.read_check(&id);
        match (&read, ok) {
            (CheckRead::Missing, _) => {}
            (CheckRead::File(f), _) => {
                if f.findings.len() > MAX_FINDINGS_KEPT
                    || f.findings.iter().any(|x| x.id >= f.next_finding)
                {
                    result = Err(TestCaseError::fail(format!("after {op:?}: limits broken")));
                    break;
                }
            }
            (other, _) => {
                result = Err(TestCaseError::fail(format!(
                    "after {op:?} (ok: {ok}) the check file reads as {other:?}"
                )));
                break;
            }
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
    result
}

proptest! {
    #![proptest_config(config(24))]

    /// fix-r1 F1 (TEST-001, ARCH-001, ERR-001): whatever sequence of legal
    /// check calls, texts at their limits in 4-byte characters and escaped
    /// quotes, a scale slip, a job reading out of its range: after every
    /// call the check file the store wrote reads back as a file, within its
    /// limits, and `findings_open` of a finish is what the file holds.
    #[test]
    fn any_sequence_of_check_calls_writes_a_file_that_reads_back(
        ops in proptest::collection::vec(check_op(), 1..40),
    ) {
        run_check_ops(&ops)?;
    }
}

/// Jobs a run of the pose properties has failed on by the own core, asked
/// every time and not only when they are drawn again (the runner keeps no
/// file of its failures): the roof is the own core's and has the same totals
/// from every corner, turned, moved and mirrored.
#[test]
fn jobs_the_pose_properties_failed_on_stay_right_by_the_own_core() {
    // `mixed_eaves_mirror_swaps_verge_sides`, 5000 cases: an internal error
    // as drawn, 63.993511 m2 mirrored.
    let sliver = project(
        [
            ((0.0, 0.0), 10.0, 2.0, 0.0),
            ((7.701386548259012, 0.0), 90.0, 2.0, 0.0),
            (
                (7.701386548259012, 1.7),
                10.0,
                4.465158779178202,
                0.01962166557904313,
            ),
            ((13.566802979063073, 1.7), 30.0, 3.368971131318822, 0.0),
            (
                (13.566802979063073, 0.0),
                10.831464789221519,
                2.922399077570209,
                0.6540270151471328,
            ),
            ((17.175381604020135, 0.0), 21.68799105855205, 2.0, 0.0),
            (
                (17.175381604020135, 4.0),
                23.86726883546676,
                3.6119330143197663,
                0.0,
            ),
            ((0.0, 4.0), 10.0, 2.0, 0.0),
        ]
        .map(|((x, y), pitch, eave, ov)| edge(Point2::new(x, y), pitch, eave, ov))
        .to_vec(),
    );
    let mut with_chimney = sliver.clone();
    with_chimney.chimneys.push(Chimney {
        corners: [
            (2.6007183597242007, 2.94138783814393),
            (2.05052478170327, 3.3017347331644484),
            (1.5241718497545924, 2.4980757952564066),
            (2.0743654277755232, 2.137728900235888),
        ]
        .map(|(x, y)| Point2::new(x, y))
        .to_vec(),
        height: 9.0,
    });
    for p in [&sliver, &with_chimney] {
        let same = |q: &Project, swap: bool| {
            let (a, b) = poses(p, q).unwrap_or_else(|e| panic!("{e}"));
            same_totals(&totals(&a), &totals(&b), swap)
                .unwrap_or_else(|e| panic!("{e}\n{}", describe(q)));
        };
        same(&mirrored(p), true);
        for k in 1..p.parts[0].edges.len() {
            let mut q = p.clone();
            q.parts[0].edges.rotate_left(k);
            same(&q, false);
        }
        for deg in [37.0, 90.0, 180.0, 270.0f64] {
            let (s, c) = deg.to_radians().sin_cos();
            let turned = |v: Point2| Point2::new(v.x * c - v.y * s, v.x * s + v.y * c);
            same(&transform(p, turned, |a| a + deg.to_radians()), false);
        }
        let moved = |v: Point2| Point2::new(v.x + 39.68, v.y - 15.09);
        same(&transform(p, moved, |a| a), false);
    }
    // Without the chimney the area by hand
    // (`a_plane_a_tenth_of_a_millimetre_wide_at_its_eave_is_one_in_any_pose`
    // of `tectora-roof`).
    let area = totals(&run(&sliver).unwrap()).1;
    assert!((area - 63.993511).abs() <= 1e-5, "{area}");
}
