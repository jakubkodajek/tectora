//! The text list for the price sheet (DACAD's "Liste", see the module docs).

use super::*;

/// 60 dashes: DACAD's separator line (DACAD.exe 0x00eae7d4).
pub(super) const DASHES: &str = "------------------------------------------------------------";

/// How the list is written.
#[derive(Debug, Clone, PartialEq)]
pub struct ListOptions {
    /// First word of the head line (DACAD writes the file path there).
    pub title: String,
    /// Date and time as DACAD writes it, `dd.mm.yyyy hh:mm`.
    pub stamp: String,
    /// Decimals of lengths and areas (DACAD's precision setting; TERRAN
    /// uses millimetres, angles always have two).
    pub decimals: usize,
}

impl ListOptions {
    pub fn new(title: impl Into<String>, stamp: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            stamp: stamp.into(),
            decimals: 3,
        }
    }
}

/// Group name of a line code in TERRAN's DACAD (string table 1542-1559).
pub(super) fn line_group(code: &str) -> &'static str {
    match code {
        "T" => "6 Odkvap -",
        "F" => "1 Hrebeň -",
        "G" => "2 Nárožie -",
        "K" => "3 Úžlabie -",
        "P" => "7 Pult -",
        "OL" => "4 Krajné ľavé -",
        "OR" => "5 Krajné pravé -",
        "OS" => "94 Krajné šikmo -",
        "WV" => "91 Predné napojenie -",
        "WH" => "93 Zadné napojenie -",
        "WS" => "92 Bočné napojenie -",
        "c" => "Zlom -",
        "v" => "Vertikálne -",
        "h" => "Horizontálne -",
        "S" => "Schlucht -",
        "z" => "Deliaca línia -",
        "n" => "žiadne -",
        _ => "Nedefinované -",
    }
}

/// Material group name in TERRAN's DACAD (strings 1600-1605). The price
/// sheet finds the tile area by this word (`Škridla - `, cell AD58 looks
/// up the row that starts with "Š"), so a name the job gives the material
/// (`material_names`, e.g. the tile model an AI was told) never replaces
/// it: the list then had `Zenit MAX EVO 235,427m˛` and the sheet read no
/// tile area. Only a material DACAD has no word for takes the job's name.
pub(super) fn material_group(project: &Project, m: u8) -> String {
    match m {
        0 => "žiadny Materiál",
        1 => "Škridla - ",
        2 => "Plech - ",
        3 => "Kameň",
        4 => "Bridlica",
        5 => "Solarpanel",
        _ => {
            let own = project
                .material_names
                .get(usize::from(m - 1))
                .map(|s| s.trim())
                .filter(|s| !s.is_empty());
            return own.map_or_else(|| format!("Material {m}"), str::to_string);
        }
    }
    .to_string()
}

/// A number with a decimal comma, as DACAD prints it under a German locale.
pub fn num(v: f64, decimals: usize) -> String {
    let s = format!("{:.*}", decimals, v);
    let s = if s
        .trim_start_matches('-')
        .chars()
        .all(|c| c == '0' || c == '.')
    {
        s.trim_start_matches('-').to_string()
    } else {
        s
    };
    s.replace('.', ",")
}

/// "m²" as DACAD shows it on TERRAN's computers: DACAD writes the ANSI
/// byte 0xB2, which a Central European Windows (code page 1250) shows as
/// "˛". TERRAN's price sheet searches for this glyph.
pub(super) const M2: &str = "m\u{2db}";

/// A length or area as DACAD's list takes it: from the SOL, where the core
/// printed it with `%10.5f`, read back as a float. The totals are sums of
/// these (5 hips of 6.4627008 m give 32,313 m in TERRAN's list, not the
/// 32,314 m of the exact sum).
pub(super) fn sol_value(v: f64) -> f64 {
    if !v.is_finite() || v.abs() > 1e9 {
        return v;
    }
    f64::from(crate::printf::requantize(v as f32))
}

pub(super) struct ListLine {
    pub(super) code: String,
    pub(super) length: f64,
    /// The materials of the faces the line bounds; of a line drawn by hand,
    /// its own.
    pub(super) covers: Vec<u8>,
    /// The part of DACAD's corrections of the line's code (`minus`) that
    /// lies on this line (`lineinfo::counted_lengths`).
    pub(super) minus_share: f64,
}

