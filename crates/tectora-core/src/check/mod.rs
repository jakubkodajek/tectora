//! Plausibility checks of a calculated roof.
//!
//! A roof can be geometrically wrong (see `docs/core-verification.md`,
//! findings 2 and 3, for roofs DACAD gives): hips running outside the
//! building, faces lying over each other, or a face area that does not
//! match the face. These checks change nothing; they measure the geometry
//! against the walls so the app can tell the user to look at the roof
//! before using its quantities.
//!
//! Every check here is independent of how the roof was calculated: it uses
//! the walls, their overhangs and the faces' own corners.

use geo::{Area, Coord, LineString, MultiPolygon, Polygon};
use serde::Serialize;

use crate::geom::{Point2, signed_area};
use crate::model::RoofPart;
use crate::result::{RoofFace, RoofGeometry};

pub(crate) mod clip;
pub(crate) mod coincide;
mod flat;
mod joins;
mod left;
mod manual;
mod objects;
mod outline;
mod overlaps;
mod past;
pub(crate) mod planes;
pub(crate) mod same_place;
mod sound;
pub use flat::FLAT_ROOF;
pub(crate) use flat::flat_roof;
use joins::*;
use left::left_behind;
pub(crate) use left::left_behind_by_part;
pub use left::{LineOffRoof, lines_off_roof};
use manual::*;
pub use manual::{FAR, FAR_FACE, ON_GROUND, UNUSUAL_FACE_AREA};
pub use objects::*;
pub use outline::*;
pub use overlaps::overlapping_objects;
pub use past::NO_FACE;
use past::objects_partly_off;
pub(crate) use past::windows_past_faces;
pub use planes::*;
pub use sound::*;

/// How far a roof corner may lie outside the eave outline, m. DACAD merges
/// points within 2 cm and snaps outline points to whole centimetres, so its
/// correct roofs reach a few centimetres past the exact outline.
pub const OUTSIDE_TOL: f64 = 0.05;
/// Plan area where faces pass through each other that is still rounding,
/// m². Sound roofs stay below 0.06 m² (2 700 DACAD-calculated roofs), the
/// faulty ones found are 0.5 m² and more.
pub const OVERLAP_TOL: f64 = 0.25;
/// Relative difference between the area reported for the roof faces and
/// the area of the faces themselves above which the quantities are suspect
/// (1 %; DACAD's sweep tolerances alone give up to about 0.5 %).
pub const AREA_TOL: f64 = 0.01;
/// Net area below which a face has lost more to its deductions than it
/// has, m² (a little below zero, for rounding of the joined roofs' cuts).
pub const OVERCUT_TOL: f64 = 0.01;

/// From this share of each one's plan two buildings on each other are told;
/// a wing across a house covers less of it.
pub const MOSTLY_COVERED: f64 = 0.7;

