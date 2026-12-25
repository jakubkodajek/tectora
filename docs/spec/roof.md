# Roof rules

Precedence and the rule format are in [`README.md`](README.md). Test paths are
relative to the repository root.

## CORE: the DACAD core port

Applies to `crates/tectora-core/src/{dcore,modell,coresol}` only.

### CORE-001 The port's output equals DACAD's

For every captured case the port writes what DACAD wrote: SO2, SOL, INT and
W3D byte for byte, line and area totals as DACAD calculated them.

- Status: enforced
- Kind: dacad-fixture
- Source: ADR-0003; owner decision 2026-12-13 ("the DACAD core should match")
- Oracle: `crates/tectora-core/tests/dacad_cases.rs::engine_matches_dacad`
- Oracle: `crates/tectora-core/tests/dacad_cases.rs::joined_roofs_match_dacad`
- Oracle: `crates/tectora-core/tests/modell_cases.rs::captured_case_is_byte_exact`
- Oracle: `crates/tectora-core/tests/coresol_cases.rs::w3d_and_wall_sol_match_dacad`
- Oracle: `crates/tectora-core/tests/dcore_emulator.rs::fixtures`

### CORE-002 The port keeps DACAD's arithmetic

float32 reads, DACAD's tolerances (POLYG 0.02, VALUE 0.01, ANGLE 0.5°, POINT
0.02, INTSCT 0.05), evaluation order, list order and first-match rules stay
as ported. No tidying, reordering or simplifying; `dcore/PORTING.md` is read
before a stage changes.

- Status: process
- Kind: decision
- Source: `.claude/rules/core.md`; ADR-0003

### CORE-003 A DACAD fixture changes only by the owner's decision

An expected output under `tests/fixtures` that comes from DACAD is never
edited, deleted, ignored or loosened without Jakub's decision written in the
PR.

- Status: process
- Kind: decision
- Source: `AGENTS.md` working rule 4

### CORE-004 DACAD's errors stay DACAD's errors

An error DACAD also ends with is `engine::Failure::Dacad`; anything else that
stops the core path is `Failure::Ours` and falls back to the sweep engine.
The two are never blurred: only a `Failure::Dacad` may start a departure of
`DEP-003`.

- Status: process
- Kind: decision
- Source: `.claude/rules/core.md`; `crates/tectora-core/src/engine/mod.rs`

### CORE-005 No input panics, hangs or returns a non-finite number

Any project that passes the limits (`INP-001`) gives a result or an error in
bounded time. Every number in a result is finite.