pub(super) struct ListFace {
    pub(super) name: String,
    pub(super) pitch: f64,
    pub(super) area: f64,
    pub(super) rafter: Option<f64>,
    pub(super) material: u8,
    /// Everything but windows cut out of the face, one negative entry per
    /// chimney or opening with its length up the slope (see [`cut_rows`]).
    pub(super) holes: Vec<Cut>,
    /// The roof windows on the face (width, height), one negative entry
    /// each.
    pub(super) windows: Vec<(f64, f64)>,
}

impl ListFace {
    /// The face's area less everything cut out of it.
    pub(super) fn net(&self) -> f64 {
        self.area
            - self.holes.iter().map(|h| h.area).sum::<f64>()
            - self.windows.iter().map(|(w, h)| w * h).sum::<f64>()
    }
}

/// The deductions of a face other than windows, `total` m² in all: one
/// row per chimney and roof opening with its area and its length up the
/// slope, as DACAD lists the holes of a face (`Z1.01:1 35,00° -0,78m²
/// Dĺžka krokvy=0,98m`, DACAD run P3a). Where those do not make up the
/// total (a dormer, a joined roof), one row without a length.
pub(super) fn cut_rows(project: &Project, face: &crate::result::RoofFace, total: f64) -> Vec<Cut> {
    if total <= 1e-9 {
        return Vec::new();
    }
    let rows = object_cuts(project, face);
    let sum: f64 = rows.iter().map(|r| r.area).sum();
    // The rows must add up to the deduction, rounding apart.
    if rows.is_empty() || (sum - total).abs() > 5e-4 {
        return vec![Cut {
            item: None,
            area: total,
            rise: None,
        }];
    }
    rows
}

/// The part of the deductions of the face `fi` of `geo` its windows are
/// booked with: the rest is the other objects' ([`cut_rows`]). On a flat roof
/// what was taken off for them, so that a window over its edge or in a
/// chimney leaves the other rows as they are; on a pitched one their whole
/// size (`GEO-009`).
pub(super) fn deducted_by_windows(project: &Project, geo: &RoofGeometry, fi: usize) -> f64 {
    (geo.window_cuts.iter())
        .filter(|w| w.face == fi)
        .map(|w| match project.flat_roof {
            true => w.taken,
            false => w.width * w.height,
        })
        .sum()
}

/// What each chimney, roof opening and tower shaft ([`cutouts`]) cuts out
/// of `face`, m² on the slope, by the plan they share.
fn object_cuts(project: &Project, face: &crate::result::RoofFace) -> Vec<Cut> {
    use geo::{Area, BooleanOps, MultiPolygon};
    let outline = MultiPolygon::new(vec![crate::planar::to_geo(&crate::planar::plan(face))]);
    let (up, tan) = crate::planar::slope(face);
    let sec = (1.0 + tan * tan).sqrt();
    let mut rows = Vec::new();
    for (item, corners) in cutouts(project).into_iter().enumerate() {
        if corners.len() < 3 {
            continue;
        }
        let cut = outline.intersection(&MultiPolygon::new(vec![crate::planar::to_geo(&corners)]));
        let a = cut.unsigned_area();
        if a < 1e-9 {
            continue;
        }
        let (lo, hi) = cut
            .0
            .iter()
            .flat_map(|p| p.exterior().points())
            .map(|q| q.x() * up.x + q.y() * up.y)
            .fold((f64::MAX, f64::MIN), |(lo, hi), t| (lo.min(t), hi.max(t)));
        let rise = (face.pitch_deg > 0.01 && hi > lo).then_some((hi - lo) * sec);
        rows.push(Cut {
            item: Some(item),
            area: a * sec,
            rise,
        });
    }
    rows
}

