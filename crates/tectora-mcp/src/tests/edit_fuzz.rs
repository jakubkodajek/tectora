//! The edit fuzzer: random sequences of MCP writes on example jobs, with the
//! rules every write must keep checked after each step. It runs a few
//! sequences in every test run (so the gate and the Stop hook run it after
//! every change) and many with a new seed every night
//! (`.github/workflows/hunt.yml`).
//!
//! The arguments are generated from each tool's own input schema, with
//! values a roofer or an AI client could type plus odd ones (negative,
//! zero, huge, just past a bound), so a new tool or a new field is fuzzed
//! without a change here. After each call:
//!
//! 1. no panic: a kernel panic answered as "roof calculation failed" fails;
//! 2. a refused write saves nothing: the job on disk is the job before;
//! 3. an accepted write keeps the editor's write rules
//!    ([`tectora_core::edit::check_written`]): what MCP saves, the editor
//!    would have saved too (the lesson of the four write routes, see
//!    `memory/lessons-learned.md`);
//! 4. an accepted write adds no input problem ([`Project::problems`]) the
//!    job did not have;
//! 5. the saved job loads again and is within the input limits;
//! 6. every call answers within [`SLOW`];
//! 7. a `revert_to` of a change gives the job as it was before that change,
//!    a `revert_last_change` the job as it was before the latest change no
//!    revert undid, and Revert all of an open review (`revert_review`, what
//!    the app's button runs) the job as the user last settled it. Nobody
//!    else edits the job here, so each is a state the job was stored in,
//!    recorded by the fuzzer itself ([`Known`]), and is never refused
//!    (`INP-007`). Rules 3 and 4 are not asked of it: they compare with the
//!    job just before the revert, while the stored state may carry a fault
//!    it already had when it was saved (a roof opening an edit of the walls
//!    left past the eave), and that comes back with it. A revert that names
//!    no recorded state (nothing left to undo, a time that is not the latest
//!    change's) keeps rules 3 and 4.
//!
//! A failure prints its seed, case and the whole sequence as JSON. Replay it
//! with `TECTORA_FUZZ_REPLAY=<file with that JSON> cargo test -p tectora-mcp
//! edit_fuzz -- --nocapture`, then turn it into a named regression test.
//!
//! `TECTORA_FUZZ_VERBOSE=1` prints every call and its answer.
//! `TECTORA_FUZZ_CASES` (default 28), `TECTORA_FUZZ_STEPS` (default 8) and
//! `TECTORA_FUZZ_SEED` (default fixed) set the run.

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use serde_json::{Map, Value, json};
use tectora_core::jobcommands;
use tectora_core::model::Project;
use tectora_core::store::{Store, now_ms};

use crate::Server;
use crate::tools::tools;

/// The longest one call may take before it counts as a hang. The work bound
/// stops a calculation long before; this catches loops outside it.
const SLOW: Duration = Duration::from_secs(30);

/// The MCP writes that edit one job's roof: what the fuzzer calls. Library,
/// file, export, settings, check and bug-report tools are left out (their
/// own tests cover them; they touch more than one job or the disk outside
/// the library). [`REVERT_TO`] and [`REVERT_REVIEW`] are drawn beside them:
/// they name a change by its time, which no schema can generate.
const WRITES: &[&str] = &[
    "update_edges",
    "set_outline",
    "add_part",
    "set_openings",
    "add_object",
    "revert_last_change",
    "edit_walls",
    "transform_part",
    "transform_items",
    "place_item",
    "update_opening",
    "add_shape_part",
    "delete_items",
    "face_to_part",
    "set_part_height",
    "set_tower",
    "add_dormer",
    "update_dormer",
    "set_manual",
    "set_roof_options",
    "roof_helper",
];

/// The MCP tool `revert_to`. Its step holds `entry`, the change to revert
/// from counted from the newest (0) and round again past the oldest, instead
/// of `ts_ms`: a replayed job has other times. [`NO_ENTRY`] is a time no
/// change has.
const REVERT_TO: &str = "revert_to";
const NO_ENTRY: usize = 99;
/// A time no change and no review has.
const NO_TIME: u64 = 1;

/// The app's Revert all of the waiting review
/// ([`jobcommands::revert_changes`] with `review`): no MCP tool, for only the
/// user settles a review. Its step holds `stale`: the review of another time.
const REVERT_REVIEW: &str = "revert_review";