- Status: partial (the work bound does not tick inside every `dcore` and
  sweep loop on main: audit 2026-12-13 ERR-002 and ERR-003, fixed in PR #86)
- Kind: invariant
- Source: `AGENTS.md` rules; lessons 2026-11-02 and 2026-11-10
- Oracle: `crates/tectora-core/tests/properties.rs::never_panics_and_stays_finite`
- Oracle: `crates/tectora-core/tests/properties.rs::degenerate_input_never_panics`
- Oracle: `crates/tectora-core/tests/invariants.rs::polygon_soup_never_panics`
- Oracle: `crates/tectora-core/tests/invariants.rs::mutated_project_json_never_panics`
- Oracle: `crates/tectora-core/tests/work_bound.rs::buildings_stacked_on_each_other_stop_at_the_bound_instead_of_running_for_minutes`

## GEO: what a calculated roof must satisfy

These hold for every result the user sees, whichever path produced it,
except where a `DEV` entry of `deviations.md` records that DACAD's core does
otherwise: there the core's result stands (`CORE-001`, `DEP-001`) and the
rule's status says so. Lengths compare to 1 mm, areas to 0.01 m², unless the
rule says otherwise.

### GEO-001 Standard roofs equal their closed forms

Gable, hip, pyramid, two pitches, asymmetric gable, mansard, gambrel,
half-hip, L, T, U and cross shapes, a chimney and a roof window in a slope
match the hand-derived formulas for every line total, face area, ridge height
and face count.

- Status: enforced
- Kind: closed-form
- Source: closed forms; `docs/core-verification.md`
- Oracle: `crates/tectora-core/tests/analytic.rs`
- Oracle: `crates/tectora-core/tests/roof_cases.rs::dormers_have_their_closed_form_area`

### GEO-002 A convex roof with one eave height is the lower envelope of its planes

Without overhangs, or with one pitch and one overhang. Mixed overhangs follow
DACAD's model instead (`DEV-001`).

- Status: enforced
- Kind: invariant
- Source: first principles; `docs/core-verification.md`
- Oracle: `crates/tectora-core/tests/invariants.rs::convex_roof_is_lower_envelope`

### GEO-003 One pitch: area is the plan area over the cosine

On an outline of right angles with one eave height, one pitch of 20° to 65°
and one overhang. Outside that domain DACAD's core does not keep it: hips
cross at low pitch and centimetre overhangs are shortened (`DEV-011`).
Tectora's own core keeps it outside that domain too: the three wider
properties of `properties.rs` that are ignored for the port run by it.

- Status: partial (the oracle's domain only; three wider properties in
  `properties.rs` are ignored as DACAD's own behaviour)
- Kind: closed-form
- Source: closed form
- Oracle: `crates/tectora-core/tests/invariants.rs::one_pitch_area_is_plan_over_cos`

### GEO-004 Faces are planar, lie at their pitch and tile the eave outline

Each face lies in its wall's plane, its area is its 3D polygon's area, the
faces cover the eave outline once, every face side is on a roof line and
every roof line on a face side. Not for the faces of `DEV-002`, `DEV-005`
and `DEV-006`.

- Status: partial (with unequal overhangs at sharp corners the flatness
  property is ignored for the port: `DEV-006`; it runs by the own core)
- Kind: invariant
- Source: first principles
- Oracle: `crates/tectora-core/tests/properties.rs::faces_lie_in_their_edge_planes`
- Oracle: `crates/tectora-core/tests/invariants.rs::mixed_roof_structure`
- Oracle: `crates/tectora-core/tests/roof_cases.rs::a_doubled_face_fails_the_structure_check`

### GEO-005 A negative face area always carries its warning

A face whose deductions exceed it carries `CutExceedsFace`. Whether a
deduction may exceed its face at all, and whether a negative building total
may be shown as a complete result, is not decided (`OPEN-007`). By
Tectora's own core a window deducts only what of it lies on its face, or on
the faces of a dormer (`MODEL-019`), and no more than the face has beside its
other cuts, on a house as on a dormer: no window takes a face below zero. What
is beyond that is not taken off. The face carries the same warning where its
windows, each at its whole `width x height` (one on a dormer less what other
faces than the one it is booked on lose to it), are larger than what the face has beside its other cuts, by the area by which they
are, and the warning names the largest of those windows; the price-sheet list
books it whole (`GEO-009`). Such a window is a typing error, or lies on a dormer
much flatter than its house, where its size is more than the dormer's roof under
it: on a house of 55 degrees a shed dormer of 10 degrees, 1.2 m wide from (4, 1), its
eave at 6 m, has 1.530 m² and a window of 1.0 x 1.6 m on it takes those, not 1.6;
the warning says 0.070.

- Status: enforced
- Kind: invariant
- Source: first principles
- Oracle: `crates/tectora-core/tests/properties.rs::a_negative_face_area_always_carries_cut_exceeds_face`
- Oracle: `crates/tectora-core/tests/check_cases.rs::a_window_larger_than_its_face_is_reported`
- Oracle: `crates/tectora-core/tests/own_list.rs::a_window_takes_no_more_than_its_face_has`
- Oracle: `crates/tectora-core/tests/own_list.rs::a_window_that_two_slopes_hold_is_not_too_large`
- Oracle: `crates/tectora-core/tests/own_joined.rs::a_face_overcut_by_a_window_in_a_chimney_has_one_warning`
- Oracle: `crates/tectora-core/tests/check_cases.rs::windows_larger_than_their_face_by_the_own_core_name_the_largest`
- Oracle: `crates/tectora-core/tests/check_cases.rs::a_window_over_two_faces_of_one_plane_is_measured_by_its_own_face`

### GEO-006 Objects only remove area

A chimney, roof window or opening never raises the roof area, and stays
deducted whichever path calculated the roof.

- Status: enforced
- Kind: invariant
- Source: first principles
- Oracle: `crates/tectora-core/tests/properties.rs::openings_only_remove_area`
- Oracle: `crates/tectora-core/tests/calc_consistency.rs::chimneys_stay_deducted_when_the_sweep_joins_faces_of_one_plane`

### GEO-007 One building: the drawing direction does not matter

The same outline drawn clockwise or counter-clockwise gives the same roof.
Moving, turning, mirroring or scaling the building, or starting at another
corner, does change the core's result within its absolute tolerances
(`DEV-010`); that is DACAD's own and stands.

- Status: enforced
- Kind: metamorphic
- Source: first principles; DACAD core emulator for the limits
- Oracle: `crates/tectora-core/tests/properties.rs::orientation_does_not_matter`
- Oracle: `crates/tectora-core/tests/roof_cases.rs::the_t_house_turned_gives_the_same_roof`

### GEO-008 A whole job: the figures do not depend on where it lies

Proposed. Moving a job, turning it by a quarter turn, mirroring it or
listing its buildings in another order changes no area and no line total
beyond a stated tolerance. DACAD's own core and join do not keep this
(`DEV-010`; audit 2026-12-13 MATH-101 to MATH-103: a joined building's area
of 131.62 to 134.71 m² over four quarter turns), so enforcing it is a
departure: a result the core calculates would be replaced, against
`DEP-001` as it stands, unless it is done by choosing the input the port is
run on (the job's pose), which leaves the port byte-exact. Before this rule
is in force it needs: the
tolerance that separates `DEV-010` noise from a defect, its scope (joined
groups only, or every job), which pose is the reference, and its line in
`DEP-003`. PR #86 implements one answer (an area audit of 0.25 m² and eight
axis poses per joined group).

- Status: proposed
- Kind: metamorphic
- Source: owner statement 2026-12-13 (`memory/decisions.md`); needs the
  owner's decision on the points above

### GEO-009 Totals are sums and every surface shows the same figures

A job total is the sum of its buildings, a building of its faces; rounding
happens once, at the end. The app, the CLI, the MCP tools, the export and the
calculation breakdown report the same numbers from the core; no roof figure
is computed in TypeScript.

A line length is rounded to the centimetre half away from zero, as the
decimal number it is: one that is on half a centimetre but for the noise of
the calculation (1e-9 of it) is on it. 3.495 m is 3.50 m whichever core
calculated it, in the totals by line code, in the sums the result panel
prints (a job's and a building's) and in every step of the breakdown: ridges
of 3.86 m and 5.395 m are 9.26 m everywhere (decided 2026-12-23; on `M3_0019` the own core's verges of 3.495 m and 12.695 m were
shown as 3.49 and 12.69 beside steps that gave 3.50 and 12.70). A total is
the sum of its lengths as calculated and is put on half a centimetre so only
once, as a whole; the breakdown shows the same total and each length by itself
(math review own-core-87, MATH-005: 1.505 m less 1.8 nm in two lines was 1.50
in the results and 1.51 in the breakdown).

One exception, decided: the price-sheet list export books a roof window at
its whole size, width x height, on the face it lies on, also where the
window lies partly off that face. With the port, which takes the whole
window off too, the list's faces add up to the roof area. The own core
deducts only what lies on the face (`MODEL-019`), so there the sum of the
list's faces may be less than the roof area by the part of the windows off
their faces (seed 2 of the generated roofs: a window of 0.9204 m² that
deducts 0.3023 m², the list 141.787 m² against 142.405 m²). The export is
not changed for it. Nor for a window that is larger than what its face has
(`GEO-005`): the roof is larger than the list and than the port's by what the
face is short of, 0.070 m² for the shed dormer there. In both cases a chimney's row
on that face is that much short (below).

A window that lies in a chimney or an opening, partly or as a whole, or runs
under a dormer is deducted there once more by both engines (`MODEL-019`), so
the chimney's or the dormer's row is its own cut and the list of such a stored
job is byte for byte the port's (DACAD's run P3a: 0.78 m² for the chimney,
0.92 m² for the window, the roof 95.96 m² in the list and in the results;
what is built is 96.05 m²).

Chimneys that overlap, or a chimney and an opening, are cut out once by the own
core, as they are built (`MODEL-019`); the port takes each off by itself. So the
list of such a stored job, which carries the warning `objects_overlap`, is not
the port's: on a 10 x 8 m hip roof at 35 degrees two chimneys of 1 m² at (4, 1)
and (4.5, 1), or a chimney and an opening there, leave `78.5/cos 35` = 95.831 m²,
by the port `78/cos 35` = 95.220 m²; the same chimney entered twice leaves
`79/cos 35` = 96.441 m², by the port 95.220 m².

A window on a dormer's own roof, its overhang included, is booked on the dormer's
face, the port books
it on the face of the house under it. The totals are the same, the rows of the
list are not: on a 12 x 8 m gable house at 35 degrees (overhang 0.5 m) with a
gable dormer from (4, 1) to (6.4, 1), a window of 0.5 x 0.5 m at (4.1, 1.8) is
`Fenster2.01/1` and the row `Z2.01/1`, by the port `Fenster1.01/1` and
`Z1.01/2`; the roof is 142.276 m² by both.

Open: a window taken off two faces, as over a dormer's ridge or hip (or off two
roofs, `MODEL-019`), is booked whole on one of them, and the other's share, deducted
there, is listed as a cut of that face, so the list is less than the roof by that
share: with a window of 0.3 x 0.4 m
over the ridge of the dormer in `MODEL-019`, 0.04 m². The port's list has the
window once, on the house.