/// What each chimney, roof opening and tower shaft takes off the roof `geo`
/// of one building, m² on the slope over all its faces, as `(kind, index,
/// area)` with `kind` `chimney`, `hole` or `tower` and `index` in that
/// kind's list (audit r23 UX-2207: the breakdown names each row by its
/// object). `None` when the sum does not match what the calculation
/// deducted for chimneys and openings (`openings` of kind chimney and
/// hole) within 1 cm² per object, so no row is named wrongly.
pub fn part_cutouts(
    project: &Project,
    geo: &crate::roof::RoofGeometry,
) -> Option<Vec<(&'static str, usize, f64)>> {
    let n_ch = project.chimneys.len();
    let n_op = project.roof_openings.len();
    let mut by: std::collections::BTreeMap<usize, f64> = Default::default();
    for f in &geo.faces {
        if f.polygon.len() < 3 {
            continue;
        }
        for row in object_cuts(project, f) {
            if let Some(i) = row.item {
                *by.entry(i).or_default() += row.area;
            }
        }
    }
    let want: f64 = (geo.openings.iter())
        .filter(|o| {
            matches!(
                o.kind,
                crate::roof::OpeningKind::Chimney | crate::roof::OpeningKind::Hole
            )
        })
        .map(|o| o.area)
        .sum();
    let sum: f64 = by.values().sum();
    if by.is_empty() || !sum.is_finite() || (sum - want).abs() > 1e-4 * by.len() as f64 + 5e-4 {
        return None;
    }
    Some(
        by.into_iter()
            .map(|(i, a)| {
                if i < n_ch {
                    ("chimney", i, a)
                } else if i < n_ch + n_op {
                    ("hole", i - n_ch, a)
                } else {
                    ("tower", i - n_ch - n_op, a)
                }
            })
            .collect(),
    )
}

/// The outlines a face's deduction rows are matched with: the chimneys,
/// the roof openings, then the shaft of every tower that calculates (cut
/// out like a chimney, `calc::with_tower_shafts`).
pub(super) fn cutouts(project: &Project) -> Vec<Vec<crate::geom::Point2>> {
    project
        .chimneys
        .iter()
        .chain(&project.roof_openings)
        .map(|c| c.corners.clone())
        .chain(project.towers.iter().map(|t| {
            if t.problems().is_empty() {
                t.footprint()
            } else {
                Vec::new()
            }
        }))
        .collect()
}

/// What each chimney and roof opening of `project` takes off the
/// calculated roofs `geos` (the project's own calculation), m² on the
/// slope, summed over every face it cuts: the rows the list export gives
/// it (audit r22 MATH-2103: a chimney on the ridge loses area on two
/// faces of different pitch). In the order chimneys, then roof openings;
/// `None` for one that cuts no face, or a face whose deductions could not
/// be told apart per object.
pub fn cutout_deductions(
    project: &Project,
    geos: &[crate::result::RoofGeometry],
) -> Vec<Option<f64>> {
    use geo::{Area, BooleanOps, MultiPolygon};
    let n = project.chimneys.len() + project.roof_openings.len();
    let mut out: Vec<Option<f64>> = vec![None; n];
    let mut unknown = vec![false; n];
    let shapes = cutouts(project);
    for geo in geos {
        for (fi, f) in geo.faces.iter().enumerate() {
            let in_windows = deducted_by_windows(project, geo, fi);
            for row in cut_rows(project, f, f.deducted - in_windows) {
                match row.item {
                    Some(i) if i < n => *out[i].get_or_insert(0.0) += row.area,
                    Some(_) => {}
                    None => {
                        // One row for the whole face: every object cutting
                        // it has no figure of its own.
                        let outline =
                            MultiPolygon::new(vec![crate::planar::to_geo(&crate::planar::plan(f))]);
                        for (i, c) in shapes.iter().enumerate().take(n) {
                            if c.len() >= 3
                                && outline
                                    .intersection(&MultiPolygon::new(vec![crate::planar::to_geo(
                                        c,
                                    )]))
                                    .unsigned_area()
                                    > 1e-9
                            {
                                unknown[i] = true;
                            }
                        }
                    }
                }
            }
        }
    }
    out.into_iter()
        .zip(unknown)
        .map(|(a, u)| if u { None } else { a.filter(|a| a.is_finite()) })
        .collect()
}

/// One row of [`cut_rows`].
pub(super) struct Cut {
    /// Index in [`cutouts`] (chimneys, roof openings, tower shafts);
    /// `None` for the rest of the face's deductions in one row.
    pub(super) item: Option<usize>,
    pub(super) area: f64,
    /// Length up the slope.
    rise: Option<f64>,
}