/// What is wrong with a calculated roof.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum WarningKind {
    /// Roof corners lie outside the walls pushed out by their overhangs
    /// (for example hips running out of the building). `value`: largest
    /// distance outside, m.
    OutsideOutline,
    /// Roof faces lie over each other in plan. `value`: plan area covered
    /// more than once, m².
    OverlappingFaces,
    /// The roof area reported for the faces differs from the area of the
    /// faces' own outlines. `value`: relative difference.
    AreaMismatch,
    /// Several roofs are joined and no face of this part's roof is left:
    /// another part covers it (a building drawn inside or on top of
    /// another). The plan shows the walls with no roof. `value`: 0.
    Covered,
    /// More is deducted from a roof face than the face has: its area is
    /// negative, so the roof total is too small. A window larger than the
    /// face it sits on does it (its `width × height` is deducted as DACAD
    /// deducts it), and so does the cut of joined roofs where it exceeds
    /// a face. `edges`: the walls of those faces (dormer faces name
    /// none). `value`: the area missing below zero, summed, m². The own core
    /// deducts of a window what lies on its face, so none is negative there:
    /// the warning then has `item`, the largest window of those faces, and
    /// `value` is what would be missing with the windows taken whole.
    CutExceedsFace,
    /// A dormer sits on no roof face (placed beside the roof or moved off
    /// it): it is left out of the calculation, so its area, lines and
    /// material are not in the result. `dormer`: its index. `value`: 0.
    DormerOffRoof,
    /// A dormer stops the roof calculation on its own (placed over a valley
    /// into another wing, past a roof edge, ...): the roof is calculated
    /// without it (`own::left_out`), so its area, lines and
    /// material are not in the result. `dormer`: its index. `value`: 0.
    DormerNotCalculated,
    /// A roof window sits on no roof face: nothing is deducted for it, so
    /// it is not in the result. `item`: its index in `project.windows`.
    /// `value`: 0.
    WindowOffRoof,
    /// A chimney lies on no roof face: it cuts nothing, so it is not in
    /// the result. `item`: its index in `project.chimneys`. `value`: 0.
    ChimneyOffRoof,
    /// A roof opening lies on no roof face: it cuts nothing, so it is not
    /// in the result. `item`: its index in `project.roof_openings`.
    /// `value`: 0.
    OpeningOffRoof,
    /// The roof plane of a wall is parallel to the plane of another wall
    /// of the building further in (same direction and pitch, not in line)
    /// and lies above it, so it runs on past that wall's eave as one
    /// plane: the part in front of the building gets no ridge of its own
    /// (a wing whose sides are gables, its front an eave). DACAD
    /// calculates such a roof; it is rarely what was meant. `edges`: the
    /// outer wall, then the inner wall. `value`: how much higher the outer
    /// plane lies, m.
    PlaneOverWall,
    /// Two parallel roof planes lie in one plane (within
    /// [`MERGE_TOL`]), so they are calculated as one face (Jakub's decision
    /// 2026-11-14, MODEL-027). DACAD stops with an error there. `edges`: the front wall, then
    /// the wall whose plane it continues. `value`: how far apart the two
    /// planes were, m.
    MergedPlanes,
    /// Several roofs are joined and a roof line lies on another roof line
    /// of the job: the same piece is counted twice, and one of the two usually carries a code the
    /// roof does not have (where two hip roofs with different eave heights
    /// touch, the join reports a hip once more as an oblique verge; audit
    /// MATHC-001). The result is kept. `value`: the length counted twice,
    /// m. With `line`: the hand-drawn line of that index lies on a calculated
    /// line of its code or on a hand-drawn one before it (`INP-007`).
    DoubledLine,
    /// The building stands further than [`FAR_ORIGIN`] from the plan's
    /// origin. The former core worked in single precision on the plan's own
    /// coordinates and lost area with the distance (1.3 % at 2.5 km on a
    /// measured roof; audit MATHC-002); this one does not (MODEL-012): the
    /// notice is about a coordinate probably mistyped (DEV-004). The result is kept. `value`: the distance
    /// of the furthest corner along x or y, m.
    FarFromOrigin,
    /// The building has roofed walls and its calculated roof has no area
    /// (0.00 m²): a chimney or opening larger than the roof took all of it
    /// (audit HUNTC-004), or its outline is only centimetres in size.
    /// `value`: 0.
    NoRoofArea,
    /// Windows, chimneys, openings, towers or dormers lie on top of each
    /// other in plan (`INP-005`: a job from before edits were refused for it,
    /// or two dormers, `OPEN-009`): each is deducted and its lines counted as
    /// if it were alone
    /// (audit MATH-003). Reported on the building nearest to them.
    /// `value`: the number of overlapping pairs; `objects`: the first pair.
    ObjectsOverlap,
    /// A dormer's roof rises above the highest point of the roof it sits
    /// on: its pitch or eave height lets it miss the roof face before the
    /// ridge, and it is cut with that face's plane continued past the
    /// ridge (audit MATH-004). Tectora's own core tells it by the dormer
    /// (`dormer`), with the same meaning: the dormer's top above the
    /// highest point of its building's roof without dormers (MODEL-020).
    /// `value`: how far above, m.
    DormerAboveRoof,
    /// The building's walls lie wholly within the walls of another
    /// building of the job (a copy left on its original, a building drawn
    /// twice) and its roof still has faces: they add to the job's area and
    /// lines (audit MATH-008). `value`: 0.
    InsideAnother,
    /// Two buildings each cover [`MOSTLY_COVERED`] or more of the other's
    /// plan (a copy moved or turned a little, `INP-007`): both roofs count.
    /// `value`: the smaller share, percent.
    BuildingsCoincide,
    /// Two walls in line with the same eave height and overhang but
    /// different roof materials (a wall split by a corner to put sheet
    /// metal on part of it): the calculation joins them into one roof
    /// plane, which takes the first wall's material, so the second wall's
    /// material is not in the area per material. `edges`: the wall whose
    /// material the plane has, then the wall whose material is not used.
    /// `value`: 0. With `code` [`FLAT_ROOF`]: a flat roof has the material of
    /// its first wall alone (`INP-007`).
    MergedMaterials,
    /// Joined buildings: roof faces of this building lie in plan inside
    /// another building's walls and below that building's roof, so they
    /// are hidden in its attic yet counted (an overhang on a shared wall
    /// where the join does not end the roof at the wall; two buildings of
    /// the same eave height in a row). The result is kept; setting the overhang of the shared wall to 0
    /// removes it. `value`: the hidden roof area, m².
    HiddenUnderNeighbour,
    /// Joined buildings: part of the plan within this building's eave
    /// outline (walls pushed out by their overhangs) has no roof face of
    /// any building over it, so the roof area is too small (two
    /// pyramid roofs in a row lose a fifth of their area in the join).
    /// The result is kept. `value`: the plan area without roof, m².
    UncoveredPlan,
    /// A face added by hand has an outline that crosses itself (a bow
    /// tie: its corners were given out of order), so its area counts the
    /// difference of its two lobes, not the face (audit 2026-11-24
    /// HUNT-1801). Tectora's own check: the area is kept as counted; new
    /// faces like this are refused. Reported on the building nearest to
    /// it. `face`: its index in `project.manual_faces`. `value`: 0.
    ManualFaceCrosses,
    /// Two faces added by hand lie on each other in plan (a face drawn
    /// twice, one traced inside another): each adds its full area, so the
    /// plan they share is counted twice (audit 2026-11-24 HUNT-2002).
    /// Tectora's own check, Jakub's decision 2 of round 21: the areas are
    /// kept as counted. Reported on the building nearest to the first
    /// face, at job level without a building. `face`, `other_face`: the
    /// two faces' indices in `project.manual_faces`. `value`: the plan area
    /// they share, m².
    ManualFacesOverlap,
    /// A face added by hand lies in plan over a calculated roof face: its
    /// area is added to the roof's. Often meant (a dormer or porch roof
    /// drawn by hand over the main roof), so only a note (Jakub's decision
    /// 2 of round 21, HUNT-2002); the areas are kept as counted. Reported
    /// on the building nearest to the face. `face`: its index. `value`: the
    /// plan area over the roof, m².
    ManualFaceOverRoof,
    /// A tower's roof starts below the roof around its shaft (its base
    /// height under the building's roof there, e.g. after the building was
    /// raised): part of the tower's roof lies inside the building's yet is
    /// counted in full, and the shaft has no walls above the roof (audit r2
    /// UX-002). Tectora's own check; the figures are kept. Reported on the
    /// building whose roof is above the base. `towers`: the tower's index
    /// in `project.towers`. `value`: how far the roof rises above the
    /// tower's base, m.
    TowerBaseBelowRoof,
    /// A tower's base is above the roof around it, but the eave its
    /// overhang carries down and out lies under that roof: the skirt is
    /// inside the building's roof yet counted in full (audit r3 MATH-005).
    /// Tectora's own check; the figures are kept. Reported on the building
    /// whose roof rises highest over the eave. `towers`: the tower's index.
    /// `value`: how far that roof rises above the eave, m.
    TowerEaveBelowRoof,
    /// The net length of a line code on this building is below zero: a
    /// chimney, opening or tower shaft a few millimetres longer than the
    /// roof line its edge lies on takes off its whole edge (DACAD's rule
    /// for hole edges on a line, kept: audit r22 MATH-2104, owner decision
    /// 5 of 2026-11-30). Tectora's own check; the figures are kept.
    /// `code`: the line code. `value`: the net length, m (below 0).
    LineLengthNegative,
    /// Gable walls without a half-hip carry pitch breaks (a job from before
    /// owner decision 1 of audit r24, UX-2301): the calculation takes the
    /// first break as a half-hip at its height, so the gable is hipped
    /// above it. Tectora's own warning; the figures are kept. `edges`: the
    /// walls. `value`: 0.
    BreakOnGable,
    /// No wall of the building carries a roof plane: every wall is a gable
    /// without a half-hip, so the roof cannot close (audit r24 HUNT-2305).
    /// Tectora's own warning beside the calculation's error. `value`: 0.
    NoEaveWall,
    /// A face added by hand has fewer than three corners: it has no area
    /// and is left out of the result (a hand-made file; new faces like
    /// this are refused). Tectora's own warning. Reported on the building
    /// nearest to it, at job level without a building. `face`: its index
    /// in `project.manual_faces`. `value`: its number of corners.
    ManualFaceTooFewCorners,
    /// Gable walls with a half-hip carry a pitch break at or below the
    /// half-hip (a job from before owner decision 2 of audit r25, M-HHB;
    /// new ones are refused, `edit::wallrules`): the calculation takes it
    /// too, so the roof starts at the break, or at the half-hip's height
    /// with the break's pitch. Tectora's own warning; the figures are
    /// kept. `edges`: the walls. `value`: 0.
    BreakBelowHalfHip,
    /// Tectora's own core (MODEL-017, MODEL-024): part or all of the
    /// overhang of these walls has no roof, because the roof closes below
    /// their eave or because the planes beside their own do not reach over
    /// it. The part without roof is not in the area. A notice: the figures
    /// are kept. `edges`: those walls (none for a dormer's wall: `dormer`
    /// names the dormer instead). `value`: the largest overhang of them, m.
    OverhangLeftOut,
    /// Tectora's own core (MODEL-024): two roofs lie one above the other over
    /// the overhangs at these walls, and the plane that hangs from their wall
    /// lines is missing there. No overhang is bare, but the area lacks that
    /// plane and is too small: a warning, not a notice. `edges` and `dormer`
    /// as for [`WarningKind::OverhangLeftOut`]. `value`: the largest overhang
    /// of those walls, m, not how much is missing.
    LayerLeftOut,
    /// Tectora's own core (MODEL-026): the plan is drawn to a grid after it
    /// was turned, and two walls of one direction lie so near one line that
    /// rounding hides whether a small step is meant between them. The roof
    /// is calculated with the likelier of the two. A notice about the
    /// drawing: the roof is sound as calculated. `edges`: the two walls, or
    /// one where the other is a wall of another building, which has the
    /// same notice. `value`: how far apart the walls are drawn, m.
    ///
    /// Also for two walls of one building whose eaves are less than a
    /// centimetre apart in height (MODEL-017), with `code` [`EAVE_HEIGHT`]:
    /// up to half of that they are calculated as level, beyond it the lower
    /// roof goes under the overhang of the higher, and nothing says which is
    /// meant. `value`: the difference of the two eave heights, m. So too where
    /// the roof of one wall reaches the eave line of the other within
    /// `DRAWN_EPS` of that eave's height (MODEL-008); `value` is the
    /// difference there.
    WallsNearLine,
    /// Tectora's own core (MODEL-020): part of a dormer's front lies
    /// beside its building, where no line of the dormer's roof passes over
    /// the building's eave outline, so that part of the dormer has no roof
    /// and adds nothing. `dormer`: the dormer. `value`: how wide that part
    /// is along the dormer's front, m.
    DormerBesideBuilding,
    /// Tectora's own core (MODEL-020): no roof of the dormer is built,
    /// because none of it lies above the roof plane it stands on (it stands
    /// wholly below that plane) or beside its building's roof, so it adds
    /// nothing. `dormer`: the dormer. `value`: its width along its front, m.
    DormerWithoutRoof,
    /// Tectora's own core (MODEL-020): where the dormer's roof comes down
    /// to the roof it stands on, its end stands above the roof under it
    /// and is closed with an upright face; area and lines are as built.
    /// `dormer`: the dormer. `value`: the greatest height of that end above
    /// the roof under it as built (other dormers included), over the
    /// stretches longer than `DRAWN_EPS`, m. A warning, not a notice.
    DormerEndAboveRoof,
    /// A window, chimney or opening lies partly off the calculated roof
    /// (`INP-007`): an edit is refused that would put it there, but it was
    /// stored before that rule, or a change of the walls left it there.
    /// `objects`: the object. `value`: the plan area of it with no roof
    /// under it, m².
    ObjectPartlyOffRoof,
    /// A roof window runs past the roof face it is deducted from, over a
    /// ridge, a hip or a valley (`INP-007`): the face loses only what lies on
    /// it (`MODEL-019`), while the price-sheet list books the whole window
    /// (`GEO-005`), so the two differ. With `code` [`NO_FACE`] it lies on no
    /// face, its foot on the ridge or the top edge of the roof: neither books
    /// any of it. `item`: its index in `project.windows`. `value`: the area not taken off the roof, m².
    WindowPastFace,
    /// A tower's roof runs into the shaft of another tower that goes on above
    /// it, or into a building beside it whose roof is higher there
    /// (`INP-007`): both are counted in full. `towers`: the tower, then the
    /// other one if it is a tower. `value`: how far what stands in the way
    /// rises above the tower's roof there, m.
    TowerRoofBlocked,
    /// A hand-drawn face is larger than [`UNUSUAL_FACE_AREA`] or, with `code`
    /// [`FAR`], further than [`FAR_FACE`] from every building (`INP-007`):
    /// usually centimetres typed as metres. A notice. `face`: its index.
    /// `value`: its area, m², or the distance, m.
    UnusualFaceSize,
    /// A hand-drawn face is steeper than `model::UNUSUAL_PITCH_DEG`
    /// (`INP-007`): its area is many times its plan. A notice. `face`: its
    /// index. `value`: its pitch, degrees.
    UnusualFacePitch,
    /// A hand-drawn eave or ridge rises by more than a tenth of its length in
    /// plan (`INP-007`), or, with `code` [`ON_GROUND`], a counted line of any
    /// code runs from the roof down to an end at height 0 (`GEO-012`). A
    /// notice. `line`: its index in `project.manual_lines`. `value`: the
    /// rise, m.
    LineNotLevel,
    /// A hand-drawn line has an end below the ground (`INP-007`). A notice.
    /// `line`: its index. `value`: the height of that end, m.
    LineBelowGround,
    /// A hand-drawn line counts with a typed length of more than ten times
    /// its drawn one (`INP-007`). A notice. `line`: its index. `value`: the
    /// typed length, m.
    LineTypedLength,
    /// A tower's roof starts higher than `notices::UNUSUAL_HEIGHT` above the
    /// ground or is taller than that itself (`INP-007`). A notice. `towers`:
    /// the tower. `value`: that height, m.
    UnusualTowerHeight,
    /// A tier wider than `tower::KNOB` stands on the point of the one under
    /// it (`INP-007`): it calculates, but nothing carries it. A knob or a
    /// spike there is a finial. A notice. `towers`: the tower. `value`: how
    /// wide it is, m.
    TowerTierOnPoint,
    /// A tower's roof reaches more than 3 m beyond its shaft, or is more than
    /// three times as wide (`INP-007`): usually a slip of the decimal point. A
    /// notice. `towers`: the tower. `value`: how far beyond the shaft, m.
    UnusualTowerSize,
    /// The job has a flat roof and this dormer (`INP-007`): it is kept, and
    /// left out of the figures and the counts. `dormer`: its index. `value`: 0.
    FlatRoofDormer,
    /// Hand-drawn faces or lines that count and lie at no building
    /// (`INP-007`): each is farther from every one of the job than it is large
    /// itself. A job without a building says nothing. One warning for all of them. `face`, `line`: the
    /// first of each. `value`: how many they are.
    ManualWithoutBuilding,
    /// A tower whose shaft stands on no building of the job and at none
    /// (`INP-007`), but near one: its figures count all the same. Over 20 m
    /// away it stands free. `towers`: the tower. `value`: how far the nearest
    /// building is, m.
    TowerWithoutBuilding,
    /// The job has hand-drawn faces that count and no building (`PROD-011`):
    /// their areas are added up, no roof is calculated from them and they give
    /// no 3D model. A notice, as a flat take-off may be meant. `face`: the first of
    /// them. `value`: how many they are.
    ManualOnly,
    /// Hand-drawn lines run along edges of hand-drawn faces of another
    /// covering and count with their own (`PROD-012`). A notice. One for each
    /// face and covering of its lines. `face`: the first of those faces. `lines`: all of them,
    /// `line` the first. `materials`: the lines', then the face's. `value`:
    /// how many lines.
    ManualLineMaterial,
}

