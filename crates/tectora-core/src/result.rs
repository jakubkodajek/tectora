//! The result of a roof calculation, shared by the calculation
//! and everything that reads it: the roof's faces and lines ([`RoofGeometry`]), the line kinds, why a
//! calculation gives no roof ([`CalcError`]) and the quantities.

use std::cell::OnceCell;

use serde::Serialize;

use crate::geom::Point2;
use crate::own::PIECE_EPS;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum LineKind {
    Eave,
    Verge,
    Ridge,
    Hip,
    Valley,
    /// Horizontal top edge of a plane against a wall (DACAD: Pult).
    Pult,
    /// Pitch break between two planes of one wall (DACAD: Knick).
    Knick,
    /// Horizontal valley where two roofs meet (DACAD: Schlucht).
    Gorge,
    /// Roof meeting the wall of another building (DACAD: Wandanschluss).
    /// Not generated yet.
    Abutment,
    /// Wall abutment on the downhill side, e.g. below a chimney (WV).
    AbutmentFront,
    /// Wall abutment on the uphill side (WH).
    AbutmentBack,
    /// Wall abutment along the slope (WS).
    AbutmentSide,
}

/// Which end of its roof plane a verge lies on, seen from outside the eave.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum VergeSide {
    Left,
    Right,
    /// Not square to the eave in plan (DACAD: OS).
    Oblique,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct RoofLine {
    pub kind: LineKind,
    pub a: [f64; 3],
    pub b: [f64; 3],
    #[serde(skip_serializing_if = "Option::is_none")]
    pub side: Option<VergeSide>,
}

impl RoofLine {
    pub(crate) fn new(kind: LineKind, a: [f64; 3], b: [f64; 3]) -> Self {
        Self {
            kind,
            a,
            b,
            side: None,
        }
    }

    /// Its length, on half a centimetre where it is but for the noise of the
    /// calculation, so that whoever adds lines up rounds alike (`GEO-009`).
    pub fn length(&self) -> f64 {
        crate::quantities::settled(dist3(self.a, self.b))
    }