/// The MCP tool `revert_last_change`, one of [`WRITES`]: its schema is enough
/// to generate it, but it is judged as a revert.
const REVERT_LAST: &str = "revert_last_change";

const REVERTS: &[&str] = &[REVERT_TO, REVERT_REVIEW];

/// Input problems ([`Project::problems`]) a write may still introduce: ones
/// accepted with a warning by decision, and known findings of a hunt ledger
/// whose fix has not landed yet (each with its id; it leaves the list with
/// the fix).
const PROBLEMS_A_WRITE_MAY_ADD: &[(&str, &str)] = &[
    // Accepted with a warning by decision of hunt 2026-12-26-nonsense
    // (existing tests rely on it): these stay.
    ("walls_overlap", "accepted with a warning (hunt 2026-12-26)"),
    (
        "zero_length_wall",
        "accepted with a warning (hunt 2026-12-26)",
    ),
];

/// Tools that put something on the roof: chosen more often in the first
/// steps, so later steps have objects to move, resize and delete.
const ADDS: &[&str] = &[
    "add_object",
    "add_dormer",
    "set_openings",
    "set_tower",
    "add_part",
];

const EXAMPLES: &[&str] = &[
    "gable", "hip", "half-hip", "pyramid", "shed", "l-shape", "t-shape", "u-shape",
];

/// SplitMix64: small, fast and the same on every platform, so a seed
/// reproduces a sequence anywhere.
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
    fn chance(&mut self, p: f64) -> bool {
        self.unit() < p
    }
    fn unit(&mut self) -> f64 {
        (self.next() >> 11) as f64 / (1u64 << 53) as f64
    }
    fn range(&mut self, lo: f64, hi: f64) -> f64 {
        lo + (hi - lo) * self.unit()
    }
    fn pick<'a, T>(&mut self, items: &'a [T]) -> &'a T {
        &items[self.below(items.len())]
    }
}

fn env_u64(name: &str, default: u64) -> u64 {
    std::env::var(name)
        .ok()
        .and_then(|v| v.trim().parse().ok())
        .unwrap_or(default)
}

/// A number for the field `key`: mostly a value a roofer could type, now and
/// then one that is odd or just past a bound.
fn number(rng: &mut Rng, key: &str, schema: &Value) -> f64 {
    let key = key.trim_end_matches("[]");
    let (min, max) = (schema["minimum"].as_f64(), schema["maximum"].as_f64());
    if let (Some(lo), Some(hi)) = (min, max) {
        if rng.chance(0.85) {
            return rng.range(lo, hi);
        }
        return *rng.pick(&[lo, hi, lo - 0.001, hi + 0.001]);
    }
    if rng.chance(0.08) {
        return *rng.pick(&[0.0, -0.001, 1e-6, -1.0, 1e4, -1e4, 0.049, 0.051]);
    }
    let v = if key.ends_with("deg") || key == "deg" {
        if rng.chance(0.5) {
            *rng.pick(&[
                0.0, 2.0, 15.0, 30.0, 45.0, 60.0, 75.0, 75.1, 85.0, 85.1, 89.9, 90.0, 180.0, -15.0,
            ])
        } else {
            rng.range(0.0, 90.0)
        }
    } else if matches!(
        key,
        "x" | "y"
            | "dx"
            | "dy"
            | "start"
            | "centre"
            | "center"
            | "point"
            | "corners"
            | "points"
            | "a"
            | "b"
    ) {
        // The example buildings lie in about 0..12 x 0..10 m.
        if rng.chance(0.85) {
            rng.range(0.0, 12.0)
        } else {
            rng.range(-4.0, 20.0)
        }
    } else if key.contains("height") || key == "rise" || key == "hip" || key == "ridge" {
        if rng.chance(0.1) {
            *rng.pick(&[200.0, 999.0, 1001.0, -0.5])
        } else {
            rng.range(0.0, 14.0)
        }
    } else if key.contains("overhang") {
        if rng.chance(0.1) {
            *rng.pick(&[3.0, 3.01, 19.9, 20.1, -0.2])
        } else {
            rng.range(0.0, 1.5)
        }
    } else {
        rng.range(-0.5, 12.0)
    };
    (v * 1000.0).round() / 1000.0
}

