# Roof core verification

How the roof core (the kernel `crates/tectora-roof` and `tectora_core::own`)
is checked, and what the checks found. Three independent references are used:
geometry derived by hand from the rules of `docs/spec/model.md`, DACAD's own
output, and the figures of the core Tectora used until 2026-12, a byte-exact
port of DACAD's (removed by ADR-0015; the last commit with it is `c5cc6f8d`).

## Layers

| Layer | Where | Reference | Runs |
|---|---|---|---|
| Closed forms and figures by hand | `crates/tectora-core/tests/analytic.rs`, `own_*.rs`, `figure_cases.rs`; `crates/tectora-roof/tests/` | formulas from plane geometry | every `cargo test` |
| DACAD fixtures | `tests/dacad_cases.rs` on `tests/fixtures/{dacad_cases,dacad_norms,multiroof}` | line and area totals DACAD calculated; where Tectora differs the test names the reason (`MODEL-016`) | every `cargo test` |
| DACAD captures | `tests/dacad_cases.rs::own_core_on_roofs_outside_the_repository` | the same, for 2,044 captured roofs outside the repository (`TECTORA_OWN_ROOFS`) | by hand |
| Frozen figures of the port | `tests/port_frozen.rs`, `own_list.rs` on `tests/fixtures/port_frozen` | areas, line totals, notices and price-sheet lists of the former core | every `cargo test` |
| Geometric invariants | `tests/invariants.rs` | lower envelope of the roof planes, tiling, invariances | every `cargo test` (400 cases), nightly 20 000 |
| Properties | `tests/properties.rs` | invariances, no figure depends on the pose, no line twice | every `cargo test`, nightly |
| Definition-based oracle | `crates/tectora-roof/tests/outside.rs` | the roof beyond the walls, straight from the definition | every `cargo test` |
| CGAL | `crates/tectora-roof/tests/cgal_oracle.rs`, `scripts/cgal_oracle.sh` | CGAL's straight skeleton | by hand |
| Fuzzing | `invariants.rs` (polygon soups, mutated project JSON), `own_hostile.rs` | no panic, finite output | every `cargo test`, nightly |
| Plausibility warnings | `src/check/`, `tests/check_cases.rs`, `invariants.rs::roofs_leaving_their_outline_are_flagged` | walls, overhangs, the faces' own corners | every `cargo test`, nightly |

Paths without a crate are in `crates/tectora-core`. The frozen figures are
data of a known origin and are not written anew: a difference from them is
decided by hand derivation (`MODEL-016`).

### Closed forms (`analytic.rs`)

Each test sweeps a grid of dimensions, pitches, eave heights and overhangs
and compares every line total, the face areas, the ridge height and the face
count with formulas derived from plane geometry:

- gable, hip, pyramid on regular 3- to 8-gons, hip with two pitches,
- asymmetric gable (pitches and eave heights per side),
- mansard (pitch break on every wall) and gambrel,
- half-hip (Krüppelwalm) on both gables,
- L, T, U and plus-shaped hip roofs (hips and valleys at 45°),
- a chimney in a slope (area loss, WV, WH, WS) and a roof window,
- scaling and translation.

Every roof must also pass `support::check_structure`: planar faces at their
pitch, face area equal to its 3D polygon, faces tiling the eave outline, every
face side on a roof line and every line on a face side, and (without gables)
face sides = 2 × inner lines + outer lines.

About 2 000 roofs; all match to 1 mm + 2·10⁻⁵ relative.

### Invariants (`invariants.rs`)

- On a convex outline with one eave height (no overhang, or one pitch and one
  overhang) the roof is the lower envelope of its edge planes. The reference
  clips the eave outline to where each plane is lowest, independently of the
  engine.
- One pitch on an outline with notches: area = plan of the eave outline / cos.
- Walls pushed out by the overhang with no overhang give the same roof.
- Raising every eave by dz lifts the roof by dz and changes nothing else.

Inputs are generated to millimetres and hundredths of a degree. Random roofs
are compared with the tolerances DACAD's core allowed itself (`Fit::Dacad`,
2.5 cm for a corner), so the roofs both cores give can be held to one check;
roofs whose exact corners lie within those tolerances of each other are
skipped by the envelope properties (`well_conditioned`).

## What DACAD's own results showed

The port was byte-identical to DACAD on every capture (1,356 roofs), so what
follows was found in DACAD's calculation. Each is held in
`docs/spec/deviations.md` as something Tectora does not do; the jobs are in
`tests/fixtures/check`.