/// Plan area two hand-drawn faces may share (or a hand-drawn face and the
/// calculated roof) before it is reported, m²: rounding of corners drawn
/// on each other's edges.
pub const MANUAL_OVERLAP_TOL: f64 = 0.01;
/// Share of the smaller face that must be covered before an overlap is
/// reported (1 %).
pub const MANUAL_OVERLAP_SHARE: f64 = 0.01;

/// `code` of a [`WarningKind::WallsNearLine`] about eave heights that are
/// near each other, not walls in plan.
pub const EAVE_HEIGHT: &str = "eave_height";

/// Distance from the plan's origin (along x or y) from which
/// [`WarningKind::FarFromOrigin`] is reported, m.
pub const FAR_ORIGIN: f64 = 2500.0;
/// Length of roof line lying on another line from which
/// [`WarningKind::DoubledLine`] is reported, m.
pub const DOUBLED_TOL: f64 = 0.05;
/// How far a dormer may rise above the roof it sits on, m.
pub const DORMER_ABOVE_TOL: f64 = 0.05;
/// Roof area hidden under a neighbour from which
/// [`WarningKind::HiddenUnderNeighbour`] is reported, m².
pub const HIDDEN_TOL: f64 = 0.5;
/// Plan area without roof from which [`WarningKind::UncoveredPlan`] is
/// reported, m².
pub const UNCOVERED_TOL: f64 = 0.5;
/// How far below the neighbour's roof a face must lie to be hidden, m.
const HIDDEN_BELOW: f64 = 0.05;
/// Roof area below which a roof has none, m² (it shows as 0.00).
pub const NO_AREA: f64 = 0.005;

impl WarningKind {
    /// A hint about the input or a note on what the calculation
    /// did with it, not a sign that the roof's geometry is wrong:
    /// the roof is sound as calculated (or, [`WarningKind::ManualOnly`],
    /// there is none and none may be meant).
    pub fn is_notice(self) -> bool {
        matches!(
            self,
            WarningKind::PlaneOverWall
                | WarningKind::MergedPlanes
                | WarningKind::FarFromOrigin
                | WarningKind::ManualFaceOverRoof
                | WarningKind::OverhangLeftOut
                | WarningKind::WallsNearLine
                | WarningKind::UnusualFaceSize
                | WarningKind::UnusualFacePitch
                | WarningKind::LineNotLevel
                | WarningKind::LineBelowGround
                | WarningKind::LineTypedLength
                | WarningKind::UnusualTowerHeight
                | WarningKind::TowerTierOnPoint
                | WarningKind::UnusualTowerSize
                | WarningKind::ManualOnly
                | WarningKind::ManualLineMaterial
        )
    }
}