fn integer(rng: &mut Rng, key: &str, schema: &Value) -> i64 {
    let (min, max) = (schema["minimum"].as_i64(), schema["maximum"].as_i64());
    let (lo, hi) = match key {
        // Copies and segments multiply the work: keep them small, the work
        // bound has its own tests.
        "copies" => (0, 2),
        "segments" => (0, 8),
        "sides" => (3, 12),
        "material" => (1, 6),
        // Indices: mostly the first items, which the job has.
        "index" | "part" | "edge" | "after" | "point_index" | "indices[]" if rng.chance(0.8) => {
            (0, 1)
        }
        _ => (min.unwrap_or(0), max.unwrap_or(4).min(min.unwrap_or(0) + 4)),
    };
    if rng.chance(0.05) {
        return *rng.pick(&[-1, 99]);
    }
    lo + rng.below((hi - lo + 1).max(1) as usize) as i64
}

/// A value for `schema` (the field `key`), for the job `id`.
fn value(rng: &mut Rng, key: &str, schema: &Value, id: &str, depth: usize) -> Value {
    if let Some(e) = schema["enum"].as_array() {
        return rng.pick(e).clone();
    }
    let ty = match &schema["type"] {
        Value::String(t) => t.clone(),
        Value::Array(ts) => {
            let ts: Vec<&str> = ts.iter().filter_map(Value::as_str).collect();
            if ts.contains(&"null") && rng.chance(0.2) {
                return Value::Null;
            }
            ts.iter()
                .find(|t| **t != "null")
                .unwrap_or(&"string")
                .to_string()
        }
        _ if schema.get("properties").is_some() => "object".into(),
        _ => "string".into(),
    };
    match ty.as_str() {
        "number" => json!(number(rng, key, schema)),
        "integer" => json!(integer(rng, key, schema)),
        "boolean" => json!(rng.chance(0.5)),
        "string" => match key {
            "id" => json!(id),
            "summary" => json!("fuzz"),
            _ => json!(*rng.pick(&["a", "Štít", ""])),
        },
        "array" => {
            let items = &schema["items"];
            let lo = schema["minItems"].as_u64().unwrap_or(0) as usize;
            let numbers = matches!(items["type"].as_str(), Some("number" | "integer"));
            let hi = schema["maxItems"]
                .as_u64()
                .map_or(3, |m| m as usize)
                .min(if numbers { 2 } else { 3 });
            let n = if numbers && schema["maxItems"].is_null() && rng.chance(0.9) {
                // A point: two numbers.
                2
            } else if key == "corners" || key == "points" {
                3 + rng.below(3)
            } else {
                lo + rng.below(hi.saturating_sub(lo) + 1)
            };
            if depth > 4 {
                return json!([]);
            }
            // The items of `points` are points, not lists of points.
            let inner = format!("{key}[]");
            Value::Array(
                (0..n)
                    .map(|_| value(rng, &inner, items, id, depth + 1))
                    .collect(),
            )
        }
        "object" => {
            let required: Vec<&str> = schema["required"]
                .as_array()
                .map(|r| r.iter().filter_map(Value::as_str).collect())
                .unwrap_or_default();
            let mut out = Map::new();
            if let Some(props) = schema["properties"].as_object() {
                for (k, s) in props {
                    let keep = required.contains(&k.as_str())
                        || k == "id"
                        || k == "summary"
                        || (k == "apply" && depth == 0)
                        || rng.chance(if depth == 0 { 0.5 } else { 0.6 });
                    if keep && depth < 5 {
                        out.insert(k.clone(), value(rng, k, s, id, depth + 1));
                    }
                }
            }
            Value::Object(out)
        }
        _ => Value::Null,
    }
}

/// The count of each input problem of `p`, by code.
fn problem_counts(p: &Project) -> BTreeMap<String, usize> {
    let mut out = BTreeMap::new();
    for problem in p.problems() {
        *out.entry(problem.code.to_string()).or_insert(0) += 1;
    }
    out
}

fn new_server() -> Server {
    static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let n = N.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!(
        "tectora-mcp-fuzz-{}-{}-{n}",
        now_ms(),
        std::process::id()
    ));
    Server::new(Store::new(dir).unwrap())
}

/// One step's call, as the failure report shows it.
#[derive(Clone)]
struct Step {
    tool: String,
    args: Value,
}

/// The arguments of a [`REVERTS`] step.
fn revert_args(rng: &mut Rng, tool: &str, id: &str) -> Value {
    if tool == REVERT_TO {
        // Mostly one of the last few changes, now and then one that is not there.
        let entry = if rng.chance(0.05) {
            NO_ENTRY
        } else {
            rng.below(5)
        };
        json!({ "id": id, "entry": entry, "summary": "fuzz" })
    } else {
        json!({ "id": id, "stale": rng.chance(0.05) })
    }
}