Open: on a face with a window that reaches over a ridge, hip or valley and a
chimney, an opening or a dormer anywhere on the face, the list gives that
object's row what is left of the face's deduction after the whole windows: too
little by the part of the window off the face, and without a length. On a 10 x
8 m hip roof at 35 degrees without overhang, with a window of 0.78 x 1.18 m at
(5, 3.6) and a chimney over (4, 1) to (4.8, 1.8), the chimney's row is 0.242 m²
and the roof 96.500 m², by the port 0.781 m² and 95.960 m². The port deducts a
window whole also beyond its face; doing so here would take a mistyped window
off the roof beyond the face it lies on (`GEO-005`, decided 2026-12-14).

- Status: enforced
- Kind: invariant
- Source: `AGENTS.md` (MCP parity, no roof math in TypeScript); owner decision 2026-12-22 (Jakub: the list export stays unchanged and books a roof window's whole size)
- Oracle: `crates/tectora-core/tests/calc_consistency.rs::example_roofs_show_the_same_figures_everywhere`
- Oracle: `crates/tectora-core/tests/calc_consistency.rs::generated_roofs_show_the_same_figures_everywhere`
- Oracle: `crates/tectora-core/tests/own_list.rs::a_window_partly_in_a_chimney_is_listed_as_by_the_port`
- Oracle: `crates/tectora-core/tests/own_list.rs::windows_within_a_chimney_or_an_opening_are_listed_as_by_the_port`
- Oracle: `crates/tectora-core/tests/own_list.rs::a_window_partly_under_a_dormer_is_listed_as_by_the_port`
- Oracle: `crates/tectora-core/tests/own_list.rs::a_window_on_a_dormer_is_deducted_where_it_is_drawn`
- Oracle: `crates/tectora-core/tests/own_list.rs::chimneys_and_openings_that_overlap_are_cut_out_once`
- Oracle: `crates/tectora-core/tests/dacad_cases.rs::breakdown_adds_up_for_every_case`
- Oracle: `crates/tectora-core/tests/dacad_cases.rs::displayed_steps_recompute`
- Oracle: `crates/tectora-core/tests/dacad_cases.rs::every_case_adds_up_by_the_port`
- Oracle: `crates/tectora-core/src/breakdown.rs::a_length_on_half_a_centimetre_is_rounded_away_from_zero_whatever_its_noise`
- Oracle: `crates/tectora-core/src/breakdown.rs::a_sum_of_lines_is_rounded_once`

### GEO-010 A suspicious roof is flagged, never silently shown as sound

A roof whose faces leave the outline, overlap, or whose reported area
disagrees with its polygons carries the matching warning
(`OutsideOutline`, `OverlappingFaces`, `AreaMismatch`). A warning that tells
the user something false is a defect as much as a missing one. This is the
rule that makes the `DEV` behaviour acceptable: the result stands, the user
is told.

- Status: partial (single buildings are enforced; `AreaMismatch` is off for
  joined roofs and `hidden_under_neighbour` over-reports: audit 2026-12-13
  MATH-001, MATH-104)
- Kind: invariant
- Source: owner decision 2026-11-02
- Oracle: `crates/tectora-core/tests/invariants.rs::roofs_leaving_their_outline_are_flagged`
- Oracle: `crates/tectora-core/tests/check_cases.rs::hips_outside_the_building`
- Oracle: `crates/tectora-core/tests/check_cases.rs::built_in_examples_are_sound`

### GEO-011 A roof lists its faces wall by wall

The price-sheet list (`GEO-009`) writes the faces in the order the roof
gives them and names each after its building and its wall (`Z1.03`: building
1, wall 3; the walls of the buildings before it are counted on). TERRAN
pastes it into a sheet that reads the rows from the top, so the order is
part of the result, whichever engine made the roof:

1. a building's faces stand in the order of its walls counter-clockwise: a
   building drawn that way from its first wall to its last, one drawn
   clockwise from its last wall to its first (the calculation turns it
   round; the names keep the walls' own numbers);
2. the faces of one wall stand from the eave up: the plane at the eave,
   then the one above each pitch break or half-hip;
3. where the join leaves such a plane in several pieces, they stand along
   the wall counter-clockwise too (the port leaves them one face);
4. after them the faces of the dormers on that building, dormer by dormer
   in the order of the job, each in the order of its chain of walls: first
   cheek, front, last cheek.

Clad gables are listed in the order of the walls too. This is the order of
DACAD's list; every known job has it by the port.

- Status: enforced
- Kind: invariant
- Source: owner decision 2026-12-22 (Jakub: the list export stays unchanged); DACAD's list of TERRAN's L roof (`TERRAN_L_LIST` in `export/mod.rs`) and the order of the faces in DACAD's results on every known job
- Oracle: `crates/tectora-core/tests/face_order.rs::every_known_job_lists_its_faces_wall_by_wall`
- Oracle: `crates/tectora-core/tests/face_order.rs::the_order_follows_the_walls_counter_clockwise`
- Oracle: `crates/tectora-core/tests/face_order.rs::pieces_of_one_plane_stand_along_their_wall`
- Oracle: `crates/tectora-core/tests/face_order.rs::a_dormers_faces_stand_in_the_order_of_its_walls`

## DEP: Tectora's departures from DACAD

### DEP-001 A roof the core calculates is not replaced

This rule and `DEP-002` to `DEP-005` are about the port (`Engine::Port`),
which no longer ships (`DEP-006`).

Tectora calculates another way only where the core stops with a DACAD error,
leaves a centimetre step between two planes that are one, or the core path
fails for a reason of ours (`CORE-004`). Otherwise the core's roof stands,
odd or not, and `GEO-010` warns. `GEO-008` (proposed) would add an exception;
until it is in force there is none.

- Status: enforced
- Kind: decision
- Source: owner decisions 2026-11-02 and 2026-11-14; `.claude/rules/core.md`
- Oracle: `crates/tectora-core/tests/departure_cases.rs::a_cm_turned_t_the_core_calculates_is_not_straightened`
- Oracle: `crates/tectora-core/tests/roof_cases.rs::hipped_l_and_hipped_wing_keep_the_standard_roof`

### DEP-002 A departure is shown only when it is sound and marked

A departed roof is used only when `check::sound` accepts it and it carries
its notice or warning. Otherwise DACAD's error stays: an error is better than
a wrong roof. `sound` is never loosened to let a case through.

- Status: enforced
- Kind: decision
- Source: owner decision 2026-11-14
- Oracle: `crates/tectora-core/tests/departure_cases.rs::five_low_wings_keep_the_core_error`
- Oracle: `crates/tectora-core/tests/departure_cases.rs::a_low_wing_and_a_wing_in_the_house_plane_keep_the_error_or_are_sound`
- Oracle: `crates/tectora-core/tests/roof_cases.rs::a_non_convex_chimney_stays_an_error_on_a_house_with_a_low_wing`

### DEP-003 The departures are a closed list

All of them live in `calc::generate_valid`, `calc::departure`,
`material_split` and `straighten`, but `DEP-007`, which is in the cleaning
of the input (`calc::cleaned`, `flat`); the order they are tried in is the
code's, not restated here:

| departure | when | marked by |
| --- | --- | --- |
| gables lowered | failing buildings have gables above all their eaves | `GablesLowered` |
| dormers left out | each of those dormers alone stops the core | `DormerNotCalculated` |
| planes merged | stepped or coplanar parallel planes (the own core for the same walls: `MODEL-027`) | `MergedPlanes` |
| wing joined | a low wing is a lean-to against the house wall | `WingJoined` |
| sweep engine | nothing above applies; without the building's objects | `NotCalculatedByCore` |
| building left out | one building fails alone; the others keep their roofs | the building's error |
| building or dormer left out by the own core | `DEP-006`, the engine that ships: the own core refuses it; the others keep the own core's roofs | the building's error `not_covered`; `DormerNotCalculated` |
| material split | walls in line roofed as one plane keep their own materials | none: areas and lines unchanged |
| straightening | centimetre-rounded turns of a building the core refuses (the own core for every building: `MODEL-026`) | none: the unturned roof |
| object left out | a chimney's or opening's outline crosses itself (`DEP-007`) | the problem `outline_crosses` |

A new departure needs a rule here and Jakub's or Fable's dated decision.

- Status: enforced
- Kind: decision
- Source: owner decisions 2026-11-14, 2026-11-21, 2026-11-29
- Oracle: `crates/tectora-core/tests/departure_cases.rs`
- Oracle: `crates/tectora-core/tests/material_split.rs::walls_in_line_with_two_materials_split_the_plane_per_wall`
- Oracle: `crates/tectora-core/tests/result_report.rs::a_building_the_core_fails_on_alone_leaves_the_others_their_roofs`

### DEP-004 A departed roof does not depend on where the building stands

The departures' fixed cases (stepped planes, low wings, the T house) give
the same roof moved and turned. This is narrower than a rule for every
building: the core a departure runs on keeps `DEV-010`.

- Status: enforced
- Kind: metamorphic
- Source: first principles; plan `core-leftovers`
- Oracle: `crates/tectora-core/tests/departure_cases.rs::a_departed_roof_does_not_depend_on_where_the_building_stands`
- Oracle: `crates/tectora-core/tests/departure_cases.rs::a_stepped_roof_is_merged_wherever_the_building_stands`
- Oracle: `crates/tectora-core/tests/departure_cases.rs::turned_buildings_with_two_low_wings_get_the_same_roof`

### DEP-005 The ways tried share one budget of core runs

Trying departures never multiplies the calculation time without bound.

The runs `DEP-006` adds are the own core's and take none of this budget,
which counts the runs of the port's core. They have no budget of their own:
all of them count their steps against the one bound of the calculation
(`INP-004`, `work::LIMIT`), so a job over it ends with `too_complex` in
whichever run reaches it, and no run starts anew with a bound of its own.

- Status: partial (the budget is per building, not per joined group: audit
  2026-12-13 HUNT-303)
- Kind: invariant
- Source: Fable decision, plan `core-leftovers`
- Oracle: `crates/tectora-core/tests/departure_cases.rs::the_ways_tried_for_one_building_share_one_budget_of_core_runs`
- Oracle: `crates/tectora-core/tests/own_left_out.rs::leaving_a_building_out_counts_every_run_against_one_bound`

### DEP-006 By the own core, what it refuses is named and nothing else calculates it

With the own core as the engine (`calc::Engine::Own`) every pitched roof is
the own core's. What it refuses (`MODEL-015`) or stops on is never handed to
another calculation. It is the engine that ships (`calc::DEFAULT_ENGINE`);
`Engine::Port` is reached only by tests and tools, as the second opinion.

**A building.** A building the own core refuses or stops on standing alone,
without any object, has no roof. It carries an error of the kind
`not_covered` with a `reason`, one of a closed list:

| reason | what is refused |
| --- | --- |
| `overhang` | the overhang of a higher eave over a lower roof has no single solution (`MODEL-017`, the nine refusals by name) |
| `lean` | a wall leans outward past its eave line, or above another building, a dormer, a chimney, an opening or a roof window (`MODEL-023`) |
| `courtyard` | the overhangs close a courtyard (`MODEL-002`) |
| `clad_gable` | another building stands against a clad gable (`MODEL-022`) |
| `no_roof_plane` | no wall carries a roof plane: every wall is an upright gable |
| `open` | the planes never close the roof |
| `input` | the walls are no outline the model takes (they cross, touch elsewhere than at one shared corner (`MODEL-002`), or one has no length or no usable pitch) |
| `too_complex` | the sweep ran out of its event budget |
| `internal` | the calculation contradicts itself, leaves the finite range or fails its own check (`MODEL-014`) |

The error's `edges` name the walls at fault where they are known: the
leaning walls of a `lean`, the clad gable of a `clad_gable`. For the other
reasons the kernel names none. Its `message` is a technical English text for
the log, never shown.

**The other buildings.** Every other building keeps its roof, calculated and
joined as if the left-out one were not there. Every chimney, opening and
window stays in the job; one that stands only over a left-out building is
not judged. Buildings apart from each other (the boxes round what each
covers in plan, walls, roof and dormers, are more than 1 cm apart) are
calculated apart, so a refusal on one never reaches the other. Of buildings
that touch and are refused only together, those at fault are left out where
they are known (the building with the leaning wall or the clad gable), else
all of that group. With two or more buildings the error's `parts` names
every building left out for the same reason.

**A dormer.** A dormer the own core refuses is left out with the warning
`dormer_not_calculated` on its building, under its number in the job, and
the building keeps its roof with the other dormers. Refused is a dormer
without which the roof comes out: the dormers are taken in the order of the
job, first those of each building on it alone, and one that cannot be added
to those before it is left out. Leaving out a dormer comes before leaving
out a building: a building that has a roof without its dormers is never
left out for one of them.

A dormer belongs to the building whose wall it names (`MODEL-020`); where it
names none, to the building whose wall outline has the point just behind the
middle of its front (`HOST_PROBE`), and of several such buildings, or of all
where none has it, to the one nearest to the start of its first wall. A
dormer of a left-out building is left out with it, is never built on a kept
one it stands over, and has no finding of its own: its building's error
stands for it (math review own-core-65, GAP-2).

**What waits.** Export, an offer and the stored result stay blocked while a
building has an error, and no figure of the job is shown as if it were
whole. The wall area is measured under the own core's roofs, and there is
none while a building has no roof.

- Status: enforced
- Kind: decision
- Source: owner instruction 2026-12-22 (the own core replaces the port); Fable decisions 2026-12-22 (`own-core-switch` F2, F7; a building left out alone); ADR-0014 (proposed)
- Oracle: `crates/tectora-core/tests/engine_choice.rs::the_own_core_is_the_default_and_the_port_does_not_name_itself`
- Oracle: `crates/tectora-core/tests/own_refusals.rs::a_refused_building_carries_the_own_cores_reason`
- Oracle: `crates/tectora-core/tests/own_refusals.rs::a_refused_dormer_is_left_out_and_its_building_keeps_its_roof`
- Oracle: `crates/tectora-core/tests/own_refusals.rs::a_leaning_building_is_left_out_and_the_one_it_leans_over_keeps_its_roof`
- Oracle: `crates/tectora-core/tests/own_refusals.rs::no_job_is_calculated_by_the_port_when_the_own_core_is_asked`
- Oracle: `crates/tectora-core/tests/own_left_out.rs::a_box_of_four_gables_is_left_out_and_the_other_building_keeps_the_own_roof`
- Oracle: `crates/tectora-core/tests/own_left_out.rs::a_left_out_building_that_touches_or_overlaps_a_kept_one_leaves_it_as_if_absent`
- Oracle: `crates/tectora-core/tests/own_left_out.rs::a_dormer_of_a_left_out_building_is_left_out_with_it`
- Oracle: `crates/tectora-core/tests/own_left_out.rs::of_three_buildings_with_one_left_out_the_other_two_stay_joined_with_each_other`
- Oracle: `crates/tectora-core/tests/own_left_out.rs::the_port_leaves_out_the_box_of_four_gables_as_before`

### DEP-007 An object whose outline crosses itself is not handed to the port

A chimney or roof opening whose outline crosses itself encloses no one area
(`MODEL-019`). The port stops on some of them, and the job then has no roof,
and on others takes nothing off without a word. Tectora leaves such an
object out above the port, on a pitched and on a flat roof, and calculates
the roof without it. It is marked by the job's problem `outline_crosses`,
which names it. The port itself is unchanged, and so is its refusal of an
outline with inward corners that does not cross itself.

- Status: enforced
- Kind: decision
- Source: orchestrator decision 2026-12-22 (review own-core-76)
- Oracle: `crates/tectora-core/tests/roof_cases.rs::a_chimney_whose_outline_crosses_itself_is_named_and_cut_out_of_nothing`
