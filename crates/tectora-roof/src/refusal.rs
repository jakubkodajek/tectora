//! The roofs outside the model, by name (MODEL-015).

use std::fmt;

/// Why the kernel refuses a roof that the model does not cover: one case
/// each, said in words by [`Refusal::text`].
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub enum Refusal {
    /// A wall leans outward only while the front is one loop with every
    /// edge it started with (MODEL-023): the sweep sees no meeting of two
    /// loops, and an edge that has left the front does not come back.
    LeansApart,
    /// A wall leaning outward on a roof with a lower roof under an
    /// overhang.
    LeansUnder,
    /// The overhang of a higher eave ends above a lower roof (MODEL-017).
    Ends,
    /// The overhang of a higher eave has no plane (MODEL-017).
    Bare,
    /// A wall's own plane does not bound the roof over its wall line
    /// (MODEL-017).
    Above,
    /// A lower roof runs in through a wall that still stands upright there
    /// (MODEL-008).
    Through,
    /// The two rules outside the walls have more than one fixpoint
    /// (`MODEL-017`, D7).
    Undecided,
    /// The pieces outside the walls would need more rounds or pieces than
    /// the construction allows (`MODEL-017`, D7).
    TooMany,
    /// The pieces and walls are not the roof's eave outline (`MODEL-017`).
    NotOutline,
    /// Rule 2 leaves a piece of a declared overhang without roof that rule
    /// 1 keeps (`MODEL-017`, undecided: refused).
    LeftBare,
    /// The roof lacks one of the two roofs that lie over each other where an
    /// overhang reaches over a lower one, and neither construction's roof is
    /// shown right (`MODEL-017`).
    LayerMissing,
    /// A plane is roofed outside the walls that its walls carry nowhere, or
    /// a plane in front of a neighbour ends square at the end of that
    /// neighbour's run with an upright step in the overhang (`MODEL-017`,
    /// undecided: refused).
    NotCarried,
    /// The faces continued in front of a gable cross inside its Front or
    /// leave it through an end (`MODEL-017`, in front of a gable: not
    /// decided).
    GableUndecided,
    /// A dormer, a chimney, an opening or a second building under a wall
    /// that leans outward.
    UnderALean,
}

impl Refusal {
    /// The refusal in words, as the callers show it.
    pub const fn text(self) -> &'static str {
        match self {
            Refusal::LeansApart => {
                "a wall leaning outward where the roof has parted or a wall has closed"
            }
            Refusal::LeansUnder => {
                "a wall leaning outward on a roof with a lower roof under an overhang"
            }
            Refusal::Ends => "the overhang of a higher eave ends above a lower roof",
            Refusal::Bare => "the overhang of a higher eave has no plane",
            Refusal::Above => "the roof is above a wall's own plane over its wall line",
            Refusal::Through => "a lower roof runs in through the wall of a higher eave",
            Refusal::Undecided => "the roof outside the walls is not decided",
            Refusal::TooMany => "the roof outside the walls needs too many pieces",
            Refusal::NotOutline => "the roof outside the walls is not one outline",
            Refusal::LeftBare => {
                "the roof outside the walls leaves a piece of an overhang without roof"
            }
            Refusal::LayerMissing => {
                "one of two roofs over each other is missing where an overhang lies over a lower roof"
            }
            Refusal::NotCarried => "the roof outside the walls has a plane its walls do not carry",
            Refusal::GableUndecided => "the roof in front of a gable is not decided",
            Refusal::UnderALean => {
                "a dormer, a chimney, an opening or a second building under a wall that leans outward"
            }
        }
    }
}

/// Written as its text, as the refusal was written when it was a string.
impl fmt::Debug for Refusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(self.text(), f)
    }
}

impl fmt::Display for Refusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.text())
    }
}