/// A state the job was stored in: the job, and the times of the changes that
/// stand in it (made and not undone), oldest first.
#[derive(Clone)]
struct Stored {
    job: Project,
    standing: Vec<u64>,
}

/// What the fuzzer recorded of the job itself, so that no revert is judged by
/// the product's own reading of its log.
struct Known {
    /// The job as the AI made it: no change stands.
    created: Project,
    /// The state before each logged entry by its time (not the entry that
    /// made the job, which cannot be reverted).
    was: BTreeMap<u64, Stored>,
    /// The changes that stand now, oldest first.
    standing: Vec<u64>,
}

impl Known {
    fn new(created: Project) -> Self {
        Known {
            created,
            was: BTreeMap::new(),
            standing: Vec::new(),
        }
    }

    /// The state the undo of the latest standing change goes back to. `None`
    /// when no change stands, or `expect` (the `ts_ms` of the call) names
    /// another one.
    fn before_the_latest(&self, expect: &Value) -> Option<Stored> {
        let latest = self.standing.last()?;
        (expect.is_null() || expect.as_u64() == Some(*latest))
            .then(|| self.was.get(latest).cloned())
            .flatten()
    }

    /// Records the entry logged at `ts` by an accepted `tool` on the job
    /// `before`; `back` is the state a revert went back to.
    fn logged(&mut self, ts: u64, tool: &str, before: &Project, back: Option<&Stored>) {
        let mut now = match back {
            Some(b) => b.standing.clone(),
            // A revert to no recorded state: which changes stand is not known.
            None if tool == REVERT_LAST || REVERTS.contains(&tool) => Vec::new(),
            None => {
                let mut all = self.standing.clone();
                all.push(ts);
                all
            }
        };
        std::mem::swap(&mut self.standing, &mut now);
        let state = Stored {
            job: before.clone(),
            standing: now,
        };
        self.was.insert(ts, state);
    }
}

/// Makes the call of `step` on job `id`. A revert that names a real change or
/// an open review also gives the state it has to end in, and may not be
/// refused.
fn call(
    s: &mut Server,
    step: &Step,
    id: &str,
    known: &Known,
) -> (Result<(), String>, Option<Stored>) {
    match step.tool.as_str() {
        REVERT_TO => {
            let entry = step.args["entry"].as_u64().unwrap_or(0) as usize;
            let log = s.store.activity(id);
            // The oldest entry made the job and cannot be reverted: named only
            // while it is the only one.
            let changes = log.len().saturating_sub(1).max(1);
            let ts = (entry != NO_ENTRY)
                .then(|| log.iter().rev().nth(entry % changes))
                .flatten()
                .map_or(NO_TIME, |e| e.ts_ms);
            let args = json!({ "id": id, "ts_ms": ts, "summary": "fuzz" });
            let answer = s.call_tool(REVERT_TO, &args).map(|_| ());
            (answer, known.was.get(&ts).cloned())
        }
        REVERT_REVIEW => {
            let review = s.store.pending_review(id);
            let since = match &review {
                Some(r) if step.args["stale"] != json!(true) => r.since_ts_ms,
                _ => NO_TIME,
            };
            let store = &s.store;
            let answer = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                jobcommands::revert_changes(store, id, since, None, Some(true))
            }));
            let answer = match answer {
                Ok(Ok(_)) => Ok(()),
                Ok(Err(e)) => Err(format!("{}: {}", e.code, e.detail)),
                Err(_) => Err("roof calculation failed: Revert all panicked".into()),
            };
            // The user settles nothing in these sequences: every review goes
            // back to the job as the AI made it.
            let created = || Stored {
                job: known.created.clone(),
                standing: Vec::new(),
            };
            (answer, (since != NO_TIME).then(created))
        }
        REVERT_LAST => {
            let answer = s.call_tool(REVERT_LAST, &step.args).map(|_| ());
            (answer, known.before_the_latest(&step.args["ts_ms"]))
        }
        _ => (s.call_tool(&step.tool, &step.args).map(|_| ()), None),
    }
}