    /// DACAD's line code, with verges split into OL (left), OR (right) and
    /// OS (oblique), seen from outside the plane's eave (cases C15–C17).
    pub fn dacad_code(&self) -> &'static str {
        match (self.kind, self.side) {
            (LineKind::Verge, Some(VergeSide::Left)) => "OL",
            (LineKind::Verge, Some(VergeSide::Right)) => "OR",
            (LineKind::Verge, Some(VergeSide::Oblique)) => "OS",
            (kind, _) => kind.dacad_code(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct RoofFace {
    /// Index of the footprint edge this plane belongs to.
    pub edge: usize,
    pub pitch_deg: f64,
    /// Outline in 3D, counter-clockwise seen from above.
    pub polygon: Vec<[f64; 3]>,
    /// True sloped area, m², less windows and chimneys.
    pub area: f64,
    /// Area deducted for windows and chimneys, m².
    #[serde(default)]
    pub deducted: f64,
    /// Roof material of the wall the face belongs to ([`crate::EdgeDef::material`]).
    pub material: u8,
}

#[derive(Debug, Clone, PartialEq, Serialize, Default)]
pub struct RoofGeometry {
    pub faces: Vec<RoofFace>,
    pub lines: Vec<RoofLine>,
    /// The edges (verges, top edges of sheds) along walls past which the roof
    /// goes on (`PROD-013`) and the steps between two such walls (also an eave),
    /// taken out of `lines`: they are drawn, and in no total. Whoever sums reads
    /// `lines`; whoever draws the roof or needs its whole edge reads
    /// [`RoofGeometry::all_lines`].
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub uncounted_lines: Vec<RoofLine>,
    /// Vertical gable walls above the eave line (for rendering).
    pub gables: Vec<Vec<[f64; 3]>>,
    /// Area of the clad gables above their eave (see [`EdgeDef::clad`](crate::model::EdgeDef::clad)),
    /// part of the roof area.
    #[serde(default, skip_serializing_if = "is_zero_f64")]
    pub clad_area: f64,
    /// The clad gables that make up `clad_area`, where the producer knows
    /// them (to explain the area; not serialized).
    #[serde(skip)]
    pub clad_faces: Vec<CladFace>,
    /// Part of `clad_area` per roof material, where the producer knows the
    /// walls; the rest is the first material's.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub clad_materials: Vec<(u8, f64)>,
    /// Area deducted per window, chimney and dormer (for norm rules).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub openings: Vec<Opening>,
    /// Area cut out of this roof's faces where roofs are joined that is no
    /// window, chimney, hole or dormer (e.g. where another part covers
    /// it), m². Already in the faces' `deducted`; kept to explain them.
    #[serde(skip)]
    pub other_cuts: f64,
    /// Line lengths removed by chimneys and dormers, by DACAD code. Nothing
    /// in the core lists any today (`GEO-013`): it is always empty.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub cut_lines: Vec<(String, f64)>,
    /// Negative lines DACAD adds where a chimney hole edge lies on a roof
    /// line, by DACAD code; the line itself stays whole.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub minus_lines: Vec<(String, f64)>,
    /// Where each `minus_lines` entry lies (the hole edge on the line),
    /// where known, in step with `minus_lines` ([`RoofGeometry::align_minus`]).
    #[serde(skip)]
    pub minus_at: Vec<Option<([f64; 3], [f64; 3])>>,
    /// Plan outlines of the dormers cut into this roof.
    #[serde(skip)]
    pub footprints: Vec<Vec<Point2>>,
    /// The roof windows deducted from this roof's faces, in project order
    /// (for the list export, which names each one after its face).
    #[serde(skip)]
    pub window_cuts: Vec<WindowCut>,
    /// Set when the core gives this building no roof; it then has no faces.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<CalcError>,
    /// What looks wrong with the calculated roof ([`crate::check`]): the
    /// roof is kept, but its quantities need a look.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub warnings: Vec<crate::check::RoofWarning>,
    /// The other parts (indices into `project.parts`) this roof is joined
    /// with: a face of one of the two is cut by
    /// a face of the other. Empty for a roof on its own and where the
    /// calculation did not join roofs.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub joined_with: Vec<usize>,
}

impl RoofGeometry {
    /// Every line of the roof, the uncounted ones last.
    pub fn all_lines(&self) -> impl Iterator<Item = &RoofLine> {
        self.lines.iter().chain(&self.uncounted_lines)
    }

    /// Gives the window cuts the numbers `of` has for their windows: from the
    /// windows of a part of a project to those of the whole one.
    pub(crate) fn renumber_windows(&mut self, of: impl Fn(usize) -> usize) {
        for cut in &mut self.window_cuts {
            cut.window = of(cut.window);
        }
    }

    /// Pads [`RoofGeometry::minus_at`] to one entry per `minus_lines`
    /// entry: entries pushed without a place get none.
    pub(crate) fn align_minus(&mut self) {
        self.minus_at.resize(self.minus_lines.len(), None);
    }

    /// Takes `other`'s line deductions with their places.
    pub(crate) fn append_minus(&mut self, other: &mut RoofGeometry) {
        self.align_minus();
        other.align_minus();
        self.minus_lines.append(&mut other.minus_lines);
        self.minus_at.append(&mut other.minus_at);
    }

    /// Puts the faces in the order of the walls counter-clockwise, the
    /// dormers' last (`GEO-011`): `clockwise` as the outline is drawn. Those
    /// of one wall keep their order; the window cuts follow their faces.
    pub(crate) fn wall_by_wall(&mut self, clockwise: bool) {
        let place = |edge: usize| match edge {
            usize::MAX => (true, 0),
            e if clockwise => (false, usize::MAX - e),
            e => (false, e),
        };
        let mut order: Vec<usize> = (0..self.faces.len()).collect();
        order.sort_by_key(|&i| place(self.faces[i].edge));
        let now = |face: usize| order.iter().position(|&i| i == face).unwrap_or(face);
        for w in &mut self.window_cuts {
            w.face = now(w.face);
            for (face, _) in &mut w.short {
                *face = now(*face);
            }
        }
        self.faces = order.iter().map(|&i| self.faces[i].clone()).collect();
        self.clad_faces.sort_by_key(|c| place(c.edge));
    }
}

/// A clad gable counted as roof area ([`EdgeDef::clad`](crate::model::EdgeDef::clad)).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct CladFace {
    /// Index of the footprint edge (wall) it belongs to.
    pub edge: usize,
    pub material: u8,
    /// Its vertical pieces in 3D.
    pub pieces: Vec<Vec<[f64; 3]>>,
    /// Area counted, m² (less anything cut out of it).
    pub area: f64,
}

/// Why a building has no calculated roof.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CalcError {
    /// What went wrong, for a translated explanation in the app.
    pub kind: CalcErrorKind,
    /// Error code; the core sets none today.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub code: Option<String>,
    /// Message number; the core sets none today.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub message_id: Option<u32>,
    /// The core's English text; the app words the error from `kind` and
    /// `reason`.
    pub message: String,
    /// With two or more buildings: the buildings (part indices, from 0)
    /// that have no roof for the same reason, this one among them; the
    /// others keep their roofs (`DEP-006`). Empty when the job has one
    /// building.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub parts: Vec<usize>,
    /// Where to look (edge indices of the part). For
    /// [`CalcErrorKind::NotCovered`] the walls at fault; for the other
    /// kinds the outer and the inner wall whose roof planes are parallel
    /// and lie in one plane, or the outer one below the inner one, so they
    /// never meet ([`crate::check::coplanar_error_walls`]). Empty when no
    /// walls are known.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub edges: Vec<usize>,
    /// The towers (indices into `project.towers`) whose shaft, cut out of the roof like a
    /// chimney, causes the error (a shaft that is not convex where the
    /// core reads it), so the user is not sent to look for a chimney
    /// (audit ERR-005). Empty when no shaft is to blame.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub towers: Vec<usize>,
    /// Why Tectora's own core gives no roof ([`CalcErrorKind::NotCovered`],
    /// `DEP-006`): the class the app and AI clients explain. `None` for
    /// every other kind.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<NotCoveredReason>,
}

/// Why Tectora's own roof core gives a building no roof (`DEP-006`): one
/// case per class of refusal the user can act on, `snake_case` in JSON.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum NotCoveredReason {
    /// The overhang of a higher eave over a lower roof has no single
    /// solution (`MODEL-017`).
    Overhang,
    /// A wall leans outward past its eave line, or above another building
    /// or an object (`MODEL-023`).
    Lean,
    /// The overhangs close a courtyard (`MODEL-002`).
    Courtyard,
    /// Another building stands against a clad gable (`MODEL-022`).
    CladGable,
    /// No wall carries a roof plane.
    NoRoofPlane,
    /// The planes never close the roof.
    Open,
    /// The walls are no outline the model takes.
    Input,
    /// The sweep ran out of its event budget.
    TooComplex,
    /// The calculation contradicts itself or fails its own check.
    Internal,
}