/// One finding about a calculated roof.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct RoofWarning {
    pub kind: WarningKind,
    /// How large the deviation is, in the unit `kind` gives.
    pub value: f64,
    /// The walls (edge indices of the part) the finding is about, where
    /// `kind` names them.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub edges: Vec<usize>,
    /// The dormer (index into `project.dormers`) the finding is about.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dormer: Option<usize>,
    /// The window, chimney or opening (index into the project's list of
    /// that kind) the finding is about.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub item: Option<usize>,
    /// The hand-drawn face (index into `project.manual_faces`) the finding
    /// is about.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub face: Option<usize>,
    /// The second hand-drawn face of a pair
    /// ([`WarningKind::ManualFacesOverlap`]).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub other_face: Option<usize>,
    /// The hand-drawn line (index into `project.manual_lines`) the finding
    /// is about.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub line: Option<usize>,
    /// The hand-drawn lines, from the lowest index, where the finding is about
    /// several ([`WarningKind::ManualLineMaterial`]).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub lines: Vec<usize>,
    /// The roof materials the finding is about, as counted
    /// ([`WarningKind::ManualLineMaterial`]).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub materials: Vec<u8>,
    /// The towers (indices into `project.towers`) whose shaft the finding
    /// is about: a shaft that took all of the roof
    /// ([`WarningKind::NoRoofArea`], audit ERR-005).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub towers: Vec<usize>,
    /// The first two objects that claim one place
    /// ([`WarningKind::ObjectsOverlap`], `INP-005`), as an edit's refusal
    /// names them, or the one partly off the roof
    /// ([`WarningKind::ObjectPartlyOffRoof`]).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub objects: Vec<crate::edit::transform::ItemRef>,
    /// The line code the finding is about ([`WarningKind::LineLengthNegative`]),
    /// or what else a kind is about ([`EAVE_HEIGHT`], [`FLAT_ROOF`],
    /// [`FAR`], [`NO_FACE`]).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub code: Option<String>,
}

impl RoofWarning {
    /// A finding about the whole roof.
    pub fn new(kind: WarningKind, value: f64) -> RoofWarning {
        RoofWarning {
            kind,
            value,
            edges: Vec::new(),
            dormer: None,
            item: None,
            face: None,
            other_face: None,
            line: None,
            lines: Vec::new(),
            materials: Vec::new(),
            towers: Vec::new(),
            objects: Vec::new(),
            code: None,
        }
    }
}

/// How far below zero a line code's net length may go before
/// [`WarningKind::LineLengthNegative`] is reported, m: from -0.005 m, what
/// the user sees as -0,01 m (owner decision 8 of audit r23, MATH-2202; a
/// total that shows as 0,00 m is not called negative).
pub const NEGATIVE_LINE_TOL: f64 = 0.005;

/// [`WarningKind::LineLengthNegative`] for every line code of the roof
/// `geo` whose lines less the deductions DACAD makes for hole edges on
/// them (`minus_lines`) come to below zero, before rounding.
pub fn negative_lines(geo: &RoofGeometry) -> Vec<RoofWarning> {
    if geo.minus_lines.is_empty() {
        return Vec::new();
    }
    let mut net: std::collections::BTreeMap<&str, f64> = Default::default();
    for line in &geo.lines {
        *net.entry(line.dacad_code()).or_default() += line.length();
    }
    for (code, len) in &geo.minus_lines {
        *net.entry(code.as_str()).or_default() -= len;
    }
    net.into_iter()
        .filter(|(_, v)| v.is_finite() && *v <= -NEGATIVE_LINE_TOL)
        .map(|(code, v)| RoofWarning {
            code: Some(code.to_string()),
            ..RoofWarning::new(WarningKind::LineLengthNegative, v)
        })
        .collect()
}

/// The warnings of `project` that belong to no building: the hand-drawn
/// faces whose outline crosses itself ([`WarningKind::ManualFaceCrosses`])
/// in a job without a building, which [`off_roof`] has no part to put on
/// (audit 2026-11-24 ERR-1901). `calc` lists them beside the parts.
///
/// Also the hand-drawn faces lying on each other
/// ([`WarningKind::ManualFacesOverlap`]) in such a job (HUNT-2002), and what
/// is odd about its hand-drawn items and towers by themselves (`INP-007`),
/// and that hand-drawn faces alone are no modelled roof (`PROD-011`).
pub fn job_warnings(project: &crate::Project, geos: &[RoofGeometry]) -> Vec<RoofWarning> {
    if project.parts.len().min(geos.len()) > 0 {
        return Vec::new();
    }
    let crossing: Vec<bool> = project.manual_faces.iter().map(|f| f.crosses()).collect();
    let mut out: Vec<RoofWarning> = crossing
        .iter()
        .enumerate()
        .filter(|(_, c)| **c)
        .map(|(i, _)| RoofWarning {
            face: Some(i),
            ..RoofWarning::new(WarningKind::ManualFaceCrosses, 0.0)
        })
        .collect();
    out.append(&mut manual_faces_overlap(&manual_plans(project, &crossing)));
    out.extend(manual_faces_too_few(project).into_iter().map(|(_, w)| w));
    out.extend(odd_items_alone(project));
    out.extend(left_behind(project, geos).into_iter().map(|(_, w)| w));
    out
}

/// Plan pieces where two faces overlap smaller than this are rounding
/// slivers along their common line, m².
const MIN_PIECE: f64 = 0.01;
/// Height difference below which two faces count as touching, m.
const Z_TOL: f64 = 0.02;

/// `z = a x + b y + c` of a face, from its Newell normal; none for one
/// steeper than about 89.9°.
pub(crate) fn plane_of(poly: &[[f64; 3]]) -> Option<[f64; 3]> {
    let n = poly.len();
    let mut nv = [0.0; 3];
    let mut c = [0.0; 3];
    for i in 0..n {
        let (p, q) = (poly[i], poly[(i + 1) % n]);
        nv[0] += (p[1] - q[1]) * (p[2] + q[2]);
        nv[1] += (p[2] - q[2]) * (p[0] + q[0]);
        nv[2] += (p[0] - q[0]) * (p[1] + q[1]);
        for k in 0..3 {
            c[k] += p[k] / n as f64;
        }
    }
    let len = (nv[0] * nv[0] + nv[1] * nv[1] + nv[2] * nv[2]).sqrt();
    if len == 0.0 || nv[2].abs() < 1e-3 * len {
        return None;
    }
    let (a, b) = (-nv[0] / nv[2], -nv[1] / nv[2]);
    Some([a, b, c[2] - a * c[0] - b * c[1]])
}

/// Whether two faces lying over each other on `piece` pass through each
/// other or coincide there. A face above another one all over the piece
/// (an overhang reaching over a lower roof) is a sound roof.
fn crossing(piece: &Polygon<f64>, a: [f64; 3], b: [f64; 3]) -> bool {
    let ring = &piece.exterior().0;
    let pts = &ring[..ring.len().saturating_sub(1)];
    if pts.is_empty() {
        return false;
    }
    let n = pts.len() as f64;
    let (cx, cy) = (
        pts.iter().map(|p| p.x).sum::<f64>() / n,
        pts.iter().map(|p| p.y).sum::<f64>() / n,
    );
    // Corners pulled a little towards the middle, so faces meeting on the
    // piece's border do not count.
    let samples = pts
        .iter()
        .map(|p| (cx + 0.9 * (p.x - cx), cy + 0.9 * (p.y - cy)))
        .chain(std::iter::once((cx, cy)));
    let (mut lo, mut hi) = (f64::INFINITY, f64::NEG_INFINITY);
    for (x, y) in samples {
        let d = (a[0] - b[0]) * x + (a[1] - b[1]) * y + (a[2] - b[2]);
        lo = lo.min(d);
        hi = hi.max(d);
    }
    (lo < -Z_TOL && hi > Z_TOL) || (lo.abs() < Z_TOL && hi.abs() < Z_TOL)
}

/// Roof faces of the part itself: not dormer faces (no footprint edge),
/// not vertical faces (clad gables have no plan area).
fn roof_faces(geo: &RoofGeometry) -> impl Iterator<Item = &RoofFace> {
    geo.faces.iter().filter(|f| roof_faces_ok(f))
}

/// Whether `f` is one of [`roof_faces`].
fn roof_faces_ok(f: &RoofFace) -> bool {
    f.edge != usize::MAX && f.pitch_deg < 89.9 && f.polygon.len() >= 3
}

