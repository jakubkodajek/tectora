//! Tectora's own roof kernel.
//!
//! The roof of a closed wall outline, each wall with its overhang and its
//! profile (eave height, pitch, pitch breaks, gable, half-hip), computed
//! from the mathematical model in `docs/spec/model.md` and from nothing
//! else: no DACAD arithmetic, no tolerances tuned to another program's
//! output (ADR-0013).
//!
//! - [`predicates`]: every geometric decision and its tolerance.
//! - [`Profile`]: a wall's offset over height.
//! - `sweep`: the wavefront sweep.
//! - [`roof()`]: eave outline, sweep, faces, lines and the self-check.
//! - [`Joiner`]: several buildings as one roof.
//! - [`work`]: the bound on the work of a calculation, counted for the
//!   caller.

pub mod faces;
mod geom;
mod join;
mod overlap;
pub mod predicates;
mod profile;
mod roof;
mod sweep;
pub mod work;

pub use geom::boxes::plan_box;
pub use geom::grid::Cells;
pub use geom::sets;
pub use join::dormer_ends;
pub use join::{
    Block, BlockKind, Building, Dormer, FaceCut, Joined, JoinedLine, Joiner, PIECE_EPS, Piece,
    Strip, Taken, WindowCut, join, join_all, join_with,
};
pub use predicates::V2;
pub use profile::{Knot, Profile};
pub use roof::{
    Face, Line, LineKind, Path, Roof, RoofError, Upright, Wall, outside_out_of_scope,
    outside_pieces, roof, roof_with,
};
pub(crate) use sweep as kernel;