/// The groups of calculation errors the app explains to the user. The core
/// creates only [`CalcErrorKind::NotCovered`]; the others come from the
/// former core (ADR-0015).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum CalcErrorKind {
    /// Roof faces do not close.
    OpenFaces,
    /// No roof fits the walls and pitches.
    NoSolution,
    /// A chimney or roof opening is not convex.
    NonConvexOpening,
    /// Any other cut error of the roof planes (no intersection point/line).
    Cut,
    /// An error of the geometry (interval, area).
    Geometry,
    /// The calculation would not finish.
    NoEnd,
    /// Tectora's own core gives no roof ([`CalcError::reason`] says why,
    /// `DEP-006`).
    NotCovered,
}

impl std::fmt::Display for CalcError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match &self.code {
            Some(c) => write!(f, "{c}: {}", self.message),
            None => f.write_str(&self.message),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum OpeningKind {
    Window,
    Chimney,
    Dormer,
    /// A hole in the roof (DACAD: Öffnung).
    Hole,
}

/// Roof area one opening took away, m².
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Opening {
    pub kind: OpeningKind,
    pub area: f64,
    /// The plan projection of `area`, m² (the roof check adds the windows,
    /// chimneys and holes back to the roof's plan area, MATH-002).
    #[serde(skip)]
    pub plan_area: f64,
}

/// A roof window deducted from a face: `width × height` in the roof plane.
#[derive(Debug, Clone, PartialEq)]
pub struct WindowCut {
    /// Which window it is: its index in the `windows` of the project the roof
    /// is of. Size and place do not tell it: two windows may share a size, and
    /// a dormer's lies over a face of the house too (GEO-005).
    pub window: usize,
    /// Index in [`RoofGeometry::faces`].
    pub face: usize,
    pub width: f64,
    pub height: f64,
    /// What of it was taken off that face, m²: what lies on the face (on a
    /// flat roof beside its chimneys and openings), or on all the faces a
    /// window on a dormer is seen over (MODEL-019). On a plane split between
    /// two coverings it is all the plane loses to the window, at most what
    /// this piece has (GEO-005).
    pub taken: f64,
    /// What the roof lost to it in all its faces, m²: the area of its
    /// [`Opening`].
    pub lost: f64,
    /// The faces that had less left than lies on them of the window, and by
    /// how much, m²: that is not taken off (GEO-005).
    pub short: Vec<(usize, f64)>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Default)]