/// The part's own sloped faces whatever their outline: those of
/// [`roof_faces`] and the ones the calculation left with fewer than three
/// corners, whose reported area still counts.
fn area_faces(geo: &RoofGeometry) -> impl Iterator<Item = &RoofFace> {
    geo.faces
        .iter()
        .filter(|f| f.edge != usize::MAX && f.pitch_deg < 89.9)
}

fn plan(face: &RoofFace) -> Vec<Point2> {
    face.polygon
        .iter()
        .map(|p| Point2::new(p[0], p[1]))
        .collect()
}

/// The box of plan points, everywhere where one is not finite.
pub(crate) fn plan_box(pts: impl Iterator<Item = (f64, f64)>) -> [f64; 4] {
    let mut b = [
        f64::INFINITY,
        f64::INFINITY,
        f64::NEG_INFINITY,
        f64::NEG_INFINITY,
    ];
    for (x, y) in pts {
        if !x.is_finite() || !y.is_finite() {
            return [
                f64::NEG_INFINITY,
                f64::NEG_INFINITY,
                f64::INFINITY,
                f64::INFINITY,
            ];
        }
        b = [b[0].min(x), b[1].min(y), b[2].max(x), b[3].max(y)];
    }
    b
}

/// Whether two plan boxes lie a millimetre or more apart: what lies in
/// them has no plan in common (the plan operations round by far less), so
/// its intersection need not be asked.
pub(crate) fn boxes_apart(a: &[f64; 4], b: &[f64; 4]) -> bool {
    const APART: f64 = 1e-3;
    a[0] > b[2] + APART || b[0] > a[2] + APART || a[1] > b[3] + APART || b[1] > a[3] + APART
}

/// How far apart two boxes are, m: never more than what is in them.
fn boxes_away(a: &[f64; 4], b: &[f64; 4]) -> f64 {
    let x = (a[0] - b[2]).max(b[0] - a[2]).max(0.0);
    let y = (a[1] - b[3]).max(b[1] - a[3]).max(0.0);
    x.hypot(y)
}

/// The roof faces of a calculated roof with their plans and, of every two
/// with a plane, the pieces of plan they have in common.
struct FacePlans<'a> {
    faces: Vec<&'a RoofFace>,
    plans: Vec<MultiPolygon<f64>>,
    planes: Vec<Option<[f64; 3]>>,
    /// `(i, j, piece)` with `i < j`, in that order, each piece no smaller
    /// than `MIN_PIECE`, with its area.
    shared: Vec<(usize, usize, Polygon<f64>, f64)>,
}

impl<'a> FacePlans<'a> {
    fn of(geo: &'a RoofGeometry) -> Self {
        let faces: Vec<&RoofFace> = roof_faces(geo).collect();
        let plans: Vec<MultiPolygon<f64>> = faces
            .iter()
            .map(|f| MultiPolygon::new(vec![to_geo(&plan(f))]))
            .collect();
        let planes: Vec<Option<[f64; 3]>> = faces.iter().map(|f| plane_of(&f.polygon)).collect();
        let boxes: Vec<[f64; 4]> = faces
            .iter()
            .map(|f| plan_box(f.polygon.iter().map(|p| (p[0], p[1]))))
            .collect();
        let mut shared = Vec::new();
        for i in 0..faces.len() {
            crate::work::tick(faces.len() - i);
            for j in i + 1..faces.len() {
                if planes[i].is_none() || planes[j].is_none() || boxes_apart(&boxes[i], &boxes[j]) {
                    continue;
                }
                for piece in clip::intersection(&plans[i], &plans[j]) {
                    let a = piece.unsigned_area();
                    if a < MIN_PIECE {
                        continue;
                    }
                    shared.push((i, j, piece, a));
                }
            }
        }
        FacePlans {
            faces,
            plans,
            planes,
            shared,
        }
    }

    /// Leaves out what faces of the two rooms of `part` have in common, where
    /// its outline is two rooms that meet at a corner: they are joined as two
    /// buildings are, whose overhangs from eaves at two heights run through
    /// each other (MODEL-002, MODEL-018). Of level eaves there is one roof over
    /// a point, and two are told.
    fn room_by_room(&mut self, part: Option<&RoofPart>) {
        let Some(eaves) = part.and_then(crate::own::rooms::room_eaves) else {
            return;
        };
        let of = |i: usize| eaves.get(self.faces[i].edge);
        let apart = |i, j| of(i).zip(of(j)).is_some_and(|(a, b)| a.apart(b));
        self.shared.retain(|(i, j, ..)| !apart(*i, *j));
    }
}

pub(crate) fn to_geo(pts: &[Point2]) -> Polygon<f64> {
    let mut ring: Vec<Coord<f64>> = pts.iter().map(|p| Coord { x: p.x, y: p.y }).collect();
    if signed_area(pts) < 0.0 {
        ring.reverse();
    }
    Polygon::new(LineString::new(ring), vec![])
}

/// True area of a planar 3D polygon.
pub(crate) fn area3(poly: &[[f64; 3]]) -> f64 {
    let n = poly.len();
    let Some(&o) = poly.first() else {
        return 0.0;
    };
    let mut s = [0.0; 3];
    for i in 1..n.saturating_sub(1) {
        let a = [poly[i][0] - o[0], poly[i][1] - o[1], poly[i][2] - o[2]];
        let b = [
            poly[i + 1][0] - o[0],
            poly[i + 1][1] - o[1],
            poly[i + 1][2] - o[2],
        ];
        s[0] += a[1] * b[2] - a[2] * b[1];
        s[1] += a[2] * b[0] - a[0] * b[2];
        s[2] += a[0] * b[1] - a[1] * b[0];
    }
    0.5 * (s[0] * s[0] + s[1] * s[1] + s[2] * s[2]).sqrt()
}

/// The point of the segment `a b` nearest to `q`.
fn seg_foot(q: Point2, a: Point2, b: Point2) -> Point2 {
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let l2 = dx * dx + dy * dy;
    let t = if l2 > 0.0 {
        (((q.x - a.x) * dx + (q.y - a.y) * dy) / l2).clamp(0.0, 1.0)
    } else {
        0.0
    };
    Point2::new(a.x + dx * t, a.y + dy * t)
}

fn inside(poly: &[Point2], q: Point2) -> bool {
    let mut c = false;
    let n = poly.len();
    for i in 0..n {
        let (a, b) = (poly[i], poly[(i + 1) % n]);
        if (a.y > q.y) != (b.y > q.y) && q.x < a.x + (b.x - a.x) * (q.y - a.y) / (b.y - a.y) {
            c = !c;
        }
    }
    c
}

/// A plan piece with its box.
type Boxed<'a> = (&'a [Point2], [f64; 4]);

/// The pieces of the eave outlines of a job with their boxes, in runs of
/// neighbours (the pieces of one building follow each other) with the box
/// of the run, so a corner asks the buildings around it, not all of them.
#[derive(Clone)]
struct Outline<'a> {
    runs: Vec<(Vec<Boxed<'a>>, [f64; 4])>,
}

/// A piece is left out by its box only where the box says so by more than
/// this, m: far above the rounding of a distance.
const CLEAR: f64 = 1e-6;

impl<'a> Outline<'a> {
    /// Pieces in one run: about those of a small house.
    const RUN: usize = 8;

    fn of(pieces: &'a [Vec<Point2>]) -> Self {
        crate::work::tick(pieces.iter().map(Vec::len).sum());
        let runs = pieces.chunks(Self::RUN).map(|run| {
            let run: Vec<Boxed<'_>> = run.iter().map(|p| (p.as_slice(), bbox(p))).collect();
            let all = run.iter().map(|p| p.1).reduce(join_bbox);
            (run, all.unwrap_or_default())
        });
        Outline {
            runs: runs.collect(),
        }
    }

    /// Whether no piece has an inside.
    fn is_empty(&self) -> bool {
        (self.runs.iter()).all(|(run, _)| run.iter().all(|(poly, _)| poly.len() < 3))
    }

