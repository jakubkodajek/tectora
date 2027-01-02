# Roof rules

Precedence and the rule format are in [`README.md`](README.md). Test paths are
relative to the repository root.

## CORE: the port of DACAD's core (removed) and what stays

The port (`dcore/`, `modell/`, `coresol/` in `crates/tectora-core/src`) was
removed (ADR-0015). Its rules keep their headings; what it gave on a set of
jobs is kept as records in `tests/fixtures/port_frozen`.

### CORE-001 The port's output equals DACAD's

Held for the port. A roof is now what the `MODEL` rules say; DACAD's own
results stay the second opinion on it (`MODEL-016`).

- Status: retired (by `MODEL-016`)

### CORE-002 The port keeps DACAD's arithmetic

Held for the port. The tolerances of Tectora's core are `MODEL-013`.

- Status: retired (by `MODEL-013`)

### CORE-003 A DACAD fixture changes only by the owner's decision

An expected output under `tests/fixtures` that comes from DACAD is never
edited, deleted, ignored or loosened without Jakub's decision written in the
PR.

- Status: process
- Kind: decision
- Source: `AGENTS.md` working rule 4

### CORE-004 DACAD's errors stay DACAD's errors

Held for the port. What Tectora's core refuses is named by `DEP-006`.

- Status: retired (by `DEP-006`)

### CORE-005 No input panics, hangs or returns a non-finite number

Any project that passes the limits (`INP-001`) gives a result or an error in
bounded time (`INP-004`). Every number in a result is finite.

- Status: enforced
- Kind: invariant
- Source: `AGENTS.md` rules; lessons 2026-11-02 and 2026-11-10
- Oracle: `crates/tectora-core/tests/properties.rs::never_panics_and_stays_finite`
- Oracle: `crates/tectora-core/tests/properties.rs::degenerate_input_never_panics`
- Oracle: `crates/tectora-core/tests/invariants.rs::polygon_soup_never_panics`
- Oracle: `crates/tectora-core/tests/invariants.rs::mutated_project_json_never_panics`
- Oracle: `crates/tectora-core/tests/work_bound.rs::buildings_stacked_on_each_other_stop_at_the_bound_instead_of_running_for_minutes`

## GEO: what a calculated roof must satisfy

These hold for every result the user sees. Lengths compare to 1 mm, areas to 0.01 m², unless the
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
`MODEL-002` and `MODEL-017`.

- Status: enforced
- Kind: invariant
- Source: first principles; `docs/core-verification.md`
- Oracle: `crates/tectora-core/tests/invariants.rs::convex_roof_is_lower_envelope`

### GEO-003 One pitch: area is the plan area over the cosine

On an outline of right angles with one eave height, one pitch of 20° to 65°
and one overhang. DACAD's core does not keep it outside that domain
(`DEV-011`); Tectora's does.

- Status: enforced
- Kind: closed-form
- Source: closed form
- Oracle: `crates/tectora-core/tests/invariants.rs::one_pitch_area_is_plan_over_cos`
- Oracle: `crates/tectora-core/tests/deviation_cases.rs::hips_do_not_cross_on_a_long_narrow_roof_at_low_pitch`

### GEO-004 Faces are planar, lie at their pitch and tile the eave outline

Each face lies in its wall's plane, its area is its 3D polygon's area, the
faces cover the eave outline once, every face side is on a roof line and
every roof line on a face side.

- Status: enforced
- Kind: invariant
- Source: first principles
- Oracle: `crates/tectora-core/tests/properties.rs::faces_lie_in_their_edge_planes`
- Oracle: `crates/tectora-core/tests/invariants.rs::mixed_roof_structure`
- Oracle: `crates/tectora-core/tests/roof_cases.rs::a_doubled_face_fails_the_structure_check`

### GEO-005 A negative face area always carries its warning

A face whose deductions exceed it carries `CutExceedsFace`. Whether a
deduction may exceed its face at all, and whether a negative building total
may be shown as a complete result, is not decided (`OPEN-007`). A window deducts only what of it lies on its face, or on
the faces of a dormer (`MODEL-019`), and no more than the face has beside its
other cuts, on a house as on a dormer: no window takes a face below zero. What
is beyond that is not taken off. The face carries the same warning where its
windows, each at its whole `width x height` (one on a dormer less what other
faces than the one it is booked on lose to it), are larger than what the face has beside its other cuts, by the area by which they
are, and the warning names the largest of those windows, the first in the job of equal
ones; the price-sheet list
books it whole (`GEO-009`). Such a window is a typing error, or lies on a dormer
much flatter than its house, where its size is more than the dormer's roof under
it: on a house of 55 degrees a shed dormer of 10 degrees, 1.2 m wide from (4, 1), its
eave at 6 m, has 1.530 m² and a window of 1.0 x 1.6 m on it takes those, not 1.6;
the warning says 0.070.

On a plane split between two coverings (`DEP-003`) a window is taken off the
part it is booked on, all that the plane loses to it, also where it reaches
over the cut, so that each covering has the area the price-sheet list gives it
(`GEO-009`), unless that part has less area than the window (below). That is
the part its corner lies on; where the corner lies on the
cut, the part that holds most of the window. No part loses more than it has:
only what that part does not have comes off the others, first off those the
window lies on, and the part carries the warning, measured by itself. A window
past the plane does not keep it in one covering. On a gable house of 10 x 8 m
at 45 degrees with overhangs of 0.5 m, its front half tiles, half sheet metal,
a window of 1 x 2 m from (2, 3) over the ridge takes `√2` = 1.414 m² off the
tiles (33.588 m²) and nothing off the sheet metal (35.002 m²); one of 1 x 1 m
from (4.5, 1), half over each, takes its 1 m² off the tiles: 104.005 m² of
tiles on the roof and 35.002 m² of sheet metal, in the results and in the list.