/// Runs `steps` on a new job made from `example`; returns the first broken
/// rule with the steps up to it.
fn run(
    example: &str,
    steps: &mut dyn FnMut(&str, usize) -> Option<Step>,
) -> Result<usize, (String, Vec<Step>)> {
    let mut s = new_server();
    let r = s
        .call_tool(
            "create_from_example",
            &json!({ "example_id": example, "name": "Fuzz", "summary": "start" }),
        )
        .map_err(|e| (format!("create_from_example {example}: {e}"), vec![]))?;
    let id = r["id"].as_str().unwrap().to_string();
    let created = s
        .store
        .load(&id)
        .map_err(|e| (format!("load the new job: {e}"), vec![]))?;
    let mut newest = s.store.activity(&id).last().map(|e| e.ts_ms);
    let mut known = Known::new(created);
    let mut done = Vec::new();
    let mut accepted = 0;
    for n in 0.. {
        let Some(step) = steps(&id, n) else { break };
        // The replayed job has another id: write this one's in.
        let mut args = step.args.clone();
        if args.get("id").is_some() {
            args["id"] = json!(id);
        }
        let step = Step {
            tool: step.tool,
            args,
        };
        done.push(step.clone());
        let before = s
            .store
            .load(&id)
            .map_err(|e| (format!("load before: {e}"), done.clone()))?;
        let t0 = Instant::now();
        let (answer, wanted) = call(&mut s, &step, &id, &known);
        let took = t0.elapsed();
        if std::env::var_os("TECTORA_FUZZ_VERBOSE").is_some() {
            let said = match &answer {
                Ok(_) => "ok".to_string(),
                Err(e) => e.chars().take(160).collect(),
            };
            eprintln!("{} {} -> {said}", step.tool, step.args);
        }
        let fail = |m: String| (m, done.clone());
        if took > SLOW {
            return Err(fail(format!(
                "{} took {took:?} (more than {SLOW:?})",
                step.tool
            )));
        }
        let after = s
            .store
            .load(&id)
            .map_err(|e| fail(format!("the job no longer loads after {}: {e}", step.tool)))?;
        let last = s.store.activity(&id).last().map(|e| e.ts_ms);
        if last != newest
            && let Some(ts) = last
        {
            known.logged(ts, &step.tool, &before, wanted.as_ref());
            newest = last;
        }
        match answer {
            Err(e) => {
                // `internal`: a check of the write itself failed.
                if e.starts_with("roof calculation failed") || e.starts_with("internal") {
                    return Err(fail(format!("{} panicked: {e}", step.tool)));
                }
                if wanted.is_some() {
                    return Err(fail(format!(
                        "{} refused to go back to a job that was stored: {e}",
                        step.tool
                    )));
                }
                if after != before {
                    return Err(fail(format!(
                        "{} was refused ({e}) but changed the saved job",
                        step.tool
                    )));
                }
            }
            Ok(()) => {
                let came_back = wanted.is_some();
                if wanted.is_some_and(|w| w.job != after) {
                    return Err(fail(format!(
                        "{} did not bring back the job it goes back to",
                        step.tool
                    )));
                }
                if after == before {
                    continue;
                }
                accepted += 1;
                if !came_back {
                    if let Err(e) = tectora_core::edit::check_written(Some(&before), &after) {
                        return Err(fail(format!(
                            "{} saved a job the editor refuses to save: {} ({})",
                            step.tool, e.code, e.detail
                        )));
                    }
                    let (old, new) = (problem_counts(&before), problem_counts(&after));
                    for (code, count) in &new {
                        let allowed = PROBLEMS_A_WRITE_MAY_ADD.iter().any(|(c, _)| c == code);
                        if !allowed && count > old.get(code).unwrap_or(&0) {
                            return Err(fail(format!(
                                "{} added the input problem {code}",
                                step.tool
                            )));
                        }
                    }
                }
                if let Err(e) = after.check_limits() {
                    return Err(fail(format!(
                        "{} saved a job over the input limits: {e}",
                        step.tool
                    )));
                }
            }
        }
    }
    Ok(accepted)
}

fn report(seed: u64, case: u64, example: &str, why: &str, steps: &[Step]) -> String {
    let seq: Vec<Value> = steps
        .iter()
        .map(|s| json!({ "tool": s.tool, "args": s.args }))
        .collect();
    let replay = json!({ "example": example, "steps": seq });
    let path = std::env::temp_dir().join(format!("tectora-fuzz-{seed}-{case}.json"));
    let _ = std::fs::write(
        &path,
        serde_json::to_string_pretty(&replay).unwrap_or_default(),
    );
    format!(
        "edit fuzzer: {why}\nseed {seed}, case {case}, example {example}; replay file {}\n{}",
        path.display(),
        serde_json::to_string(&replay).unwrap_or_default()
    )
}