    /// The runs that can hold or be nearest to a corner in the box `of`:
    /// no corner there is further from the pieces than from the far end of
    /// the run whose far end is nearest.
    fn around(&self, of: [f64; 4]) -> Outline<'a> {
        crate::work::tick(2 * self.runs.len());
        let far = |b: &[f64; 4]| {
            let x = (b[2] - of[0]).max(of[2] - b[0]);
            let y = (b[3] - of[1]).max(of[3] - b[1]);
            x.hypot(y)
        };
        let gap = |b: &[f64; 4]| {
            let x = (b[0] - of[2]).max(of[0] - b[2]).max(0.0);
            let y = (b[1] - of[3]).max(of[1] - b[3]).max(0.0);
            x.hypot(y)
        };
        let reach = self.runs.iter().map(|r| far(&r.1));
        let reach = reach.fold(f64::INFINITY, f64::min) + CLEAR;
        let runs = self.runs.iter().filter(|r| gap(&r.1) <= reach);
        Outline {
            runs: runs.cloned().collect(),
        }
    }

    /// Distance of `q` outside all of the pieces (0 inside one).
    fn outside_by(&self, q: Point2) -> f64 {
        // How far `q` lies outside the box.
        let off = |b: &[f64; 4]| {
            let dx = (b[0] - q.x).max(q.x - b[2]).max(0.0);
            let dy = (b[1] - q.y).max(q.y - b[3]).max(0.0);
            dx.hypot(dy)
        };
        crate::work::tick(self.runs.len());
        for (run, _) in self.runs.iter().filter(|r| off(&r.1) <= CLEAR) {
            crate::work::tick(run.len());
            for (poly, _) in run.iter().filter(|p| off(&p.1) <= CLEAR) {
                crate::work::tick(poly.len());
                if inside(poly, q) {
                    return 0.0;
                }
            }
        }
        // The distance itself is asked only of a side whose square is not
        // clearly larger than the least so far: the square's rounding is far
        // below a billionth of it (and below 1e-300).
        let (mut least, mut least2) = (f64::INFINITY, f64::INFINITY);
        crate::work::tick(self.runs.len());
        for (run, b) in &self.runs {
            if off(b) > least + CLEAR {
                continue;
            }
            crate::work::tick(run.len());
            for (poly, b) in run {
                if off(b) > least + CLEAR {
                    continue;
                }
                let n = poly.len();
                crate::work::tick(n);
                for i in 0..n {
                    let foot = seg_foot(q, poly[i], poly[(i + 1) % n]);
                    let (dx, dy) = (q.x - foot.x, q.y - foot.y);
                    let d2 = dx * dx + dy * dy;
                    if d2 > least2 * (1.0 + 1e-9) + 1e-300 {
                        continue;
                    }
                    least = least.min(q.distance(foot));
                    least2 = least2.min(d2);
                }
            }
        }
        least
    }
}

/// The warnings for each part's calculated roof (same order as `parts`);
/// empty for a sound roof and for a building without a roof.
///
/// Where a project has several roofs they are joined: a lower roof runs on
/// to the higher building, so a roof may cover every building's eave
/// outline, and its faces are the pieces the join leaves; the area check
/// is then left out.
pub fn check(parts: &[RoofPart], geos: &[RoofGeometry]) -> Vec<Vec<RoofWarning>> {
    check_cut(parts, geos, &[])
}

/// [`check`] of roofs that have the plan polygons `cuts` cut out of them
/// on purpose (chimneys, roof openings, tower shafts): plan under a cut is
/// no plan "without a roof" (audit r2 MATH-008).
pub fn check_cut(
    parts: &[RoofPart],
    geos: &[RoofGeometry],
    cuts: &[Vec<Point2>],
) -> Vec<Vec<RoofWarning>> {
    let outline: Vec<Vec<Point2>> = parts.iter().flat_map(eave_outline).collect();
    let outline = Outline::of(&outline);
    let joined = parts.len() > 1;
    let mut out: Vec<Vec<RoofWarning>> = geos
        .iter()
        .enumerate()
        .map(|(i, geo)| {
            let roofed = parts
                .get(i)
                .is_some_and(|p| p.edges.iter().any(|e| !e.is_gable()));
            if joined && roofed && geo.error.is_none() && geo.faces.is_empty() {
                return vec![RoofWarning::new(WarningKind::Covered, 0.0)];
            }
            let mut w = warnings(&outline, geo, parts.get(i), joined);
            if let Some(part) = parts.get(i) {
                w.extend(plane_over_wall(part, geo));
                if geo.error.is_none() && !geo.faces.is_empty() {
                    w.extend(far_from_origin(part));
                    if roofed && no_area(geo) {
                        w.push(RoofWarning::new(WarningKind::NoRoofArea, 0.0));
                    }
                }
            }
            if let Some(part) = parts.get(i) {
                w.extend(merged_materials(part, geo));
                w.extend(break_on_gable(part));
                w.extend(break_below_half_hip(part));
                w.extend(no_eave_wall(part));
            }
            w
        })
        .collect();
    // Joined roofs only: the join derives every line anew. Its reference
    // results have such lines too: M3_0012, equal to DACAD's result, has
    // an abutment of 0.34 m lying 1 to 2 cm beside the other building's
    // ridge, and gets this warning on both parts (audit-core-r1
    // MATH-006). Within one roof faces folded through each other
    // have such lines and are
    // reported as `OverlappingFaces`.
    if joined {
        for (i, len) in doubled_lines(geos).into_iter().enumerate() {
            if len > DOUBLED_TOL {
                out[i].push(RoofWarning::new(WarningKind::DoubledLine, len));
            }
        }
    }
    for i in inside_another(parts, geos) {
        out[i].push(RoofWarning::new(WarningKind::InsideAnother, 0.0));
    }
    for (i, share) in coincide::near_copies(parts) {
        let shown = |g: &RoofGeometry| g.error.is_none() && !g.faces.is_empty();
        // A copy without a roof, or wholly inside, has its warning.
        if geos.iter().all(shown) && !out[i].iter().any(|w| w.kind == WarningKind::InsideAnother) {
            out[i].push(RoofWarning::new(WarningKind::BuildingsCoincide, share));
        }
    }
    if joined {
        for (i, area) in uncovered_plan(parts, geos, cuts).into_iter().enumerate() {
            if area > UNCOVERED_TOL {
                out[i].push(RoofWarning::new(WarningKind::UncoveredPlan, area));
            }
        }
        for (i, area) in hidden_under_neighbour(parts, geos, cuts)
            .into_iter()
            .enumerate()
        {
            if area > HIDDEN_TOL && !out[i].iter().any(|w| w.kind == WarningKind::InsideAnother) {
                out[i].push(RoofWarning::new(WarningKind::HiddenUnderNeighbour, area));
            }
        }
    }
    out
}

/// [`WarningKind::BreakOnGable`] for the gable walls of `part` that have
/// pitch breaks and no half-hip.
pub fn break_on_gable(part: &RoofPart) -> Option<RoofWarning> {
    let edges: Vec<usize> = (part.edges.iter().enumerate())
        .filter(|(_, e)| crate::edit::wallrules::plain_gable_with_breaks(e))
        .map(|(i, _)| i)
        .collect();
    (!edges.is_empty()).then(|| RoofWarning {
        edges,
        ..RoofWarning::new(WarningKind::BreakOnGable, 0.0)
    })
}

/// [`WarningKind::BreakBelowHalfHip`] for the gable walls of `part` with a
/// pitch break at or below their half-hip.
pub fn break_below_half_hip(part: &RoofPart) -> Option<RoofWarning> {
    let edges: Vec<usize> = (part.edges.iter().enumerate())
        .filter(|(_, e)| crate::edit::wallrules::break_below_half_hip(e))
        .map(|(i, _)| i)
        .collect();
    (!edges.is_empty()).then(|| RoofWarning {
        edges,
        ..RoofWarning::new(WarningKind::BreakBelowHalfHip, 0.0)
    })
}

