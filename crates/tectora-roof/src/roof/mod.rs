//! From walls to a roof: the eave outline (MODEL-002), the sweep over it
//! (MODEL-003), the faces and lines, and the self-check every result must
//! pass before it is returned (MODEL-014).

use crate::Refusal;
use crate::faces::{area3, outlines, plan_area, union};
use crate::geom::boxes::{apart, boxed};
use crate::geom::grid::{Cells, FEW};
use crate::geom::lines::stretch;
use crate::geom::poly::{
    Plane, Poly, Tag, Where, area, clean, clip, common, locate, triangles, without as cut_out,
};
use crate::geom::sets;
use crate::overlap::{self, Half};
use crate::predicates::{
    AREA_EPS, BESIDE_EPS, DRAWN_EPS, HEIGHT_EPS, LEVEL_EPS, PARALLEL_EPS, POINT_EPS, SEAM_EPS,
    SURFACE_EPS, V2, flat, level, lower, on_the_lowest, opposite, same_direction, same_height,
    same_point, segment_distance, segment_within, signed_area, square_as_drawn,
};
use crate::predicates::{BESIDE_EPS_SQ, POINT_EPS_SQ, POINT_EPS_X4, POINT_EPS_X8, POINT_EPS_X16};
use crate::profile::{Knot, Profile};
use crate::sweep::{EdgeIn, InLine, Node, Strip, Sweep, SweepError, Waiting, sweep, sweep_with};

mod assemble;
mod check;
mod eaves;
mod goes_on;
mod groups;
mod layers;
mod mouth;
mod outline;
mod outside;
mod overhang_lines;
mod overhangs;
mod recess;
mod search;

use assemble::*;
use check::*;
use eaves::*;
use goes_on::*;
pub use groups::meets_itself;
use groups::*;
use layers::*;
use mouth::*;
pub use outline::eaves;
use overhang_lines::*;
use overhangs::*;
use recess::*;
use search::*;

/// A loop of the eave outline: its corners, and the group each side
/// from its corner belongs to.
type Outline = Vec<(V2, Option<usize>)>;

