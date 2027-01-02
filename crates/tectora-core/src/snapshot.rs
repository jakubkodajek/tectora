//! The stored result of a job: the figures an offer was made with, kept in
//! the project so a later change of the design or of the roof engine shows
//! up as a difference instead of silently changing the numbers.

use std::collections::BTreeMap;

use schemars::JsonSchema;
use serde::{Deserialize, Deserializer, Serialize};

use crate::model::Project;

/// Version of the roof engine (this crate) that calculates the results.
pub const ENGINE_VERSION: &str = env!("CARGO_PKG_VERSION");

/// Values closer than this count as equal (results are kept to centimetres).
const TOLERANCE: f64 = 0.005;

#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
pub struct MaterialArea {
    pub material: u8,
    /// m²
    pub area: f64,
}

/// A number no material has makes the area not a number, so that the result
/// is dropped like one with any other impossible figure ([`figure`]).
impl<'de> Deserialize<'de> for MaterialArea {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        struct Read {
            material: serde_json::Number,
            #[serde(deserialize_with = "figure")]
            area: f64,
        }
        let r = Read::deserialize(d)?;
        let material = r.material.as_u64().and_then(|m| u8::try_from(m).ok());
        Ok(MaterialArea {
            material: material.unwrap_or_default(),
            area: material.map_or(f64::NAN, |_| r.area),
        })
    }
}

/// A figure of a stored result: `null`, which is how NaN and infinity are
/// written in JSON, reads as not a number. The value of a stored result
/// never stops the job from opening (`INP-003`); [`drop_impossible`] leaves
/// such a result out.
fn figure<'de, D: Deserializer<'de>>(d: D) -> Result<f64, D::Error> {
    Ok(Option::<f64>::deserialize(d)?.unwrap_or(f64::NAN))
}

/// [`figure`] for the line lengths.
fn figures<'de, D: Deserializer<'de>>(d: D) -> Result<BTreeMap<String, f64>, D::Error> {
    BTreeMap::deserialize(d).map(numbers)
}

/// [`figures`] for the further figures, which a result of an older Tectora
/// has none of.
fn further_figures<'de, D: Deserializer<'de>>(
    d: D,
) -> Result<Option<BTreeMap<String, f64>>, D::Error> {
    let read = Option::<BTreeMap<String, Option<f64>>>::deserialize(d)?;
    Ok(read.map(numbers))
}

/// Each `null` as not a number ([`figure`]).
fn numbers(read: BTreeMap<String, Option<f64>>) -> BTreeMap<String, f64> {
    read.into_iter()
        .map(|(k, v)| (k, v.unwrap_or(f64::NAN)))
        .collect()
}

/// The time of a stored result: a number that is no time (below zero, a
/// fraction, `null`, beyond `u64`) reads as the latest one, which
/// [`ResultSnapshot::impossible_time`] names (`INP-003`).
fn time<'de, D: Deserializer<'de>>(d: D) -> Result<u64, D::Error> {
    let n = Option::<serde_json::Number>::deserialize(d)?;
    Ok(n.and_then(|n| n.as_u64()).unwrap_or(u64::MAX))
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct ResultSnapshot {
    /// Roof engine version that calculated the result.
    pub engine_version: String,
    /// When it was stored, ms since the Unix epoch.
    #[serde(deserialize_with = "time")]
    pub taken_ms: u64,
    /// Roof area, m².
    #[serde(deserialize_with = "figure")]
    pub roof_area: f64,
    /// Ridge height, m.
    #[serde(deserialize_with = "figure")]
    pub ridge_height: f64,
    /// Line lengths by line code, m.
    #[serde(deserialize_with = "figures")]
    pub lines_by_code: BTreeMap<String, f64>,
    #[serde(default)]
    pub area_by_material: Vec<MaterialArea>,
    /// Further figures by key (`DATA-009`): `covering:<material>:line:<code>`,
    /// the line rows by covering, m. Absent in a result an older Tectora
    /// stored; a key of a family this one does not know is kept.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "further_figures"
    )]
    pub figures: Option<BTreeMap<String, f64>>,
}

/// Most further figures of a stored result.
pub const MAX_STORED_FIGURES: usize = 1024;
/// Longest key of a further figure, in characters.
pub const MAX_FIGURE_KEY_CHARS: usize = 40;

/// Most line codes a stored result may hold: the core gives about 15.
pub const MAX_STORED_CODES: usize = 64;
/// Longest line code of a stored result, in characters (the core's are
/// one or two letters).
pub const MAX_CODE_CHARS: usize = 4;
/// Most bytes the line codes of a stored result may hold together: as many
/// as [`MAX_STORED_CODES`] codes of [`MAX_CODE_CHARS`] letters. Their size is
/// limited like their count (ARCH-303), whatever they say.
const MAX_CODES_BYTES: usize = MAX_STORED_CODES * MAX_CODE_CHARS;
/// Longest engine version of a stored result, in characters.
pub const MAX_ENGINE_VERSION_CHARS: usize = 40;
/// Most material figures of a stored result (materials are 0 to 255).
pub const MAX_STORED_MATERIALS: usize = 256;
/// Largest absolute figure of a stored result (m², m).
const MAX_FIGURE: f64 = 1.0e9;
/// Latest time a stored result may carry, ms since the Unix epoch: the
/// last date JavaScript (the app) can show, 13 September 275760. It is
/// below 2^53, so the app reads and sends back every allowed time exactly
/// (audit 2026-11-22 HUNT-802).
pub const MAX_TAKEN_MS: u64 = 8_640_000_000_000_000;
/// Most differences [`compare`] gives: a second bound after the stored
/// result's own (ARCH-303).
pub const MAX_DIFFERENCES: usize = 100;