pub(super) struct Collected {
    pub(super) lines: Vec<ListLine>,
    /// Faces per part (index = part), then the dormer and hand-drawn faces.
    pub(super) faces: Vec<Vec<ListFace>>,
    pub(super) other_faces: Vec<ListFace>,
    /// Faces of another covering than tiles on a roof that has tiles too:
    /// out of the face rows and the line totals, in the material rows only
    /// (see [`tiles_only`]).
    pub(super) covering_faces: Vec<ListFace>,
    /// Per part: all its faces are of another covering, so it has no
    /// `Dach-Nummer` row.
    pub(super) all_other: Vec<bool>,
    /// The roof has tiles and another covering: the rows and totals are the
    /// tiles' alone.
    pub(super) mixed: bool,
    pub(super) minus: BTreeMap<String, f64>,
}

impl Collected {
    /// Every face with its own material row in PLOCHY.
    pub(super) fn all_faces(&self) -> impl Iterator<Item = &ListFace> {
        self.faces
            .iter()
            .flatten()
            .chain(&self.other_faces)
            .chain(&self.covering_faces)
    }
}

/// The price sheet prices tiles: it sums the face rows for the roof area
/// and takes the eave, verge (its verge tiles), ridge and valley lengths
/// from the line totals. On a roof with tiles and another covering (sheet
/// metal on a lean-to, say) the face rows and the line totals hold the
/// tiles only: the faces of the other coverings, and the lines that bound
/// no tile face, are left out of them, and the material rows of PLOCHY
/// still give every covering's area. A line between tiles and sheet metal
/// bounds a tile face and stays. A roof of one covering keeps its list as
/// it was (bug report 2026-12-22, Batelov 134: the lean-to's sheet metal
/// was in the sheet's roof area, eave and verge tiles).
fn tiles_only(c: &mut Collected, other_by_hand: bool) {
    let tiles = |m: u8| crate::result::counted_material(m) == 1;
    let has_tiles = c.all_faces().any(|f| tiles(f.material));
    let has_other = other_by_hand || c.all_faces().any(|f| !tiles(f.material));
    if !has_tiles || !has_other {
        return;
    }
    c.mixed = true;
    c.all_other = c
        .faces
        .iter()
        .map(|fs| !fs.is_empty() && fs.iter().all(|f| !tiles(f.material)))
        .collect();
    let mut moved = Vec::new();
    for fs in c
        .faces
        .iter_mut()
        .chain(std::iter::once(&mut c.other_faces))
    {
        let (keep, other): (Vec<_>, Vec<_>) = std::mem::take(fs)
            .into_iter()
            .partition(|f| tiles(f.material));
        *fs = keep;
        moved.extend(other);
    }
    c.covering_faces.extend(moved);
    // Each kept line counts less its own share of DACAD's corrections, so
    // the shares of the lines left out do not come off the tiles' totals.
    c.lines
        .retain(|l| l.covers.is_empty() || l.covers.iter().any(|m| tiles(*m)));
    for l in &mut c.lines {
        l.length -= l.minus_share;
    }
    c.minus.clear();
}

/// The line totals of a roof of tiles and another covering, split by
/// covering (`PROD-007`): what the Results panel, the plan sheet, MCP
/// `calc` and the CLI show beside the totals of every line.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct CoveringLines {
    /// The tiles' lines, as the list's LÍNIE ([`tiles_only`]) but of the
    /// exact lengths ([`tile_lines`]), hand-drawn lines of the tiles
    /// included.
    pub tiles: LineSums,
    /// Every other covering's lines, by material number
    /// ([`crate::quantities::lines_by_material_in`]), with the hand-drawn
    /// lines of that covering. A line between tiles
    /// and another covering counts for both.
    pub other: Vec<OtherCovering>,
}

/// One covering other than the tiles and its lines.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct OtherCovering {
    pub material: u8,
    #[serde(flatten)]
    pub lines: LineSums,
}

/// Line totals by code, rounded to centimetres, and the grouped rows of
/// the Results panel: `O` the verges, `W` the abutments.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct LineSums {
    pub codes: BTreeMap<String, f64>,
    pub groups: BTreeMap<String, f64>,
}

impl LineSums {
    fn new(codes: BTreeMap<String, f64>) -> Self {
        let round = |v: f64| (v * 100.0).round() / 100.0 + 0.0;
        let groups = crate::quantities::LINE_GROUPS
            .iter()
            .map(|(group, subs)| {
                let sum = subs
                    .iter()
                    .chain(std::iter::once(group))
                    .filter_map(|c| codes.get(*c))
                    .sum();
                (group.to_string(), round(sum))
            })
            .collect();
        Self { codes, groups }
    }
}