/// One wall of the outline, from `a` to `b`, the building to its left.
#[derive(Debug, Clone, PartialEq)]
pub struct Wall {
    pub a: V2,
    pub b: V2,
    /// How far the roof reaches out beyond the wall, in plan, metres.
    pub overhang: f64,
    /// The wall's surface above its eave line (the wall line moved out by
    /// the overhang): vertical below the first knot.
    pub profile: Profile,
    /// Where this wall's surface and a parallel neighbour's come to lie in
    /// one line, this wall's ends there even if it is the flatter one
    /// (MODEL-008).
    pub yields: bool,
    /// Below its eave this wall stands on the wall line, and its overhang
    /// juts out above whatever lower roof runs into it (MODEL-017). Set
    /// for a wall that carries a roof plane from its eave; not for a
    /// gable, whose overhang is the verge of the planes beside it.
    pub eave_wall: bool,
    /// The way a wall without length (`a == b`) runs: its plane starts
    /// from the point and rises to the left of this direction (MODEL-021).
    /// `None` on such a wall: it is no wall.
    pub direction: Option<V2>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum LineKind {
    /// The bottom edge of a roof plane.
    Eave,
    /// The horizontal line where two roof planes close.
    Ridge,
    /// Two roof planes meeting at a corner that points outward.
    Hip,
    /// Two roof planes meeting at a corner that points inward.
    Valley,
    /// The end of a roof plane at an upright face, on the plane's left
    /// seen from outside its eave.
    VergeLeft,
    /// As `VergeLeft`, on the right.
    VergeRight,
    /// A verge that is not square to the plane's eave in plan.
    VergeOblique,
    /// A roof plane running into an upright face that rises above it.
    WallValley,
    /// The horizontal line where a plane changes its pitch.
    Break,
    /// The horizontal top of a roof plane against an upright face.
    ShedTop,
    /// The horizontal line where the roofs of two buildings meet and both
    /// rise away from it (MODEL-018).
    Gutter,
    /// A roof plane ending at its top on the wall of another building.
    WallFront,
    /// A roof plane ending at its bottom on the wall of another building:
    /// the water runs to the wall.
    WallRear,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Line {
    pub kind: LineKind,
    pub a: [f64; 3],
    pub b: [f64; 3],
    /// The walls whose surfaces meet in the line (`None`: a step). Where a
    /// plane meets an upright face the plane's wall comes first.
    pub walls: [Option<usize>; 2],
}

impl Line {
    pub fn length(&self) -> f64 {
        let d = [
            self.b[0] - self.a[0],
            self.b[1] - self.a[1],
            self.b[2] - self.a[2],
        ];
        (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt()
    }
}

/// A roof plane.
#[derive(Debug, Clone, PartialEq)]
pub struct Face {
    /// The first of the walls it belongs to ([`Roof::walls_of`]): walls
    /// in one plane share one label, that of the first of them in drawing
    /// order, so which wall labels a shared plane depends on the wall drawn
    /// first. Compare it with `Roof::lead` of a wall, never with the wall's
    /// own index.
    pub wall: usize,
    /// Segment of the wall's profile (1 above the first knot).
    pub segment: usize,
    /// Horizontal run per metre of height (`1 / tan(pitch)`).
    pub slope: f64,
    /// Outline in space, counter-clockwise seen from above.
    pub polygon: Vec<[f64; 3]>,
    /// Sloped area, m².
    pub area: f64,
}

/// A vertical face: a gable, a wall standing above a lower plane, or a
/// step between two walls in line.
#[derive(Debug, Clone, PartialEq)]
pub struct Upright {
    pub wall: Option<usize>,
    pub polygon: Vec<[f64; 3]>,
    pub area: f64,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Roof {
    pub faces: Vec<Face>,
    pub uprights: Vec<Upright>,
    pub lines: Vec<Line>,
    /// The eave outline, counter-clockwise.
    pub outline: Vec<V2>,
    /// The eaves round each courtyard the overhangs close, clockwise
    /// (MODEL-002).
    pub courtyards: Vec<Vec<V2>>,
    /// For every wall the wall its faces are reported under: walls in line
    /// with one overhang and one profile are one wall to the kernel.
    pub lead: Vec<usize>,
    /// Events of the sweep.
    pub events: usize,
    /// The plan area that lies under the overhang of a higher eave and is
    /// roofed twice: by the lower roof and by that overhang (MODEL-017).
    pub under_overhangs: f64,
    /// The walls taken without their overhang: the roof closes below
    /// their eave, so they carry no plane (MODEL-017). By lead wall.
    pub without_overhang: Vec<usize>,
    /// The walls whose plane is missing over or under another roof in a
    /// declared overhang: nothing is bare there, but the area lacks one of the
    /// two roofs (MODEL-024). By lead wall.
    pub layer_left_out: Vec<usize>,
}

impl Roof {
    /// The walls a face of `wall` belongs to.
    pub fn walls_of(&self, wall: usize) -> impl Iterator<Item = usize> + '_ {
        self.lead
            .iter()
            .enumerate()
            .filter(move |(_, l)| **l == wall)
            .map(|(i, _)| i)
    }

    pub fn area(&self) -> f64 {
        self.faces.iter().map(|f| f.area).sum()
    }

    /// Total length of the lines of `kind`.
    pub fn length(&self, kind: LineKind) -> f64 {
        self.lines
            .iter()
            .filter(|l| l.kind == kind)
            .map(Line::length)
            .sum()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum RoofError {
    /// The walls are no outline the model covers; the text says why.
    Input(&'static str),
    /// The overhangs close a courtyard on a roof with a wall that stands
    /// back, or the roof round it did not come out: not covered yet
    /// (MODEL-015).
    Courtyard,
    /// Outside the model, by name (MODEL-015).
    NotCovered(Refusal),
    /// No wall carries a roof plane.
    NoPlanes,
    /// The planes never close the roof.
    Open,
    /// The sweep ran out of its event budget.
    Budget,
    /// A number left the finite range.
    NotFinite,
    /// The kernel contradicts itself.
    Internal(&'static str),
    /// The result failed the self-check: the planes cover `cover` m² of an
    /// eave outline of `outline` m².
    Unsound { cover: f64, outline: f64 },
    /// As `Unsound`, for the roof of the walls without their overhangs from
    /// which the definition builds the roof outside them (`MODEL-017`): a
    /// refusal of the walls' roof, which is named, not a failed check of the
    /// roof the definition builds.
    WallsUnsound { cover: f64, outline: f64 },
}

impl From<SweepError> for RoofError {
    fn from(e: SweepError) -> Self {
        match e {
            SweepError::Open => RoofError::Open,
            SweepError::Budget => RoofError::Budget,
            SweepError::Internal(s) => RoofError::Internal(s),
            SweepError::NotFinite => RoofError::NotFinite,
            SweepError::NotCovered(s) => RoofError::NotCovered(s),
        }
    }
}

/// The roof of `walls` (counter-clockwise, closed): in the scope of the
/// direct construction (`MODEL-017`, scope) the roof of the definition where
/// the definition decides it, everywhere else the sweeps'.
pub fn roof(walls: &[Wall]) -> Result<Roof, RoofError> {
    posed(walls, answered_from)
}

/// What [`roof`] gives for a roof in the scope of the definition: `direct`,
/// the definition's roof or why it has none, or the `sweep`'s (`MODEL-017`,
/// scope, which failure goes where).
pub fn answer(
    direct: Result<Roof, RoofError>,
    sweep: impl FnOnce() -> Result<Roof, RoofError>,
) -> Result<Roof, RoofError> {
    // The sweep's answer in the place of the definition's `named` failure: a
    // defect of the sweep's own does not hide why the roof has none.
    let instead = |named: &RoofError| match sweep() {
        Err(RoofError::Internal(_)) if matches!(named, RoofError::NotCovered(_)) => {
            Err(named.clone())
        }
        out => out,
    };
    match &direct {
        // The definition does not decide the roof.
        Err(
            named @ RoofError::NotCovered(
                Refusal::Undecided
                | Refusal::LeftBare
                | Refusal::NotCarried
                | Refusal::GableUndecided,
            ),
        ) => instead(named),
        // Its roof fails its own check: the sweep's, a roof only where that
        // passes its checks.
        Err(named @ (RoofError::Unsound { .. } | RoofError::NotCovered(Refusal::NotOutline))) => {
            instead(named)
        }
        // A roof, or a failure of the calculation itself, which is named.
        _ => direct,
    }
}

/// How [`roof_with`] builds the roof outside the walls.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Path {
    /// The sweeps alone.
    Sweep,
    /// The sweeps alone, given only as [`roof()`] gives their roof: refused
    /// (in the scope of the definition) or with the wall named (out of it)
    /// where a piece of a declared overhang has no roof.
    SweepWhole,
    /// From the definition of `MODEL-017` where the roof is in its scope,
    /// otherwise as `Sweep`; refused where the definition leaves the roof
    /// undecided: a declared overhang left without roof (`LeftBare`), a
    /// plane its walls do not carry (`NotCarried`), a roof in front of a
    /// gable it does not decide (`GableUndecided`), or more than one
    /// fixpoint of its rules (`Undecided`).
    Direct,
    /// As `Direct`, but built also where the definition leaves the roof
    /// undecided: the figures the definition gives there, for tests.
    Undecided,
}

/// The roof of `walls` built along `path`; [`roof()`] chooses between the
/// two.
pub fn roof_with(walls: &[Wall], path: Path) -> Result<Roof, RoofError> {
    match path {
        Path::Sweep => posed(walls, roof_from),
        Path::SweepWhole => posed(walls, swept_whole),
        Path::Direct => posed(walls, |w| direct_from(w, outside::Doubt::Refuse)),
        Path::Undecided => posed(walls, |w| direct_from(w, outside::Doubt::Build)),
    }
}

/// The roof `from` builds of `walls` from their canonical start, with the
/// labels of the walls as drawn.
fn posed(
    walls: &[Wall],
    from: impl Fn(&[Wall]) -> Result<Roof, RoofError>,
) -> Result<Roof, RoofError> {
    // The sweep is run from a start fixed by the outline itself, so the
    // wall drawn first does not decide the roof (MODEL-017, one result in
    // every pose); the labels are then those of the walls as drawn.
    let k = canonical_start(walls);
    if k == 0 {
        return from(walls);
    }
    let n = walls.len();
    let mut turned = walls.to_vec();
    turned.rotate_left(k);
    let mut r = from(&turned)?;
    let Ok((_, drawn)) = groups(walls) else {
        return Err(RoofError::Internal(
            "the walls group differently from another start",
        ));
    };
    let label = |i: usize| drawn[(i + k) % n];
    for f in &mut r.faces {
        f.wall = label(f.wall);
    }
    for u in &mut r.uprights {
        u.wall = u.wall.map(label);
    }
    for l in &mut r.lines {
        l.walls = l.walls.map(|w| w.map(label));
    }
    let mut lead = vec![0; n];
    for (i, &l) in r.lead.iter().enumerate() {
        lead[(i + k) % n] = label(l);
    }
    r.lead = lead;
    for walls in [&mut r.without_overhang, &mut r.layer_left_out] {
        for w in walls.iter_mut() {
            *w = label(*w);
        }
        walls.sort_unstable();
    }
    Ok(r)
}

/// A piece outside the walls: lead wall, profile segment, plan.
pub type OutsidePiece = (usize, usize, Vec<V2>);

/// The pieces of the roof outside the walls as `MODEL-017` defines them,
/// for a roof in the scope of the direct construction: (lead wall, profile
/// segment, plan) of each convex piece; `None` for a roof out of scope.
/// For tests.
pub fn outside_pieces(walls: &[Wall]) -> Result<Option<Vec<OutsidePiece>>, RoofError> {
    let (groups, lead) = groups(walls)?;
    if !outside::direct_scope(&groups) {
        return Ok(None);
    }
    let (_, pieces) = outside::pieces_of(&groups, &lead)?;
    Ok(Some(
        pieces
            .into_iter()
            .map(|(g, seg, _, _, x)| (groups[g].lead, seg, x.into_iter().map(|(q, _)| q).collect()))
            .collect(),
    ))
}

/// Why `walls` are out of the scope of the direct construction
/// (`MODEL-017`, scope): the first condition they fail; `None` for a roof in
/// scope.
pub fn outside_out_of_scope(walls: &[Wall]) -> Result<Option<&'static str>, RoofError> {
    let (groups, _) = groups(walls)?;
    Ok(outside::out_of_scope(&groups))
}

/// A profile in the order of its text, which is written only for two that
/// differ: a number's text is its own (`-0.0` is not `0.0`), so profiles of
/// the same bits have the same text and no others do.
struct ByText<'a>(&'a Profile);

impl Ord for ByText<'_> {
    fn cmp(&self, o: &Self) -> std::cmp::Ordering {
        let bits = |p: &Self| {
            p.0.knots()
                .iter()
                .map(|k| (k.z.to_bits(), k.slope.to_bits()))
        };
        if bits(self).eq(bits(o)) {
            return std::cmp::Ordering::Equal;
        }
        format!("{:?}", self.0).cmp(&format!("{:?}", o.0))
    }
}

impl PartialOrd for ByText<'_> {
    fn partial_cmp(&self, o: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(o))
    }
}

impl PartialEq for ByText<'_> {
    fn eq(&self, o: &Self) -> bool {
        self.cmp(o).is_eq()
    }
}