pub struct RoofQuantities {
    pub roof_area: f64,
    pub ridge_length: f64,
    pub hip_length: f64,
    pub hip_count: usize,
    pub valley_length: f64,
    pub valley_count: usize,
    pub eave_length: f64,
    pub verge_length: f64,
    pub pult_length: f64,
    pub knick_length: f64,
    #[serde(default)]
    pub gorge_length: f64,
    pub abutment_length: f64,
    pub ridge_height: f64,
    /// Roof area per material number, sorted by number (DACAD's result
    /// faces list each face's material).
    #[serde(default)]
    pub area_by_material: Vec<(u8, f64)>,
}

/// The material a face counts with: materials are numbered from 1, and a
/// wall with material 0 (a file or an AI client can send it) counts with
/// the first one, the default of every wall. Otherwise its faces are in
/// the roof area and in no material's (audit MATH-007).
pub fn counted_material(material: u8) -> u8 {
    material.max(1)
}

/// Adds `area` to `material`'s entry of a list sorted by material.
pub fn add_material_area(list: &mut Vec<(u8, f64)>, material: u8, area: f64) {
    let material = counted_material(material);
    match list.binary_search_by_key(&material, |e| e.0) {
        Ok(i) => list[i].1 += area,
        Err(i) => list.insert(i, (material, area)),
    }
}

impl RoofQuantities {
    /// Adds another part's quantities (the ridge height is the maximum).
    pub fn add(&mut self, q: &RoofQuantities) {
        self.roof_area += q.roof_area;
        self.ridge_length += q.ridge_length;
        self.hip_length += q.hip_length;
        self.hip_count += q.hip_count;
        self.valley_length += q.valley_length;
        self.valley_count += q.valley_count;
        self.eave_length += q.eave_length;
        self.verge_length += q.verge_length;
        self.pult_length += q.pult_length;
        self.knick_length += q.knick_length;
        self.gorge_length += q.gorge_length;
        self.abutment_length += q.abutment_length;
        self.ridge_height = self.ridge_height.max(q.ridge_height);
        for &(m, a) in &q.area_by_material {
            add_material_area(&mut self.area_by_material, m, a);
        }
    }

    /// The same quantities with every length and area as it is rounded for
    /// display, which is how the totals by line code round it (`GEO-009`).
    pub(crate) fn settled(mut self) -> Self {
        for length in [
            &mut self.ridge_length,
            &mut self.hip_length,
            &mut self.valley_length,
            &mut self.eave_length,
            &mut self.verge_length,
            &mut self.pult_length,
            &mut self.knick_length,
            &mut self.gorge_length,
            &mut self.abutment_length,
        ] {
            *length = crate::quantities::settled(*length);
        }
        for area in std::iter::once(&mut self.roof_area)
            .chain(self.area_by_material.iter_mut().map(|(_, a)| a))
        {
            *area = crate::quantities::settled_area(*area);
        }
        self
    }
}

impl LineKind {
    /// DACAD's line code: T Traufe, F First, G Grat, K Kehle, O Ortgang,
    /// P Pult, c Knick, S Schlucht, W Wandanschluss. See [`RoofLine::dacad_code`] for
    /// the verge sides.
    pub fn dacad_code(self) -> &'static str {
        match self {
            LineKind::Eave => "T",
            LineKind::Ridge => "F",
            LineKind::Hip => "G",
            LineKind::Valley => "K",
            LineKind::Verge => "O",
            LineKind::Pult => "P",
            LineKind::Knick => "c",
            LineKind::Gorge => "S",
            LineKind::Abutment => "W",
            LineKind::AbutmentFront => "WV",
            LineKind::AbutmentBack => "WH",
            LineKind::AbutmentSide => "WS",
        }
    }
}