/// Whether `code` reads as a line code: 1 to [`MAX_CODE_CHARS`] ASCII
/// letters and digits (`T`, `OL`, `c`, `WV`, …).
pub fn is_line_code(code: &str) -> bool {
    (1..=MAX_CODE_CHARS).contains(&code.len()) && code.bytes().all(|b| b.is_ascii_alphanumeric())
}

/// Whether `key` may name a further figure of a stored result: ASCII
/// letters, digits, `:` and `_` from a letter on, so never `__proto__`.
fn is_figure_key(key: &str) -> bool {
    key.len() <= MAX_FIGURE_KEY_CHARS
        && key.starts_with(|c: char| c.is_ascii_alphabetic())
        && (key.bytes()).all(|b| b.is_ascii_alphanumeric() || matches!(b, b':' | b'_'))
}

/// The covering of a line row by covering (`covering:<material>:line:<code>`),
/// `None` for a key of another family.
fn covering_of(key: &str) -> Option<u8> {
    let (material, code) = key.strip_prefix("covering:")?.split_once(":line:")?;
    let number: u8 = material.parse().ok()?;
    // As Tectora writes it only: `02` is no covering 2.
    (is_line_code(code) && number.to_string() == material).then_some(number)
}

impl ResultSnapshot {
    /// Why this stored result is not one Tectora wrote, or `None`: over its
    /// counts ([`ResultSnapshot::count_problem`]), or a value no real result
    /// has: a code that is no line code, an engine version that is not one
    /// short line, a figure that is not a finite number of a real roof.
    pub fn problem(&self) -> Option<String> {
        self.out_of_bounds().map(damaged)
    }

    /// Why the job of this stored result is refused (`Project::check_limits`),
    /// or `None`: too many line codes, materials or further figures. A job
    /// from outside (a received bundle, a file copied into the library) is
    /// held to it:
    /// 200 000 codes froze the editor and made every MCP read of the job
    /// 23 MB (ARCH-303). Its values never refuse the job (`INP-003`):
    /// [`drop_impossible`].
    pub fn count_problem(&self) -> Option<String> {
        self.over_counts().map(damaged)
    }

    /// What of this result is outside the bounds [`ResultSnapshot::problem`]
    /// holds a stored result to, or `None`.
    fn out_of_bounds(&self) -> Option<String> {
        self.over_counts().or_else(|| self.impossible_value())
    }

    fn over_counts(&self) -> Option<String> {
        let code_bytes: usize = self.lines_by_code.keys().map(String::len).sum();
        if self.lines_by_code.len() > MAX_STORED_CODES {
            Some(format!(
                "too many line codes: {} (at most {MAX_STORED_CODES})",
                self.lines_by_code.len()
            ))
        } else if code_bytes > MAX_CODES_BYTES {
            Some(format!(
                "the line codes are too long: {code_bytes} bytes together (at most {MAX_CODES_BYTES})"
            ))
        } else if self.area_by_material.len() > MAX_STORED_MATERIALS {
            Some(format!(
                "too many materials: {} (at most {MAX_STORED_MATERIALS})",
                self.area_by_material.len()
            ))
        } else if self.figures.iter().any(|f| f.len() > MAX_STORED_FIGURES) {
            Some(format!(
                "too many further figures (at most {MAX_STORED_FIGURES})"
            ))
        } else {
            None
        }
    }

    /// The value of this result that no real one has, or `None`.
    fn impossible_value(&self) -> Option<String> {
        let why = if let Some(k) = self.lines_by_code.keys().find(|k| !is_line_code(k)) {
            let shown: String = k.chars().take(8).collect();
            format!("{shown:?} is not a line code")
        } else if let Some(k) = (self.figures.iter().flatten()).find(|(k, _)| !is_figure_key(k)) {
            let shown: String = k.0.chars().take(MAX_FIGURE_KEY_CHARS).collect();
            format!("{shown:?} is not the key of a figure")
        } else if self.engine_version.chars().count() > MAX_ENGINE_VERSION_CHARS
            || crate::edit::check_label("engine version", &self.engine_version).is_err()
        {
            format!(
                "the engine version is not one line of at most {MAX_ENGINE_VERSION_CHARS} characters"
            )
        } else if [self.roof_area, self.ridge_height]
            .into_iter()
            .chain(self.lines_by_code.values().copied())
            .chain(self.area_by_material.iter().map(|m| m.area))
            .chain(self.figures.iter().flatten().map(|(_, v)| *v))
            .any(|v| !(v.is_finite() && v.abs() <= MAX_FIGURE))
        {
            format!(
                "a figure is not a number of a real roof (an area of at most {MAX_FIGURE} m², a length or height of at most {MAX_FIGURE} m)"
            )
        } else {
            return None;
        };
        Some(why)
    }

    /// Why the time of this stored result cannot be a real one (after
    /// [`MAX_TAKEN_MS`]), or `None`. Not a reason to refuse the job: the
    /// time is metadata (lessons-learned 2026-11-03), so such a result is
    /// dropped instead ([`drop_impossible`]).
    pub fn impossible_time(&self) -> Option<String> {
        (self.taken_ms > MAX_TAKEN_MS).then(|| {
            format!(
                "the stored result has no date a calendar shows (read as {} ms after 1970, at most {MAX_TAKEN_MS}); it was left out",
                self.taken_ms
            )
        })
    }

    /// Why this result, read from a record or the change log, may not be
    /// written into a job as its stored result: damaged
    /// ([`ResultSnapshot::problem`]) or dated after any calendar date
    /// ([`ResultSnapshot::impossible_time`]), which every later read would
    /// drop (audit 2026-11-23 HUNT-1102). `Ok` when it may.
    pub fn writable(&self) -> Result<(), String> {
        match self.problem().or_else(|| self.impossible_time()) {
            Some(why) => Err(why),
            None => Ok(()),
        }
    }