/// Whether some wall of `part` carries a roof plane: an eave, or a gable
/// with a half-hip or a pitch break (direction-change markers aside).
pub fn has_roof_plane(part: &RoofPart) -> bool {
    (part.edges.iter())
        .filter(|e| e.direction_rad.is_none())
        .any(|e| !e.is_gable() || e.half_hip.is_some() || !e.breaks.is_empty())
}

/// [`WarningKind::NoEaveWall`] for a building of three walls or more of
/// which none carries a roof plane.
pub fn no_eave_wall(part: &RoofPart) -> Option<RoofWarning> {
    let walls = (part.edges.iter())
        .filter(|e| e.direction_rad.is_none())
        .count();
    (walls >= 3 && !has_roof_plane(part)).then(|| RoofWarning::new(WarningKind::NoEaveWall, 0.0))
}

/// `[min x, min y, max x, max y]` of plan points.
fn bbox(pts: &[Point2]) -> [f64; 4] {
    pts.iter().fold(
        [
            f64::INFINITY,
            f64::INFINITY,
            f64::NEG_INFINITY,
            f64::NEG_INFINITY,
        ],
        |b, p| [b[0].min(p.x), b[1].min(p.y), b[2].max(p.x), b[3].max(p.y)],
    )
}

fn join_bbox(a: [f64; 4], b: [f64; 4]) -> [f64; 4] {
    [
        a[0].min(b[0]),
        a[1].min(b[1]),
        a[2].max(b[2]),
        a[3].max(b[3]),
    ]
}

/// Whether two boxes overlap or touch (within a centimetre).
fn boxes_meet(a: [f64; 4], b: [f64; 4]) -> bool {
    a[0] <= b[2] + 0.01 && b[0] <= a[2] + 0.01 && a[1] <= b[3] + 0.01 && b[1] <= a[3] + 0.01
}

/// [`WarningKind::FarFromOrigin`] for a building with a corner further
/// than [`FAR_ORIGIN`] from the origin along x or y.
fn far_from_origin(part: &RoofPart) -> Option<RoofWarning> {
    let far = part
        .edges
        .iter()
        .map(|e| e.start.x.abs().max(e.start.y.abs()))
        .fold(0.0, f64::max);
    (far.is_finite() && far >= FAR_ORIGIN)
        .then(|| RoofWarning::new(WarningKind::FarFromOrigin, far))
}

/// Whether a calculated roof with faces has no area to show.
fn no_area(geo: &RoofGeometry) -> bool {
    let area = geo.faces.iter().map(|f| f.area).sum::<f64>() + geo.clad_area;
    area.is_finite() && area < NO_AREA
}

/// The warnings of the roof of the building `part` measured against
/// `outline`. `joined`: whether it is joined with another one's.
fn warnings(
    outline: &Outline<'_>,
    geo: &RoofGeometry,
    part: Option<&RoofPart>,
    joined: bool,
) -> Vec<RoofWarning> {
    if geo.error.is_some() || geo.faces.is_empty() {
        return Vec::new();
    }
    let mut faces = FacePlans::of(geo);
    faces.room_by_room(part);
    let m = measure_with(outline, geo, &faces);
    let mut out = Vec::new();
    if m.outside > OUTSIDE_TOL {
        out.push(RoofWarning::new(WarningKind::OutsideOutline, m.outside));
    }
    // Faces of one building standing over its roof count like faces
    // passing through each other.
    let alone = part.filter(|_| !joined);
    let mut overlap = m.overlap + alone.map_or(0.0, |part| faces_over_roof(part, &faces));
    overlap += part.map_or(0.0, |part| askew_front_overlap(part, &faces));
    if overlap > OVERLAP_TOL {
        out.push(RoofWarning::new(WarningKind::OverlappingFaces, overlap));
    }
    if !joined && m.area > AREA_TOL {
        out.push(RoofWarning::new(WarningKind::AreaMismatch, m.area));
    }
    if let Some(w) = over_cut(geo) {
        out.push(w);
    }
    out
}

/// The faces (dormer faces too) whose deductions exceed their gross area.
pub fn over_cut(geo: &RoofGeometry) -> Option<RoofWarning> {
    let mut missing = 0.0;
    let mut edges = Vec::new();
    for f in geo.faces.iter().filter(|f| f.area < -OVERCUT_TOL) {
        missing -= f.area;
        if f.edge != usize::MAX && !edges.contains(&f.edge) {
            edges.push(f.edge);
        }
    }
    edges.sort_unstable();
    (missing > 0.0).then_some(RoofWarning {
        edges,
        ..RoofWarning::new(WarningKind::CutExceedsFace, missing)
    })
}