/// Whether two pieces of a roof line lie on one straight line in space:
/// both ends of the shorter within `PIECE_EPS` of the longer's line, the one
/// nearness of the pieces of one line (`MODEL-025`).
fn in_one_line(x: &RoofLine, y: &RoofLine) -> bool {
    let (x, y) = if y.length() > x.length() {
        (y, x)
    } else {
        (x, y)
    };
    let d: [f64; 3] = std::array::from_fn(|k| x.b[k] - x.a[k]);
    let n = dist3(x.a, x.b);
    let off = |p: [f64; 3]| {
        let w: [f64; 3] = std::array::from_fn(|k| p[k] - x.a[k]);
        let cross = [
            w[1] * d[2] - w[2] * d[1],
            w[2] * d[0] - w[0] * d[2],
            w[0] * d[1] - w[1] * d[0],
        ];
        dist3(cross, [0.0; 3]) / n
    };
    n > 0.0 && off(y.a) <= PIECE_EPS && off(y.b) <= PIECE_EPS
}

/// The line each of the `pieces` is of, by the number of its first piece:
/// pieces on one line of the same two faces of `geos` are one, whatever a
/// chimney or an opening took from between them (`MODEL-025`). Where only one
/// of the faces is in `geos` (a valley to another building, asked of its own
/// roof alone) that one is asked. Each piece is compared with the earlier ones
/// `near` names; `face` says which face the one of a number in the roof of a
/// number is.
pub(crate) fn lines_of_pieces<I: Iterator<Item = usize>>(
    pieces: &[&RoofLine],
    near: impl Fn(usize) -> I,
    geos: &[RoofGeometry],
    face: impl Fn(usize, usize) -> usize,
) -> Vec<usize> {
    let faces: usize = geos.iter().map(|g| g.faces.len()).sum();
    // The faces beside each piece, once asked.
    let mut beside: Vec<Option<Vec<(usize, usize)>>> = vec![None; pieces.len()];
    let faces_of = |l: &RoofLine| -> Vec<(usize, usize)> {
        crate::work::tick(faces);
        let mid = std::array::from_fn(|k| (l.a[k] + l.b[k]) / 2.0);
        let mut of: Vec<(usize, usize)> = (geos.iter().enumerate())
            .flat_map(|(gi, g)| g.faces.iter().enumerate().map(move |(fi, f)| (gi, fi, f)))
            .filter(|(_, _, f)| crate::quantities::bounds(f, mid))
            .map(|(gi, fi, _)| (gi, face(gi, fi)))
            .collect();
        of.sort_unstable();
        of.dedup();
        of
    };
    let mut line: Vec<usize> = (0..pieces.len()).collect();
    for i in 0..pieces.len() {
        let mut asked = 0;
        for j in near(i) {
            asked += 1;
            let (x, y) = (pieces[i], pieces[j]);
            if line[i] == line[j] || x.dacad_code() != y.dacad_code() || !in_one_line(x, y) {
                continue;
            }
            for k in [i, j] {
                if beside[k].is_none() {
                    beside[k] = Some(faces_of(pieces[k]));
                }
            }
            let (Some(a), Some(b)) = (&beside[i], &beside[j]) else {
                continue;
            };
            let shared = a.iter().filter(|f| b.contains(f)).count();
            if shared >= 2 || (shared == 1 && a.len() == 1 && b.len() == 1) {
                crate::work::tick(line.len());
                let (keep, gone) = (line[i].min(line[j]), line[i].max(line[j]));
                (line.iter_mut())
                    .filter(|l| **l == gone)
                    .for_each(|l| *l = keep);
            }
        }
        // Counted like every step that grows with the job (`INP-004`).
        crate::work::tick(asked);
    }
    line
}

/// How far a corner of a face may lie off the plane or a side of the one a
/// change of covering parted it from ([`parted_by_covering`]), m.
const PARTED_OFF: f64 = 1e-4;