    /// The engine version of a stored result from outside as one line of
    /// at most [`MAX_ENGINE_VERSION_CHARS`] characters (ARCH-303).
    pub fn clean(&mut self) {
        self.engine_version =
            crate::edit::clean_line(&self.engine_version, MAX_ENGINE_VERSION_CHARS);
    }
}

fn damaged(why: String) -> String {
    format!("the stored result is damaged: {why}")
}

/// Drops the stored result of `project` when its time or another value of
/// it cannot be a real one ([`ResultSnapshot::impossible_time`], `INP-003`)
/// and says why; the job opens without it. The app could neither show nor
/// send back such a time, so the job could never be saved from the app
/// (audit 2026-11-22 HUNT-802; owner decision: open the job, drop the
/// result, warn). One over its counts stays, for the reader to refuse
/// ([`ResultSnapshot::count_problem`]).
pub fn drop_impossible(project: &mut Project) -> Option<String> {
    let stored = project.result_snapshot.as_ref()?;
    let why = stored.impossible_time().or_else(|| {
        if stored.over_counts().is_some() {
            return None;
        }
        let why = stored.impossible_value()?;
        Some(format!("{}; it was left out", damaged(why)))
    })?;
    project.result_snapshot = None;
    Some(why)
}

fn r2(v: f64) -> f64 {
    (v * 100.0).round() / 100.0
}

/// The project's current result.
/// [`take`] for input from outside: refuses a project out of range
/// (`Err(Refused::OutOfRange)`) and turns a kernel panic into
/// `Err(Refused::Internal)` instead of aborting the caller.
pub fn take_checked(project: &Project) -> Result<ResultSnapshot, Refused> {
    project.check_limits().map_err(Refused::OutOfRange)?;
    // No figures to offer (UX-102), or not all of them (`DATA-006`).
    crate::export::ready::check_input(project)?;
    // One calculation for the check and the figures, bounded in work like
    // every calculating entry point: a job too complex to calculate is
    // refused in seconds instead of keeping the caller (MCP `store_result`,
    // `update_job` leaving the draft, the store's origin check) busy for
    // minutes (audit 2026-11-24 HUNT-1903).
    crate::work::calculate(|| {
        let geos = crate::calc::generate_project(project);
        crate::export::ready::check(&geos, project)?;
        let taken = take_of(&geos, project);
        // A result the store would refuse to keep is refused here, for what
        // it is: the roof is too large, not a damaged file (audit 2026-11-22
        // HUNT-405, ARCH-403 item 1).
        match taken.out_of_bounds() {
            Some(why) => Err(Refused::TooLarge(why)),
            None => Ok(taken),
        }
    })?
}

/// Why [`take_checked`] stored no result.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refused {
    /// A number of the project is out of range (the detail says which).
    OutOfRange(String),
    /// The roof calculation failed.
    Internal(String),
    /// A part of the roof cannot be calculated (the detail says which).
    NotCalculated(String),
    /// The job has no building and no hand-drawn face: nothing to store.
    NoBuilding,
    /// A roof face lost more than it has, so its area is below zero (the
    /// detail says where).
    CutExceedsFace(String),
    /// The figures are larger than a stored result may hold (a roof of
    /// over 10⁹ m² or m): the detail says which bound.
    TooLarge(String),
    /// The calculation needs more work than [`crate::work::limit`]:
    /// [`crate::work::TOO_COMPLEX`].
    TooComplex,
}

impl From<crate::work::Refusal> for Refused {
    fn from(r: crate::work::Refusal) -> Self {
        match r {
            crate::work::Refusal::TooComplex => Refused::TooComplex,
            crate::work::Refusal::Failed(d) => Refused::Internal(d),
        }
    }
}

impl std::fmt::Display for Refused {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Refused::OutOfRange(d) => write!(f, "out of range: {d}"),
            Refused::Internal(d) => f.write_str(d),
            Refused::NotCalculated(d) => write!(f, "the roof cannot be calculated: {d}"),
            Refused::NoBuilding => {
                f.write_str("the job has no building, so there are no figures to store")
            }
            Refused::CutExceedsFace(d) => {
                write!(
                    f,
                    "cut_exceeds_face: a roof face has less than no area: {d}"
                )
            }
            Refused::TooLarge(d) => write!(f, "the figures are too large to keep: {d}"),
            Refused::TooComplex => f.write_str(crate::work::TOO_COMPLEX),
        }
    }
}

pub fn take(project: &Project) -> ResultSnapshot {
    take_of(&crate::calc::generate_project(project), project)
}

/// [`take`] of roofs already calculated (`calc::generate_project`).
pub fn take_of(geos: &[crate::result::RoofGeometry], project: &Project) -> ResultSnapshot {
    let t = crate::quantities::roof_totals_of(geos, project);
    let lines_by_code: BTreeMap<String, f64> =
        crate::quantities::dacad_line_totals_of(geos, project)
            .into_iter()
            .map(|(k, v)| (k, r2(v)))
            .filter(|(_, v)| v.abs() >= TOLERANCE)
            .collect();
    let figures = covering_rows(geos, project, &lines_by_code);
    ResultSnapshot {
        engine_version: ENGINE_VERSION.to_string(),
        taken_ms: crate::store::now_ms(),
        roof_area: r2(t.roof_area),
        ridge_height: r2(t.ridge_height),
        lines_by_code,
        area_by_material: t
            .area_by_material
            .iter()
            .map(|&(material, a)| MaterialArea {
                material,
                area: r2(a),
            })
            .collect(),
        figures: Some(figures),
    }
}