/// [`CoveringLines`] of roofs already calculated; `None` on a roof of one
/// covering, whose totals are its lines (bug report 2026-12-29: the Results
/// panel counted the metal lean-to's eave and verges with the tiles').
pub fn covering_lines_of(project: &Project, geos: &[RoofGeometry]) -> Option<CoveringLines> {
    if !crate::quantities::tiles_and_another_covering(geos, project) {
        return None;
    }
    let stretches = crate::linecover::of_project(project, geos);
    let tiles = tile_lines(project, geos, &stretches);
    let other = crate::quantities::lines_by_covering_with(geos, project, &stretches)
        .into_iter()
        .filter(|(m, _)| crate::result::counted_material(*m) != 1)
        .map(|(material, codes)| OtherCovering {
            material,
            lines: LineSums::new(codes),
        })
        .collect();
    Some(CoveringLines {
        tiles: LineSums::new(tiles),
        other,
    })
}

/// The tiles' line totals of a roof of tiles and another covering, rounded to
/// centimetres: the lines the list's LÍNIE have, of their lengths as
/// calculated. The list's own are printed to five decimals in single
/// precision first ([`sol_value`]), which leaves 3.495 m under the half and
/// made the tiles' row 1 cm shorter than the other covering's (`GEO-009`).
/// A line beside no face at all is the tiles', as in the list.
fn tile_lines(
    project: &Project,
    geos: &[RoofGeometry],
    stretches: &[Vec<Vec<crate::linecover::Stretch>>],
) -> BTreeMap<String, f64> {
    let tiles = |m: u8| crate::result::counted_material(m) == 1;
    let mut out: BTreeMap<String, f64> = BTreeMap::new();
    let mut add = |code: &str, length: f64| {
        if code != "n" && code != "z" {
            *out.entry(code.to_string()).or_default() += length;
        }
    };
    for (geo, of) in geos.iter().zip(stretches) {
        for (l, of) in geo.lines.iter().zip(of) {
            for s in of {
                if s.materials.is_empty() || s.materials.iter().any(|m| tiles(*m)) {
                    add(l.dacad_code(), s.counted);
                }
            }
        }
    }
    for l in project.manual_lines.iter().filter(|l| l.counted()) {
        if tiles(l.material) {
            add(&l.code, l.length());
        }
    }
    for (material, code, length) in crate::quantities::tower_lines_by_covering(project) {
        if tiles(material) {
            add(code, length);
        }
    }
    for v in out.values_mut() {
        *v = (crate::quantities::settled(*v) * 100.0).round() / 100.0 + 0.0;
    }
    out
}