#[test]
fn random_edit_sequences_keep_the_write_rules() {
    if let Ok(file) = std::env::var("TECTORA_FUZZ_REPLAY") {
        let replay: Value = serde_json::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
        let example = replay["example"].as_str().unwrap_or("gable").to_string();
        let steps: Vec<Step> = replay["steps"]
            .as_array()
            .unwrap()
            .iter()
            .map(|s| Step {
                tool: s["tool"].as_str().unwrap().into(),
                args: s["args"].clone(),
            })
            .collect();
        let mut it = steps.into_iter();
        if let Err((why, done)) = run(&example, &mut |_, _| it.next()) {
            panic!("{}", report(0, 0, &example, &why, &done));
        }
        return;
    }
    let seed = env_u64("TECTORA_FUZZ_SEED", 0x7EC7_0FA2);
    let cases = env_u64("TECTORA_FUZZ_CASES", 28);
    let length = env_u64("TECTORA_FUZZ_STEPS", 8) as usize;
    let list = tools();
    let schemas: BTreeMap<&str, Value> = list
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|t| {
            let name = t["name"].as_str()?;
            WRITES
                .contains(&name)
                .then(|| (name, t["inputSchema"].clone()))
        })
        .collect();
    assert_eq!(
        schemas.len(),
        WRITES.len(),
        "a tool of WRITES is no longer offered: update the list"
    );
    let drawn: Vec<&str> = WRITES.iter().chain(REVERTS).copied().collect();
    let mut accepted = 0;
    let mut failures = Vec::new();
    for case in 0..cases {
        let mut rng = Rng(seed ^ case.wrapping_mul(0xA24B_AED4_963E_E407));
        let example = *rng.pick(EXAMPLES);
        let mut next_step = |id: &str, n: usize| {
            if n >= length {
                return None;
            }
            let tool = if n < length / 2 && rng.chance(0.5) {
                *rng.pick(ADDS)
            } else if n >= length / 2 && rng.chance(0.15) {
                // Once there is something to revert.
                *rng.pick(REVERTS)
            } else {
                *rng.pick(&drawn)
            };
            let args = match schemas.get(tool) {
                Some(schema) => value(&mut rng, "", schema, id, 0),
                None => revert_args(&mut rng, tool, id),
            };
            Some(Step {
                tool: tool.into(),
                args,
            })
        };
        match run(example, &mut next_step) {
            Ok(n) => accepted += n,
            Err((why, steps)) => {
                failures.push(report(seed, case, example, &why, &steps));
                // Many failures of one run usually share a cause: show a few.
                if failures.len() >= 3 {
                    break;
                }
            }
        }
    }
    println!(
        "edit fuzzer: seed {seed}, {cases} sequences of {length} steps, {accepted} writes accepted and checked"
    );
    assert!(failures.is_empty(), "{}", failures.join("\n\n"));
}

/// Both reverts do their work in the fuzzer's own runner: without this they
/// could be refused every time and the fuzzer would pass while testing none.
#[test]
fn the_edit_fuzzer_reverts_to_a_change_and_the_whole_review() {
    let step = |tool: &str, args: Value| Step {
        tool: tool.into(),
        args,
    };
    let height = |h: f64| {
        let args = json!({ "id": "", "part": 0, "height": h, "summary": "fuzz" });
        step("set_part_height", args)
    };
    let to = |entry: usize| step(REVERT_TO, json!({ "id": "", "entry": entry }));
    let all = |stale: bool| step(REVERT_REVIEW, json!({ "id": "", "stale": stale }));
    let count = |steps: Vec<Step>| {
        let mut it = steps.into_iter();
        run("gable", &mut |_, _| it.next()).unwrap_or_else(|(why, _)| panic!("{why}"))
    };
    // Two changes, both reverted in one step, that revert taken back.
    assert_eq!(count(vec![height(4.0), height(5.0), to(1), to(0)]), 4);
    // Refused: a time no change has, a review of another time.
    assert_eq!(count(vec![height(4.0), to(NO_ENTRY), all(true)]), 1);
    // Revert all, and a second one with nothing left to revert.
    assert_eq!(
        count(vec![height(4.0), height(5.0), all(false), all(false)]),
        3
    );
}