// ------------------------------------------------------------ self-check

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{DEFAULT_MATERIAL, EdgeDef, Project};

    fn edge(x: f64, y: f64, pitch_deg: f64, eave_height: f64) -> EdgeDef {
        EdgeDef {
            start: Point2::new(x, y),
            pitch_deg,
            eave_height,
            overhang: 0.5,
            half_hip: None,
            breaks: Vec::new(),
            priority: 0,
            direction_rad: None,
            clad: false,
            roof_continues: false,
            source: None,
            material: DEFAULT_MATERIAL,
        }
    }

    /// A 10 × 8 m roof, the short walls hips or gables, as the standard
    /// calculation gives it.
    fn house(end_pitch: f64) -> (RoofPart, RoofGeometry) {
        let part = RoofPart::new(
            "A",
            vec![
                edge(0.0, 0.0, 40.0, 3.0),
                edge(10.0, 0.0, end_pitch, 3.0),
                edge(10.0, 8.0, 40.0, 3.0),
                edge(0.0, 8.0, end_pitch, 3.0),
            ],
        );
        let mut p = Project::new("house");
        p.parts.push(part.clone());
        let geo = crate::calc::generate_project(&p).remove(0);
        (part, geo)
    }

    #[test]
    fn standard_roofs_are_sound() {
        for end in [40.0, 90.0] {
            let (part, geo) = house(end);
            assert_eq!(sound(&part, &geo, Fit::STANDARD), Ok(()), "ends {end}");
        }
    }

    fn refused(part: &RoofPart, geo: &RoofGeometry, why: &str) {
        let got = sound(part, geo, Fit::STANDARD);
        assert!(
            got.as_ref().is_err_and(|e| e.contains(why)),
            "want an error with {why:?}, got {got:?}"
        );
    }

    #[test]
    fn a_roof_without_faces_is_refused() {
        let (part, mut geo) = house(40.0);
        geo.faces.clear();
        refused(&part, &geo, "no faces");
    }

    #[test]
    fn a_face_with_an_area_that_is_not_its_polygons_is_refused() {
        let (part, mut geo) = house(40.0);
        geo.faces[0].area *= 1.5;
        refused(&part, &geo, "against polygon");
        geo.faces[0].area = -1.0;
        refused(&part, &geo, "area");
        geo.faces[0].area = f64::NAN;
        refused(&part, &geo, "area");
    }

    #[test]
    fn a_face_emitted_twice_is_refused() {
        let (part, mut geo) = house(40.0);
        geo.faces.push(geo.faces[0].clone());
        assert!(sound(&part, &geo, Fit::STANDARD).is_err());
    }

    /// The roof of the same house with one eave 1 m higher: its faces are
    /// planar, tile the plan and carry their lines, but one wall's roof
    /// is not at that wall's eave height.
    #[test]
    fn a_roof_that_ignores_an_eave_height_is_refused() {
        let (mut part, geo) = house(90.0);
        part.edges[0].eave_height = 2.0;
        refused(&part, &geo, "the eave height gives");
    }

    #[test]
    fn a_wall_without_a_roof_face_is_refused() {
        let (part, mut geo) = house(40.0);
        let gone = geo.faces.remove(1);
        // Its neighbours' lines stay, so the first thing missing is the
        // plan it covered or the face itself.
        let got = sound(&part, &geo, Fit::STANDARD);
        assert!(got.is_err(), "face of wall {} removed", gone.edge);
    }

    #[test]
    fn a_face_side_without_a_line_and_a_line_without_a_face_are_refused() {
        let (part, geo) = house(40.0);
        let mut no_ridge = geo.clone();
        no_ridge
            .lines
            .retain(|l| l.kind != crate::result::LineKind::Ridge);
        refused(&part, &no_ridge, "has no line");
        let mut stray = geo.clone();
        let mut l = stray.lines[0].clone();
        l.a = [2.0, 2.0, 9.0];
        l.b = [5.0, 5.0, 9.0];
        stray.lines.push(l);
        refused(&part, &stray, "bounds no face");
    }

    #[test]
    fn a_face_off_its_pitch_or_out_of_its_plane_is_refused() {
        let (part, geo) = house(40.0);
        let mut bent = geo.clone();
        // One corner of the largest face lifted by 5 cm.
        let k = (0..bent.faces.len())
            .max_by(|&a, &b| bent.faces[a].area.total_cmp(&bent.faces[b].area))
            .unwrap();
        bent.faces[k].polygon[0][2] += 0.05;
        assert!(sound(&part, &bent, Fit::STANDARD).is_err());
        let mut mislabelled = geo.clone();
        mislabelled.faces[k].pitch_deg = 35.0;
        refused(&part, &mislabelled, "reports 35");
    }

    #[test]
    fn a_face_whose_outline_touches_itself_is_refused() {
        let (part, mut geo) = house(90.0);
        // A spike: out along one side and back.
        let f = &mut geo.faces[0];
        let (a, b) = (f.polygon[0], f.polygon[1]);
        let mid = [
            (a[0] + b[0]) / 2.0,
            (a[1] + b[1]) / 2.0,
            (a[2] + b[2]) / 2.0,
        ];
        f.polygon.insert(1, a);
        f.polygon.insert(1, mid);
        refused(&part, &geo, "touches itself");
    }

    #[test]
    fn error_walls_only_for_planes_that_can_be_the_cause() {
        use crate::result::CalcErrorKind as K;
        // Jakub's T: wing front (wall 0) between gables, its plane in the
        // house's front plane (wall 2).
        let t = |front: f64| {
            RoofPart::new(
                "T",
                vec![
                    edge(5.0, 0.0, 40.0, front),
                    edge(10.0, 0.0, 90.0, 5.0),
                    edge(10.0, 2.5, 40.0, 5.0),
                    edge(15.0, 2.5, 90.0, 5.0),
                    edge(15.0, 7.5, 40.0, 5.0),
                    edge(0.0, 7.5, 90.0, 5.0),
                    edge(0.0, 2.5, 40.0, 5.0),
                    edge(5.0, 2.5, 90.0, 5.0),
                ],
            )
        };
        assert_eq!(coplanar_error_walls(&t(2.9), K::Cut), [0, 2]);
        assert_eq!(coplanar_error_walls(&t(2.9), K::OpenFaces), [0, 2]);
        assert_eq!(coplanar_error_walls(&t(2.5), K::Cut), [0, 2]);
        // Not for an object's error or an invalid wall.
        assert!(coplanar_error_walls(&t(2.9), K::NonConvexOpening).is_empty());
        assert!(coplanar_error_walls(&t(2.9), K::Geometry).is_empty());
        // Not 0.9 m below, and not above (that roof calculates).
        assert!(coplanar_error_walls(&t(2.0), K::Cut).is_empty());
        assert!(coplanar_error_walls(&t(3.2), K::Cut).is_empty());
    }

    #[test]
    fn error_walls_named_for_a_hipped_wing_in_the_house_plane() {
        use crate::result::CalcErrorKind as K;
        // The same T with hips beside the wing front: the core stops too,
        // and no departure gives a sound roof (the wing's side walls stand
        // above the joined plane), so the hint must name the two walls.
        let t = RoofPart::new(
            "T",
            vec![
                edge(5.0, 0.0, 40.0, 2.9),
                edge(10.0, 0.0, 40.0, 5.0),
                edge(10.0, 2.5, 40.0, 5.0),
                edge(15.0, 2.5, 40.0, 5.0),
                edge(15.0, 7.5, 40.0, 5.0),
                edge(0.0, 7.5, 40.0, 5.0),
                edge(0.0, 2.5, 40.0, 5.0),
                edge(5.0, 2.5, 40.0, 5.0),
            ],
        );
        assert_eq!(coplanar_error_walls(&t, K::OpenFaces), [0, 2]);
    }

    #[test]
    fn walls_turned_and_rounded_to_millimetres_are_still_parallel() {
        // The T turned by 17.3°, corners rounded to mm.
        let (s, c) = 17.3f64.to_radians().sin_cos();
        let mm = |v: f64| (v * 1000.0).round() / 1000.0;
        let pts = [
            (5.0, 0.0, 40.0, 2.9),
            (10.0, 0.0, 90.0, 5.0),
            (10.0, 2.5, 40.0, 5.0),
            (15.0, 2.5, 90.0, 5.0),
            (15.0, 7.5, 40.0, 5.0),
            (0.0, 7.5, 90.0, 5.0),
            (0.0, 2.5, 40.0, 5.0),
            (5.0, 2.5, 90.0, 5.0),
        ];
        let part = RoofPart::new(
            "T",
            pts.iter()
                .map(|&(x, y, p, h)| edge(mm(x * c - y * s), mm(x * s + y * c), p, h))
                .collect(),
        );
        let wings = wing_planes(&part);
        // The wing's front against both halves of the house's front.
        let mut inner: Vec<usize> = wings
            .iter()
            .filter(|p| p.outer == 0)
            .map(|p| p.inner)
            .collect();
        inner.sort_unstable();
        assert_eq!(inner, [2, 6], "{wings:?}");
        assert!(wings.iter().all(|p| p.rise.abs() < 0.01), "{wings:?}");
    }

    /// The distance outside several pieces, asked only of the sides that
    /// can be the nearest, is the least of the distances of all sides:
    /// points on, near and far from the sides of overlapping rectangles.
    #[test]
    fn the_distance_outside_is_the_least_of_all_sides() {
        let mut seed = 0x9e37_79b9_7f4a_7c15_u64;
        let mut unit = || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            (seed >> 11) as f64 / (1u64 << 53) as f64
        };
        let mut outside = 0;
        for case in 0..5_000 {
            let (sin, cos) = (unit() * 6.3).sin_cos();
            let turned = |x: f64, y: f64| Point2::new(x * cos - y * sin, x * sin + y * cos);
            let pieces: Vec<Vec<Point2>> = (0..3 + 9 * (case % 2))
                .map(|_| {
                    let far = if case % 2 == 0 { 5.0 } else { 30.0 };
                    let (x, y) = ((unit() * far).floor(), (unit() * far).floor());
                    let (w, h) = (1.0 + (unit() * 4.0).floor(), 1.0 + (unit() * 4.0).floor());
                    [(x, y), (x + w, y), (x + w, y + h), (x, y + h)]
                        .map(|(x, y)| turned(x, y))
                        .to_vec()
                })
                .collect();
            let hair = [0.0, 1e-13, 1e-9, 0.3][(unit() * 4.0) as usize % 4];
            let q = turned((unit() * 9.0).floor() + hair, (unit() * 9.0).floor() - hair);
            let all = pieces
                .iter()
                .map(|p| {
                    if inside(p, q) {
                        return 0.0;
                    }
                    (0..p.len())
                        .map(|i| q.distance(seg_foot(q, p[i], p[(i + 1) % p.len()])))
                        .fold(f64::INFINITY, f64::min)
                })
                .fold(f64::INFINITY, f64::min);
            assert_eq!(
                Outline::of(&pieces).outside_by(q).to_bits(),
                all.to_bits(),
                "case {case}"
            );
            // Asked around a box that holds the corner: the same.
            let (dx, dy) = (unit() * 2.0, unit() * 2.0);
            let around = [q.x - dx, q.y - dy, q.x + dy, q.y + dx];
            let near = Outline::of(&pieces).around(around).outside_by(q);
            assert_eq!(near.to_bits(), all.to_bits(), "case {case}, around");
            outside += usize::from(all > 0.0);
        }
        assert!(outside > 1_000, "{outside}");
    }
}