1. **Mixed overhangs.** DACAD keeps an overhanging wall vertical up to its
   wall top (eave + overhang · tan pitch) before its plane moves in, so with
   wall tops at different heights the hips bend there. Tectora's definition is
   `MODEL-008` and `MODEL-017`.
2. **Hips outside the building** (C1, C3). About 1 in 3,000 roofs with mixed
   overhangs and pitches gets hips running outside the eave outline or
   overlapping faces (C1: 60.35 m² on a 35.2 m² roof).
3. **Reported area and face polygons** (C2, C5). DACAD takes each face's area
   from its own edge list, not from the merged corners; in C2 the total is
   1.2 % above the exact roof while the polygons are exact.
4. **Precision far from the origin.** DACAD works in absolute float32
   coordinates: an 82.86 m² L-shaped roof loses 0.05 % at (−120, 260) and
   1.3 % at (0, −2500). Tectora's figures do not depend on the place
   (`MODEL-012`, `analytic.rs::far_from_origin_precision`).
5. **Merged apex and single-line faces** (P16, F5, F6, F8, G6, V6). Where
   planes nearly meet at the top DACAD merges their corners, up to 1.16 cm off
   a face's own plane; a short wall between sharp neighbours gets a face
   bounded by a single line.
6. **Walls in line are joined before their pitches are looked at.** Two walls
   in line with one eave height and overhang become one face with the first
   wall's pitch and breaks. Tectora keeps each wall's plane (`MODEL-008`).

A job with a number beyond ±100 000 (100 km in metres) is refused on input
(`model::MAX_ABS_VALUE`); the core itself refuses coordinates, heights and
overhangs beyond ±1 000 km (`model::MAX_COORD`,
`huge_coordinates_are_rejected`), and `RoofFace::polygon` may come in either
orientation.

### Open: faces of material 0 in the list

Materials are numbered from 1; DACAD's string 1600 names material 0 "no
material" (`model/mod.rs`). A wall with material 0 (a file or an AI client can
send it) keeps its faces in the roof area, and since audit MATH-007 the
area per material (`quantities`, `tectora calc`) and the calculation sheet
(`breakdown`) count them with material 1, the default of every wall. The
price-sheet list (`export::dacad_list`, `list_summary`) keeps its older
rule and leaves them out of the material rows (audit-core-r1 MATH-005).
Whether DACAD's list does the same is not known: a DACAD run of a 12 x 8 m
gable with one eave wall set to "no material", and its list, settles it.
If DACAD lists such faces as material 1, the list follows; if not, the
totals may have to follow the list, or material 0 be refused on input.

## Plausibility warnings

`tectora_core::check` changes no result: it measures every calculated
roof against its walls and the app and MCP show a warning (`RoofGeometry::warnings`):