/// The line rows by covering (`DATA-009`): the lines of each covering the
/// roof has, of a single one `totals`. From the exact lengths, as the
/// results' rows (`covering_lines_of`), not from the price list's: those are
/// printed to 5 decimals first, so half a centimetre may round the other way
/// there and an unchanged ridge would be told as changed.
fn covering_rows(
    geos: &[crate::result::RoofGeometry],
    project: &Project,
    totals: &BTreeMap<String, f64>,
) -> BTreeMap<String, f64> {
    let mut rows: BTreeMap<u8, BTreeMap<String, f64>> = BTreeMap::new();
    for (m, codes) in crate::quantities::lines_by_covering_in(geos, project) {
        let row = rows.entry(crate::result::counted_material(m)).or_default();
        for (code, v) in codes {
            *row.entry(code).or_default() += v;
        }
    }
    if rows.len() <= 1 {
        let only = rows.keys().next().copied();
        let only = only.unwrap_or(crate::model::DEFAULT_MATERIAL);
        rows = BTreeMap::from([(only, totals.clone())]);
    }
    (rows.iter())
        .flat_map(|(m, codes)| {
            (codes.iter())
                .filter(|(_, v)| v.abs() >= TOLERANCE)
                .map(move |(code, v)| (format!("covering:{m}:line:{code}"), r2(*v)))
        })
        .collect()
}

/// One value that differs between the stored and the current result.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Difference {
    /// `roof_area`, `ridge_height`, `line:<code>`, `material:<number>` or
    /// `covering:<number>:line:<code>` (a line row of one covering).
    pub key: String,
    pub stored: f64,
    pub current: f64,
}

/// What changed from `stored` to `current`; empty when the result is the same.
pub fn compare(stored: &ResultSnapshot, current: &ResultSnapshot) -> Vec<Difference> {
    let mut out = Vec::new();
    let mut check = |key: String, a: f64, b: f64| {
        if (a - b).abs() >= TOLERANCE {
            out.push(Difference {
                key,
                stored: a,
                current: b,
            });
        }
    };
    check("roof_area".into(), stored.roof_area, current.roof_area);
    check(
        "ridge_height".into(),
        stored.ridge_height,
        current.ridge_height,
    );
    let codes: std::collections::BTreeSet<&String> = stored
        .lines_by_code
        .keys()
        .chain(current.lines_by_code.keys())
        .collect();
    for c in codes {
        let get = |s: &ResultSnapshot| s.lines_by_code.get(c).copied().unwrap_or(0.0);
        check(format!("line:{c}"), get(stored), get(current));
    }
    let mats: std::collections::BTreeSet<u8> = stored
        .area_by_material
        .iter()
        .chain(&current.area_by_material)
        .map(|m| m.material)
        .collect();
    // One default material is the roof area again; only a split says more.
    if mats.iter().any(|&m| m != crate::model::DEFAULT_MATERIAL) {
        for m in mats {
            let get = |s: &ResultSnapshot| {
                s.area_by_material
                    .iter()
                    .find(|x| x.material == m)
                    .map_or(0.0, |x| x.area)
            };
            check(format!("material:{m}"), get(stored), get(current));
        }
    }
    // The rows of a result an older Tectora stored are not known; where both
    // sides have the same single covering they are the line totals again.
    if let (Some(a), Some(b)) = (&stored.figures, &current.figures) {
        let rows: BTreeMap<&String, u8> = (a.keys().chain(b.keys()))
            .filter_map(|k| Some((k, covering_of(k)?)))
            .collect();
        let coverings: std::collections::BTreeSet<u8> = rows.values().copied().collect();
        if coverings.len() > 1 {
            for k in rows.into_keys() {
                let get = |f: &BTreeMap<String, f64>| f.get(k).copied().unwrap_or(0.0);
                check(k.clone(), get(a), get(b));
            }
        }
    }
    out.truncate(MAX_DIFFERENCES);
    out
}

/// How the figures (area, line lengths, ridge height, area by material)
/// change from `before` to `after`; `None` stands for a project without a
/// roof. A roof that is out of range or makes the calculation fail gives no
/// figures, so its change is unknown (`None`).
pub fn change_in_figures(before: Option<&Project>, after: &Project) -> Option<Vec<Difference>> {
    let figures = |p: &Project| {
        p.check_limits().ok()?;
        // Bounded: a job too complex to calculate gives "figures not
        // available" in seconds, so the review banner (app and MCP
        // `get_review`) still answers (audit 2026-11-24 HUNT-1903).
        crate::work::calculate(|| take(p)).ok()
    };
    let empty = ResultSnapshot {
        engine_version: ENGINE_VERSION.to_string(),
        taken_ms: 0,
        roof_area: 0.0,
        ridge_height: 0.0,
        lines_by_code: BTreeMap::new(),
        area_by_material: Vec::new(),
        figures: Some(BTreeMap::new()),
    };
    let a = match before {
        Some(p) => figures(p)?,
        None => empty,
    };
    Some(compare(&a, &figures(after)?))
}

/// How the change-log entry of [`refreshed`] begins; the app reads it to
/// show the sentence in the user's language. The entry reads
/// `Stored result recalculated (Tectora <from> -> <to>): roof area <a> -> <b> m2`.
/// When the roof area is the same it names what else changed instead
/// ([`refreshed_what`]): `line lengths G, K` or `other figures`.
pub const REFRESHED_PREFIX: &str = "Stored result recalculated";

/// How many line codes the summary of a recalculation names.
const REFRESHED_CODES: usize = 8;