pub(super) fn collect(project: &Project, geos: &[RoofGeometry]) -> Collected {
    let mut lines = Vec::new();
    let mut minus: BTreeMap<String, f64> = BTreeMap::new();
    let mut faces = Vec::new();
    let mut dormer_faces = Vec::new();
    let dormer_roof = geos.len() + 1;
    let mut wall_offset = 0usize;
    let stretches = crate::linecover::of_project(project, geos);
    for (pi, geo) in geos.iter().enumerate() {
        for (l, of) in geo.lines.iter().zip(&stretches[pi]) {
            // The stretches add up to the line's own figure, so a list of
            // every line is the same however a line is cut.
            let mut left = sol_value(l.length());
            for (k, s) in of.iter().enumerate() {
                let length = if k + 1 == of.len() {
                    left
                } else {
                    sol_value(s.length)
                };
                left -= length;
                lines.push(ListLine {
                    code: l.dacad_code().to_string(),
                    length,
                    covers: s.materials.clone(),
                    minus_share: (s.length - s.counted).max(0.0),
                });
            }
        }
        for (code, len) in &geo.minus_lines {
            *minus.entry(code.clone()).or_default() += len;
        }
        let n_walls = project.parts.get(pi).map_or(0, |p| p.edges.len());
        let mut part_faces = Vec::new();
        for (fi, f) in geo.faces.iter().enumerate() {
            let zs = f.polygon.iter().map(|p| p[2]);
            let (lo, hi) = zs.fold((f64::MAX, f64::MIN), |(lo, hi), z| (lo.min(z), hi.max(z)));
            let s = f.pitch_deg.to_radians().sin();
            let rafter = (f.pitch_deg > 0.01 && s > 1e-9 && hi >= lo).then(|| (hi - lo) / s);
            let windows: Vec<(f64, f64)> = geo
                .window_cuts
                .iter()
                .filter(|w| w.face == fi)
                .map(|w| (w.width, w.height))
                .collect();
            let in_windows = deducted_by_windows(project, geo, fi);
            let mut face = ListFace {
                name: String::new(),
                pitch: f.pitch_deg,
                area: sol_value(f.area + f.deducted),
                rafter,
                material: f.material,
                holes: cut_rows(project, f, f.deducted - in_windows),
                windows,
            };
            // Dormer faces belong to no wall of the part (edge usize::MAX).
            if f.edge < n_walls {
                face.name = format!("Z{}.{:02}", pi + 1, wall_offset + f.edge + 1);
                part_faces.push(face);
            } else {
                face.name = format!("Z{dormer_roof}.{:02}", dormer_faces.len() + 1);
                dormer_faces.push(face);
            }
        }
        for c in &geo.clad_faces {
            // The list still numbers the wall of a building drawn clockwise
            // from the other end, as it always has (issue #145).
            let clockwise = (project.parts.get(pi))
                .is_some_and(|p| crate::geom::signed_area(&p.outline()) < 0.0);
            let edge = match clockwise && c.edge < n_walls {
                true => n_walls - 1 - c.edge,
                false => c.edge.min(n_walls),
            };
            part_faces.push(ListFace {
                name: format!("Z{}.{:02}", pi + 1, wall_offset + edge + 1),
                pitch: 90.0,
                area: c.area,
                rafter: None,
                material: c.material,
                holes: Vec::new(),
                windows: Vec::new(),
            });
        }
        faces.push(part_faces);
        wall_offset += n_walls;
    }
    for l in project.manual_lines.iter().filter(|l| l.counted()) {
        lines.push(ListLine {
            code: l.code.clone(),
            length: sol_value(l.length()),
            covers: vec![l.material],
            minus_share: 0.0,
        });
    }
    let manual = project
        .manual_faces
        .iter()
        .enumerate()
        .filter(|(_, f)| f.pitch_counts())
        .map(|(i, f)| ListFace {
            name: format!("Z0.{:02}", i + 1),
            pitch: f.pitch_deg,
            area: f.area(),
            rafter: None,
            material: f.material,
            holes: Vec::new(),
            windows: Vec::new(),
        });
    dormer_faces.extend(manual);
    let results = crate::tower::results(project);
    let roofs = tower_list_roofs(project, geos, &results);
    // Towers: each roof tier (and a flat top) is a face of its own roof,
    // numbered after the dormers' (`Z<n>.<tier>`), with its lines. A row
    // carries the tier's number from 1 as the tower dialog and the
    // results' steps count them (lantern tiers are wall, no row; the flat
    // top is the number after the last tier), so `Z2.03` is "Pás 3" (audit
    // r2 UX-006). A rectangle's sides along its depth, of their own pitch
    // (audit MATH-006), are a second row of the tier's number, as the list
    // gives every face of one wall the wall's number.
    for (ti, (r, roof_no)) in results
        .iter()
        .zip(roofs)
        .enumerate()
        .filter_map(|(i, (r, n))| Some((i, (r.as_ref()?, n?))))
    {
        let tier_material = |i: usize| {
            project
                .towers
                .get(ti)
                .and_then(|t| t.tiers.get(i))
                .map_or(crate::tower::DEFAULT_TOWER_MATERIAL, |x| x.material)
        };
        for t in r
            .tiers
            .iter()
            .filter(|t| t.kind == crate::tower::TierKind::Roof)
        {
            let own = t.area - t.depth_sides.map_or(0.0, |d| d.area);
            let rows = std::iter::once((t.pitch_deg, own))
                .chain(t.depth_sides.map(|d| (d.pitch_deg, d.area)));
            for (pitch, area) in rows {
                dormer_faces.push(ListFace {
                    name: tower_row_name(roof_no, t.index),
                    // A tier leaning outward (over 90°, under a cornice) is
                    // listed with its slope from the horizontal.
                    pitch: pitch.min(180.0 - pitch),
                    area,
                    rafter: None,
                    material: t.material,
                    holes: Vec::new(),
                    windows: Vec::new(),
                });
            }
        }
        if let Some(cap) = &r.cap {
            dormer_faces.push(ListFace {
                name: tower_row_name(roof_no, r.tiers.len()),
                pitch: 0.0,
                area: cap.area,
                rafter: None,
                material: cap.material,
                holes: Vec::new(),
                windows: Vec::new(),
            });
        }
        for l in &r.lines {
            // A pitch break at the bottom of a tier also bounds the tier
            // below (`tower::lines_by_material`).
            let mut covers = vec![tier_material(l.tier)];
            if l.code == "c" && l.tier > 0 && l.at_bottom {
                covers.push(tier_material(l.tier - 1));
            }
            lines.push(ListLine {
                code: l.code.to_string(),
                length: l.length,
                covers,
                minus_share: 0.0,
            });
        }
    }
    let mut c = Collected {
        lines,
        faces,
        other_faces: dormer_faces,
        covering_faces: Vec::new(),
        all_other: Vec::new(),
        mixed: false,
        minus,
    };
    // Sheet metal drawn as lines alone, without a face of it. A line of no
    // length counts for nothing.
    let other_by_hand = (project.manual_lines.iter()).any(|l| {
        l.counted() && l.length() > 0.0 && crate::result::counted_material(l.material) != 1
    });
    tiles_only(&mut c, other_by_hand);
    c
}