impl Eq for ByText<'_> {}

/// The wall the sweep starts from: of the walls that begin a run of walls
/// in line, the one from which the walls, read in drawing direction, are
/// least by what does not change when the plan is moved or turned (each
/// wall's length, the turn into it, its overhang, profile and kind,
/// rounded to a micrometre); 0 where the walls are no closed outline.
fn canonical_start(walls: &[Wall]) -> usize {
    let n = walls.len();
    if n < 3 || walls.iter().any(|w| !w.a.is_finite() || !w.b.is_finite()) {
        return 0;
    }
    let q = |x: f64| (x * 1e6).round() as i64;
    let dir = |w: &Wall| {
        (w.b - w.a)
            .unit()
            .or(w.direction.filter(|d| d.is_finite()).and_then(|d| d.unit()))
    };
    let dirs: Vec<Option<V2>> = walls.iter().map(dir).collect();
    // The direction of the last wall with one before `i`.
    let before = |i: usize| (1..=n).find_map(|s| dirs[(i + n - s) % n]);
    type Key<'w> = (
        i64,
        i64,
        i64,
        i64,
        ByText<'w>,
        bool,
        bool,
        Option<(i64, i64)>,
    );
    let key: Vec<Key<'_>> = (0..n)
        .map(|i| {
            let w = &walls[i];
            let (t, c) = match (before(i), dirs[i]) {
                (Some(p), Some(u)) => (q(p.cross(u)), q(p.dot(u))),
                _ => (0, 0),
            };
            let d = match (w.direction, dirs[i]) {
                (Some(d), Some(u)) if d.is_finite() => Some((q(u.dot(d)), q(u.cross(d)))),
                _ => None,
            };
            (
                q((w.b - w.a).len()),
                t,
                c,
                q(w.overhang),
                ByText(&w.profile),
                w.yields,
                w.eave_wall,
                d,
            )
        })
        .collect();
    // A run of walls in line goes on where a wall turns by nothing and
    // has the overhang, profile and kind of the wall before.
    let begins = |i: usize| {
        let h = (i + n - 1) % n;
        !(dirs[i].is_some()
            && key[i].1 == 0
            && key[i].2 > 0
            && key[i].3 == key[h].3
            && key[i].4 == key[h].4
            && key[i].5 == key[h].5
            && key[i].6 == key[h].6)
    };
    let mut best: Option<usize> = None;
    for c in (0..n).filter(|&c| begins(c)) {
        best = match best {
            Some(b)
                if (0..n)
                    .map(|s| &key[(b + s) % n])
                    .le((0..n).map(|s| &key[(c + s) % n])) =>
            {
                Some(b)
            }
            _ => Some(c),
        };
    }
    best.unwrap_or(0)
}