/// What a recalculation changed, for its change-log summary, from the
/// `differences` themselves (audit 2026-11-22 UX-807: "roof area 142.83 ->
/// 142.83 m2" read as "nothing changed" while the hips changed by 2 m):
/// the roof area when it differs, else the codes of the lines whose
/// lengths differ, else "other figures" (the ridge height, the areas by
/// material or of the lines by covering). The app reads all three (`live.svelte.ts`).
fn refreshed_what(differences: &[Difference]) -> String {
    if let Some(area) = differences.iter().find(|d| d.key == "roof_area") {
        return format!("roof area {:.2} -> {:.2} m2", area.stored, area.current);
    }
    let codes: Vec<&str> = differences
        .iter()
        .filter_map(|d| d.key.strip_prefix("line:"))
        // A code is a word of a DACAD line table; one from a file that is
        // none would break the sentence.
        .filter(|c| !c.is_empty() && c.len() <= 8 && c.chars().all(|c| c.is_ascii_alphanumeric()))
        .take(REFRESHED_CODES)
        .collect();
    if codes.is_empty() {
        "other figures".into()
    } else {
        format!("line lengths {}", codes.join(", "))
    }
}

/// `a.b.c` as numbers, for comparing engine versions.
fn version(v: &str) -> Option<(u64, u64, u64)> {
    // A clean `a.b.c[-pre][+build]` only: the string comes from the file
    // and goes into the change log.
    if v.len() > 32
        || !v
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '+'))
    {
        return None;
    }
    let mut it = v.split(['.', '-', '+']).map(|n| n.parse::<u64>().ok());
    Some((it.next()??, it.next()??, it.next()??))
}

/// A fingerprint of what the roof is calculated from: the project without
/// its name, notes, job data and stored result (FNV-1a over its JSON).
/// Equal fingerprints mean the design is unchanged.
///
/// The format version in it is fixed: a new format is no change of the
/// design, and the fingerprints older releases recorded (0.15.1 read up to
/// 5) still name it, so their stored results and roof checks stay valid.
pub fn input_digest(project: &Project) -> String {
    const DIGEST_FORMAT: u32 = 5;
    let mut p = project.clone();
    p.schema_version = DIGEST_FORMAT;
    p.result_snapshot = None;
    p.name.clear();
    p.notes.clear();
    p.job = Default::default();
    p.extra.clear();
    // What the builder read from the drawings is no roof input either.
    p.evidence = None;
    let text = serde_json::to_string(&p).unwrap_or_default();
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in text.bytes() {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    format!("{h:016x}")
}

/// The job with its stored result recalculated, where an older engine
/// stored it and this one, with its corrections, gives other figures
/// (Jakub's decision 2026-11-21: stored results follow a fixed
/// calculation, the old figures stay in the change log). `None` when the
/// result was stored by this engine or a newer one, the figures are the
/// same, or the roof cannot be calculated now (then the stored result
/// stays as the offer had it), with the change log's summary otherwise.
/// Whether the design changed since the result was stored is not known
/// here: [`crate::store::Store::refresh_stored_result`] checks that.
pub fn refreshed(project: &Project) -> Option<(Project, String)> {
    let stored = project.result_snapshot.as_ref()?;
    if version(&stored.engine_version)? >= version(ENGINE_VERSION)? {
        return None;
    }
    let current = take_checked(project).ok()?;
    let differences = compare(stored, &current);
    if differences.is_empty() {
        return None;
    }
    let summary = format!(
        "{REFRESHED_PREFIX} (Tectora {} -> {}): {}",
        stored.engine_version,
        ENGINE_VERSION,
        refreshed_what(&differences)
    );
    let mut p = project.clone();
    p.result_snapshot = Some(current);
    Some((p, summary))
}

/// The stored result against the current one, for the app and the agents.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct SnapshotStatus {
    pub stored: ResultSnapshot,
    pub differences: Vec<Difference>,
    /// The stored result came from another engine version.
    pub engine_changed: bool,
}

pub fn status(project: &Project) -> Option<SnapshotStatus> {
    project.result_snapshot.as_ref()?;
    status_of(&crate::calc::generate_project(project), project)
}