/// Seed 11, case 254 (1200 sequences of 12 steps): walls drawn anew leave a
/// roof opening past the eave, Revert all takes it out, and the revert of
/// that revert brings the job back as it was stored, though no edit may put
/// an opening there (`INP-007`).
#[test]
fn a_revert_brings_back_an_opening_the_walls_left_past_the_eave() {
    let step = |tool: &str, args: Value| Step {
        tool: tool.into(),
        args,
    };
    let points = json!([[6.225, 1.342], [7.658, 9.22], [10000.0, 4.099]]);
    let part = json!({ "edges": [], "name": "a", "points": points });
    let outline = json!([[-3.464, 2.441], [0.038, 8.703], [5.205, 0.0]]);
    let edits = [
        step(
            "add_part",
            json!({ "id": "", "part": part, "summary": "fuzz" }),
        ),
        step(
            "add_object",
            json!({ "id": "", "kind": "roof_opening", "x": 4.855, "y": 6.232, "summary": "fuzz" }),
        ),
        step(
            "set_outline",
            json!({ "id": "", "points": outline, "summary": "fuzz" }),
        ),
    ];
    let all = step(REVERT_REVIEW, json!({ "id": "", "stale": false }));
    let back = step(REVERT_TO, json!({ "id": "", "entry": 0 }));

    // The fuzzer's own judgement of it.
    let mut it = edits.iter().chain([&all, &back]).cloned();
    let ran = run("u-shape", &mut |_, _| it.next());
    assert_eq!(ran.map_err(|(why, _)| why), Ok(5));

    // The same by hand, with the opening looked at.
    let mut s = new_server();
    let new = json!({ "example_id": "u-shape", "name": "Fuzz", "summary": "start" });
    let r = s.call_tool("create_from_example", &new).unwrap();
    let id = r["id"].as_str().unwrap().to_string();
    let created = s.store.load(&id).unwrap();
    for e in &edits {
        let mut args = e.args.clone();
        args["id"] = json!(id);
        s.call_tool(&e.tool, &args).unwrap();
    }
    let stored = s.store.load(&id).unwrap();
    assert_eq!(stored.roof_openings.len(), 1);
    let known = Known::new(created.clone());
    assert_eq!(call(&mut s, &all, &id, &known).0, Ok(()));
    let reverted = s.store.load(&id).unwrap();
    assert_eq!(reverted, created);
    let e = tectora_core::edit::check_written(Some(&reverted), &stored).unwrap_err();
    assert!(e.detail.starts_with("object_off_roof"), "{}", e.detail);
    assert_eq!(call(&mut s, &back, &id, &known).0, Ok(()));
    assert_eq!(s.store.load(&id).unwrap(), stored);
}

/// `revert_last_change` is judged by the state the fuzzer recorded before the
/// latest change that stands, whatever was reverted in between.
#[test]
fn the_edit_fuzzer_knows_what_the_last_change_goes_back_to() {
    let mut s = new_server();
    let new = json!({ "example_id": "gable", "name": "Fuzz", "summary": "start" });
    let r = s.call_tool("create_from_example", &new).unwrap();
    let id = r["id"].as_str().unwrap().to_string();
    let created = s.store.load(&id).unwrap();
    let mut known = Known::new(created.clone());
    // Makes the call, records it as `run` does and gives the recorded state
    // it had to end in.
    let mut go = |tool: &str, args: Value| {
        let mut args = args;
        args["id"] = json!(id);
        args["summary"] = json!("fuzz");
        let step = Step {
            tool: tool.into(),
            args,
        };
        let before = s.store.load(&id).unwrap();
        let logged = s.store.activity(&id).len();
        let (answer, wanted) = call(&mut s, &step, &id, &known);
        let log = s.store.activity(&id);
        if log.len() > logged {
            let ts = log.last().unwrap().ts_ms;
            known.logged(ts, tool, &before, wanted.as_ref());
        }
        (answer, wanted.map(|w| w.job), s.store.load(&id).unwrap())
    };
    let height = |h: f64| json!({ "part": 0, "height": h });
    let low = go("set_part_height", height(4.0)).2;
    let mid = go("set_part_height", height(5.0)).2;
    let high = go("set_part_height", height(6.0)).2;
    assert!(created != low && low != mid && mid != high);

    let to = |job: &Project| (Ok(()), Some(job.clone()), job.clone());
    // One more step back each time, not the revert taken back.
    assert_eq!(go(REVERT_LAST, json!({})), to(&mid));
    assert_eq!(go(REVERT_LAST, json!({})), to(&low));
    // That revert taken back: the job is `mid`, with two changes standing.
    assert_eq!(go(REVERT_TO, json!({ "entry": 0 })), to(&mid));
    assert_eq!(go(REVERT_LAST, json!({ "ts_ms": null })), to(&low));
    // A change after the reverts is the latest again.
    assert_eq!(go("set_part_height", height(7.0)).0, Ok(()));
    // Not the change the caller expects: no state to go back to, refused.
    let (answer, wanted, after) = go(REVERT_LAST, json!({ "ts_ms": 3 }));
    assert!(answer.unwrap_err().contains("revert_stale"));
    assert!(wanted.is_none() && after != low);
    assert_eq!(go(REVERT_LAST, json!({})), to(&low));
    assert_eq!(go(REVERT_LAST, json!({})), to(&created));
    // Only the entry that made the job is left.
    let (answer, wanted, after) = go(REVERT_LAST, json!({}));
    assert!(answer.is_err() && wanted.is_none());
    assert_eq!(after, created);
}