/// The roof number each tower's rows carry in the list (`Z<n>.<tier>`),
/// in the order of `results` (`tower::results` of the project): after the
/// buildings' roofs and the dormers' and hand-drawn faces' roof when
/// there is one; `None` for a tower without a roof. What the breakdown
/// names the tiers by (audit r3 UX-008).
pub fn tower_list_roofs(
    project: &Project,
    geos: &[RoofGeometry],
    results: &[Option<crate::tower::TowerResult>],
) -> Vec<Option<usize>> {
    let others = geos.iter().enumerate().any(|(pi, g)| {
        let n = project.parts.get(pi).map_or(0, |p| p.edges.len());
        g.faces.iter().any(|f| f.edge >= n)
    }) || project.manual_faces.iter().any(|f| f.pitch_counts());
    let mut no = geos.len() + usize::from(others);
    results
        .iter()
        .map(|r| {
            r.as_ref().map(|_| {
                no += 1;
                no
            })
        })
        .collect()
}

/// The list's name of the row of tier `tier` (from 0; the tier count for
/// the flat top) of the tower listed as roof `roof`.
pub fn tower_row_name(roof: usize, tier: usize) -> String {
    format!("Z{roof}.{:02}", tier + 1)
}

pub(super) fn section(out: &mut String, head: &str) {
    out.push_str("\n\n");
    out.push_str(DASHES);
    out.push('\n');
    out.push_str(head);
    out.push('\n');
    out.push_str(DASHES);
    out.push('\n');
}

/// The text list for the price sheet (DACAD's "Liste", see the module docs).
/// Lines end with `\n`; a pasted list fills one spreadsheet row per line.
pub fn dacad_list(project: &Project, opts: &ListOptions) -> String {
    dacad_list_of(project, &crate::calc::generate_project(project), opts)
}