/// [`status`] of roofs already calculated.
pub fn status_of(
    geos: &[crate::result::RoofGeometry],
    project: &Project,
) -> Option<SnapshotStatus> {
    let stored = project.result_snapshot.clone()?;
    let current = take_of(geos, project);
    Some(SnapshotStatus {
        differences: compare(&stored, &current),
        engine_changed: stored.engine_version != ENGINE_VERSION,
        stored,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::examples;
    use crate::model::JobStatus;

    /// Audit 2026-11-22 UX-807: the summary of a recalculation says what
    /// changed, from the differences: the area when it differs, else the
    /// line codes, else "other figures".
    #[test]
    fn the_recalculation_summary_names_what_changed() {
        let d = |key: &str, stored: f64, current: f64| Difference {
            key: key.into(),
            stored,
            current,
        };
        assert_eq!(
            refreshed_what(&[d("roof_area", 150.0, 142.834), d("line:G", 30.41, 28.41)]),
            "roof area 150.00 -> 142.83 m2"
        );
        assert_eq!(
            refreshed_what(&[d("line:G", 30.41, 28.41), d("line:K", 1.0, 2.0)]),
            "line lengths G, K"
        );
        assert_eq!(
            refreshed_what(&[d("ridge_height", 4.0, 4.2)]),
            "other figures"
        );
        assert_eq!(
            refreshed_what(&[d("material:2", 4.0, 4.2)]),
            "other figures"
        );
        // A code that is no word of a line table never breaks the sentence.
        assert_eq!(
            refreshed_what(&[d("line:a, b): x", 1.0, 2.0), d("line:WV", 1.0, 2.0)]),
            "line lengths WV"
        );
        let many: Vec<Difference> = (0..20)
            .map(|i| d(&format!("line:L{i}"), 1.0, 2.0))
            .collect();
        assert_eq!(refreshed_what(&many).split(", ").count(), REFRESHED_CODES);

        // Through `refreshed`: the same area, one line 2 m longer before.
        let mut p = examples::find("gable").unwrap().project();
        let mut s = take(&p);
        s.engine_version = "0.0.1".into();
        let code = s.lines_by_code.keys().next().unwrap().clone();
        *s.lines_by_code.get_mut(&code).unwrap() += 2.0;
        p.result_snapshot = Some(s);
        let (_, summary) = refreshed(&p).expect("recalculated");
        assert_eq!(
            summary,
            format!("{REFRESHED_PREFIX} (Tectora 0.0.1 -> {ENGINE_VERSION}): line lengths {code}")
        );
    }

    /// Audit 2026-11-22 HUNT-405, ARCH-403 item 1: the result of a roof
    /// the core calculates but a stored result may not hold (a face of
    /// 40 km x 40 km, 1.85e9 m²) is refused as too large, not as a damaged
    /// file, and is never handed out to be stored.
    #[test]
    fn a_result_too_large_to_keep_is_refused_as_too_large_not_damaged() {
        use crate::geom::Point2;
        let mut p = examples::find("gable").unwrap().project();
        let s = 40_000.0;
        p.manual_faces.push(crate::model::ManualFace {
            points: vec![
                Point2::new(20.0, 0.0),
                Point2::new(20.0 + s, 0.0),
                Point2::new(20.0 + s, s),
                Point2::new(20.0, s),
            ],
            pitch_deg: 30.0,
            label: String::new(),
            material: 1,
        });
        assert!(p.check_limits().is_ok());
        assert!(take(&p).roof_area > MAX_FIGURE, "the core calculates it");
        let e = take_checked(&p).unwrap_err();
        assert!(matches!(e, Refused::TooLarge(_)), "{e:?}");
        let text = e.to_string();
        assert!(text.contains("too large"), "{text}");
        // With its units, for the AI as for the app (UX-504).
        assert!(text.contains(" m²") && text.contains(" m)"), "{text}");
        assert!(!text.contains("damaged"), "{text}");
        let e = crate::commands::take_snapshot(&p).unwrap_err();
        assert_eq!(e.code, "figures_too_large", "{e:?}");
        assert!(!e.detail.contains("damaged"), "{e:?}");
    }

    /// A gable job whose stored result an older engine took with a roof
    /// area 2 m² off (a calculation fixed since).
    fn stored_by(version: &str, off: f64) -> Project {
        let mut p = examples::find("gable").unwrap().project();
        let mut s = take(&p);
        s.engine_version = version.into();
        s.roof_area += off;
        p.result_snapshot = Some(s);
        p
    }

    #[test]
    fn a_result_an_older_engine_stored_follows_the_corrected_calculation() {
        let p = stored_by("0.0.1", 2.0);
        let (q, summary) = refreshed(&p).expect("refreshed");
        let s = q.result_snapshot.as_ref().unwrap();
        assert_eq!(s.engine_version, ENGINE_VERSION);
        assert!(compare(s, &take(&p)).is_empty());
        let old = p.result_snapshot.as_ref().unwrap().roof_area;
        assert_eq!(
            summary,
            format!(
                "{REFRESHED_PREFIX} (Tectora 0.0.1 -> {ENGINE_VERSION}): roof area {old:.2} -> {:.2} m2",
                s.roof_area
            )
        );
        // Nothing else of the job changes.
        let mut back = q.clone();
        back.result_snapshot = p.result_snapshot.clone();
        assert_eq!(back, p);
    }

    #[test]
    fn a_result_stored_by_this_or_a_newer_engine_or_with_the_same_figures_stays() {
        assert!(refreshed(&stored_by(ENGINE_VERSION, 2.0)).is_none());
        assert!(refreshed(&stored_by("999.0.0", 2.0)).is_none());
        assert!(refreshed(&stored_by("0.0.1", 0.0)).is_none());
        assert!(refreshed(&stored_by("not a version", 2.0)).is_none());
        assert!(refreshed(&stored_by("0.0.1-a b", 2.0)).is_none());
        assert!(refreshed(&stored_by("0.0.1+x\ny", 2.0)).is_none());
        assert!(refreshed(&stored_by(&format!("0.0.1-{}", "x".repeat(40)), 2.0)).is_none());
        assert!(refreshed(&stored_by("0.0.1-rc.1+build.5", 2.0)).is_some());
        let mut none = stored_by("0.0.1", 2.0);
        none.result_snapshot = None;
        assert!(refreshed(&none).is_none());
    }

    /// TEST-004 (review 2026-12-13 r1): versions compare as numbers, part
    /// by part, the patch included; never as text ("0.9.0" >= "0.14.0").
    #[test]
    fn versions_compare_as_numbers_with_the_patch() {
        assert!(version("0.9.0") < version("0.14.0"));
        assert!(version("0.9.9") < version("0.10.0"));
        assert!(version("0.14.0") < version("0.14.1"));
        assert!(version("0.14.9") < version("0.14.10"));
        assert!(version("1.0.0") > version("0.99.99"));
        assert_eq!(version("0.14.1-rc.1+b5"), Some((0, 14, 1)));
    }

    /// TEST-004: a job stored by an engine older only in a number of fewer
    /// digits, or only in its patch, follows the corrected calculation; one
    /// stored by a newer patch stays.
    #[test]
    fn an_older_minor_with_fewer_digits_or_an_older_patch_is_refreshed() {
        let (major, minor, patch) = version(ENGINE_VERSION).unwrap();
        // A minor of one digit below a two-digit one: older as numbers,
        // "newer" as text.
        if minor >= 10 {
            let old = format!("{major}.9.0");
            assert!(
                old.as_str() > ENGINE_VERSION,
                "the case needs a text order the other way"
            );
            assert!(refreshed(&stored_by(&old, 2.0)).is_some(), "{old}");
        }
        if minor > 0 {
            let old = format!("{major}.{}.99", minor - 1);
            assert!(refreshed(&stored_by(&old, 2.0)).is_some(), "{old}");
        }
        if patch > 0 {
            let old = format!("{major}.{minor}.{}", patch - 1);
            assert!(refreshed(&stored_by(&old, 2.0)).is_some(), "{old}");
        }
        let newer_patch = format!("{major}.{minor}.{}", patch + 1);
        assert!(
            refreshed(&stored_by(&newer_patch, 2.0)).is_none(),
            "{newer_patch}"
        );
        let newer_minor = format!("{major}.{}.0", minor + 1);
        assert!(
            refreshed(&stored_by(&newer_minor, 2.0)).is_none(),
            "{newer_minor}"
        );
    }

    #[test]
    fn a_stored_result_stays_when_the_roof_cannot_be_calculated_now() {
        let mut p = stored_by("0.0.1", 2.0);
        p.parts[0].edges[0].start.x = 1e300;
        assert!(refreshed(&p).is_none());
    }

    #[test]
    fn storing_the_result_of_a_roof_out_of_range_is_refused_not_run() {
        let ok = examples::find("gable").unwrap().project();
        assert_eq!(take_checked(&ok).unwrap().roof_area, take(&ok).roof_area);
        let mut far = ok.clone();
        far.parts[0].edges[0].start.x = 1e300;
        assert!(matches!(take_checked(&far), Err(Refused::OutOfRange(_))));
    }

    #[test]
    fn storing_the_result_of_a_roof_that_cannot_be_calculated_is_refused() {
        // ERR-003 / DR-001: a non-convex chimney leaves the part without a
        // roof; the offer stored 0 m² as its figures.
        let mut p = examples::find("hip").unwrap().project();
        let pt = |x, y| crate::geom::Point2::new(x, y);
        p.chimneys = vec![crate::model::Chimney {
            corners: vec![
                pt(3.0, 3.0),
                pt(4.0, 3.0),
                pt(3.5, 3.4),
                pt(4.0, 4.0),
                pt(3.0, 4.0),
            ],
            height: 0.0,
        }];
        // The own core cuts such a chimney out (MODEL-019).

        // A box of four gables has a roof by no core (DEP-006).
        let mut p = examples::find("hip").unwrap().project();
        for e in &mut p.parts[0].edges {
            e.pitch_deg = 90.0;
        }
        assert!(matches!(take_checked(&p), Err(Refused::NotCalculated(_))));
    }

    #[test]
    fn change_in_figures_reports_area_and_lines() {
        let a = examples::find("gable").unwrap().project();
        let mut b = a.clone();
        for e in &mut b.parts[0].edges {
            e.overhang += 0.3;
        }
        let d = change_in_figures(Some(&a), &b).unwrap();
        let area = d.iter().find(|x| x.key == "roof_area").unwrap();
        assert!(area.current > area.stored);
        assert!(d.iter().any(|x| x.key == "line:T"));
        assert!(change_in_figures(Some(&a), &a).unwrap().is_empty());
        let created = change_in_figures(None, &a).unwrap();
        assert_eq!(created[0].stored, 0.0);
    }

    #[test]
    fn leaving_draft_stores_the_result_and_a_change_shows_up() {
        let mut p = examples::find("gable").unwrap().project();
        assert!(p.result_snapshot.is_none());
        assert!(p.set_status(JobStatus::Offer));
        assert!(!p.set_status(JobStatus::Ordered), "kept once stored");
        let s = status(&p).unwrap();
        assert!(s.differences.is_empty());
        assert!(!s.engine_changed);
        p.parts[0].edges[0].pitch_deg += 5.0;
        let s = status(&p).unwrap();
        assert!(s.differences.iter().any(|d| d.key == "roof_area"));
    }

    /// The cases the UI's copy of this rule (`app/src/lib/offer.ts`
    /// `snapshotDifferences`) is tested with too, so the two cannot drift
    /// (TEST-302): the keys `compare` reports, in its order.
    #[test]
    fn compare_matches_the_shared_cases() {
        let text = std::fs::read_to_string(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../tests/fixtures/parity/snapshot_compare_cases.json"),
        )
        .unwrap();
        let file: serde_json::Value = serde_json::from_str(&text).unwrap();
        let snap = |over: &serde_json::Value| -> ResultSnapshot {
            let mut v = file["base"].clone();
            v["engine_version"] = "test".into();
            v["taken_ms"] = 0.into();
            for (k, x) in over.as_object().unwrap() {
                v[k] = x.clone();
            }
            serde_json::from_value(v).unwrap()
        };
        let cases = file["cases"].as_array().unwrap();
        assert!(cases.len() >= 10);
        for c in cases {
            let keys: Vec<String> = compare(&snap(&c["stored"]), &snap(&c["current"]))
                .into_iter()
                .map(|d| d.key)
                .collect();
            let want: Vec<String> = serde_json::from_value(c["differs"].clone()).unwrap();
            assert_eq!(keys, want, "{}", c["name"]);
        }
    }

    /// `DATA-009`: a result an older Tectora stored does not hold the rows by
    /// covering, so none is told as changed, and it is not completed.
    #[test]
    fn a_result_of_an_older_tectora_is_not_compared_by_covering() {
        let mut p = examples::find("gable").unwrap().project();
        p.parts[0].edges[0].material = 2;
        let now = take(&p);
        assert!(now.figures.as_ref().unwrap().len() > 2, "{now:?}");
        let mut v = serde_json::to_value(&now).unwrap();
        v.as_object_mut().unwrap().remove("figures");
        let old: ResultSnapshot = serde_json::from_value(v.clone()).unwrap();
        assert_eq!(old.problem(), None);
        assert_eq!(compare(&old, &now), []);
        assert_eq!(serde_json::to_value(&old).unwrap(), v);
    }

    #[test]
    fn figures_out_of_their_bounds_are_a_damaged_result() {
        let base = take(&examples::find("gable").unwrap().project());
        let with = |figures: Vec<(String, f64)>| ResultSnapshot {
            figures: Some(figures.into_iter().collect()),
            ..base.clone()
        };
        let many = |n: usize| (0..n).map(|i| (format!("x:{i}"), 1.0)).collect();
        assert_eq!(with(many(MAX_STORED_FIGURES)).problem(), None);
        for bad in [
            many(MAX_STORED_FIGURES + 1),
            vec![("covering:1 line:T".into(), 1.0)],
            vec![(String::new(), 1.0)],
            vec![("__proto__".into(), 1.0)],
            vec![("x".repeat(MAX_FIGURE_KEY_CHARS + 1), 1.0)],
            vec![("covering:1:line:T".into(), 1e10)],
            vec![("covering:1:line:T".into(), f64::NAN)],
        ] {
            assert!(with(bad).problem().is_some());
        }
    }

    /// A later Tectora may store other figures without a new format.
    #[test]
    fn figures_of_an_unknown_family_are_kept_and_not_compared() {
        let mut p = examples::find("gable").unwrap().project();
        let now = take(&p);
        let mut later = now.clone();
        (later.figures.as_mut().unwrap()).extend([
            ("window:1".to_string(), 3.0),
            ("covering:2:area".into(), 5.0),
            ("covering:999:line:T".into(), 5.0),
        ]);
        assert_eq!(compare(&later, &now), []);
        p.result_snapshot = Some(later);
        let back = Project::from_json(&p.to_json().unwrap()).unwrap();
        assert_eq!(back, p);
    }

    /// A raised format is no change of the design: 0.15.1 gave this
    /// fingerprint for the example, in format 5.
    #[test]
    fn a_new_format_keeps_the_design_fingerprint() {
        let mut p = examples::find("gable").unwrap().project();
        let now = input_digest(&p);
        p.schema_version = 5;
        assert_eq!(input_digest(&p), now);
        assert_eq!(now, "465ee8156fd10a12");
    }

    #[test]
    fn older_files_migrate_and_newer_ones_are_refused() {
        let p = examples::find("gable").unwrap().project();
        let mut v = serde_json::to_value(&p).unwrap();
        v["schema_version"] = 1.into();
        let back = Project::from_json(&v.to_string()).unwrap();
        assert_eq!(back.schema_version, crate::model::SCHEMA_VERSION);
        v["schema_version"] = 99.into();
        let err = Project::from_json(&v.to_string()).unwrap_err().to_string();
        assert!(err.contains("newer"), "{err}");
    }

    /// Audit 2026-11-24 HUNT-1903: the figures of the review and of a
    /// stored result are calculated in the work bound, so a job too complex
    /// to calculate answers "figures not available" / "too complex" in
    /// seconds instead of keeping the review banner, MCP `get_review`,
    /// `store_result` and `update_job` busy for minutes.
    #[test]
    fn the_review_figures_and_a_stored_result_stay_in_the_work_bound() {
        // Two buildings that overlap: their join counts its work.
        let mut a = examples::find("gable").unwrap().project();
        let mut second = a.parts[0].clone();
        for e in &mut second.edges {
            e.start.x += 3.0;
            e.start.y += 2.0;
        }
        a.parts.push(second);
        let mut b = a.clone();
        b.parts[0].edges[0].overhang = 0.7;
        assert!(change_in_figures(Some(&a), &b).is_some());
        let (_, once) = crate::work::bounded_by(u64::MAX, || take(&b));
        assert!(once > 1);
        crate::work::with_limit(once / 2, || {
            assert_eq!(change_in_figures(Some(&a), &b), None);
            assert_eq!(take_checked(&b), Err(Refused::TooComplex));
            assert_eq!(
                Refused::TooComplex.to_string(),
                crate::work::TOO_COMPLEX.to_string()
            );
        });
        // Through the store, as the app's banner and MCP `get_review` read it.
        let dir = std::env::temp_dir().join(format!(
            "tectora-test-review-bound-{}",
            crate::store::now_ms()
        ));
        let store = crate::store::Store::new(dir.clone()).unwrap();
        let id = store.save_as(None, &a, "claude", "Created").unwrap();
        let ts = store.activity(&id).unwrap()[0].ts_ms;
        store.mark_reviewed(&id, ts).unwrap();
        std::thread::sleep(std::time::Duration::from_millis(2));
        store
            .save_as(Some(id.clone()), &b, "claude", "Overhang")
            .unwrap();
        let open = store.review_status(&id).unwrap().expect("a review waits");
        assert!(open.differences.is_some());
        let bounded = crate::work::with_limit(once / 2, || store.review_status(&id))
            .unwrap()
            .expect("the review still answers");
        assert_eq!(bounded.differences, None);
        assert_eq!(bounded.pending.count, open.pending.count);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