/// The walls of a wing drawn anew leave a roof opening past the eave, the
/// next change takes that opening off, and `revert_last_change` puts it back
/// where it was stored, though no edit may put an opening there (`INP-007`).
#[test]
fn the_last_change_reverted_brings_back_an_opening_past_the_eave() {
    let step = |tool: &str, args: Value| Step {
        tool: tool.into(),
        args,
    };
    let points = json!([[6.225, 1.342], [7.658, 9.22], [10000.0, 4.099]]);
    let part = json!({ "edges": [], "name": "a", "points": points });
    let outline = json!([[-3.464, 2.441], [0.038, 8.703], [5.205, 0.0]]);
    let edits = [
        step(
            "add_part",
            json!({ "id": "", "part": part, "summary": "fuzz" }),
        ),
        step(
            "add_object",
            json!({ "id": "", "kind": "roof_opening", "x": 4.855, "y": 6.232, "summary": "fuzz" }),
        ),
        step(
            "set_outline",
            json!({ "id": "", "points": outline, "summary": "fuzz" }),
        ),
    ];
    let later = step(
        "delete_items",
        json!({ "id": "", "items": [{ "kind": "roof_opening", "index": 0 }], "summary": "fuzz" }),
    );
    let last = step(REVERT_LAST, json!({ "id": "", "summary": "fuzz" }));

    // The fuzzer's own judgement of it.
    let mut it = edits.iter().chain([&later, &last]).cloned();
    let ran = run("u-shape", &mut |_, _| it.next());
    assert_eq!(ran.map_err(|(why, _)| why), Ok(5));

    // The same by hand, with the opening looked at.
    let mut s = new_server();
    let new = json!({ "example_id": "u-shape", "name": "Fuzz", "summary": "start" });
    let r = s.call_tool("create_from_example", &new).unwrap();
    let id = r["id"].as_str().unwrap().to_string();
    let mut on_job = |step: &Step| {
        let mut args = step.args.clone();
        args["id"] = json!(id);
        s.call_tool(&step.tool, &args).unwrap();
        s.store.load(&id).unwrap()
    };
    for e in &edits[..2] {
        on_job(e);
    }
    let stored = on_job(&edits[2]);
    assert_eq!(stored.roof_openings.len(), 1);
    let without = on_job(&later);
    assert_eq!(without.roof_openings.len(), 0);
    // What rules 3 and 4 would have called a defect.
    let e = tectora_core::edit::check_written(Some(&without), &stored).unwrap_err();
    assert!(e.detail.starts_with("object_off_roof"), "{}", e.detail);
    assert_eq!(on_job(&last), stored);
}

/// The generator reaches past the schema check: without this a fuzzer whose
/// every call is refused for its arguments passes while testing nothing.
#[test]
fn the_edit_fuzzer_gets_writes_accepted() {
    let list = tools();
    let mut s = new_server();
    let r = s
        .call_tool(
            "create_from_example",
            &json!({ "example_id": "gable", "name": "Fuzz", "summary": "start" }),
        )
        .unwrap();
    let id = r["id"].as_str().unwrap().to_string();
    let mut rng = Rng(1);
    let mut ok = 0;
    for _ in 0..60 {
        let tool = *rng.pick(ADDS);
        let schema = list
            .as_array()
            .unwrap()
            .iter()
            .find(|t| t["name"] == tool)
            .unwrap()["inputSchema"]
            .clone();
        let args = value(&mut rng, "", &schema, &id, 0);
        if s.call_tool(tool, &args).is_ok() {
            ok += 1;
        }
    }
    assert!(
        ok >= 5,
        "only {ok} of 60 generated additions were accepted: the generator no longer fits the schemas"
    );
}