| Warning | Measure | Tolerance |
|---|---|---|
| `outside_outline` | largest distance of a face corner outside the eave outline (each wall's strip out to its overhang, mitred; for joined roofs every building's) | 5 cm |
| `overlapping_faces` | plan area where two faces pass through each other or coincide; a face lying above another one (an overhang over a lower roof) is sound | 0.25 m² |
| `area_mismatch` | relative difference of the reported face areas (plus deductions) to the faces' own 3D polygons; single roofs only, not joined roofs | 1 % |
| `covered` | several roofs are joined and a part with roofed walls is left with no face (another part covers it, e.g. a building drawn inside another); the result is unchanged | — |
| `doubled_line` | joined roofs only: length of roof line lying on another roof line of the job, whichever building stands first; lines that meet at an angle are two lines (`GEO-010`; the join reports a hip once more as an oblique verge where two hip roofs with different eaves touch; audit MATHC-001) | 5 cm |
| `no_roof_area` | a building with roofed walls whose calculated roof has faces and no area (an object larger than the roof, on a flat roof too; an outline of a few centimetres) | 0.005 m² |
| `dormer_above_roof` | highest dormer corner above the highest corner of the building's own faces (the dormer is cut with the host plane continued past the ridge) | 5 cm |
| `object_partly_off_roof` | plan of a window, chimney or opening that no roof lies under, for an object that is on the roof with the rest | as the edit rule `object_off_roof` |
| `window_past_face` | area of a window that lies beyond its roof face and is not deducted; with `code` `no_face` all of it, as its foot is on the ridge or the top edge of the roof | 0.01 m² |
| `tower_roof_blocked` | a tower's roof that runs into another tower's shaft, or into a building beside its own that is higher there | 2 cm |
| `manual_without_building` | hand-drawn faces and lines that count and lie farther from the eaves of every building than they are large; `value` = how many (`INP-007`) | its own diagonal |
| `manual_only` | a notice: hand-drawn faces that count in a job without a building, so no roof is calculated from them; `value` = how many (`PROD-011`) | — |
| `manual_line_material` | a notice: hand-drawn `lines` that count and run in plan along edges of hand-drawn faces of another covering (`face` the first), and along none of their own, of a hand-drawn face or a calculated roof; not told over 50 million pairs of line and edge; `materials` = the lines', the face's (`PROD-012`) | 5 cm |
| `tower_without_building` | a tower's shaft that stands off the eaves of every building by more than its own overhang; `value` = m to the nearest one | 1 m |
| `flat_roof_dormer` | a dormer stored in a job with a flat roof, left out of the figures | — |
| `inside_another` | a building whose walls lie within another building's walls (99 % of its plan) while both roofs have faces and its sloped faces do not all lie in the other roof's planes (a box in the house's plane, DACAD cases C60, C63 to C65, splits a face and adds no area) | 2 cm |
| `buildings_coincide` | two buildings that each cover most of the other's plan, and both roofs count (a copy moved a little); on the later one, `value` = the smaller share in percent. No edit is refused for it (`INP-007`) | 70 % |
| `objects_overlap` | pairs of windows, chimneys, openings, towers and dormers whose plans overlap; a roof window is still deducted whole, chimneys, openings and shafts that overlap are cut out once (`MODEL-019`). An object on a dormer's own roof is not paired with the dormers. An edit that makes such a pair is refused (`INP-005`), so only older jobs carry it, or two dormers (front strip, `OPEN-009`) | a circle of 5 mm fits into both; 0.01 m² for two dormers and for a dormer and a tower |

`overlapping_faces` also counts a face of a single building that stands
over the roof's other faces outside its own overhang strip, and
`area_mismatch` counts faces the core reports with fewer than three corners
(both: a pitch break at the ridge height, audit MATH-001).

`far_from_origin` (`value` = m) is a notice about the input: a building
2.5 km or more from the plan's origin, usually a slip in a typed coordinate;
the figures are not affected.

Two more kinds are notices, not faults. `plane_over_wall` (`value` = m
higher, `edges` = outer wall, inner wall) is a hint about the input: a wall's
plane runs on over a parallel inner wall's eave because the walls beside it
are gables. `merged_planes` (`value` = m apart, `edges` = outer wall, inner
wall) says that two parallel planes less than 10 cm apart are calculated as one
face (`MODEL-027`). The full list of kinds is `check::WarningKind`.

`check::sound` asks the same measures as a yes or no; tests ask
it of roofs the other checks do not measure (`tests/overcover_cases.rs`,
`straighten_cases.rs`).

Tolerances were set on 2 779 roofs of DACAD (its captures and 60 of the
worst random ones). Sound roofs stay below 1 cm outside
and 0.06 m² overlap; 13 roofs get a warning, all of them geometrically
wrong:

- outside and overlapping: C1, mass s2 R2_0152, R2_0250, R2_0909 (faces of up to 7 000 m² on a 150 m² building);
- overlapping only: C3, C4 (DACAD's mixed-overhang model folds two faces
  through each other; the same roof with the walls moved out is sound),
  mass s2 R2_0236;
- area only: C2, the near-pyramid hip S02 1000 m
  from the origin in three variants (10–26 %, single precision).

`roofs_leaving_their_outline_are_flagged` checks on random mixed-overhang
roofs, against the convex outline's own half-planes, that every roof more
than 10 cm outside is flagged and no roof within 3 cm is (120 000 cases over
six seeds pass). The closed-form and invariant tests require that no sound
roof gets a warning.

## Running

```sh
cargo test --release -p tectora-core --test analytic --test invariants --test check_cases
cargo run --release -p tectora-core --example check_scan -- FILE.DAD|PROJECT.json...
PROPTEST_CASES=20000 cargo test --release -p tectora-core --test invariants
TECTORA_OWN_ROOFS=<folder of captured roofs> cargo test --release -p tectora-core \
  --test dacad_cases own_core_on_roofs_outside -- --include-ignored --nocapture
```