/// Whether two faces of a roof are neighbouring pieces of one plane that a
/// change of covering parted (`material_split`): of two coverings, in one
/// plane and with a stretch of their outlines in common.
fn parted_by_covering(x: &RoofFace, y: &RoofFace) -> bool {
    const OFF: f64 = PARTED_OFF;
    if counted_material(x.material) == counted_material(y.material)
        || (x.pitch_deg - y.pitch_deg).abs() > 1e-6
    {
        return false;
    }
    crate::work::tick(x.polygon.len() * y.polygon.len());
    let sides = |f: &RoofFace| -> Vec<[[f64; 3]; 2]> {
        let next = f.polygon.iter().cycle().skip(1);
        f.polygon.iter().zip(next).map(|(a, b)| [*a, *b]).collect()
    };
    let (of_x, of_y) = (sides(x), sides(y));
    let minus = |a: [f64; 3], b: [f64; 3]| -> [f64; 3] { std::array::from_fn(|k| a[k] - b[k]) };
    let dot = |a: [f64; 3], b: [f64; 3]| -> f64 { (0..3).map(|k| a[k] * b[k]).sum() };
    let shared = of_x.iter().any(|[a, b]| {
        let (d, n) = (minus(*b, *a), dist3(*a, *b));
        // Along the side, and off it.
        let at = |p: [f64; 3]| {
            let (w, t) = (minus(p, *a), dot(minus(p, *a), d) / n);
            (t, (dot(w, w) - t * t).max(0.0).sqrt())
        };
        n > OFF
            && of_y.iter().any(|[p, q]| {
                let ((t, off), (u, far)) = (at(*p), at(*q));
                off <= OFF && far <= OFF && t.max(u).min(n) - t.min(u).max(0.0) > OFF
            })
    });
    if !shared {
        return false;
    }
    // In the plane of the larger one, by its normal (Newell).
    let normal = |sides: &[[[f64; 3]; 2]]| {
        let mut nrm = [0.0f64; 3];
        for [a, b] in sides {
            for (k, v) in nrm.iter_mut().enumerate() {
                let (i, j) = ((k + 1) % 3, (k + 2) % 3);
                *v += (a[i] - b[i]) * (a[j] + b[j]);
            }
        }
        (dist3(nrm, [0.0; 3]), nrm)
    };
    let (nx, ny) = (normal(&of_x), normal(&of_y));
    let ((len, nrm), on, other) = if nx.0 >= ny.0 { (nx, x, y) } else { (ny, y, x) };
    len > 0.0
        && (other.polygon.iter()).all(|p| (dot(minus(*p, on.polygon[0]), nrm) / len).abs() <= OFF)
}

/// For each face of `geo` the first of those that were one with it before a
/// change of covering parted them ([`parted_by_covering`], one after the
/// other). Found once for the roof: only faces whose boxes in plan touch are
/// compared. Each box looked at is a step of the calculation (`INP-004`), and
/// so is each side compared with another.
fn before_coverings(geo: &RoofGeometry) -> Vec<usize> {
    fn first(of: &mut [usize], mut i: usize) -> usize {
        while of[i] != i {
            of[i] = of[of[i]];
            i = of[i];
        }
        i
    }
    let faces = &geo.faces;
    crate::work::tick(faces.len());
    let mut of: Vec<usize> = (0..faces.len()).collect();
    let covering = |f: &RoofFace| counted_material(f.material);
    if faces.windows(2).all(|w| covering(&w[0]) == covering(&w[1])) {
        return of;
    }
    // Wider than two faces that share a side can lie apart.
    let wide = 2.0 * PARTED_OFF;
    let mut boxes: Vec<(usize, [f64; 4])> = (faces.iter().enumerate())
        .map(|(i, f)| {
            let none = [f64::INFINITY, f64::INFINITY, -f64::INFINITY, -f64::INFINITY];
            let around = (f.polygon.iter()).fold(none, |b, p| {
                [
                    b[0].min(p[0]),
                    b[1].min(p[1]),
                    b[2].max(p[0]),
                    b[3].max(p[1]),
                ]
            });
            (i, around)
        })
        .collect();
    boxes.sort_by(|(_, a), (_, b)| a[0].total_cmp(&b[0]));
    for (k, (i, a)) in boxes.iter().enumerate() {
        let beside = boxes[k + 1..]
            .iter()
            .take_while(|(_, b)| b[0] <= a[2] + wide);
        for (j, b) in beside {
            crate::work::tick(1);
            if b[1] > a[3] + wide || a[1] > b[3] + wide {
                continue;
            }
            let (x, y) = (first(&mut of, *i), first(&mut of, *j));
            if x != y && parted_by_covering(&faces[*i], &faces[*j]) {
                of[x.max(y)] = x.min(y);
            }
        }
    }
    (0..of.len()).map(|i| first(&mut of, i)).collect()
}