With its foot on the ridge or the top edge of the roof (a shed's or a
lean-to's), within the kernel's point tolerance (`MODEL-013`), a window lies on no face: it has no cut and no row in the price-sheet list, and
the warning `window_past_face` tells it.

The result does not depend on the order of the job's windows (where two of them
want more than a part has, the first in the job is taken first): every window is
followed by its number in the job, never found again by its size or where it
lies, and one on a dormer's own roof over the split plane stays booked on the
dormer. On a gable house of 12 x 8 m at 40 degrees with overhangs of 0.5 m, the
front tiles up to x = 6 and sheet metal beyond, a shed dormer from (2, 0.8) to
(4, 0.8) with a window of 0.8 x 1 m, and one of the same size from (8.5, 0.5)
on the sheet metal: the front sheet metal is 37.383 m² and the tiles, which
only the dormer cuts, 33.616 m², whichever of the two windows stands first
(issue #126). A warning about a window names that window for the same reason.

Where the part a window is booked on has less area than the window, the window
takes that part down to nothing and the rest off the neighbouring part of the
same plane, so the roof's total stays right. The list books the window whole on
its part, so there the list is short of the roof by what spills over
(`GEO-009`), and the warning tells the user. With the same house cut at x = 0.3,
tiles then sheet metal, a window of 3 x 3 m from (-0.4, 0.5) is booked on a
strip of 5.091 m²: the tiles are 70.004 m², the sheet metal 61.004 m², the roof
131.007 m², and the warning says 3.909.

- Status: enforced
- Kind: invariant
- Source: first principles; on a split plane the owner's decision 2026-12-22 (Jakub: the list books a window whole and stays unchanged) and the orchestrator's 2026-12-29 (a window is taken from the covering it is booked on)
- Oracle: `crates/tectora-core/tests/properties.rs::a_negative_face_area_always_carries_cut_exceeds_face`
- Oracle: `crates/tectora-core/tests/check_cases.rs::a_window_larger_than_its_face_is_reported`
- Oracle: `crates/tectora-core/tests/own_list.rs::a_window_takes_no_more_than_its_face_has`
- Oracle: `crates/tectora-core/tests/special_roofs.rs::a_window_takes_off_a_flat_roof_what_lies_on_it`
- Oracle: `crates/tectora-core/tests/own_list.rs::a_window_that_two_slopes_hold_is_not_too_large`
- Oracle: `crates/tectora-core/tests/own_joined.rs::a_face_overcut_by_a_window_in_a_chimney_has_one_warning`
- Oracle: `crates/tectora-core/tests/check_cases.rs::windows_larger_than_their_face_by_the_own_core_name_the_largest`
- Oracle: `crates/tectora-core/tests/check_cases.rs::a_window_over_two_faces_of_one_plane_is_measured_by_its_own_face`
- Oracle: `crates/tectora-core/tests/material_split.rs::a_window_over_the_ridge_takes_what_lies_on_its_own_strip`
- Oracle: `crates/tectora-core/tests/material_split.rs::a_window_larger_than_the_plane_leaves_the_plane_split`
- Oracle: `crates/tectora-core/tests/material_split.rs::windows_over_each_other_take_no_strip_below_zero`
- Oracle: `crates/tectora-core/tests/material_split.rs::a_window_larger_than_its_strip_leaves_the_list_short_of_the_roof`
- Oracle: `crates/tectora-core/tests/material_split.rs::a_window_across_the_cut_is_taken_off_the_strip_it_is_booked_on`
- Oracle: `crates/tectora-core/src/material_split.rs::a_window_booked_beside_the_split_plane_keeps_what_the_plane_is_short_of`
- Oracle: `crates/tectora-core/tests/material_split.rs::a_window_on_a_split_plane_is_not_taken_for_one_of_its_size_on_a_dormer`
- Oracle: `crates/tectora-core/tests/material_split.rs::the_order_of_the_windows_changes_no_figure`
- Oracle: `crates/tectora-core/tests/material_split.rs::a_window_a_hair_under_the_ridge_is_booked_on_the_part_under_its_corner`
- Oracle: `crates/tectora-core/tests/material_split.rs::a_window_with_its_foot_on_the_ridge_leaves_the_plane_split_and_is_told`
- Oracle: `crates/tectora-core/tests/special_roofs.rs::a_window_on_the_top_edge_of_a_lean_to_lies_on_no_face`
- Oracle: `crates/tectora-core/tests/material_split.rs::a_window_without_a_size_before_the_others_changes_no_figure`
- Oracle: `crates/tectora-core/tests/own_list.rs::the_window_too_large_for_a_dormer_is_named_whatever_stands_before_it`
- Oracle: `crates/tectora-core/src/calc/tests.rs::a_window_cut_names_its_window_by_its_number_in_the_job`
- Oracle: `crates/tectora-core/src/own/tests.rs::a_window_too_large_for_the_second_room_is_told_of_its_own_face`

### GEO-006 Objects only remove area

A chimney, roof window or opening never raises the roof area, and stays
deducted.

- Status: enforced
- Kind: invariant
- Source: first principles
- Oracle: `crates/tectora-core/tests/properties.rs::openings_only_remove_area`
- Oracle: `crates/tectora-core/tests/calc_consistency.rs::chimneys_stay_deducted_when_the_sweep_joins_faces_of_one_plane`

### GEO-007 One building: the drawing direction does not matter

The same outline drawn clockwise or counter-clockwise gives the same roof.
Moving, turning or mirroring it, or starting at another corner, is
`MODEL-012`.

- Status: enforced
- Kind: metamorphic
- Source: first principles
- Oracle: `crates/tectora-core/tests/properties.rs::orientation_does_not_matter`
- Oracle: `crates/tectora-core/tests/roof_cases.rs::the_t_house_turned_gives_the_same_roof`

### GEO-008 A whole job: the figures do not depend on where it lies

Proposed. Moving a job, turning it by a quarter turn, mirroring it or
listing its buildings in another order changes no area and no line total
beyond a stated tolerance. DACAD's own core and join did not keep this
(`DEV-010`; audit 2026-12-13 MATH-101 to MATH-103: a joined building's area
of 131.62 to 134.71 m² over four quarter turns). For Tectora's core
`MODEL-012` says it, with its tolerance and its domain; whether anything of
this rule is left beside it is the owner's to decide.

- Status: proposed
- Kind: metamorphic
- Source: owner statement 2026-12-13 (`memory/decisions.md`); needs the
  owner's decision on the points above

### GEO-009 Totals are sums and every surface shows the same figures

A job total is the sum of its buildings, a building of its faces; rounding
happens once, at the end. The app, the CLI, the MCP tools, the export and the
calculation breakdown report the same numbers from the core; no roof figure
is computed in TypeScript. The lines summed are the counted ones
(`PROD-013`). The areas by pitch have no row for a tier of a tower that
has no area.

A line length is rounded to the centimetre half away from zero, as the
decimal number it is: one that is on half a centimetre but for the noise of
the calculation (1e-9 of it) is on it. 3.495 m is 3.50 m in the totals by line code, in the sums the result panel
prints (a job's and a building's) and in every step of the breakdown: ridges
of 3.86 m and 5.395 m are 9.26 m everywhere (decided 2026-12-23; on `M3_0019` verges of 3.495 m and 12.695 m were
shown as 3.49 and 12.69 beside steps that gave 3.50 and 12.70). A total is
the sum of its lengths as calculated and is put on half a centimetre so only
once, as a whole; the breakdown shows the same total and each length by itself
(math review own-core-87, MATH-005: 1.505 m less 1.8 nm in two lines was 1.50
in the results and 1.51 in the breakdown). The tiles' line rows on a roof of
several coverings (`PROD-007`) are sums of the exact lengths too, not of the
price list's, which are printed to five decimals first (hunt 2026-12-31,
MATH-01: the tiles' ridge was 3.49 m beside 3.50 m of sheet metal).

An area shown with two decimals is settled the same way: one on half a
hundredth of a square metre but for the noise of the calculation (1e-9 of it)
is on it and is rounded away from zero, in the roof area, the areas by covering
and by pitch, the areas of the breakdown and the stored result, the area of
each face, tower tier, flat top and opening in the results, on the plan, in the
dialogs and over MCP, each once, as a whole (hunt 2026-12-31, MATH-03: a flat
roof of 3.5 x 4.33 m was 15.16 m² and, moved by 3.3 and 7.1 m, 15.15; an
offer's stored result was told as changed by the move). An area further from
the half than that stays as calculated; further than about 10 km from the
drawing's origin the coordinates themselves are coarser than the bound. An area
over 100,000 m² is left as calculated: there the noise bound would reach areas
on no half. The text list prints areas to three decimals and is not touched by
this.

One exception, decided: the price-sheet list export books a roof window at
its whole size, width x height, on the face it lies on, also where the
window lies partly off that face. The roof
deducts only what lies on the face (`MODEL-019`), so the sum of the
list's faces may be less than the roof area by the part of the windows off
their faces (seed 2 of the generated roofs: a window of 0.9204 m² that
deducts 0.3023 m², the list 141.787 m² against 142.405 m²). The export is
not changed for it. Nor for a window that is larger than what its face has
(`GEO-005`): the roof is larger than the list by what the
face is short of, 0.070 m² for the shed dormer there. In both cases a chimney's row
on that face is that much short (below).

The same on a plane split between two coverings, where the window is larger
than the part it is booked on (`GEO-005`): the list books it whole on that
part, whose rows may then add up to less than nothing, and the neighbouring
part carries what spills over as a cut row without a name. The list is short of
the roof by the spill, and the warning `CutExceedsFace` tells the user. In the
example of `GEO-005` the tiles' strip has the rows `Z1.01` 5.091 and `Z1.01/1`
-9.000 m²; the list has 66.095 m² of tiles and 61.004 m² of sheet metal,
127.099 m² in all, 3.909 m² less than the roof.

A window that lies in a chimney or an opening, partly or as a whole, or runs
under a dormer is deducted there once more (`MODEL-019`), so
the chimney's or the dormer's row is its own cut and the list of such a stored
job is byte for byte the one the port gave (`port_frozen/lists.json`; DACAD's run P3a: 0.78 m² for the chimney,
0.92 m² for the window, the roof 95.96 m² in the list and in the results;
what is built is 96.05 m²).

Chimneys that overlap, or a chimney and an opening, are cut out once, as they
are built (`MODEL-019`); the port took each off by itself. So the
list of such a job stored before the change, which carries the warning
`objects_overlap`, is another one now: on a 10 x 8 m hip roof at 35 degrees two chimneys of 1 m² at (4, 1)
and (4.5, 1), or a chimney and an opening there, leave `78.5/cos 35` = 95.831 m²,
by the port it was `78/cos 35` = 95.220 m²; the same chimney entered twice leaves
`79/cos 35` = 96.441 m², by the port 95.220 m².

A window on a dormer's own roof, its overhang included, is booked on the dormer's
face, the port booked
it on the face of the house under it. The totals are the same, the rows of the
list are not: on a 12 x 8 m gable house at 35 degrees (overhang 0.5 m) with a
gable dormer from (4, 1) to (6.4, 1), a window of 0.5 x 0.5 m at (4.1, 1.8) is
`Fenster2.01/1` and the row `Z2.01/1`, by the port `Fenster1.01/1` and
`Z1.01/2`; the roof is 142.276 m² by both.

Open: a window taken off two faces, as over a dormer's ridge or hip (or off two
roofs, `MODEL-019`), is booked whole on one of them, and the other's share, deducted
there, is listed as a cut of that face, so the list is less than the roof by that
share: with a window of 0.3 x 0.4 m
over the ridge of the dormer in `MODEL-019`, 0.04 m². The port's list had the
window once, on the house.

Open: on a face with a window that reaches over a ridge, hip or valley and a
chimney, an opening or a dormer anywhere on the face, the list gives that
object's row what is left of the face's deduction after the whole windows: too
little by the part of the window off the face, and without a length. On a 10 x
8 m hip roof at 35 degrees without overhang, with a window of 0.78 x 1.18 m at
(5, 3.6) and a chimney over (4, 1) to (4.8, 1.8), the chimney's row is 0.242 m²
and the roof 96.500 m², by the port 0.781 m² and 95.960 m². The port deducted a
window whole also beyond its face; doing so here would take a mistyped window
off the roof beyond the face it lies on (`GEO-005`, decided 2026-12-14). On a
flat roof the other objects' rows are their own whatever a window takes, so its
list is the one it was before a window was cut to the roof there (decided
2026-12-29).

- Status: enforced
- Kind: invariant
- Source: `AGENTS.md` (MCP parity, no roof math in TypeScript); owner decision 2026-12-22 (Jakub: the list export stays unchanged and books a roof window's whole size); orchestrator decision 2027-01-02 (hunt whole-objects, EXP-TOW-03: no row for a tier without area)
- Oracle: `crates/tectora-core/tests/tower/lines.rs::a_tier_of_no_size_gives_no_row_by_pitch`
- Oracle: `crates/tectora-core/tests/calc_consistency.rs::example_roofs_show_the_same_figures_everywhere`
- Oracle: `crates/tectora-core/tests/calc_consistency.rs::generated_roofs_show_the_same_figures_everywhere`
- Oracle: `crates/tectora-core/tests/own_list.rs::a_window_partly_in_a_chimney_is_listed_as_by_the_port`
- Oracle: `crates/tectora-core/tests/material_split.rs::a_window_larger_than_its_strip_leaves_the_list_short_of_the_roof`
- Oracle: `crates/tectora-core/tests/special_roofs.rs::the_list_of_a_flat_roof_books_a_window_whole_and_the_chimney_as_it_is`
- Oracle: `crates/tectora-core/tests/own_list.rs::windows_within_a_chimney_or_an_opening_are_listed_as_by_the_port`
- Oracle: `crates/tectora-core/tests/own_list.rs::a_window_partly_under_a_dormer_is_listed_as_by_the_port`
- Oracle: `crates/tectora-core/tests/own_list.rs::a_window_on_a_dormer_is_deducted_where_it_is_drawn`
- Oracle: `crates/tectora-core/tests/own_list.rs::chimneys_and_openings_that_overlap_are_cut_out_once`
- Oracle: `crates/tectora-core/tests/material_split.rs::a_window_across_the_cut_is_listed_as_in_the_results`
- Oracle: `crates/tectora-core/tests/dacad_cases.rs::breakdown_adds_up_for_every_case`
- Oracle: `crates/tectora-core/tests/dacad_cases.rs::displayed_steps_recompute`
- Oracle: `crates/tectora-core/src/breakdown.rs::a_length_on_half_a_centimetre_is_rounded_away_from_zero_whatever_its_noise`
- Oracle: `crates/tectora-core/src/breakdown.rs::a_sum_of_lines_is_rounded_once`
- Oracle: `crates/tectora-core/tests/settled_figures.rs::the_tiles_line_rows_are_rounded_as_every_other_row`
- Oracle: `crates/tectora-core/tests/settled_figures.rs::the_tiles_rows_of_houses_on_a_5_mm_grid_are_the_closed_forms`
- Oracle: `crates/tectora-mcp/src/tests/towers_and_arcs.rs::calc_rounds_the_tiles_line_rows_as_the_others`
- Oracle: `crates/tectora-core/tests/settled_figures.rs::an_area_on_half_a_hundredth_is_rounded_up_in_every_position`
- Oracle: `crates/tectora-core/tests/settled_figures.rs::a_moved_pyramid_keeps_its_stored_areas`
- Oracle: `crates/tectora-core/tests/settled_figures.rs::a_face_with_a_chimney_adds_up_to_its_half_hundredth`
- Oracle: `crates/tectora-core/tests/settled_figures.rs::an_area_beside_a_half_is_not_moved`
- Oracle: `crates/tectora-core/src/quantities.rs::an_area_past_the_noise_bounds_reach_is_left_alone`
- Oracle: `crates/tectora-core/src/quantities.rs::an_area_is_settled_within_the_noise_bound_and_no_further`
- Oracle: `crates/tectora-core/tests/settled_figures.rs::the_plan_and_the_dialogs_show_the_area_of_the_results`
- Oracle: `crates/tectora-core/tests/settled_figures.rs::an_opening_on_half_a_hundredth_is_rounded_up_in_every_position`
- Oracle: `crates/tectora-mcp/src/tests/towers_and_arcs.rs::calc_gives_an_area_on_half_a_hundredth_as_the_app`

### GEO-010 A suspicious roof is flagged, never silently shown as sound

A roof whose faces leave the outline, overlap, or whose reported area
disagrees with its polygons carries the matching warning
(`OutsideOutline`, `OverlappingFaces`, `AreaMismatch`). A warning that tells
the user something false is a defect as much as a missing one. This is the
rule for what the core's own check (`MODEL-014`) lets through.

`doubled_line` tells what is counted twice: two roof lines of joined roofs
that run beside each other, up to 2.5 cm apart, for more than 5 cm. Two lines
that meet at an angle (from a sine of 0.1, about 6 degrees) are two lines,
however near they are at the size of a small box: a valley and the hip beside
it. It is the same whichever building stands first in the job and however a line
is cut into pieces: whole lines are compared, the pieces of one code on one
straight line between the same two planes being one line where each goes on from
the one before it (one lying over another is its double), and the angle is that
between the whole lines; the length told is that of their pieces beside each
other. A line between two roofs is booked to one of them by the order of the
buildings, so the warning is told on the buildings whose faces the two lines
bound or lie in. Where the core itself gives another roof in another order (a
line more, or a longer one), the warning follows the roof there is.

- Status: partial (single buildings are enforced; `AreaMismatch` is off for
  joined roofs and `hidden_under_neighbour` over-reports: audit 2026-12-13
  MATH-001, MATH-104)
- Kind: invariant
- Source: owner decision 2026-11-02; orchestrator decision 2026-12-31 (`doubled_line` in any order of the buildings and of whole lines, CORE-MATH-R1-05)
- Oracle: `crates/tectora-core/tests/invariants.rs::roofs_leaving_their_outline_are_flagged`
- Oracle: `crates/tectora-core/tests/check_doctored.rs::a_corner_outside_the_eave_outline_is_named_with_its_distance`
- Oracle: `crates/tectora-core/tests/check_doctored.rs::a_face_given_twice_is_named_with_the_plan_it_doubles`
- Oracle: `crates/tectora-core/tests/check_doctored.rs::an_area_that_is_not_the_faces_is_named_with_its_share`
- Oracle: `crates/tectora-core/tests/check_doctored.rs::a_line_lying_on_another_line_is_named_with_its_length`
- Oracle: `crates/tectora-core/tests/check_doctored.rs::a_line_two_buildings_both_report_is_named_on_both`
- Oracle: `crates/tectora-core/tests/doubled_line_order.rs::a_box_in_a_house_counts_no_line_twice_whichever_is_listed_first`
- Oracle: `crates/tectora-core/tests/doubled_line_order.rs::the_order_of_the_buildings_changes_no_doubled_line`
- Oracle: `crates/tectora-core/tests/doubled_line_order.rs::a_valley_cut_into_pieces_doubles_no_line`
- Oracle: `crates/tectora-core/tests/doubled_line_order.rs::a_doubled_line_within_a_face_is_told_on_that_building_in_any_order`
- Oracle: `crates/tectora-core/tests/doubled_line_order.rs::a_line_beside_another_is_told_in_any_order`
- Oracle: `crates/tectora-core/tests/doubled_line_order.rs::the_order_changes_no_doubled_line_of_a_turned_box`
- Oracle: `crates/tectora-core/tests/check_doctored.rs::plan_without_a_roof_is_named_with_its_area`
- Oracle: `crates/tectora-core/tests/check_doctored.rs::roof_under_the_neighbours_roof_is_named_with_its_area`
- Oracle: `crates/tectora-core/tests/check_doctored.rs::a_line_total_below_zero_is_named_with_its_code`
- Oracle: `crates/tectora-core/tests/check_doctored.rs::a_sound_roof_is_not_warned_about`
- Oracle: `crates/tectora-core/tests/check_cases.rs::the_faulty_roofs_are_sound_by_the_own_core`
- Oracle: `crates/tectora-core/tests/check_cases.rs::built_in_examples_are_sound`

### GEO-011 A roof lists its faces wall by wall

The price-sheet list (`GEO-009`) writes the faces in the order the roof
gives them and names each after its building and its wall (`Z1.03`: building
1, wall 3; the walls of the buildings before it are counted on). TERRAN
pastes it into a sheet that reads the rows from the top, so the order is
part of the result:

1. a building's faces stand in the order of its walls counter-clockwise: a
   building drawn that way from its first wall to its last, one drawn
   clockwise from its last wall to its first (the calculation turns it
   round; the names keep the walls' own numbers);
2. the faces of one wall stand from the eave up: the plane at the eave,
   then the one above each pitch break or half-hip;
3. where the join leaves such a plane in several pieces, they stand along
   the wall counter-clockwise too;
4. after them the faces of the dormers on that building, dormer by dormer
   in the order of the job, each in the order of its chain of walls: first
   cheek, front, last cheek.

The faces a plane over walls in line with different coverings is split into
(`DEP-003`) are faces of their own walls and stand where those do.

Clad gables are listed in the order of the walls too. This is the order of
DACAD's list; every known job had it by the port.

- Status: enforced
- Kind: invariant
- Source: owner decision 2026-12-22 (Jakub: the list export stays unchanged); DACAD's list of TERRAN's L roof (`TERRAN_L_LIST` in `export/mod.rs`) and the order of the faces in DACAD's results on every known job
- Oracle: `crates/tectora-core/tests/face_order.rs::every_known_job_lists_its_faces_wall_by_wall`
- Oracle: `crates/tectora-core/tests/face_order.rs::the_order_follows_the_walls_counter_clockwise`
- Oracle: `crates/tectora-core/tests/face_order.rs::pieces_of_one_plane_stand_along_their_wall`
- Oracle: `crates/tectora-core/tests/face_order.rs::a_dormers_faces_stand_in_the_order_of_its_walls`
- Oracle: `crates/tectora-core/tests/face_order.rs::a_plane_of_two_coverings_is_listed_wall_by_wall`
- Oracle: `crates/tectora-core/tests/face_order.rs::a_split_plane_with_a_pitch_break_is_listed_wall_by_wall`
- Oracle: `crates/tectora-core/tests/face_order.rs::a_dormers_faces_stand_after_a_split_plane`

### GEO-012 A hand-drawn line lies on the roof it is drawn on

An end of a hand-drawn line given by a plan point, by a click in the editor
or as `[x, y]` over MCP, lies

1. on the roof corner within 25 cm of it (an end of a calculated line, a
   corner of a face),
2. else on the calculated roof under it, where roofs lie over each other on the
   highest,
3. else on the roof edge (eave, verge) within 25 cm of it, along its whole
   length and however the house is turned: the end moves onto the edge,
4. and at height 0 only farther from every roof.

The two ends together come before the four steps: a line whose two ends both
lie along one calculated line, a roof's or a tower's, lies on that line,
whatever roof is above or under it: the abutment of a low wing under the
overhang of the house, the eave of a tower over the roof. So a level line
counts its plan length and a sloped one its true length. Along means each end
within 5 cm of it in plan, or within 25 cm for an end clicked on the plan's
grid, and at most 25 cm past its end; of several lines the nearest in plan
counts. Of several in one place (up to 1 cm apart) the one that fits the type
of the drawn line best counts, and of those the higher, as the plan is seen from
above. One end alone on such a line, or a line across it, follows the four
steps. It is the same on a flat roof.

| a line drawn as | fits best | then |
| --- | --- | --- |
| eave `T`, pitch break `c` | a line of its own code | the other one of the two |
| ridge `F`, shed top edge `P` | a line of its own code | the other one of the two |
| valley `K`, horizontal valley `S` | a line of its own code | the other one of the two |
| hip `G` | `G` | none |
| verge `OL`, `OR`, `OS` | a line of its own code | any verge |
| abutment `WV`, `WH`, `WS` | a line of its own code | any abutment |
| `M`, `X` | none: the higher | |

So at a tower without overhang, whose foot and eave are one line in plan, an
abutment lies on the foot and an eave on the eave. In the editor the type is
chosen after the line is drawn: a line that lies on a calculated line then moves
onto the one in the same place that fits its new type better
(`edit::probe::ends_for_code`). A line at other heights stays. Where the line of
its kind bends between the two ends, as the foot of a tower over a ridge does,
the ends lie on that one by the four steps, not on a straight line of another
kind above it.

So a line along 3.5 m of a ridge counts 3.5 m, and one from the eave to the
ridge the length of the rafter: on a gable roof of 40 degrees over 8 m,
`4/cos 40` = 5.222 m. A job too complex to calculate has no roof to lie on:
height 0.

The plan's grid does not take an end off the roof: a click lies on the roof
corner, else on the line of the roof (ridge, hip, valley, eave, verge) within
25 cm of the pointer, before the grid. Farther from every line the grid holds,
but it pulls no click off the roof and none onto it. Two clicks along one
calculated line in plan, the foot or the eave of a tower too and also where it
bends, lie on it: on an end of it within 25 cm, else at the point nearest to the
click, whatever the grid drew. With Alt there is no grid:
the end lies as one given by `[x, y]`, by the four steps and, with the other
end, along a line within 5 cm.

A corner of a hand-drawn face lies where a click lies: on the roof corner or
roof line within 25 cm of it, so a face drawn along an eave and a ridge reaches
both. Each corner is laid by itself, as the plan is seen from above, and the
face keeps only the plan of its corners, so the two ends of a line above do not
bear on it. A corner clicked with Alt follows the four steps. Over MCP too, where the answer
lists the faces it changed (`faces_on_roof`), with two exceptions: a corner the
job already holds stays, and a face the move would fold is kept as given, in the
editor too once it is closed: one that would no longer be a face, that would have
two corners on one point, or less than three quarters or more than twice its plan
area. A strip narrower than the radius folds so along a line of the roof, and past
the end of that line, where only one end of it moves.

A counted line with one end on the roof and the other at height 0, drawn so or
stored before this rule, is told: `line_not_level` with `code` `on_ground`
(`INP-007`). One with a typed length counts that and is not told.

A line keeps its ends when the pitch, the eave or the outline of the roof is
changed afterwards, and so its length. The edit that leaves an end that lay on
the roof more than 5 cm above or under it, still over the roof, tells the line:
`line_off_roof` (`INP-007`). The roofs of dormers and towers count as the roof,
and an end that lay on the roof of a tower is told also where no roof is under
it any more (`beside_roof`). No figure changes; drawn again, the line lies on
the new roof. A line with a typed length counts that and is not told.

A departure from DACAD, which puts an end beside the roof points at height 0
(measured 2026-10-29): 3.5 m of that ridge from its end counted 7.63 m, silently
(`UI-02`). An end given with its height, `[x, y, z]`, and a line stored before
the rule stay as they are.

- Status: enforced
- Kind: decision
- Source: Fable decision 2026-12-26 on the nonsense hunt (UI-02); derived by hand
- Oracle: `crates/tectora-core/tests/manual_line_ends.rs`
- Oracle: `crates/tectora-core/tests/hand_lines.rs`
- Oracle: `crates/tectora-mcp/src/tests/editor_tools.rs::a_line_end_given_in_plan_lies_on_the_roof`
- Oracle: `crates/tectora-mcp/src/tests/editor_tools.rs::a_line_end_a_hair_outside_the_eave_lies_on_it`
- Oracle: `crates/tectora-mcp/src/tests/editor_tools.rs::a_face_given_beside_an_eave_and_a_ridge_reaches_them`
- Oracle: `app/e2e/editor-honest.e2e.ts`

## DEP: Tectora's departures from DACAD

### DEP-001 A roof the core calculates is not replaced

Held for the port, whose stops were the only place for a departure.
Tectora's core has no second calculation (`DEP-006`).

- Status: retired (by `DEP-006`)

### DEP-002 A departure is shown only when it is sound and marked

Held for the port's departures. A roof of Tectora's core that fails its own
check is never returned (`MODEL-014`).

- Status: retired (by `MODEL-014`)

### DEP-003 The departures are a closed list

Where Tectora treats a job otherwise than DACAD does, by a dated decision.
The differences that follow from the model itself are in `MODEL-016`.

| departure | when | marked by |
| --- | --- | --- |
| planes merged | a wing's plane a few centimetres off the house's (`MODEL-027`) | `MergedPlanes` |
| building or dormer left out | Tectora's core refuses it; the others keep their roofs (`DEP-006`) | the building's error `not_covered`; `DormerNotCalculated` |
| material split | walls in line roofed as one plane keep their own materials | none: areas and lines unchanged |
| straightening | centimetre-rounded turns of a building (`MODEL-026`) | none: the unturned roof; `WallsNearLine` where the drawing leaves a doubt |
| roof continues | a gable past which the roof goes on (`PROD-013`); DACAD has no such wall | the wall's `roof_continues`; its verge or shed top edge, and the step between two such walls, in `uncounted_lines` |
| object left out | a chimney's or opening's outline crosses itself (`DEP-007`) | the problem `outline_crosses` |

A new departure needs a rule here and Jakub's or Fable's dated decision. The
departures above the port (gables lowered, a wing joined, the sweep engine)
went with it: its core needed them, Tectora's does not.

- Status: enforced
- Kind: decision
- Source: owner decisions 2026-11-14, 2026-11-21, 2026-11-29, 2026-12-30
- Oracle: `crates/tectora-core/tests/departure_cases.rs`
- Oracle: `crates/tectora-core/tests/roof_continues.rs::a_continuing_gable_loses_its_two_verges_and_nothing_else`
- Oracle: `crates/tectora-core/tests/material_split.rs::walls_in_line_with_two_materials_split_the_plane_per_wall`
- Oracle: `crates/tectora-core/tests/material_split.rs::a_window_across_the_cut_is_taken_off_the_strip_it_is_booked_on`
- Oracle: `crates/tectora-core/tests/material_split.rs::a_window_from_the_cut_on_is_booked_on_the_strip_that_holds_it`
- Oracle: `crates/tectora-core/tests/material_split.rs::a_window_that_lies_on_no_face_leaves_the_plane_split`
- Oracle: `crates/tectora-core/tests/result_report.rs::a_building_the_core_fails_on_alone_leaves_the_others_their_roofs`

### DEP-004 A departed roof does not depend on where the building stands

The fixed cases (stepped planes, low wings, the T house) give the same roof
moved and turned. The rule for every building is `MODEL-012`.

- Status: enforced
- Kind: metamorphic
- Source: first principles
- Oracle: `crates/tectora-core/tests/departure_cases.rs::a_departed_roof_does_not_depend_on_where_the_building_stands`
- Oracle: `crates/tectora-core/tests/departure_cases.rs::a_stepped_roof_is_merged_wherever_the_building_stands`
- Oracle: `crates/tectora-core/tests/departure_cases.rs::turned_buildings_with_two_low_wings_get_the_same_roof`

### DEP-005 The ways tried share one budget of core runs

Held for the port's departures. Every run of Tectora's core counts against
the one bound of the calculation (`INP-004`), the runs of `DEP-006` too.

- Status: retired (by `INP-004`)

### DEP-006 What the core refuses is named and nothing else calculates it

Every pitched roof is made by Tectora's own core. What it refuses
(`MODEL-015`) or stops on is never handed to another calculation: there is
none.

**A building.** A building the core refuses or stops on standing alone,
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
not judged. The object counts of a calculation (`calc`, the Results panel) count
an object as on the roof only where it stands on a calculated face: one over or
nearest to a building without a roof, and every one in a job without a building,
counts as off the roof and is listed so, without a warning. Buildings apart from each other (the boxes round what each
covers in plan, walls, roof and dormers, are more than 1 cm apart) are
calculated apart, so a refusal on one never reaches the other. Of buildings
that touch and are refused only together, those at fault are left out where
they are known (the building with the leaning wall or the clad gable), else
all of that group. With two or more buildings the error's `parts` names
every building left out for the same reason.

**A dormer.** A dormer the core refuses is left out with the warning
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
whole. The wall area is measured under the roofs, and there is
none while a building has no roof.

**The work.** The runs that find what to leave out have no budget of their
own: all of them count their steps against the one bound of the calculation
(`INP-004`, `work::LIMIT`), so a job over it ends with `too_complex` in
whichever run reaches it, and no run starts anew with a bound of its own.

- Status: enforced
- Kind: decision
- Source: owner instruction 2026-12-22 (the own core replaces the port); Fable decisions 2026-12-22 (`own-core-switch` F2, F7; a building left out alone); ADR-0014 (proposed); ADR-0015 (proposed)
- Oracle: `crates/tectora-core/tests/own_pipeline.rs::a_job_the_own_core_refuses_is_named_and_has_no_roof`
- Oracle: `crates/tectora-core/tests/port_frozen.rs::every_fixture_building_the_port_roofed_has_a_roof`
- Oracle: `crates/tectora-core/tests/own_refusals.rs::a_refused_building_carries_the_own_cores_reason`
- Oracle: `crates/tectora-core/tests/own_refusals.rs::a_refused_dormer_is_left_out_and_its_building_keeps_its_roof`
- Oracle: `crates/tectora-core/tests/own_refusals.rs::a_leaning_building_is_left_out_and_the_one_it_leans_over_keeps_its_roof`
- Oracle: `crates/tectora-core/tests/own_refusals.rs::a_job_with_a_building_without_a_roof_has_no_wall_area`
- Oracle: `crates/tectora-core/tests/own_left_out.rs::a_box_of_four_gables_is_left_out_and_the_other_building_keeps_the_own_roof`
- Oracle: `crates/tectora-core/tests/own_left_out.rs::a_left_out_building_that_touches_or_overlaps_a_kept_one_leaves_it_as_if_absent`
- Oracle: `crates/tectora-core/tests/own_left_out.rs::a_dormer_of_a_left_out_building_is_left_out_with_it`
- Oracle: `crates/tectora-core/tests/object_counts.rs::no_object_is_on_the_roof_of_a_job_without_a_building`
- Oracle: `crates/tectora-core/tests/object_counts.rs::no_object_is_on_the_roof_of_a_building_that_has_none`
- Oracle: `crates/tectora-core/tests/object_counts.rs::objects_over_a_building_without_a_roof_are_off_it_beside_a_sound_one`
- Oracle: `crates/tectora-mcp/src/tests/job_answers.rs::calc_counts_no_object_on_a_roof_that_is_not_there`
- Oracle: `crates/tectora-core/tests/own_left_out.rs::of_three_buildings_with_one_left_out_the_other_two_stay_joined_with_each_other`
- Oracle: `crates/tectora-core/tests/own_left_out.rs::leaving_a_building_out_counts_every_run_against_one_bound`

### DEP-007 An object whose outline crosses itself is not calculated

A chimney or roof opening whose outline crosses itself encloses no one area
(`MODEL-019`). Tectora leaves such an object out, on a pitched and on a flat
roof, and calculates the roof without it. It is marked by the job's problem
`outline_crosses`, which names it.

- Status: enforced
- Kind: decision
- Source: orchestrator decision 2026-12-22 (review own-core-76)
- Oracle: `crates/tectora-core/tests/roof_cases.rs::a_chimney_whose_outline_crosses_itself_is_named_and_cut_out_of_nothing`

### GEO-013 A norm total is the plain total with the small deductions left in

`quantities::norm_totals` measures a job to DIN 18338, ÖNORM B 2219 or SIA. Its
roof area is the plain total (`GEO-009`) plus the deductions the norm does not
take off: a roof window or chimney at or below the norm's area limit (2.5, 4.0,
1.0 m²), and under DIN also the roof under a dormer of that size. A roof opening
is deducted in full under every norm. Its line lengths by code are the plain
ones: the core lists no line piece that a small object takes, so none is counted
back. In three of the fixtures DACAD does count one back (`CUT_LINE_KEPT` in the
first oracle); Tectora's figure there is DACAD's without the norm.

Everything else counts as in the plain totals:

- a hand-drawn face and a counted hand-drawn line in full,
- a tower's roof and its lines in full. This is Tectora's own reading and no
  evidence from DACAD, which has no towers,
- a tower's shaft as the chimney it is to the roof: at or below the limit the
  roof under it is not deducted, though the tower's own roof counts too.

On a job without a small deduction the norm totals equal the plain ones, the
area to 1e-9 m² and the lines to the centimetre. The figure is the whole roof's,
not split by covering. The product shows no norm total, and the text list has no
"-Norm" row, as DACAD's has none with its default setting.

The hand-drawn part rests on a reading of DACAD's program, not on a run of it.
There the total under a norm starts from the sum of all items of its group
except the deductions the norm forgives, and every later item that is no such
deduction is added to both totals; where an added item came from is not asked.
One flag that makes an item skipped could not be identified. A run under DIN
would settle it: a gable roof of 10 x 8 m, 40 degrees, eave 3 m, overhang 0.5 m,
with a roof window of 0.78 x 1.18 m, a chimney of 0.6 m on the ridge, a ridge and
a hip of 4 m each drawn by hand, and a new roof face of 4 x 3 m at 60 degrees in
tiles. The reading holds when the norm's tiles exceed the plain ones by the
window only and its ridge by the 0.6 m only; it is wrong when they are lower than
that by 24 m² or by 4 m.

- Status: partial (that hand-drawn faces and lines count is read from DACAD's program, no DACAD run shows it)
- Kind: dacad-fixture
- Source: DACAD runs under the norms DIN, ÖNORM and SIA (`tests/fixtures/dacad_norms`, cases C04, C24-C31, C37, C38); reading of DACAD's program 2026-12-29 for the hand-drawn part; owner decision 2026-12-29 (Jakub: as DACAD exported it; issue 120, GAP-MATH-007), the tower and its shaft decided by the orchestrator under it; closed forms for the tower and the hand-drawn face
- Oracle: `crates/tectora-core/tests/dacad_cases.rs::norm_groups_match_dacad`
- Oracle: `crates/tectora-core/tests/norm_totals.rs::a_job_without_small_deductions_has_the_plain_totals_under_every_norm`
- Oracle: `crates/tectora-core/tests/norm_totals.rs::a_towers_roof_counts_under_every_norm`
- Oracle: `crates/tectora-core/tests/norm_totals.rs::a_small_shaft_is_not_deducted_where_the_norm_says_so`
- Oracle: `crates/tectora-core/tests/norm_totals.rs::hand_drawn_faces_and_lines_count_under_every_norm`
- Oracle: `crates/tectora-core/tests/norm_totals.rs::a_norm_total_differs_from_the_plain_one_by_the_small_deductions_only`
- Oracle: `crates/tectora-core/src/export/mod.rs::a_roof_window_is_listed_and_deducted_as_dacad_lists_it`

### GEO-014 A pitch break of a tower lies where its profile turns

A tower's roof is a stack of tiers. A pitch break (`c`) is listed on the ring
where two roof tiers meet, as long as that ring, when one of these holds:

- the pitches of the two chords (from the bottom to the top of each tier) differ
  by more than 0.5 degrees, or the tier below has no area,
- the direction of the profile at the top of the lower tier and at the bottom of
  the upper one differ by more than 0.5 degrees. The direction of a straight
  tier is its chord, 0 degrees level inward, 90 upright, 180 level outward. An
  arc of chord `l` and bulge `b` leaves its chord by 2 atan(2b / l) at both
  ends: outward it starts steeper and ends flatter by that much.

The first condition lists a break also where two arcs run on in each other
smoothly with chords of two pitches (a dome entered as two tiers): it is taken
as a seam of the covering.

A rectangular tower that is not square has two pairs of sides, and the same
tiers rise on each over a run of its own: half the `width` on one pair, half the
`depth` on the other, an arc drawn in or out by `depth` / `width` with it. Both
conditions are asked on both pairs. When either pair folds by more than 0.5
degrees the whole ring is the break; a part of a ring is none. So a tower does
not depend on which of its sides is entered as the width.

Where a roof tier meets a vertical one there is no pitch break but an
eave (`T`) or a top edge (`P`), and the edge of a flat top is a pitch break of
its own.

A pitch break between two tiers counts for the covering of both. A tier that
neither rises nor changes the width has no size and is no neighbour: the break
belongs to the nearest tier below it that has one (`tower::tier_below`) and to
that tier's covering.

A flat top has the covering of the last tier, also where that tier has no size.
Its edge over a roof tier counts for the covering of both, as a break between
two tiers does; over a vertical tier or the shaft it is the top's own eave and
counts for the top's covering alone. The edge itself is a line of the last tier
that has a size (without one, of the first), as every line is of a tier it
bounds; the price list books it by that tier, as it did.

- Status: enforced
- Kind: closed-form
- Source: orchestrator decision 2026-12-31 (hunt whole-objects, TOW-01 and TOW-02) and 2027-01-02 (the same hunt, R2B-03: both pairs of sides; EXP-TOW-02: the edge of a flat top); the tangent at the end of a circular arc; ADR-0009 lists the pitch breaks among a tower's lines
- Oracle: `crates/tectora-core/tests/tower/lines.rs::a_kink_beside_a_curved_tier_is_a_pitch_break`
- Oracle: `crates/tectora-core/tests/tower/lines.rs::the_fold_of_a_flat_ledge_is_a_pitch_break`
- Oracle: `crates/tectora-core/tests/tower/lines.rs::a_pitch_break_passes_over_a_tier_of_no_size`
- Oracle: `crates/tectora-core/tests/tower/lines.rs::a_flat_top_on_a_tier_of_no_size_has_its_edge_by_its_own_covering`
- Oracle: `crates/tectora-core/tests/tower/lines.rs::the_list_of_a_flat_top_on_empty_tiers_stays_as_it_was`
- Oracle: `crates/tectora-core/tests/tower/lines.rs::every_line_carries_a_tier_that_has_a_size`
- Oracle: `crates/tectora-core/tests/tower/lines.rs::a_rectangles_pitch_break_does_not_depend_on_which_side_is_the_width`
- Oracle: `crates/tectora-core/tests/tower/lines.rs::a_curve_folds_on_the_depth_sides_by_its_drawn_in_arc`
- Oracle: `crates/tectora-core/tests/tower/lines.rs::a_rectangular_tower_is_the_same_whichever_side_is_the_width`
- Oracle: `crates/tectora-core/tests/tower/lines.rs::a_square_entered_with_its_depth_is_the_same_square`
- Oracle: `crates/tectora-core/src/tower/mod.rs::a_spherical_zone_of_an_onion_matches_archimedes`

### GEO-015 A tower's shaft is clad from the roof under its own sides

The cladding of a tower's shaft (`shaft.wall_area`) is, side by side, the area
between the roof under that side's own line and the tower's base height. Where
no roof lies under the line, beyond an eave or a verge, it is measured from the
ground (height 0), however near the roof is. A side that crosses an eave, a
verge, a ridge or a step is cut where its own line crosses it, at any angle.
Where several faces lie under a side the highest counts, and roof above the base
height takes nothing off.

The shaft itself is cut out of the roof (`MODEL-019`), so the roof under a side
is the one that meets its line from outside. At each place along the side a roof
counts when it goes on for more than 5 mm before the side, square to it; a strip
of roof up to and with 5 mm wide is none (`MODEL-018`; the bound is compared with
a micrometre of allowance, so that the last digits of a turned or far house do
not decide). This is asked of each roof for itself: a roof goes on over a ridge,
a valley or a pitch break, but not over a step. So a strip of one roof before a
step to another is none, also though the other roof lies there, and the side
stands on that other roof. Where the edge of a roof comes to the side at an angle
and is more than 5 mm from it elsewhere before the side, the roof narrows to
nothing there and is no strip: it counts up to the crossing. So:

- a side on the eave or verge line or up to 5 mm inside it, with the shaft
  inside, is clad from the ground,
- a side farther inside, or with the shaft beyond the edge and roof under its
  line, is clad from that roof, on the line too,
- a side beyond the edge, be it by a millimetre, is clad from the ground,
- a side on a step, flush with a dormer's front or with the wall of a taller
  house, is clad from the roof behind the step, as the building may be turned.

The heights of the shaft's corners follow the same rule. The area is part of no
roof total and of no list.

- Status: enforced
- Kind: closed-form
- Source: orchestrator decision 2026-12-31 (hunt whole-objects, TOW-07 and GAP-MATH-01) and 2027-01-01 (review finding CODE-003: the cut at a small angle, the side just beside an edge) and 2027-01-02 (the same hunt, R2B-01: the 5 mm asked of each roof); plane geometry
- Oracle: `crates/tectora-core/tests/tower/shaft.rs::a_shaft_over_the_verge_is_clad_from_the_roof_and_from_the_ground`
- Oracle: `crates/tectora-core/tests/tower/shaft.rs::a_shaft_side_is_clad_from_the_roof_under_its_own_line`
- Oracle: `crates/tectora-core/tests/tower/shaft.rs::shafts_anywhere_on_a_gable_roof_have_their_closed_form_cladding`
- Oracle: `crates/tectora-core/tests/tower/shaft.rs::a_shaft_side_at_a_small_angle_to_a_roof_edge_is_cut_where_it_crosses`
- Oracle: `crates/tectora-core/tests/tower/shaft.rs::a_shaft_side_along_a_verge_needs_roof_under_and_before_it`
- Oracle: `crates/tectora-core/tests/tower/shaft.rs::a_shaft_before_a_dormers_front_is_clad_from_the_dormer_at_every_turn`
- Oracle: `crates/tectora-core/tests/tower/shaft.rs::a_shaft_side_on_a_taller_houses_wall_is_clad_from_that_house_at_every_turn`
- Oracle: `crates/tectora-core/tests/tower/shaft.rs::a_shaft_side_at_a_small_angle_to_a_step_is_cut_where_it_crosses`
- Oracle: `crates/tectora-core/tests/tower/shaft.rs::the_five_millimetres_before_a_side_do_not_hang_on_the_last_digit`