/// [`dacad_list`] of roofs already calculated
/// (`calc::generate_project(project)`).
pub fn dacad_list_of(project: &Project, geos: &[RoofGeometry], opts: &ListOptions) -> String {
    let d = opts.decimals.min(6);
    let len = |v: f64| format!("{}m", num(v, d));
    let area = |v: f64| format!("{}{M2}", num(v, d));
    let deg = |v: f64| format!("{}°", num(v, 2));
    let c = collect(project, geos);

    // Head: path, padded to 60 characters, then date and time.
    let title: String = opts.title.chars().filter(|ch| !ch.is_control()).collect();
    let pad = 60usize
        .saturating_sub(title.chars().count() + opts.stamp.chars().count())
        .max(1);
    let mut out = format!("{title}{}{}", " ".repeat(pad), opts.stamp);
    let rafter = |r: Option<f64>| {
        r.map(|r| format!(" Dĺžka krokvy={}", len(sol_value(r))))
            .unwrap_or_default()
    };

    // Roof windows, named after their face and numbered within it
    // (`Fenster1.01/1`), before the faces as in DACAD's list (FUN_00d0ac30,
    // strings 1774-1775; DACAD run P3a, 2026-11-10). Tectora keeps no window
    // material, which is DACAD's default ("žiadny Materiál", string 1600).
    let faces = || c.faces.iter().flatten().chain(&c.other_faces);
    // A roof window is a product of its own: it is listed whatever the
    // covering of its face (`tiles_only` takes only the face rows).
    if c.all_faces().any(|f| !f.windows.is_empty()) {
        section(&mut out, "STREŠNÉ OKNÁ");
        for f in c.all_faces() {
            let face = f.name.strip_prefix('Z').unwrap_or(&f.name);
            for (k, (w, h)) in f.windows.iter().enumerate() {
                let _ = writeln!(
                    out,
                    " Fenster{face}/{}   Breite = {}   Höhe = {}   Material = žiadny Materiál",
                    k + 1,
                    len(*w),
                    len(*h)
                );
            }
        }
    }

    // Faces with their rafter length. Each face is followed by its
    // deductions, numbered within the face: chimneys and openings as
    // `Z1.01:1`, then every window as `Z1.01/2` with the face's rafter
    // length (DACAD runs P3a, P3c).
    section(&mut out, "STREŠNÉ PLOCHY");
    for f in faces() {
        let _ = writeln!(
            out,
            "{} {} {}{}",
            f.name,
            deg(f.pitch),
            area(f.area),
            rafter(f.rafter)
        );
        let mut k = 0;
        for h in &f.holes {
            k += 1;
            let _ = writeln!(
                out,
                "{}:{k} {} {}{}",
                f.name,
                deg(f.pitch),
                area(-h.area),
                rafter(h.rise)
            );
        }
        for (w, h) in &f.windows {
            k += 1;
            let _ = writeln!(
                out,
                "{}/{k} {} {}{}",
                f.name,
                deg(f.pitch),
                area(-(w * h)),
                rafter(f.rafter)
            );
        }
    }
    if project.parts.len() > 1 {
        for (i, fs) in c.faces.iter().enumerate() {
            // A roof all of another covering than the tiles has no row of
            // its own (`tiles_only`).
            if c.all_other.get(i).copied().unwrap_or(false) {
                continue;
            }
            let s: f64 = fs.iter().map(ListFace::net).sum();
            let _ = writeln!(out, "   Dach-Nummer {}: normal: S={}", i + 1, area(s));
        }
    }
    out.push_str(DASHES);
    out.push('\n');

    // The wall area, then the area per material. DACAD adds a "-Norm" group
    // only when a measuring norm is set (Konfigurácia > Norma); out of the
    // box it is "(0) none" and the list has no such row (DACAD runs P3a,
    // P3c, 2026-11-10). A gross "-Norm" row would also be the last
    // "Škridla" row the price sheet's lookup finds.
    section(&mut out, "PLOCHY");
    if let Some(w) = crate::calc::wall_area_of(project, geos).filter(|w| *w > 1e-9) {
        let _ = writeln!(out, "Stena : 1 {}", area(w));
    }
    let mut by_material: BTreeMap<u8, f64> = BTreeMap::new();
    // Material 0 is DACAD's "no material" (string 1600): its faces stay
    // in the roof area and out of the material rows, the list's rule
    // before audit MATH-007; whether DACAD's list does the same is open
    // (`docs/core-verification.md`, audit-core-r1 MATH-005).
    for f in c.all_faces() {
        if f.material > 0 {
            *by_material.entry(f.material).or_default() += f.net();
        }
    }
    for (m, total) in &by_material {
        let name = material_group(project, *m);
        let _ = writeln!(out, "{name} {}", area(*total));
    }

    // Line totals, sorted by group name like DACAD's group list.
    section(&mut out, "LÍNIE");
    let mut groups: BTreeMap<&'static str, (String, f64)> = BTreeMap::new();
    for l in &c.lines {
        if l.code == "n" || l.code == "z" {
            continue;
        }
        let g = groups
            .entry(line_group(&l.code))
            .or_insert_with(|| (l.code.clone(), 0.0));
        g.1 += l.length;
    }
    for (name, (code, total)) in &groups {
        let total = total - c.minus.get(code).copied().unwrap_or(0.0);
        let _ = writeln!(out, "{name} {}", len(total));
    }
    out
}
