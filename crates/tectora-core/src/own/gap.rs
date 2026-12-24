//! What the own core refuses by name (MODEL-015) and the class of it a
//! user is told (`DEP-006`).

use tectora_roof::{Refusal, RoofError};

use crate::model::RoofPart;
use crate::result::NotCoveredReason;

use super::walls::leans_anywhere;
use super::{OwnError, OwnError::NotCovered, OwnError::Roof};

/// One case the model does not cover yet (MODEL-015), said in words by
/// [`Gap::text`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Gap {
    /// The kernel's own refusal.
    Kernel(Refusal),
    /// A flat roof has its own calculation (`crate::flat`).
    FlatRoof,
    NoBuilding,
    NotValid,
    /// A gable leaning outward from its eave line beside another building.
    GableLeansBeside,
    /// A leaning wall on a roof with roof windows, or on a dormer.
    LeansWithWindows,
    /// A wall leaning outward past its eave line above a plane.
    LeansPast,
    PitchNotPositive,
    PitchHalfTurn,
    ProfileNotFinite,
    WallWithoutLength,
    /// The clad gable `edge` of the building `part` has another building
    /// or a dormer against it.
    CladGable {
        part: usize,
        edge: usize,
    },
    /// A piece of the joined roof that is no face of the roof without
    /// objects.
    PieceOfNoFace,
    DormerOnRidge,
    DormerOverBreak,
    DormerFewWalls,
    DormerCheek,
    DormerTurned,
    /// A dormer none of whose lines comes over the eave outline has no
    /// roof: it stands beside its building and is left out (MODEL-020).
    DormerNotOverOutline,
    DormerHole,
    DormerNoPlane,
}

impl Gap {
    /// The case in words (English, for the log and AI clients' detail).
    pub fn text(&self) -> &'static str {
        match self {
            Gap::Kernel(r) => r.text(),
            Gap::FlatRoof => "a flat roof",
            Gap::NoBuilding => "no building",
            Gap::NotValid => "a project that is not valid",
            Gap::GableLeansBeside => {
                "a gable leaning outward from its eave line on a roof with several buildings"
            }
            Gap::LeansWithWindows => {
                "a wall leaning outward on a roof with roof windows, or on a dormer"
            }
            Gap::LeansPast => "a wall that leans out past its eave line",
            Gap::PitchNotPositive => "a pitch that is not positive",
            Gap::PitchHalfTurn => "a pitch of half a turn or more",
            Gap::ProfileNotFinite => "a profile that is not finite",
            Gap::WallWithoutLength => "a wall without length",
            Gap::CladGable { .. } => {
                "a clad gable that another building or a dormer stands against"
            }
            Gap::PieceOfNoFace => "a piece of roof that is no face of the roof without objects",
            Gap::DormerOnRidge => {
                "a dormer on a ridge, hip or valley whose front faces down none of its planes alone"
            }
            Gap::DormerOverBreak => "a dormer over a pitch break of its host wall",
            Gap::DormerFewWalls => "a dormer with fewer than two walls",
            Gap::DormerCheek => "a dormer cheek without a direction",
            Gap::DormerTurned => "a dormer whose walls do not have its roof on their left",
            Gap::DormerNotOverOutline => {
                "a dormer whose cheeks do not run over the eave outline of its building"
            }
            Gap::DormerHole => "a dormer roof with a hole in the plan it is kept in",
            Gap::DormerNoPlane => "a dormer without one roof plane under it",
        }
    }
}

/// The class of a refusal the user is told (`DEP-006`).
fn reason_of(gap: Gap) -> NotCoveredReason {
    use NotCoveredReason as R;
    match gap {
        Gap::Kernel(
            Refusal::Ends
            | Refusal::Bare
            | Refusal::Above
            | Refusal::Through
            | Refusal::Undecided
            | Refusal::TooMany
            | Refusal::NotOutline
            | Refusal::LeftBare
            | Refusal::LayerMissing
            | Refusal::NotCarried
            | Refusal::GableUndecided,
        ) => R::Overhang,
        Gap::Kernel(Refusal::LeansApart | Refusal::LeansUnder | Refusal::UnderALean)
        | Gap::GableLeansBeside
        | Gap::LeansWithWindows
        | Gap::LeansPast => R::Lean,
        Gap::CladGable { .. } => R::CladGable,
        Gap::FlatRoof
        | Gap::NoBuilding
        | Gap::NotValid
        | Gap::PitchNotPositive
        | Gap::PitchHalfTurn
        | Gap::ProfileNotFinite
        | Gap::WallWithoutLength => R::Input,
        // A refused dormer is left out, so none of these is a building's
        // reason; were one to reach a building, the calculation has
        // contradicted itself.
        Gap::PieceOfNoFace
        | Gap::DormerOnRidge
        | Gap::DormerOverBreak
        | Gap::DormerFewWalls
        | Gap::DormerCheek
        | Gap::DormerTurned
        | Gap::DormerNotOverOutline
        | Gap::DormerHole
        | Gap::DormerNoPlane => R::Internal,
    }
}

impl OwnError {
    /// The class of the error the user is told (`DEP-006`).
    pub fn reason(&self) -> NotCoveredReason {
        use NotCoveredReason as R;
        match self {
            NotCovered(gap) => reason_of(*gap),
            Roof(RoofError::NotCovered(r)) => reason_of(Gap::Kernel(*r)),
            Roof(RoofError::Courtyard) => R::Courtyard,
            Roof(RoofError::NoPlanes) => R::NoRoofPlane,
            Roof(RoofError::Open) => R::Open,
            Roof(RoofError::Input(_)) => R::Input,
            Roof(RoofError::Budget) => R::TooComplex,
            Roof(
                RoofError::NotFinite
                | RoofError::Internal(_)
                | RoofError::Unsound { .. }
                | RoofError::WallsUnsound { .. },
            ) => R::Internal,
        }
    }

    /// The buildings of `parts` at fault, each with its walls at fault
    /// (edge indices): the leaning walls, the clad gable. Empty for a
    /// reason whose walls are not known.
    pub(super) fn at_fault(&self, parts: &[RoofPart]) -> Vec<(usize, Vec<usize>)> {
        match self {
            NotCovered(Gap::CladGable { part, edge }) => vec![(*part, vec![*edge])],
            e if e.reason() == NotCoveredReason::Lean => (parts.iter().enumerate())
                .filter_map(|(k, p)| {
                    let walls: Vec<usize> = (0..p.edges.len())
                        .filter(|&i| leans_anywhere(&p.edges[i]))
                        .collect();
                    (!walls.is_empty()).then_some((k, walls))
                })
                .collect(),
            _ => Vec::new(),
        }
    }
}

impl std::fmt::Display for Gap {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.text())
    }
}