/// How many straight lines of `kind` the `lines` are ([`lines_of_pieces`]),
/// `geos` the roofs whose faces they lie between; a face parted by a change of
/// covering is one: `whole` keeps [`before_coverings`] of each roof asked.
fn straight_lines(
    lines: &[RoofLine],
    kind: LineKind,
    geos: &[RoofGeometry],
    whole: &[OnceCell<Vec<usize>>],
) -> usize {
    let pieces: Vec<&RoofLine> = lines.iter().filter(|l| l.kind == kind).collect();
    let line = lines_of_pieces(
        &pieces,
        |i| 0..i,
        geos,
        |g, f| whole[g].get_or_init(|| before_coverings(&geos[g]))[f],
    );
    line.iter().enumerate().filter(|(i, l)| i == *l).count()
}

impl RoofGeometry {
    /// The same roof with the area of every face as it is rounded for display
    /// (`GEO-009`): what the results list and the plan writes on the faces.
    pub(crate) fn settled(&self) -> Self {
        let mut out = self.clone();
        (out.faces.iter_mut().map(|f| &mut f.area))
            .chain(out.clad_faces.iter_mut().map(|c| &mut c.area))
            .for_each(|area| *area = crate::quantities::settled_area(*area));
        out
    }

    pub fn quantities(&self) -> RoofQuantities {
        self.quantities_among(std::slice::from_ref(self))
    }

    /// [`RoofGeometry::quantities`] of one of the roofs `geos`: its hips and
    /// valleys are counted by the faces of all of them, as a valley between
    /// two buildings lies on a face of each.
    pub(crate) fn quantities_among(&self, geos: &[RoofGeometry]) -> RoofQuantities {
        let mut q = RoofQuantities {
            roof_area: self.faces.iter().map(|f| f.area).sum::<f64>() + self.clad_area,
            ..Default::default()
        };
        for f in &self.faces {
            add_material_area(&mut q.area_by_material, f.material, f.area);
        }
        let mut clad_rest = self.clad_area;
        for &(m, a) in &self.clad_materials {
            add_material_area(&mut q.area_by_material, m, a);
            clad_rest -= a;
        }
        if clad_rest.abs() > 1e-9 {
            add_material_area(
                &mut q.area_by_material,
                crate::model::DEFAULT_MATERIAL,
                clad_rest,
            );
        }
        for l in &self.lines {
            let len = l.length();
            match l.kind {
                LineKind::Eave => q.eave_length += len,
                LineKind::Verge => q.verge_length += len,
                LineKind::Pult => q.pult_length += len,
                LineKind::Knick => q.knick_length += len,
                LineKind::Gorge => q.gorge_length += len,
                LineKind::Abutment
                | LineKind::AbutmentFront
                | LineKind::AbutmentBack
                | LineKind::AbutmentSide => q.abutment_length += len,
                LineKind::Ridge => q.ridge_length += len,
                LineKind::Hip => q.hip_length += len,
                LineKind::Valley => q.valley_length += len,
            }
        }
        let whole = vec![OnceCell::new(); geos.len()];
        q.hip_count = straight_lines(&self.lines, LineKind::Hip, geos, &whole);
        q.valley_count = straight_lines(&self.lines, LineKind::Valley, geos, &whole);
        // The roof is as high as it is, whatever of it is counted.
        for l in self.all_lines() {
            q.ridge_height = q.ridge_height.max(l.a[2]).max(l.b[2]);
        }
        q
    }
}

pub(crate) fn dist3(a: [f64; 3], b: [f64; 3]) -> f64 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
}

fn is_zero_f64(v: &f64) -> bool {
    *v == 0.0
}
