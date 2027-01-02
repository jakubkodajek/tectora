# Input, data, parity and product rules

Precedence and the rule format are in [`README.md`](README.md).

## INP: untrusted input

### INP-001 Limits are checked before anything is calculated or written

Job files, bundles, Tauri commands and MCP calls are untrusted. Ids, counts,
sizes and coordinate ranges (`model::MAX_COORD`, `model/limits.rs`) are
checked first; everything after runs inside `model::guarded`. A job has at most
255 material names, one for each material number: a write that sends more is
refused. An earlier Tectora wrote more, so reading a job (its file, a bundle, a
version in the change log or the review's baseline) leaves out the names past
the 255th, which no wall can use, and the next save writes the rest.

- Status: enforced
- Kind: invariant
- Source: `AGENTS.md` rules; lessons 2026-11-02; hunt 2026-12-31-whole-jobs
  (FILES-05, E-R1)
- Oracle: `crates/tectora-core/tests/invariants.rs::huge_coordinates_are_rejected`
- Oracle: `crates/tectora-core/tests/schema.rs::unknown_keys_are_bounded_and_never_reach_the_calculation`
- Oracle: `crates/tectora-core/tests/input_checks.rs`
- Oracle: `crates/tectora-core/tests/metadata_numbers.rs::more_material_names_than_there_are_material_numbers_are_refused`
- Oracle: `crates/tectora-core/tests/metadata_numbers.rs::a_stored_job_with_names_past_the_last_material_number_opens_and_heals`
- Oracle: `crates/tectora-core/tests/metadata_numbers.rs::a_revert_goes_past_names_no_material_number_has`
- Oracle: `crates/tectora-mcp/src/tests/material_names.rs::a_stored_job_with_300_material_names_opens_and_is_saved_with_255`

### INP-002 The wall rules run on every write

No pitch break on a plain gable, none at or below the eave or the half-hip,
no half-hip below the eave, `roof_continues` on nothing but a plain gable of a
building (`PROD-013`). One core check (`edit::wallrules`) refuses a
write that introduces a violation, from the app, the bars, apply-to-all, MCP
merged saves and reverts (`edit::check_written`). A stored violation only
warns, and Undo or a revert back to it is never refused.

A pitch break is below the eave when it is lower by more than the last digits of
the two heights (`LEVEL_SLACK`, `MODEL-013`). One a job was stored with up to 5 mm
(`DRAWN_EPS`) below its eave stops neither opening nor calculating: it is
calculated as the break at the eave (`MODEL-006`), and it has no warning of its
own. One stored farther below is a wrong input, and its building has no roof
(`break_below_eave`). A half-hip counts as below the eave from 5 mm on: nearer,
its roof differs from the one at the eave by no more than those millimetres.
An eave height given to a whole building takes the breaks along: one at the eave
is at the new eave as typed, and one above it is not below that, though other
moved heights are stored to the millimetre.

- Status: partial ("at" the eave is accepted on main: audit 2026-12-13
  HUNT-001)
- Kind: decision
- Source: owner decision 2026-12-01; orchestrator decision 2026-12-31 (a break up
  to 5 mm below the eave, MATH-R1-02)
- Oracle: `crates/tectora-core/src/edit/wallrules.rs::each_rule_a_write_introduces_is_refused`
- Oracle: `crates/tectora-core/tests/break_at_eave.rs::a_write_refuses_a_break_a_hair_below_the_eave`
- Oracle: `crates/tectora-core/tests/break_at_eave.rs::a_stored_break_a_hair_below_the_eave_stops_no_other_edit`
- Oracle: `crates/tectora-core/tests/break_at_eave.rs::a_break_at_the_eave_stays_there_when_the_eave_height_is_moved`
- Oracle: `crates/tectora-core/tests/break_at_eave.rs::a_break_at_an_eave_finer_than_a_millimetre_stays_there_when_moved_again`
- Oracle: `crates/tectora-mcp/src/tests/object_values.rs::an_eave_height_finer_than_a_millimetre_takes_the_break_at_the_eave_along`
- Oracle: `crates/tectora-mcp/src/tests/object_values.rs::an_eave_height_moved_on_by_whole_millimetres_takes_the_break_along`
- Oracle: `crates/tectora-core/tests/break_at_eave.rs::a_stored_half_hip_a_hair_below_the_eave_is_nearly_the_one_at_the_eave`
- Oracle: `crates/tectora-mcp/src/tests/object_values.rs::a_break_a_hair_below_the_eave_is_refused_on_every_route`
- Oracle: `crates/tectora-mcp/src/tests/object_values.rs::a_stored_break_a_hair_below_the_eave_stops_no_other_tool`
- Oracle: `crates/tectora-core/src/edit/wallrules.rs::roof_continues_belongs_to_a_plain_gable_of_a_building`
- Oracle: `crates/tectora-core/src/edit/wallrules.rs::a_stored_break_passes_an_unrelated_edit_a_move_and_a_copy`
- Oracle: `crates/tectora-mcp/src/tests/object_values.rs::a_revert_that_breaks_a_wall_rule_is_refused`

### INP-003 Metadata never refuses the roof

Fields that are not roof input (evidence, stored results, timestamps) have
limits on their counts only (of a stored result: its line codes, their text
together, its materials, and its further figures, at most 1024, `DATA-009`).
Their values never stop a job from opening or calculating. A number an integer
field of the evidence cannot hold (-1, 1.5, 4294967296) is read as one that is
wrong there: a reading gets a new id, a page is out of range, a sheet, part or
wall is one the job does not have, and the roof check says so. A stored result
with a value no result has (a figure that is no number or over 10⁹, a code that
is no line code, a key that names no further figure, a time no calendar shows) is
left out when the job is read, and the reader says so (`result_dropped`), an
import in its answer (`load_warnings`), as the job it adds has none left, and
the app window for a file opened from the system (`take_open_warnings`); a
revert leaves it out of the version it puts back, and the undo of logged
changes, step by step (`undo_onto`), also out of the versions of the change
log it compares with the job, so it is no edit in the way of that undo (one of
two results that could be is). Revert all of a review whose baseline took over
another program's save (`fold_outside`) leaves such a result out of the versions
it compares too. A stored result that is only old or differs from the roof
stays. `null` is what a writer makes
of a figure that is no number and is read as one; a value of another JSON type
(a string, an object) or a number too large for a 64-bit float (`1e400`) is a
damaged file, which does not open.

- Status: enforced
- Kind: decision
- Source: lessons 2026-11-03 and 2026-12-05
- Oracle: `crates/tectora-core/tests/evidence_cases.rs`
- Oracle: `crates/tectora-core/tests/metadata_numbers.rs::a_number_no_evidence_field_holds_does_not_stop_the_job`
- Oracle: `crates/tectora-core/tests/stored_result_values.rs`
- Oracle: `crates/tectora-core/src/store/tests/revert.rs::a_revert_leaves_an_impossible_stored_result_of_the_log_out`
- Oracle: `crates/tectora-core/src/store/tests/revert.rs::revert_all_leaves_an_impossible_stored_result_of_the_baseline_out`
- Oracle: `crates/tectora-core/src/store/tests/revert.rs::revert_all_leaves_an_impossible_stored_result_folded_in_from_the_log_out`
- Oracle: `crates/tectora-core/src/store/tests/revert.rs::a_revert_past_an_impossible_stored_result_puts_the_earlier_one_back`
- Oracle: `crates/tectora-core/src/store/tests/revert.rs::a_revert_still_stops_at_two_possible_stored_results`
- Oracle: `crates/tectora-core/src/store/tests/review_outside.rs::an_impossible_stored_result_in_the_log_is_no_edit_of_another_program`
- Oracle: `crates/tectora-mcp/src/tests/tool_coverage.rs::mcp_reverts_past_an_impossible_stored_result`
- Oracle: `crates/tectora-mcp/src/tests/tool_coverage.rs::mcp_opens_a_job_whose_stored_result_has_an_impossible_figure`
- Oracle: `crates/tectora-core/src/bundle.rs::an_import_tells_that_the_stored_result_was_left_out`
- Oracle: `crates/tectora-core/tests/open_files.rs::a_file_opened_from_the_system_tells_that_its_stored_result_was_left_out`
- Oracle: `crates/tectora-core/tests/app_commands.rs::the_app_keeps_what_an_opened_file_lost_until_the_window_takes_it`
- Oracle: `app/src/lib/startup.test.ts`
- Oracle: `crates/tectora-mcp/src/tests/tool_coverage.rs::mcp_says_on_import_that_a_stored_result_was_left_out`

### INP-004 Every calculation an app command or MCP tool starts is bounded

The work is counted, not timed (`work::LIMIT` steps), so a job gives the
same answer on every machine; over the bound the calculation ends with
`too_complex`. Tectora's own roof core (`tectora-roof`) counts its steps
the same way: every loop of its sweep, faces and join whose length depends
on the input counts them, `own` charges them to the same bound, and a job
over it ends with `too_complex`, without a second calculation. A second look at a
roof that is calculated already (what an opening cuts at a continuing wall,
`PROD-013`) has one more such bound for the whole calculation, apart from the
job's steps, and what it does not get done with stays unknown. The count never changes a roof that
finishes. A roof with as many objects as the limits allow, each standing
apart (500 dormers, or 250 dormers and 250 chimneys, on one roof), finishes
under the bound. Its indexes by place hold a bounded
number of entries whatever the boxes, so a job inside the limits whose
faces span many squares (200 buildings of 120 m) is held in bounded
memory too. A polygon that a cut adds and the calculation holds on to counts
128 steps, so a job is stopped before its pieces fill the memory (about
2 million of them, some 400 MB, at the bound). The checks of the calculated
roof run inside the same bound: a call of the polygon clipper
cannot be stopped, so its steps are counted by the corners it is given and by
how often their sides cross before it starts (where a plan is narrowed, by the
sides moved in and the arcs laid round its inward corners, and by how often
all of these cross, whatever the shape of the plan), and the faces of a roof are joined two by two, not one by one.
The join of the roof calls it counted the same way, and takes what a dormer covers
in few calls, with the corners of what it gives and of what it is given made one
before each: sides a hair apart it cuts again and again, seconds of work for one
dormer that no count sees.
The object rules of a write measure the job before it too, on a bound of its
own: a job that calculates inside the bound by itself has its objects judged
whatever it was before. Where that job before alone runs out of its steps, the
job after is judged all the same, and an object is excused only if the job
before held it unchanged, in the same place and size (`edit::held_unchanged`).
Finding out whether two objects that were in one place lie deeper in each other
now (`INP-005`) has one work bound of its own for a whole save, with all its
steps (`work::one_comparison`), and never uses up the steps of the job. A pair
it does not get done with is refused, not skipped.
Open: two hostile jobs that calculate inside the bound have their objects not
judged (`memory/hunts/2026-12-30-held-store-fixes-r1.json`): a save that
turns a building with hundreds of stored overlapping chimneys and adds an object
(`HELD-R1-TURN-1`), and a job near the bound, 24 stacked houses
(`HELD-R1-NEAR-1`).
An export (the price list with its tables in the app and over MCP, the Export
dialog, the plan as a file) is refused as too complex only when its calculation is: it calculates the
job's roof once, on that bound, and what it writes from it (each building's
roof standing alone, for the wall area, once; the plan sheet) has one more such
bound.
Only the checks of hand-drawn faces have a budget of their own
(`MANUAL_CLIP_BUDGET`): what they find is a note, for which no job is refused.
Reading the lines of a drawing is bounded the same way: every line of a PDF is cut to the
page box with a small slack around it, and looking for the marks along a line
takes no more steps than there are marks, whatever numbers the file holds.
A page whose displayed size is not a finite positive size of at most 100 m a
side, the bound of every sheet coordinate the drawing tools take, is refused
with a named error, never answered with `null` figures; the other pages of the
file stay usable (`drawing_info` names the refused one in its place in the
list, and is an error itself when no page can be used). A page box without an
area, or one that is no box, is displayed as A4 and is read as that.

- Status: enforced
- Kind: invariant
- Source: Fable decision (audit 2026-11-21); for the own core Fable decision 2026-12-18; for an export Fable decision 2026-12-31 (LIST-03, ERR-01)
- Oracle: `crates/tectora-core/tests/app_commands.rs::no_app_command_calculates_a_roof_outside_the_work_bound`
- Oracle: `crates/tectora-core/tests/work_bound.rs::ordinary_jobs_stay_far_below_the_bound`
- Oracle: `crates/tectora-core/tests/own_bound.rs::hostile_jobs_stop_at_the_bound_on_the_own_core`
- Oracle: `crates/tectora-core/tests/own_bound.rs::a_job_whose_checks_are_too_much_work_stops_at_the_bound`
- Oracle: `crates/tectora-core/tests/export_bound.rs`
- Oracle: `crates/tectora-core/src/export/mod.rs::an_export_is_refused_only_when_its_calculation_is`
- Oracle: `crates/tectora-mcp/src/tests/export_bound.rs`
- Oracle: `crates/tectora-core/tests/own_bound.rs::the_checks_of_a_calculated_roof_are_counted`
- Oracle: `crates/tectora-core/tests/own_bound.rs::a_dormer_beside_a_pointed_corner_is_calculated_at_once`
- Oracle: `crates/tectora-core/tests/own_bound.rs::dormers_over_lower_roofs_of_turned_houses_are_calculated_at_once`
- Oracle: `crates/tectora-core/tests/own_bound.rs::openings_that_cross_thousands_of_times_stop_at_the_bound`
- Oracle: `crates/tectora-core/tests/own_bound.rs::the_building_of_an_overlap_is_looked_for_once_per_object`
- Oracle: `crates/tectora-core/tests/own_bound.rs::objects_by_the_hundred_on_one_spot_are_held_to_the_bound`
- Oracle: `crates/tectora-drawing/src/tests.rs::a_line_with_an_extreme_end_is_read_on_the_sheet`
- Oracle: `crates/tectora-drawing/src/tests.rs::a_line_of_thousands_of_kilometres_is_read_on_the_sheet`
- Oracle: `crates/tectora-drawing/src/tests.rs::a_line_that_leaves_the_sheet_keeps_its_marks_on_it`
- Oracle: `crates/tectora-drawing/src/tests.rs::an_extreme_page_is_read_in_bounded_steps`
- Oracle: `crates/tectora-drawing/src/tests.rs::a_page_without_a_usable_size_is_refused`
- Oracle: `crates/tectora-drawing/src/tests.rs::a_page_box_without_an_area_is_read_as_a4`
- Oracle: `crates/tectora-mcp/src/tests/drawings.rs::a_page_without_a_usable_size_is_an_error_and_the_others_stay_usable`
- Oracle: `crates/tectora-core/tests/own_bound.rs::ordinary_jobs_stay_far_below_the_bound_on_the_own_core`
- Oracle: `crates/tectora-core/tests/own_bound.rs::the_count_changes_no_roof_that_finishes`
- Oracle: `crates/tectora-core/src/check/clip.rs::narrowing_counts_the_sides_it_moves_past_each_other`
- Oracle: `crates/tectora-core/src/check/clip.rs::narrowing_counts_the_sides_and_the_inward_corners_it_compares`
- Oracle: `crates/tectora-core/src/commands.rs::a_save_of_toothed_chimneys_counts_its_work_or_is_stopped`
- Oracle: `crates/tectora-core/src/commands.rs::the_overlaps_measured_in_the_steps_of_a_save_are_counted`
- Oracle: `crates/tectora-core/src/commands.rs::a_job_that_calculates_inside_the_bound_has_its_objects_judged`
- Oracle: `crates/tectora-core/src/commands.rs::a_window_put_on_another_is_refused_beside_stored_overlaps`
- Oracle: `crates/tectora-core/src/commands.rs::a_chimney_too_high_is_refused_beside_stored_overlaps`
- Oracle: `crates/tectora-mcp/src/tests/same_place.rs::stored_overlaps_excuse_no_new_object_from_its_rules`
- Oracle: `crates/tectora-core/src/commands.rs::an_object_new_over_a_too_complex_job_is_judged`
- Oracle: `crates/tectora-core/src/commands.rs::an_object_a_too_complex_job_held_is_judged_when_it_changes`
- Oracle: `crates/tectora-core/src/commands.rs::an_object_a_too_complex_job_held_unchanged_is_no_reason_to_refuse`
- Oracle: `crates/tectora-core/src/commands.rs::what_the_job_had_stays_its_own_near_the_bound`
- Oracle: `crates/tectora-core/tests/own_bound.rs::five_hundred_dormers_on_one_roof_finish_under_the_bound`
- Oracle: `crates/tectora-core/tests/own_bound.rs::dormers_and_chimneys_by_the_hundred_finish_under_the_bound`
- Oracle: `crates/tectora-core/tests/own_bound.rs::no_degenerate_input_panics_the_own_core`
- Oracle: `crates/tectora-core/tests/own_bound.rs::an_estate_of_large_buildings_is_held_in_bounded_memory`
- Oracle: `crates/tectora-core/tests/own_bound.rs::a_comb_of_long_buildings_is_held_in_bounded_memory`
- Oracle: `crates/tectora-roof/src/geom/poly.rs::the_pieces_of_a_cut_are_counted_as_held`
- Oracle: `crates/tectora-roof/src/roof/overhangs.rs::looking_for_the_level_valleys_is_counted_and_stops_at_the_bound`
- Oracle: `crates/tectora-core/tests/work_bound.rs::a_house_of_level_valleys_stops_at_the_bound`
- Oracle: `crates/tectora-roof/tests/drawn.rs::walls_a_hair_off_one_line_take_no_more_work_than_a_roof`
- Oracle: `crates/tectora-roof/src/geom/poly.rs::a_strip_thinner_than_a_point_is_not_doubled_by_the_cuts_along_it`
- Oracle: `crates/tectora-core/tests/own_bound.rs::many_sided_dormers_on_each_other_stop_at_the_bound`
- Oracle: `crates/tectora-core/tests/own_hostile.rs::a_building_whose_planes_run_out_of_sight_is_refused_by_name`
- Oracle: `crates/tectora-core/tests/own_bound.rs::giant_windows_and_chimneys_over_all_dormers_stop_at_the_bound`
- Oracle: `crates/tectora-core/tests/own_hostile.rs::combs_of_hundreds_of_walls_calculate_well_under_the_bound`
- Oracle: `crates/tectora-roof/src/join/tests.rs::lines_side_by_side_count_the_pairs_they_compare`
- Oracle: `crates/tectora-roof/src/join/tests.rs::lines_out_of_reach_in_x_are_not_compared`
- Oracle: `crates/tectora-core/tests/app_commands.rs::every_own_core_calculation_is_charged_to_the_work_bound`

### INP-005 No edit puts two roof objects in one place

Chimneys, roof windows, roof openings and towers (their shafts) do not overlap
in plan, whichever two they are, two of one kind too: a circle of 5 mm
(`DRAWN_EPS`) fits into no two of their plans at once. Objects that touch, or
overlap by a strip up to that wide, are fine, in every direction. A roof
window's plan is the one it is drawn with: on the face of the building it sits
on, also under a dormer. A tower's is the shaft as it is drawn.

A dormer claims the place it takes from the host roof: its walls and the plan
of its own roof, without the overhang beyond its walls. Where the dormer lies
below the host roof it builds no roof and takes no place: one that is wholly
buried (`dormer_without_roof`) takes none, one whose front is buried only what
stands out behind it. A chimney, window or
opening of the host roof may not reach into it; one that lies wholly on the
dormer's own roof (its overhang included, a strip up to 5 mm aside) belongs to
the dormer and is no overlap. One partly on the dormer and partly on the house
is in one place with the dormer, a window too, wherever its middle lies. What
belongs to the dormer goes with it: an edit that moves, turns or copies the
dormer (dragged, nudged, placed by its distances, given another start or direction, in the
editor and over MCP) leaves it where it was on the dormer, the top of a chimney
as high above the dormer's eave (`edit::carry`). It is taken by the way the
dormer's stored corners went, not rounded to millimetres again, so many small
turns end where one does. The edit is judged with what
it takes along, in the dormer's bar and window as at the save. A dormer made
another size takes nothing along. A
tower's shaft may not stand in a dormer at all. Two dormers are not judged
(`OPEN-009`). That holds whichever building the dormer stands on, also where
another one runs into that house and its outline is nearer to the dormer.

An edit that makes such an overlap, or a deeper one, is refused with
`objects_overlap`, in either order, and names both objects (`edit::overlap`);
it is one check for the editor, its saves and every MCP write, and for a
revert, in the app or over MCP: an object does not come back onto one placed
there since. A pair one stored state had comes back with it, whichever step of
the Undo it was; objects of two states that never stood together do not
(each state Undo or Redo went back to counts by itself). A job that has
an overlap already opens as it is and stays editable: an object can be
deleted, moved away or moved with its building, and Undo back to it is not
refused. Which object is which is told by the objects, not by their number
where the list got shorter (`edit::overlap`): one of them deleted, a pair comes
apart in the same write wherever the deleted one stood in the list. Such a
write excuses no deeper pair and no other one. A copy of the building would make a second overlap and is refused.
Deeper is measured by the largest circle that fits into both plans, so many
small edits do not add up. Only where both objects made one and the same
motion (a building moved, turned or mirrored, `edit::motion`) may it grow by
the rounding of their corners to millimetres (2 mm).
Nothing is measured where nothing can have grown: two objects whose plans stand
to each other as they stood, all their corners unchanged or gone by one shift,
exactly (to 1e-7 m, the noise of the arithmetic), and two chimneys, openings or
towers that made one motion whose corners were then rounded to the
millimetre grid. A changed pair that has too many corners to compare within the
bound kept for it (`INP-004`) refuses the write with `out_of_range` and
`objects_too_complex`, naming both, not as two objects in one place: they
were that before.
Open (`memory/hunts/2026-12-30-held-store-fixes-r1.json`): a building with
stored overlapping objects of many corners cannot be turned by some angles, the
turn is refused as `objects_too_complex` (`HELD-R1-TURN-2`); and the 1e-7 m are
measured from the job just before, so they can add up over tens of thousands of
saves (`HELD-R1-SLACK-1`, by reading only).

The calculation refuses nothing for it: a stored job with an overlap is
calculated by either engine as any other, each object deducted by the engine's
own rule (`MODEL-019`: a window whole, on a flat roof what of it lies beside the
others, chimneys and openings that overlap once), with the warning `objects_overlap` on the building nearest to the
pair (`check::overlapping_objects`; on a flat roof as well). It counts
the pairs and names the first two objects as the refusal does. Warning and
refusal use one definition (`check::same_place`), which asks every dormer by
itself, also one that runs into another dormer or is hidden in it, and a shaft
in a dormer from the same 5 mm on; beyond it the warning keeps
two dormers whose front walls lie on each other (`OPEN-009`; no edit is refused
for two dormers), a dormer whose
roof with its overhang meets a shaft (owner decision 2026-11-30), and windows
off the roof on one spot, which no edit is refused for.

Plans that are no input for the calculation (an outline that crosses itself,
no area, a window on no face of the roof) claim no place at an edit; their own
rules name them. In a job too complex to calculate the check is skipped at the
edit as the other object rules are (`INP-004`).

A window on a dormer is judged where it is drawn and deducted (`MODEL-019`): along
the eave of the building's face under it. A dormer turned with its window does
not turn that direction, so a window near the dormer's side may reach out of its
roof after the turn; the turn is then refused, and only then.

- Status: enforced
- Kind: decision
- Source: owner decision 2026-12-24; Fable decision 2026-12-29 (issue #129: each state of Undo by itself); orchestrator decision 2026-12-31, hunt whole-objects PAIR-01, PAIR-03, PAIR-06
- Oracle: `crates/tectora-core/tests/same_place.rs`
- Oracle: `crates/tectora-core/tests/object_pairs.rs::an_object_half_in_a_dormer_is_refused_beside_a_nearer_wing_too`
- Oracle: `crates/tectora-core/tests/object_pairs.rs::a_tower_over_a_dormers_back_is_refused_beside_a_nearer_wing_too`
- Oracle: `crates/tectora-core/tests/object_pairs.rs::a_stored_pair_comes_apart_while_another_object_is_deleted`
- Oracle: `crates/tectora-core/tests/object_pairs.rs::a_deletion_excuses_no_deeper_and_no_other_pair`
- Oracle: `crates/tectora-core/tests/object_pairs.rs::a_tower_in_a_dormer_is_told_exactly_when_it_is_refused`
- Oracle: `crates/tectora-mcp/src/tests/object_pairs.rs::a_deletion_lets_a_stored_pair_come_apart_and_go_no_deeper`
- Oracle: `crates/tectora-core/src/edit/onroof.rs::the_box_a_dormer_is_looked_for_in_holds_its_roof`
- Oracle: `crates/tectora-mcp/src/tests/object_pairs.rs::an_object_half_in_a_dormer_beside_a_wing_is_refused_and_saves_nothing`
- Oracle: `crates/tectora-core/src/commands.rs::stored_overlaps_moved_together_are_saved`
- Oracle: `crates/tectora-core/src/commands.rs::a_building_with_stored_overlaps_is_moved_in_the_editor`
- Oracle: `crates/tectora-core/src/commands.rs::a_changed_pair_too_complex_to_compare_is_refused_as_that`
- Oracle: `crates/tectora-mcp/src/tests/same_place.rs::stored_overlaps_moved_together_are_written_with_their_rules_judged`
- Oracle: `app/src/lib/sameplace.test.ts`
- Oracle: `crates/tectora-core/tests/restored_states.rs::objects_of_two_undo_steps_may_not_stand_on_each_other`
- Oracle: `crates/tectora-core/tests/restored_states.rs::a_pair_one_state_held_comes_back_with_it`
- Oracle: `crates/tectora-mcp/src/tests/same_place.rs::placing_an_object_on_another_is_refused_and_saves_nothing`
- Oracle: `crates/tectora-mcp/src/tests/same_place.rs::a_revert_onto_what_the_user_placed_is_refused`
- Oracle: `crates/tectora-mcp/src/tests/same_place.rs::a_dormer_takes_the_objects_on_its_own_roof_along`
- Oracle: `crates/tectora-core/src/store/tests/revert.rs::a_revert_brings_back_a_stored_overlap`
- Oracle: `crates/tectora-mcp/src/tests/same_place.rs::a_saved_overlap_is_named_by_calc_and_can_be_moved_apart`
- Oracle: `crates/tectora-core/tests/check_warning_cases.rs::objects_on_top_of_each_other_are_warned`

### INP-007 No edit introduces a value that cannot be a roof

A value or an outline no building has is refused where a write introduces it,
with its code and the building, wall, dormer or tower it is on. One entry
point judges every write rule, `edit::check_written`: a save from the editor,
an MCP write, a write merged onto another writer's and a revert.

Walls, outline and bounds (`edit::buildable`; the app answers
`not_buildable` with the code in the detail):

| Code | Refused |
|---|---|
| `walls_cross`, `too_few_edges`, `pitch_range`, `eave_negative`, `overhang_negative` and the values that are no numbers | the model's own problems (`Project::problems`) |
| `outline_too_thin` | a building narrower than 5 cm, or two of its walls that run against each other nearer than 5 cm over more than 5 cm (a spike, a slit). A step between two walls in one direction is fine. Pieces of one straight wall count as one. 5 cm itself is enough, and a length of 5 cm too short, in every pose and anywhere in the range of coordinates: widths and lengths are compared with a slack of 1e-6 m for the arithmetic (`WIDTH_NOISE`) |
| `walls_touch` | a building whose walls touch so that the calculation has no roof for it: a corner on another wall, a courtyard at a corner or wall of the outline. The calculation's own test on the walls it takes (`MODEL-002`, within 1e-7 m, after they are put on common lines, `MODEL-026`), so what is saved has a roof there. Not walls on each other, which are told; a wall of no length is `zero_length_wall`. One stored with it, or crossing itself, may stay so when it is edited. A corner deleted is no refusal, though the wall that closes the gap runs through a corner that stays (the outer corner of an L with equal wings): the building had its corners there, `calc` names the missing roof, and the user goes on from it. That holds for a building that only lost corners, not for one whose corners were also moved or added, nor for a copy beside it |
| `wall_past_opposite` | a building turned over: a wall moved beyond the opposite one or the opposite corner (`edit::turned`), named by the wall that was moved. The end counts, whatever corners were put in or deleted in the same write: an outline that ran counter-clockwise, as every tool stores it, and now runs clockwise, or a triangle whose sides run back along their own lines. A building turned, mirrored or drawn anew is none, nor a triangle whose corner is dragged over the opposite wall. One stored clockwise is not judged: it may be the one that is put right; nor is one whose outline crossed itself, which runs round neither way |
| `direction_change` | a building wall that says a direction (a wall without length, `MODEL-021`) where the building has more of them than before the write, or a new building has one. A stored one stays, goes with its corner and its building, and can be deleted. Its direction alone cannot be cleared: that leaves a `zero_length_wall`. Not a dormer's cheeks |
| `zero_length_wall` | a building wall shorter than 1 cm that says no direction, two corners almost on one point, where the building has more of them than before the write, or a new building or a copy has one. The measure is the calculation's own (`MIN_WALL_LENGTH`; a wall of 1 cm is a wall), which has no roof for such a building. A stored one opens, is told as a problem, stays editable and goes with either of its corners. Not a dormer's cheeks |
| `eave_range`, `break_range`, `half_hip_range`, `height_range` | an eave, a pitch break, a half-hip, a building's height or a tower's base above 1000 m, typed or lifted there with the building |
| `overhang_range` | an overhang above 20 m |
| `material_unknown` | a material that is neither one of the five nor named in the job; also a name taken off the job's list while a wall, dormer, tower or hand-drawn line or face has its number |
| `priority_range` | a wall priority other than 0 and 1 |

A window, chimney, opening or dormer end that the calculation could only
leave out (no size, no corners, an outline that crosses itself) is refused in
the same place, with the code of the problem (`eave_negative`, `bad_size`,
`outline_crosses`, …). A tower with a tier the core
cannot calculate is refused by the tower tools and dialog only.

A roof window larger than what the windows before it left of its roof face is
refused too. The face is the one the calculation takes it off (`MODEL-019`): a
window the calculation books on a dormer uses up the dormer's face, not the house's
beside it, whichever was placed first, and one that reaches past the dormer
is measured on the house. On a dormer it is refused, and told with that
face's area, only where the house's face under it has no room for it and the
other windows there either, for the flatter roof of a dormer may be smaller than
a window that lies on it.

An outline crosses itself also where it does so exactly at one of its corners:
a corner on another corner, or on another wall, from which it goes on to the
other side. One that only touches there and turns back is no crossing: two
rooms that meet at a corner are a roof (`MODEL-002`), any other touch is
`walls_touch`.

An outline is judged as the calculation takes it: a direction change
(one stored) is no wall, and imported wall records do not count (`model::taken_outline`).

A building of the job that is moved, turned, mirrored or copied is as wide as
it was: its corners are rounded to millimetres there, which may take up to 2 mm
off its width, and it is not refused for that. An outline given with corners
rounded to millimetres is judged by these corners.

A hand-drawn face made into a building (`edit::face_to_part`, the editor and
MCP) gives walls held to the checks of any new wall (`edit::check_new_wall`):
a pitch from 2 (`MIN_PITCH_DEG`) to below 89.999 degrees (`GABLE_PITCH_DEG`),
an eave height and an overhang in their ranges. The face's own pitch is not
judged there: one stored with any pitch opens, is deleted and is made into a
building with a pitch a wall takes.

A wall is shifted parallel to itself (`edit::transform::shift_wall`, the editor
and MCP `edit_walls`), its neighbours stretched to meet it. A rounded corner at
its end goes along whole, along the wall behind it: the outline is that of the
sharp corners shifted and rounded then. The shift is refused, in every pose
alike, where there is no corner that could move: `shift_in_line`, the wall
beside it runs in line with it (within 0.01 as the sine of the angle, more for a
wall so short that corners rounded to millimetres turn it farther; one wall
drawn in two pieces); `shift_arc`, it runs on, without a corner, into an arc that is
no rounded corner (a semicircular end). Two walls of one length are a rounded corner
too (a radius of 0.2 to 0.28 m has no more) where they meet the walls beside them at half
the angle they meet each other at, within what rounding their corners to millimetres turns
them; `straighten_arc` takes such a corner back. The third refusal is
`shift_no_length`, the wall or the one beside it has no length.

A wall is bent by at most half its length, a semicircle, and by what rounding its two
corners to millimetres takes from that half (0.71 mm): a wall drawn 1 m long that a turn
left 0.9998 m long is bent by 0.5 m.

Only what the write introduces counts. A wall, building or tower that is as it
was is not judged; one that is changed may be no worse than it was. Each wall
counts for itself: a wall with such a value gives no other one the right to
it, and its own building's walls come before another's. A tower that reaches too far excuses itself and its copies, one for
one, and no other. The value goes along with its wall, to the pieces of a wall that is split
and to a copy of its building or tower; a building, wall or tier made anew has
no excuse in it. A revert is judged by the names of its result: a number they
do not cover is refused, unless the job it starts from or the recorded version
it goes back to held it without a name on the same wall or tier. An eave that no building
can have does not become the building's height (`RoofPart::freeze_height`), so
it can be put right. A list of operations and a
merged save are judged by the job they end in. A state that was stored comes
back by Undo or a revert as it was, also what was at fault only on the roof of
the restored buildings and the remaining ones together; what a revert mixes from
two states is judged as an edit. With `direction_change` and `zero_length_wall`
each building is judged against the one it was: the very same, else the one it
keeps most corners of, else the one it is moved, turned or mirrored, else the
one that shares a corner, else by its place. What fits no building this way is
refused only where no building left over could have been it. A state Undo brings back is such
a building too: it may be edited further before the save, and it excuses one
building, not a copy beside it. Buildings have no name of their own: one
that is replaced at its place by another with as many such walls is taken for it. With
these two codes a revert is refused only
where it leaves a building with more such walls than it had both in the job and in
the recorded version before the reverted step, so one an AI deleted comes back also
after a later edit. A stored job with such a value opens, calculates and stays
editable.

A save of the editor may carry more than one edit: after a save that
failed, or when two edits fall into one save. It is judged first as one
write. Where that is refused, it is judged edit by edit, on the states the
editor went through since the job it last read or wrote
(`commands::check_write_stepwise`, at most 32 states). Each step is a write
judged from the last state this rule took, the first from the stored job; a
step it refuses, a state over the limits (`INP-001`) too, is left out, as the
failed save of that edit alone would have been. The save is taken when the job that is saved is a write the rule takes
from the last of these states. So what the user
could save one edit at a time is never refused because the saves came
together, and nothing is taken that single saves would not take. The states
Undo and Redo put back count for every step. A restored state is one the store
held: read from the file, answered by a revert, or written by a save that went
through. Behind a step that was never saved stands the newest state before it
that was, so an edit the core refused does not excuse itself when Undo or Redo
comes back to it, and Undo or Redo to such a step sends the steps that lead to it from
that state. A save brings at most 32 restored states; the editor sends
the newest. When the steps lead to no state from which the job saved is taken, the refusal is the
one of the save as one write. The check as one write, with the restored states, has the
work bound of any write (`INP-004`); all the steps of one save
share one more. Where it runs out before a
step or a restored state is judged, the refusal of the save as one write
stands: running out of work never turns a refusal into a save. Edits not saved yet that are merged with another writer's save keep their
steps, each merged with that save, and are judged by them as the save is
(`check_save`). MCP has no such list: each call is a write of
its own, and a list of operations is judged by the job it ends in.

A state Undo or Redo put back comes with its own list of material names. It
excuses the number of a wall, tier, hand-drawn line or face only where that
state held it there without a name (`material_unknown`): a new item, or a name
taken off since, is judged as after any other edit. A state put back
whose building is in the job, changed or not, is used up by that building.

These are taken and only told, because captured roofs and existing
tests hold them (the refusal is dropped, not the test):

- a steep pitch. The ranges of the fields and tools stay as they are (up to
  178 degrees in the model, a plane that leans out, `MODEL-023`): walls of 89
  to 89.9 degrees are stored, and a captured dormer front has 100. A lower
  bound needs the owner's decision. The defaults in the settings keep their
  range too.
- two buildings on one place. A copy lands beside or on its original before it
  is moved away. `transform_part` over MCP alone refuses `copies` of which one
  would lie on the original (not moved, or turned all the way round): nobody is
  there to move it away.
- `walls_overlap`. Such a building is saved without a
  roof and named by the write's answer and the calculation; only the tools
  that make one building or place one object refuse it
  (`edit::buildable::check_new_problems`).

No wall with a length says a direction after an edit. A direction change stored
up to 1 cm long is a point (`MODEL-021`) and is on its corner: it is moved with the corner,
deleted with it, and a wall beside it is not shifted (`shift_no_length`). Deleted alone, the corner stays.

What is told: the notices
(`notices`): `unusual_pitch`, a roof plane steeper than 75 degrees, its
half-hip and pitch breaks too, but not a wall upright at 90 degrees nor a
curve of four pitch breaks or more (a half-hip of 90 degrees is told: it
changes nothing). A direction change is told what it does not share with the
wall after it, and that it is one: `direction_change_stored`, one notice for
each building that has one; `steep_pitch`, an eave without a pitch
break from 60 to 75 degrees, where percent may have been typed as degrees;
`unusual_size`, a building whose shorter side is under 1 m, or whose longer
one is over 200 m though none of its walls is. The warning
`buildings_coincide` of the calculation is for two buildings that cover each
other by 70 % or more.

A building the calculation cannot take after it straightens the outline, so
that nothing of it is left, has an error and is never silently missing from a
complete roof.

Dormers and roof objects: a write that gives a dormer, chimney, roof window or
opening a value no roof has is refused with its code and the object
(`edit::values`, one check with the wall and overlap rules in
`edit::check_written`): the editor's saves, every MCP write, the job a write is
merged onto and a revert.

| Code | Refused |
| --- | --- |
| `dormer_below_roof` | the eave lies below the roof under the middle of the front, or a front corner lies under another roof (below), by one tolerance: where a dormer is made or edited, and by a move or a copy. One that comes with a job written whole is stored and told |
| `dormer_pitch`, `dormer_segments` | a plane under 2 degrees or, from 89.999 (`GABLE_PITCH_DEG`), upright as a gable (`MODEL-005`), the bound of a wall's pitch too: the calculation leaves such a dormer out. One stored with it stays and may be put right |
| `dormer_direction` | the front is turned more than 45 degrees off the fall line of the face under its middle, read there and 1 cm before and behind it: the face it suits best counts. What the rounding of its two ends to millimetres turns a front is no fault; no more than that is let through. Not on a level roof. A dormer added without a direction looks straight down the face under its start; where the middle of its front then lies on another face, it takes a direction that suits that one; where it lies on no face, past a verge or an eave, the front stays straight and is judged so (`object_off_roof`). One whose start lies off the roof looks straight out of the nearest eave wall and is never turned to bring its front onto the roof: in front of the eave it is refused as with that direction given (`object_off_roof`, `INP-006`) (`edit::dormers::default_angle`, the editor and MCP alike) |
| `dormer_too_high` | the top the calculation gives the dormer taken alone (`MODEL-020`, the `dormer_above_roof` it warns of) is more than 2 m above the highest point of its building's roof. A shed roof as steep as the roof or steeper never meets it and rises to the far eave. A shed dormer added, or made one, without a front pitch gets one it is not refused for: 15 degrees where it is then flatter than the roof under its front and not too high; else half that roof's pitch (at most 7.5), halved again down to 2 degrees until it is (`edit::dormers::default_front_pitch`, the editor and MCP alike; a trapezoid dormer only where 15 makes it too high; one of these two kinds made the other keeps the pitch it had where it is not refused with it, `edit::dormers::front_pitch_of_kind`). A pitch that is typed is never changed. Where the building lies does not matter: a dormer the calculation leaves out far from the origin is judged by the height it is calculated with near it, and one left out there too by its own values |
| `dormer_width` | a front under 0.1 m (less 1.5 mm, the rounding of the plan to the millimetre) |
| `dormer_overhang` | a front or side overhang over 3 m |
| `dormer_half_hip` | a half-hip that does not start above the dormer's eave and below its ridge |
| `object_too_small` | a side under 0.05 m: a typed width or depth as it is typed, at every turn (the corners of a turned object are rounded to millimetres, so a 0.049 cannot be told from them). 0.05 is enough wherever the object stands: a typed rectangle gets its first corner in whole millimetres and the others measured from that one, so its sides do not depend on its place. An outline given by its corners is measured on these, one that is turned with the millimetre its corners are rounded by. A negative size is refused, not turned over. One as small the job holds may be sent back, moved and made larger, not smaller by more than the millimetre its corners are rounded by; it excuses no other object (below) |
| `chimney_height` | a top under the ground, or more than 20 m above the roof under it (one measure, below). One under the roof (0: no height given) is stored and told |

Over a front corner of a dormer every roof counts that lies over it, of any wall
of any building, other than the plane the dormer stands on as seen from its own
wall: the calculated face under the middle of the front, or another stretch of the
same wall's profile (a pitch break), is the dormer's own, so the uphill corner of a
front turned there is not judged.

- Followed along the front from the corner to its middle, an overhang over the
  corner is left out when it stays above the top of the dormer's front wall and
  above the roof the dormer stands on all the way, by more than the rounding, and so
  never meets the two: it hangs in the air, high above the middle too or ending
  before it. It is judged when on that way it comes down to the top of the front
  wall or below it (the wall goes up through it), or onto the roof the dormer stands
  on (a valley). This holds on the dormer's own face and off it (past a hip or a
  verge), and for another wall of the same building as for another building: a taller
  house's overhang beside the dormer, a wing's whose eave is higher than the roof
  there. An overhang is a roof with another one under it or outside the walls of its
  building; a front that runs into the walls of a taller building is under no such.
  A roof comes down onto the dormer's own also where the eaves of the two meet in an
  inner corner and the front passes the corner no more than 2 cm (`MIN_WIDTH`)
  outside.
- Every other roof is judged: the corner is refused where it lies under it, and the
  roof is higher there than the plane the middle stands on (past a hip it mostly
  falls). So a wing whose roof comes down onto the dormer's face is a valley,
  drawn in one outline with the house or as a building of its own; the calculation
  keeps the strip of the house's face under the wing's overhang in both.

The roof is read at the corner itself, never a face beside it drawn on to it; at the
wall of a higher building the front ends at, it is the roof on the front's side. The
reason is that no dormer is built across a valley; what is judged is the roof of
another wall at the corner. A curved wall is drawn in
straight pieces, each a wall: a corner at most 5 cm (`MAX_UNDER_FACET`) under any
facet of the same arc (`edit::arcs::arc_run`) is not refused, one that lies
deeper is.

Open: so two fronts are refused that cross no valley, both on a wall with a
concave pitch break (25 degrees, then 50): one turned so that its corner lies
past a hip under the steeper face of the other wall (hip ends of 40 degrees), and
one turned across the joint of two joined row houses, whose roof is one plane
there but belongs to two walls. And a front across the seam of a curved wall is
refused, at only 1 cm under the next facet, where the arc is not known for one:
turned as a whole a house has its corners stored to the millimetre, and of the
fronts across every inner seam at 18 turns 18 % were refused on facets of 0.58 m
and 26 % on facets of 0.46 m (none with corners to 0.1 mm) (L-1).

A dormer on a wall with a pitch break at exactly the eave height has the figures and
the answer it has on a wall of the break's pitch: its roof rises with that from the
eave up (`MODEL-006`). The profile of a dormer's own cheek is read the same way, a
break stored up to 5 mm (`DRAWN_EPS`) below its eave as one at the eave.

A dormer added without a height gets a front wall of 1 m; where its top would
then be too high, its eave comes down by as much, as far as the front wall
allows (`edit::dormers::fit_default_eave`): it is not refused for a height
nobody gave. A shed or trapezoid dormer comes down by the rounding of its
defaults only, up to 3 cm: beyond that its front pitch is the reason.

A dormer given another kind or pitch keeps its front wall, and its eave, at the
edge of the overhang, follows; a pointed one has no front wall and its eave
stays on the roof. One core function says so for MCP `update_dormer`, the
editor's dormer bar and its dormer window (`edit::dormers::reshaped`). An eave
given with the change is taken as given. The same function keeps the front wall
of a round dormer given another number of segments.

Open: MCP `update_dormer` and the editor's dormer bar and window do not ask it
for the segments yet, so there the eave stays and the front wall of a round
dormer with a side overhang changes (sections mcp and ui of the whole-app test
2026-12-31).

An edit of the walls that is refused (a length, a corner typed or dragged, a
corner deleted), also for what it does to the objects,
leaves the editor's plan as it was before it, with the reason, and the edits
after it are saved.

A mirrored building keeps each roof window at its place on the mirrored face.
One whose foot hangs over the edge of the roof belongs to the face beside it and
hangs over the mirrored edge as far
(`edit::transform::window_alongs_on`), so no figure changes and a second mirror
gives the job back.

How far a chimney stands above the roof is measured in one place
(`edit::facts::above_roof`) for the refusal, the notices, the default top, the
object bar and `get_project`: from the highest point of the roof as built under
the whole plan of the chimney, so from the ridge it stands across and from the
roof of the dormer it stands on (`upper`; `lower` from the lowest point). A
refusal shows its value with as many decimals as it takes to read past the
bound.

A dormer whose front is of no standard kind is judged by its own values and
its height, every dormer on a flat roof by its own values only. Refused is
what the write introduces: an object that stands as it stood is not judged,
and one that breaks a rule already may be edited, moved and copied as long as it does not break it
further, measured on its old roof and on the walls as they are now. It excuses
itself and its copies, no other object: one the job has is compared with itself
(the one that stands unchanged, else the one of its number, and where the write
deletes some the one nearest to it), however like a stored faulty one it is, and
only a new one with the stored one it is a copy of, by its size. Which one a
write deleted is a guess. So where it leaves fewer objects, one that its own
stored object does not excuse is excused by another faulty one of its size that
is none of the objects left: a faulty one moved past the place of a deleted
sound one. One stored fault excuses one object in this way. Every route
gives the same answer. Undo
brings back what was there; a revert is refused only for what neither the job
nor the version it goes back to had.

A building moved, turned, mirrored or copied with its dormers and chimneys (one
motion of both, as `INP-005` takes it) changes nothing between them: where they
face, how high they stand and how deep they lie is not judged anew, also when
the building comes under a higher roof, which is told. So does a chimney,
opening or window a wall edit left partly off the roof: as far off as it was, it
is no new `object_off_roof`. A window stores no direction, and on a flat roof
its sides stay along the axes, so that one at the edge may stand over it once
the building is turned. An edit of the object itself is judged by how far
off the roof it lay and lies (`INP-006`). A chimney that lies under the roof keeps
its depth when it follows the slope, so its height may become less than 0. What
the rounding of corners to millimetres does, times the slope of the roof in
height, is no fault.

A dormer that names its host wall (`MODEL-020`) and is moved or turned, over MCP
or in the editor's bar and dialog, takes that record along with its front
(`edit::dormers::host_wall_after`), as `transform_items` does: on another slope
it names no wall any more and the dormer is calculated as one made there.

A rule is skipped only for a job too complex to calculate by itself (`INP-004`),
not where only the job before it was: then what that one held unchanged is all
that is excused. Nor for objects stored in each other that take long to compare
(`INP-005`): those have steps of their own. One that
finds another calculation still running waits for it to end. A check that fails
inside, or a roof it needs whose calculation breaks off, refuses the write on
every route with `internal`: a save of the editor, an MCP write, one merged onto
another writer's and a revert; nothing is written. What a stored state held is
not measured again, so such a state saves, comes back by Undo and is reverted to
also then.

`dormer_too_high` departs from `MODEL-020`, which builds a dormer that stands
above the roof as drawn and warns (`dormer_above_roof`): up to 2 m that holds
for an edit too, above 2 m no edit introduces one. A stored one calculates and
warns as before and may be edited towards better.

A wall edit is not refused for what it does to the objects on the roof: the
roofer turns the roof first and the dormers after. One exception is `INP-005`:
an edit that would put two objects in one place, such as a flatter roof on which
a dormer runs into a chimney, is refused (`objects_overlap`). What it leaves, and what is
odd but may be meant, the job is told as `input_notices`, in the Results and
the roof check: `dormer_below_roof`, `dormer_direction`, `chimney_below_roof`,
also when another building's roof goes over them; `chimney_too_high`, a stored
top more than 20 m above the roof; `object_on_taller_building`,
a window or opening within the walls of a building that another one's eave is
higher than the whole of; `unusual_object_size`, a window or chimney side over
3 m or any object that takes more than half of its face, a flat roof's too, and
a dormer's own where the object lies wholly on a dormer's roof;
`unusual_pitch`, a dormer's plane over 75 degrees (a round one's cheeks aside). The figures do
not change.

Flat roofs, towers and hand-drawn items: a write is refused, with its code and
the item it is on, when it introduces one of these (`edit::special`):

| Code | Refused |
|---|---|
| `tower_tier_size` | a tier that reaches more than 20 m out from the shaft, its curve included. On every write (`edit::check_written`) |
| `flat_roof_dormer` | a dormer added to a job whose roof is flat and stays so, on every write, a copy of a dormer too. A building is copied with its own; one the job has may be moved, changed and deleted |
| `below_ground` | a building height that would put a dormer, chimney or hand-drawn line of the building below the ground (`edit::height`). Nothing is clamped. A tower that goes below the ground with its building is refused too, with the tower's own code: `tower_overhang` when the eave of its overhang does, else `tower_base`. A chimney at height 0 (none given) or below goes down with its roof. A hand-drawn line moves whole, so that its length stays; an end at height 0 lies on no roof (`GEO-012`) and refuses nothing: `line_below_ground` says where it went |

A hip helper with a hip of 0 or less gives no pitch.

A flat roof is checked as a pitched one is: buildings on one level that lie on
each other (`overlapping_faces`) or run on inside a higher building
(`hidden_under_neighbour`) count twice; a second material on its walls is not
used (`merged_materials`, code `flat_roof`); objects beside it, on each other
or larger than it are told and beside it do not count as on the roof; its
dormers are left out of the counts.

What stands in a stored job, or an edit of the walls leaves behind, is told by
the calculation and never refused. Warnings: `object_partly_off_roof` (a
window, chimney or opening with a part of its plan beside the roof),
`window_past_face` (a window deducted only in part, because it runs past its
face, while the price-sheet list takes it whole; with `code` `no_face` one
deducted neither here nor in the list, its foot on the ridge or the top edge of the roof, `GEO-005`), `tower_roof_blocked` (a
tower's roof through another tower's shaft or a higher building beside it),
`doubled_line` with `line` (a hand-drawn line on a calculated line of its code,
a tower's too, or on another hand-drawn line; up to 5 cm beside it, a step of
the plan's grid. It is compared in plan with the calculated ones, whatever its heights: a pitch, an eave or a
building height changed afterwards leaves it inside the roof or in the air, and it still counts twice. It is a
line of its own only where at its heights, within 10 cm, it lies on another calculated roof, a tower's too, than the
one that has the calculated line there, or
1 m or more above that line; one from the roof down to height 0 has its notice (`on_ground`) already. Two hand-drawn lines are the same within 10 cm of height). Notices: `unusual_face_size` (over 10 000 m²,
or over 1000 m from every building), `unusual_face_pitch` (over 75 degrees),
`line_not_level` (an eave or ridge whose ends differ by over 50 cm and 0.1 of
its plan length, and that lies on no eave or ridge of the roof; with `code` `on_ground` a line of
any counted code from the roof down to height 0, `GEO-012`), `line_below_ground`, `line_typed_length` (over ten times the
drawn length), `unusual_tower_height` (a base or a roof over 30 m), `unusual_tower_size` (a
roof that reaches over 3 m beyond its shaft, its overhang included, or is over
three times as wide), `tower_tier_on_point` (a tier wider than 0.5 m on one that
ends in a point: it calculates, but nothing carries it; a narrower one is a
finial). No figure
changes for any of them. One fact is told once: a window over a covered house
is `object_on_taller_building` alone, unless it also runs past its face or the
roof. An object beside a flat roof with a side on its very edge, for which nothing
is deducted, is told as off the roof.

What an edit leaves behind: no edit is refused for what stays without its
building or its roof; the job says it until it is deleted. Warnings:
`flat_roof_dormer` (a dormer on a roof made flat, or brought back onto one by a
revert: kept, left out of the figures and the counts), `manual_without_building`
(the hand-drawn faces and lines that count and lie farther from the eaves of
every building of the job than they are large; one warning for all of them, none
in a job without a building, which may be of hand-drawn faces alone (told there by the notice `manual_only`, `PROD-011`); a face told as `unusual_face_size` for its distance is not told again),
`tower_without_building` (a shaft over 1 m farther from the eaves of every
building than its own overhang, but within 20 m of one; farther off, or in a job
without a building, it stands free, `MODEL-019`). A wall made shorter leaves its towers where they are; an outline given
anew (MCP `set_outline`) deletes those that stood on the old one and stand on no
building, and names them (`removed_with_outline`). A hand-drawn line that lay on
the roof and does not after an edit of the walls (a pitch, an eave, the outline, a roof made flat)
or of a dormer or a tower (deleted, or its roof moved) is told by that edit, `line_off_roof` (`GEO-012`): in the
editor, one message with how many lines there are and the first of them, and in the
answer of the MCP write, every one of them (`lines_off_roof`). It is no warning of the job: a line
may be drawn off the roof on purpose, and the job does not say which it was. When the last building of a
job is deleted and hand-drawn lines, faces or towers stay, the question of the
editor and the answer of `delete_items` (`stays_without_building`) say how many
of each.

A hand-drawn line with a negative typed length (`line_length`) and a face with a
pitch outside 0 to 89.9 degrees (`face_pitch`) are problems of the job
(`Project::problems`): no write adds one, a stored one opens, stays editable, is
left out of the figures and makes the job partial. The library card's
`roof_state` is the one `calc` gives, for these and every other input left out.

A new hand-drawn face is refused where its area would count wrong: its outline
crosses itself, folds back along an edge or lies on one line (`face_crosses`),
or it covers part of its area twice, walked round twice or with a loop inside
that turns the same way (`face_overlaps_itself`, `model::covers_twice`). One
whose parts only touch and turn the same way is taken. A stored one opens and
stays as it is.

An outline given anew keeps the roof of each wall, whichever corner it starts at
and whichever way round it goes (`edit::outline`). A building that still stands was changed in place and there is
no shift: a new wall lies between the same two corners as an old one with the
building on the same side, or an old corner is still a corner of the same kind.
Corners are of the same kind where the wall that ends there and the wall that
starts there both run the same ways (within 2.5 degrees), both outlines taken the
same way round, whichever way they are given; a corner is where it was within 1 cm
(corners written to centimetres). This only rules a shift out; which
old wall each new one is, the list below says. (A building moved by just its own
width has old corners and a wall between two of them too, but of another kind and
on its other side.) Otherwise the building was moved by the shift that puts the
most old corners on new ones of the same kind (within 2 mm in all, each written to
millimetres), at least two; of several with as many the shortest counts, then the
first by x, then y. No shift takes part as one of length 0, and one of up to 4 mm
counts as none. The shift is taken off first: the old walls are compared with
the new ones as if they stood shifted, so an outline moved and changed in one
call gives every wall the definition, and the answer the new walls (`new_walls`)
and the changes of `roof_continues`, that the same outline changed in place
gives. Only the answer of `set_outline` tells the changes so; every other list of
changes, the stored log included, compares the corners as they are. They are
always those of the building written: where another writer made the list of
buildings longer or shorter meanwhile, or changed the walls of a building that
gets another count of them, the call is refused and nothing is saved. The windows,
chimneys and other objects stay where they are, as after `set_outline` with a move
alone. Each wall is by the first of these that holds:

1. It has the old corners, listed from any of them and either way round: nothing
   changes, direction changes included. The walls keep their order and numbers,
   nothing is saved and the log gets no entry.
2. It has as many corners and is the old outline moved, turned by any angle,
   scaled (evenly, or along the axes of the plan or of its longest wall),
   mirrored, or corrected so that every wall runs as it did within 5 degrees
   once the common turn is taken off: the walls keep their roofs and direction
   changes in their order in the list. A building that still stands (above), or
   whose outline is the same line in the plan, is read in place: it was not
   turned and not mirrored, only corrected. So a U given as its mirror image
   where it stands has one leg made shorter and the other longer, whichever
   corner comes first; the mirror tool mirrors a building. Any other building is
   the first of these that fits, by how far its corners lie off: exactly (2 cm)
   moved only, turned, or mirrored; where nothing fits exactly, corrected without
   a turn if that is off by no more than 10 cm beyond the best fit (so a nearly
   square house made a little wider is not turned); turned (10 cm); not turned but
   of another size; turned and of another size. Where
   several turns fit alike (a rectangle, a square), it was not turned, else given
   in the order it had, else turned the least. A rectangle turned by exactly 180
   degrees is so read as moved: its figures are the same.
3. Otherwise a new wall is the old one between the same two corners, else the one
   it lies along (within 1 cm where both stand, over more than 2 cm or half of the
   shorter one, the longest shared piece first), else the one that
   starts or ends at the same corner (within 1 cm) and turned by less than 60
   degrees, else the one that stood in its position: between the same walls found
   before it. A piece of a wall that was cut, and a wall on the line of one that
   is found, count as found, so what lies between two pieces of one wall is no
   old wall. In one position as many walls as before, each turned by less than 60
   degrees, are the old ones in their order; else an old wall is the longest of
   the new ones that run its way (within 2.5 degrees), by more than 1 cm, so the cheek of a porch or bay does not
   get the roof of the long wall beside it; this counts for all walls in that
   position, also where they lie apart (two recesses down to the same wall). Where several old walls are left in
   one position, a new one is the one of them that stood there (the only one
   within 10 cm beside it, over half of the shorter one, and the shorter one more
   than two thirds as long as the longer), else the one that is
   both the longest and the nearest, and only if the building bends the same way at its ends. Where that
   cannot be told the wall is new; the definition of a wall that is gone goes
   with it. No definition goes to a wall that runs across or against its old one.
   An old wall is one new wall: of a wall cut in two in its place the longer piece
   keeps the roof and the other one is new. Direction changes are dropped.
4. A wall that is no old one gets the eave most walls of the building have,
   never a gable. Every wall that is no old one is named in the answer
   (`new_walls`), the shorter piece of a cut wall too where it keeps the
   definition (`PROD-013`).

`edit::outline::match_walls` also returns which old wall each new one has its
definition from, by the numbers of the stored building, and none for a new wall: for each wall of the building after the call, whose order
is the stored one for the same corners. Where several name one old wall, the one
that is not in `new_walls` is that wall.

Open, because the corners alone do not say what was meant:

- a building whose corners repeat (a terrace, a stair, two corners inside one
  straight wall) moved by just one repeat keeps a corner or a wall and is read as
  changed in place;
- a building moved and changed so that fewer than two of its corners are left of
  the same kind (a rectangle with a wall bent and made longer) has no shift and
  is compared where it stood;
- an outline changed in place so that neither a wall nor a corner of the same
  kind stays may be read as moved;
- an outline moved and changed so that another shift puts as many or more corners
  on new ones of the same kind is matched under that one (of as many, the
  shortest). A gable house moved, made longer and with a porch cut from a corner
  can so give a gable to the short porch wall; the wall that lost it is named
  (`new_walls`). Where a house is moved and lengthened and a corner is put into a
  wall past which the roof goes on, `roof_continues` can go there; the loss is
  told;
- a wing taken down and a porch, bay or recess added so that as many walls run the
  same ways in the same order as before is read as the wing made lower and wider,
  and its gable goes to the wall in its place without being named: in the whole
  outline (2; an L 14 x 6 m with gables on walls 1 and 4 given as (0,0) (14,0)
  (14,4) (11,4) (11,6) (0,6) has a gable at the back), and with another count of
  corners in one position between walls that are found (3; a T, a Z, a cross). In
  the sweep of 2027-01-02 that was 87 of 1,249 outlines changed in place and 140
  of 1,172 also moved (before this rule 1,204 and 1,137);
- a wall that comes to lie within 1 cm on the line of a shorter one that is gone is
  that wall (3): a house of 12 m made deeper just to the end of its 3 m bay has the
  roof of that end, a gable included, on the whole wall and it is not named;
- a bay that is gone whose end was longer than each piece of the wall beside it
  gives its roof to the whole wall, unnamed (3, the longest): a wall of 12 m with a
  centred bay of 4.1 m and 1 m, the house then made 8.6 to 10 m deep without it;
- of a wall that was moved and cut in two, the piece that starts nearer to the
  old wall's start keeps the roof, be it the shorter one; the other is named
  (decision D2 of 2027-01-02 wants the longer one, as in 3);
- a rectangle or a square turned by more than 5 degrees and listed from another
  corner is read in the order of the list, so its roof may be turned by half or a
  quarter (decision D5 of 2027-01-02 wants the smallest turn);
- a rectangle turned and made another size in one call is read in the order of the
  list;
- one turned, mirrored or scaled and given other corners in the same call is
  matched by the corners that happen to fit, under a shift or under none;
- one moved and changed in one call, its corners written to centimetres on other
  millimetres than the stored ones, may have no shift or another one: a shift
  wants its corners within 2 mm.

A tower stands on a building when its centre lies within the walls or on them, a
corner included, up to 5 cm beside them and however the building is turned
(`edit::transform::tower_on`). It moves, turns, is copied and is deleted with the
building when it stands on no other, and rises with it.

A hand-drawn line or face belongs to the building on whose roof it lies in plan
(`edit::transform::DrawnOn`). The first of these that holds for any building says
which; where it holds for two, the line belongs to neither:

1. all its ends (corners) lie on the eaves and verges of the building, up to 5 cm
   beside them: a line along an eave, a ridge from verge to verge;
2. its middle lies within the walls, more than 5 cm from them;
3. its middle lies within the eaves (the walls with their overhangs) or up to
   5 cm beside them.

It moves, turns, is mirrored and copied with its building, and a line rises with
it. A mirror turns a left verge line (`OL`) into a right one (`OR`) and back, as
it does the building's own. A deleted building leaves its hand-drawn lines and
faces (see above).

A dormer is deleted with the chimneys, windows and openings that belong to it
(`INP-005`: wholly on its own roof), in the editor, whose question names them,
and over MCP (`removed_with_dormers`); one Undo brings all of it back. In a job
too complex to calculate the dormer goes alone.

- Status: enforced
- Kind: decision
- Source: Fable decision 2026-12-26 on the owner rule of 2026-12-24 (the core refuses what makes no sense in the real world); owner decision 2026-12-29 (no wall without length); Fable decision 2026-12-29 (review 2026-12-27 ERR-007, TEST-003: a save that carries several edits); issue #128 (names after Undo); orchestrator decision 2026-12-31, hunt whole-objects DORM-01 (start off the roof), DORM-02 (front corners, on the owner's word of 2026-11-30 that no dormer is built across a valley; the roof read at the corner, 2027-01-01; only off the dormer's own face, 2027-01-02), R2A-01 (a middle beside the roof, 2027-01-02), R2A-06 and L-2 (the facets of a curved wall, 2027-01-02), N-1, N-2, N-3 and P-1 (one rule for an overhang in the air, measured against the dormer's front wall too, 2027-01-02), DORM-06 (`reshaped` keeps the front wall for segments), R2A-04 (a stored fault excuses only its own object), MODEL-R1-02 (a break at the eave, 2027-01-02), R2C-01 (past a deleted one); orchestrator decision 2027-01-02, hunt whole-mcp R2-O3 (a face that covers its area twice)
- Oracle: `crates/tectora-core/src/store/tests/summary.rs::a_card_has_the_roof_state_calc_gives`
- Oracle: `crates/tectora-mcp/src/tests/trash.rs::the_list_has_the_roof_state_of_calc_and_no_hidden_files`
- Oracle: `crates/tectora-core/tests/dormer_windows.rs`
- Oracle: `crates/tectora-core/tests/dormer_windows.rs::a_window_beside_the_dormer_is_taken_in_either_order`
- Oracle: `crates/tectora-core/tests/dormer_windows.rs::a_window_that_reaches_past_the_dormer_is_measured_on_the_house`
- Oracle: `crates/tectora-core/tests/save_steps.rs::edits_taken_one_by_one_are_taken_in_one_save`
- Oracle: `crates/tectora-core/tests/save_steps.rs::a_step_no_single_save_takes_is_still_refused`
- Oracle: `crates/tectora-core/tests/save_steps.rs::a_refused_step_is_left_out_and_the_next_is_judged_from_the_last_good_one`
- Oracle: `crates/tectora-core/tests/save_steps.rs::a_wall_put_back_is_no_excuse_for_another_building_in_the_steps`
- Oracle: `crates/tectora-core/tests/save_steps.rs::a_save_taken_as_one_write_is_not_judged_by_its_steps`
- Oracle: `crates/tectora-core/tests/save_steps.rs::more_states_than_the_limit_are_refused`
- Oracle: `crates/tectora-core/tests/save_steps.rs::a_wall_put_back_stays_when_its_building_is_moved_and_cut_since`
- Oracle: `crates/tectora-core/tests/restored_states.rs`
- Oracle: `crates/tectora-core/tests/restored_states.rs::more_than_32_states_put_back_are_refused`
- Oracle: `crates/tectora-core/tests/restored_states.rs::undo_to_a_step_between_two_saves_is_excused_by_the_stored_state_before_it`
- Oracle: `app/src/lib/savesteps.test.ts`
- Oracle: `app/e2e/held-saves.e2e.ts`
- Oracle: `crates/tectora-core/tests/save_steps_command.rs`
- Oracle: `crates/tectora-core/src/commands.rs::states_put_back_that_use_up_the_work_do_not_excuse_a_refused_save`
- Oracle: `crates/tectora-core/src/commands.rs::the_steps_of_one_save_share_one_work_bound`
- Oracle: `crates/tectora-core/src/commands.rs::a_step_too_complex_to_judge_passes_nothing`
- Oracle: `crates/tectora-mcp/src/tests/save_steps.rs`
- Oracle: `crates/tectora-core/tests/buildable.rs::a_face_becomes_a_building_only_with_walls_a_new_building_takes`
- Oracle: `crates/tectora-mcp/src/tests/editor_tools.rs::a_face_becomes_no_building_with_a_pitch_no_new_wall_takes`
- Oracle: `crates/tectora-mcp/src/tests/hunt_whole_r2_obj.rs::a_face_that_covers_its_area_twice_is_refused`
- Oracle: `crates/tectora-mcp/src/tests/hunt_whole_r2_obj.rs::only_a_face_with_area_covered_twice_is_told_apart_from_one_that_touches_itself`
- Oracle: `crates/tectora-core/tests/check_cases.rs`
- Oracle: `crates/tectora-mcp/src/tests/hunt_whole_r2_obj.rs::other_segments_keep_the_front_wall_of_a_round_dormer`
- Oracle: `crates/tectora-core/tests/buildable.rs`
- Oracle: `crates/tectora-core/tests/stored_direction_change.rs`
- Oracle: `crates/tectora-core/tests/point_walls.rs`
- Oracle: `crates/tectora-mcp/src/tests/point_walls.rs`
- Oracle: `crates/tectora-mcp/src/tests/direction_change.rs`
- Oracle: `crates/tectora-core/src/notices.rs::a_stored_direction_change_is_told`
- Oracle: `crates/tectora-core/src/examples.rs::no_example_has_a_direction_change`
- Oracle: `crates/tectora-core/tests/shapes_in_every_pose.rs`
- Oracle: `crates/tectora-mcp/src/tests/buildable.rs::a_wall_is_shifted_parallel_to_itself_or_not_at_all`
- Oracle: `crates/tectora-mcp/src/tests/buildable.rs::a_building_is_turned_and_moved_wherever_it_may_stand`
- Oracle: `crates/tectora-core/src/notices.rs::a_pitch_that_may_be_percent_is_a_notice`
- Oracle: `crates/tectora-core/src/notices.rs::an_upright_half_hip_is_a_notice`
- Oracle: `crates/tectora-core/src/notices.rs::an_unusual_direction_change_is_a_notice`
- Oracle: `crates/tectora-core/src/notices.rs::a_building_far_too_small_or_large_is_a_notice`
- Oracle: `crates/tectora-core/src/store/tests/revert.rs::a_revert_mixes_no_roof_an_edit_could_not_make`
- Oracle: `crates/tectora-core/src/store/tests/revert.rs::a_revert_brings_back_a_stored_outline_no_edit_may_make`
- Oracle: `crates/tectora-core/src/store/tests/revert.rs::a_revert_whose_check_fails_is_refused`
- Oracle: `crates/tectora-core/src/store/tests/revert.rs::a_stored_state_comes_back_though_its_check_would_fail`
- Oracle: `crates/tectora-core/src/edit/judging.rs::a_save_whose_check_fails_is_refused`
- Oracle: `crates/tectora-core/src/edit/judging.rs::a_stored_state_saves_though_its_check_would_fail`
- Oracle: `crates/tectora-mcp/src/tests/same_place.rs::a_write_whose_check_fails_is_refused_and_saves_nothing`
- Oracle: `crates/tectora-mcp/src/tests/buildable.rs::an_outline_no_building_has_is_refused_and_saves_nothing`
- Oracle: `crates/tectora-mcp/src/tests/buildable.rs::corners_and_direction_changes_in_the_same_list_hide_nothing`
- Oracle: `crates/tectora-core/src/store/tests/revert.rs::a_revert_leaves_no_material_without_its_name`
- Oracle: `crates/tectora-mcp/src/tests/buildable.rs::a_new_building_takes_no_stored_value_for_an_excuse`
- Oracle: `crates/tectora-mcp/src/tests/buildable.rs::a_wall_past_the_opposite_one_is_named_itself`
- Oracle: `crates/tectora-mcp/src/tests/buildable.rs::a_stored_violation_is_put_right_and_lends_nothing`
- Oracle: `crates/tectora-mcp/src/tests/buildable.rs::a_wall_with_a_stored_fault_takes_another_change`
- Oracle: `crates/tectora-mcp/src/tests/buildable.rs::an_upright_half_hip_is_told_and_a_copy_says_it_too`
- Oracle: `crates/tectora-mcp/src/tests/buildable.rs::a_change_merged_onto_another_writers_is_judged_again`
- Oracle: `crates/tectora-core/tests/object_values.rs`
- Oracle: `crates/tectora-mcp/src/tests/object_values.rs::a_dormer_no_roof_has_is_refused_and_saves_nothing`
- Oracle: `crates/tectora-core/tests/input_checks.rs::a_dormer_pitch_is_refused_from_where_it_is_a_gable`
- Oracle: `crates/tectora-mcp/src/tests/object_values.rs::a_dormer_pitch_the_calculation_takes_for_a_gable_is_refused`
- Oracle: `crates/tectora-mcp/src/tests/object_values.rs::a_dormer_material_of_0_is_refused_as_for_a_wall`
- Oracle: `crates/tectora-mcp/src/tests/object_values.rs::a_dormer_turned_off_the_eave_is_calculated_as_the_guide_says`
- Oracle: `crates/tectora-core/tests/object_values.rs::a_shed_dormer_as_steep_as_its_roof_is_too_high`
- Oracle: `crates/tectora-core/tests/object_values.rs::the_height_of_a_dormer_is_the_calculated_one`
- Oracle: `crates/tectora-core/tests/object_values.rs::a_stored_fault_moves_turns_and_mirrors_with_its_building`
- Oracle: `crates/tectora-core/tests/object_values.rs::a_pointed_dormer_on_a_very_steep_roof_takes_every_pose`
- Oracle: `crates/tectora-core/tests/object_values.rs::only_a_dormer_that_goes_with_its_building_is_taken_as_it_is`
- Oracle: `crates/tectora-core/tests/object_values.rs::a_building_goes_under_a_higher_roof_with_its_dormer`
- Oracle: `crates/tectora-core/tests/object_values.rs::a_chimney_without_a_height_follows_its_roof_down`
- Oracle: `crates/tectora-core/tests/object_values.rs::a_chimney_far_too_high_is_told`
- Oracle: `crates/tectora-core/tests/object_values.rs::an_unusually_large_object_on_a_flat_roof_is_told`
- Oracle: `crates/tectora-core/tests/object_values.rs::a_window_too_small_may_get_larger`
- Oracle: `crates/tectora-core/tests/object_values.rs::a_steep_dormer_is_told`
- Oracle: `crates/tectora-core/tests/object_values.rs::a_dormer_of_no_standard_kind_is_too_high_too`
- Oracle: `crates/tectora-core/tests/object_measures.rs`
- Oracle: `crates/tectora-core/src/edit/dormers.rs::suits_every_place_of_a_roof`
- Oracle: `crates/tectora-core/tests/dormer_fronts.rs::a_dormer_with_a_front_corner_under_the_roof_is_refused`
- Oracle: `crates/tectora-core/tests/dormer_fronts.rs::a_front_on_a_plain_face_or_across_a_hip_is_taken`
- Oracle: `crates/tectora-core/tests/dormer_fronts.rs::a_front_turned_on_one_face_is_taken`
- Oracle: `crates/tectora-core/tests/dormer_fronts.rs::a_front_corner_under_a_neighbours_overhang_is_taken`
- Oracle: `crates/tectora-core/tests/dormer_fronts.rs::a_front_corner_under_a_wings_overhang_past_the_valley_is_refused`
- Oracle: `crates/tectora-core/tests/dormer_fronts.rs::a_front_with_its_middle_on_the_valley_line_is_refused`
- Oracle: `crates/tectora-core/tests/dormer_fronts.rs::a_wing_with_a_higher_eave_counts_from_where_its_valley_starts`
- Oracle: `crates/tectora-core/tests/dormer_fronts.rs::a_front_out_over_the_eave_of_an_l_is_refused_past_the_valley`
- Oracle: `crates/tectora-core/tests/dormer_fronts.rs::a_front_turned_over_a_concave_pitch_break_is_taken`
- Oracle: `crates/tectora-core/tests/dormer_fronts.rs::a_turned_front_beside_a_pitch_break_is_taken`
- Oracle: `crates/tectora-core/tests/dormer_fronts.rs::a_front_corner_beside_an_unequal_hip_is_taken`
- Oracle: `crates/tectora-core/tests/dormer_fronts.rs::a_front_that_ends_at_a_higher_building_is_taken`
- Oracle: `crates/tectora-core/tests/dormer_fronts.rs::a_stored_dormer_with_a_corner_under_the_roof_stays_editable`
- Oracle: `crates/tectora-core/tests/dormer_fronts.rs::a_dormer_that_starts_off_the_roof_looks_out_of_the_nearest_eave_wall`
- Oracle: `crates/tectora-core/tests/dormer_fronts.rs::a_front_whose_middle_lies_beside_the_roof_is_not_turned`
- Oracle: `crates/tectora-mcp/src/tests/dormer_fronts.rs::a_dormer_that_runs_past_the_roof_is_refused_with_and_without_a_direction`
- Oracle: `crates/tectora-core/tests/dormer_fronts.rs::a_front_across_the_seam_of_a_curved_wall_is_taken`
- Oracle: `crates/tectora-core/tests/dormer_fronts.rs::a_front_deep_under_a_curved_wall_is_refused`
- Oracle: `crates/tectora-core/tests/dormer_fronts.rs::a_front_that_reaches_the_second_facet_of_a_curved_wall_is_taken`
- Oracle: `crates/tectora-core/tests/dormer_fronts.rs::a_front_deep_under_the_second_facet_of_a_curved_wall_is_refused`
- Oracle: `crates/tectora-core/tests/dormer_fronts.rs::a_front_across_a_blunt_inner_corner_is_refused`
- Oracle: `crates/tectora-core/tests/dormer_fronts.rs::a_wing_of_the_same_outline_with_a_higher_eave_is_judged`
- Oracle: `crates/tectora-core/tests/dormer_fronts.rs::an_l_with_an_arm_of_a_higher_eave_is_judged`
- Oracle: `crates/tectora-core/tests/dormer_fronts.rs::a_corner_past_a_hip_under_a_neighbours_overhang_is_taken`
- Oracle: `crates/tectora-core/tests/dormer_fronts.rs::a_corner_past_its_verge_under_a_neighbours_overhang_is_taken`
- Oracle: `crates/tectora-core/tests/dormer_fronts.rs::a_front_that_cuts_the_corner_of_two_eaves_is_under_the_other_roof`
- Oracle: `crates/tectora-core/tests/dormer_fronts.rs::a_front_wall_up_through_a_wings_overhang_is_refused`
- Oracle: `crates/tectora-core/tests/dormer_fronts.rs::a_front_all_along_under_an_overhang_high_above_it_is_taken`
- Oracle: `crates/tectora-mcp/src/tests/dormer_fronts.rs::a_dormer_under_a_wing_of_the_same_outline_is_refused_and_saves_nothing`
- Oracle: `crates/tectora-mcp/src/tests/dormer_fronts.rs::a_dormer_up_through_a_wings_overhang_is_refused_and_saves_nothing`
- Oracle: `crates/tectora-core/tests/dormer_fronts.rs::a_dormer_on_a_wall_with_a_break_at_the_eave_is_as_on_the_steeper_wall`
- Oracle: `crates/tectora-core/src/edit/dormers.rs::a_break_at_the_eave_is_read_from_the_eave_up`
- Oracle: `crates/tectora-core/tests/dormer_fronts.rs::another_number_of_segments_keeps_the_front_wall`
- Oracle: `crates/tectora-mcp/src/tests/dormer_fronts.rs::a_dormer_in_front_of_the_eave_is_refused_with_and_without_a_direction`
- Oracle: `crates/tectora-mcp/src/tests/dormer_fronts.rs::a_dormer_across_a_valley_is_refused_and_saves_nothing`
- Oracle: `crates/tectora-mcp/src/tests/object_edits.rs`
- Oracle: `crates/tectora-mcp/src/tests/object_shapes.rs`
- Oracle: `crates/tectora-core/tests/object_values.rs::a_window_larger_than_its_face_excuses_no_other`
- Oracle: `crates/tectora-core/tests/object_values.rs::a_building_goes_down_with_a_chimney_without_a_height`
- Oracle: `crates/tectora-core/tests/object_values.rs::an_object_partly_off_the_roof_goes_with_its_building`
- Oracle: `crates/tectora-core/tests/object_values.rs::an_object_of_another_building_does_not_go_with_the_one_moved`
- Oracle: `crates/tectora-core/tests/object_values.rs::a_flat_roof_turns_with_a_window_at_its_edge`
- Oracle: `crates/tectora-core/tests/object_values.rs::a_dormer_partly_beside_the_roof_goes_with_its_building`
- Oracle: `crates/tectora-mcp/src/tests/object_values.rs::an_object_at_the_roofs_edge_goes_with_its_building`
- Oracle: `crates/tectora-core/tests/object_values_sweep.rs::a_rule_says_of_a_dormer_what_the_calculation_builds`
- Oracle: `crates/tectora-mcp/src/tests/object_values.rs::a_stored_fault_is_judged_by_itself`
- Oracle: `crates/tectora-core/tests/object_values_sweep.rs::a_job_with_any_object_moves_with_its_building`
- Oracle: `crates/tectora-mcp/src/tests/object_values.rs::a_shed_dormer_as_steep_as_its_roof_is_refused_and_measured_as_built`
- Oracle: `crates/tectora-mcp/src/tests/object_values.rs::a_stored_fault_goes_with_its_building_and_its_slope`
- Oracle: `crates/tectora-mcp/src/tests/object_values.rs::what_no_roof_has_is_told_on_every_roof`
- Oracle: `crates/tectora-mcp/src/tests/object_values.rs::a_dormer_made_a_shed_one_gets_a_usual_front_pitch`
- Oracle: `crates/tectora-mcp/src/tests/object_values.rs::a_shed_dormer_without_a_pitch_suits_a_shallow_roof`
- Oracle: `crates/tectora-core/tests/object_values_sweep.rs::a_shed_dormer_has_a_front_pitch_its_roof_carries`
- Oracle: `crates/tectora-mcp/src/tests/object_values.rs::a_chimney_or_opening_no_roof_has_is_refused_and_saves_nothing`
- Oracle: `crates/tectora-mcp/src/tests/hunt_whole_p10.rs::a_typed_side_of_49_mm_is_refused_at_every_turn`
- Oracle: `crates/tectora-core/tests/hunt_whole_r2_core.rs::a_rectangle_of_5_cm_is_taken_wherever_it_stands`
- Oracle: `crates/tectora-core/tests/hunt_whole_r2_core.rs::a_typed_side_under_5_cm_is_refused_at_every_turn`
- Oracle: `crates/tectora-mcp/src/tests/hunt_whole_r2_core.rs::a_chimney_of_5_cm_is_saved_on_a_half_millimetre`
- Oracle: `crates/tectora-core/tests/hunt_whole_r2_core.rs::a_pitch_break_or_half_hip_over_1000_m_is_refused_by_every_write`
- Oracle: `crates/tectora-mcp/src/tests/hunt_whole_r2_core.rs::a_height_that_lifts_a_break_or_half_hip_over_1000_m_saves_nothing`
- Oracle: `crates/tectora-mcp/src/tests/hunt_whole_r2_final.rs::a_standard_half_hip_over_1000_m_names_the_pitch_and_the_width`
- Oracle: `crates/tectora-mcp/src/tests/hunt_whole_r2_walls.rs::a_copy_that_is_not_moved_is_refused`
- Oracle: `crates/tectora-mcp/src/tests/hunt_whole_r2_final.rs::a_copy_turned_onto_the_original_is_refused`
- Oracle: `crates/tectora-mcp/src/tests/hunt_whole_p10.rs::a_smaller_chimney_the_job_holds_may_be_sent_back_as_a_rectangle`
- Oracle: `crates/tectora-mcp/src/tests/object_values.rs::a_dormer_with_a_new_input_problem_is_refused_and_saves_nothing`
- Oracle: `crates/tectora-core/tests/object_pairs.rs::a_stored_buried_dormer_excuses_no_other_dormer`
- Oracle: `crates/tectora-core/tests/object_pairs.rs::a_stored_faulty_chimney_excuses_only_itself_and_its_copies`
- Oracle: `crates/tectora-mcp/src/tests/object_pairs.rs::a_stored_faulty_object_excuses_no_other_one_in_any_tool`
- Oracle: `crates/tectora-core/tests/object_pairs.rs::a_faulty_object_goes_past_a_deleted_one`
- Oracle: `crates/tectora-core/tests/object_pairs.rs::a_stored_thin_object_gets_no_thinner_and_lets_no_other_be`
- Oracle: `crates/tectora-mcp/src/tests/object_pairs.rs::a_faulty_chimney_goes_past_a_deleted_one_in_one_call`
- Oracle: `crates/tectora-mcp/src/tests/object_values.rs::a_merged_job_is_judged_too`
- Oracle: `crates/tectora-mcp/src/tests/object_values.rs::a_revert_that_mixes_two_states_is_judged_too`
- Oracle: `crates/tectora-core/tests/special_roofs.rs`
- Oracle: `crates/tectora-core/src/store/tests/revert_special.rs::a_revert_sets_no_wide_roof_on_a_narrow_tower`
- Oracle: `crates/tectora-mcp/src/tests/special_roofs.rs::what_no_flat_roof_or_tower_has_is_refused_and_saves_nothing`
- Oracle: `crates/tectora-mcp/src/tests/special_roofs.rs::a_tower_merged_onto_another_writers_is_judged_again`
- Oracle: `crates/tectora-mcp/src/tests/special_roofs.rs::a_dormer_is_not_copied_on_a_flat_roof`
- Oracle: `crates/tectora-core/tests/left_behind.rs`
- Oracle: `crates/tectora-core/tests/left_behind.rs::undo_brings_back_a_window_too_large_only_on_the_joined_roof`
- Oracle: `crates/tectora-core/tests/left_behind.rs::a_building_changed_after_undo_excuses_no_window`
- Oracle: `crates/tectora-core/tests/hand_lines.rs`
- Oracle: `crates/tectora-core/src/store/tests/revert_special.rs::a_revert_brings_a_dormer_back_onto_a_flat_roof_and_says_so`
- Oracle: `crates/tectora-mcp/src/tests/special_roofs.rs::what_a_shortened_house_leaves_behind_is_told`
- Oracle: `crates/tectora-mcp/src/tests/special_roofs.rs::set_outline_keeps_the_walls_by_their_corners`
- Oracle: `crates/tectora-mcp/src/tests/special_roofs.rs::deleting_a_dormer_deletes_what_lies_on_it`
- Oracle: `crates/tectora-core/tests/outline_anew.rs`
- Oracle: `crates/tectora-mcp/src/tests/special_roofs.rs::set_outline_moves_a_house_with_its_roofs`
- Oracle: `crates/tectora-core/tests/outline_matching.rs::a_wing_taken_down_takes_its_gable_with_it`
- Oracle: `crates/tectora-core/tests/outline_matching.rs::a_recess_under_a_wing_taken_down_gets_no_gable`
- Oracle: `crates/tectora-core/tests/outline_matching.rs::a_porch_gets_no_wall_of_a_stem_taken_down`
- Oracle: `crates/tectora-core/tests/outline_matching.rs::a_porch_gets_no_gable_of_a_wing_taken_down`
- Oracle: `crates/tectora-core/tests/outline_matching.rs::a_porch_in_the_place_of_a_wing_gets_no_gable`
- Oracle: `crates/tectora-core/tests/outline_matching.rs::a_gable_pushed_out_beside_a_porch_stays_on_the_long_wall`
- Oracle: `crates/tectora-core/tests/outline_matching.rs::a_wall_bent_in_an_outline_to_the_centimetre_keeps_its_roof`
- Oracle: `crates/tectora-core/tests/outline_matching.rs::a_u_mirrored_onto_itself_is_read_in_place_from_every_corner`
- Oracle: `crates/tectora-core/tests/outline_matching.rs::a_u_mirrored_to_another_place_is_read_as_mirrored_from_every_corner`
- Oracle: `crates/tectora-core/tests/outline_matching.rs::the_first_corner_and_the_way_round_change_nothing`
- Oracle: `crates/tectora-core/tests/outline_matching.rs::the_outline_sent_again_changes_no_wall`
- Oracle: `crates/tectora-core/tests/outline_matching.rs::every_wall_without_an_old_roof_is_named_and_none_runs_another_way`
- Oracle: `crates/tectora-core/tests/outline_matching.rs::the_old_wall_of_each_new_one_is_where_its_definition_went`
- Oracle: `crates/tectora-core/tests/outline_matching.rs::both_pieces_of_a_cut_wall_name_the_old_one`
- Oracle: `crates/tectora-core/tests/outline_matching.rs::a_listed_direction_change_moves_with_its_building`
- Oracle: `crates/tectora-core/tests/outline_matching.rs::of_two_recesses_neither_gets_the_gable_that_is_gone`
- Oracle: `crates/tectora-core/tests/outline_matching.rs::a_nearly_square_house_moved_and_corrected_is_not_turned`
- Oracle: `crates/tectora-core/tests/outline_matching.rs::no_old_wall_is_two_new_ones`
- Oracle: `crates/tectora-core/tests/outline_matching.rs::a_gable_moved_by_a_centimetre_and_cut_stays_on_the_longer_piece`
- Oracle: `crates/tectora-core/tests/outline_matching.rs::a_wall_made_longer_keeps_its_roof_where_the_old_one_was_askew`
- Oracle: `crates/tectora-core/tests/outline_matching.rs::a_wall_askew_that_stands_keeps_its_roof_beside_a_longer_one_that_is_gone`
- Oracle: `crates/tectora-core/tests/outline_matching.rs::of_two_pieces_of_a_continuing_gable_the_shorter_is_named`
- Oracle: `crates/tectora-core/tests/outline_matching.rs::a_bay_that_is_gone_gives_its_gable_to_no_wall_four_times_as_long`
- Oracle: `crates/tectora-core/tests/outline_matching.rs::the_piece_that_is_the_old_wall_is_not_named`
- Oracle: `crates/tectora-core/tests/outline_matching.rs::a_nearly_square_house_made_wider_keeps_its_gables`
- Oracle: `crates/tectora-core/tests/outline_matching.rs::an_exact_turn_or_mirror_image_is_no_correction`
- Oracle: `crates/tectora-core/tests/outline_matching.rs::a_wall_of_two_pieces_made_one_is_not_the_gable_of_one`
- Oracle: `crates/tectora-core/tests/outline_matching.rs::the_wing_of_an_l_mirrored_in_its_place_is_new_and_named`
- Oracle: `crates/tectora-mcp/src/tests/outline_matching.rs::set_outline_names_the_wing_of_an_l_mirrored_in_its_place`
- Oracle: `crates/tectora-mcp/src/tests/outline_matching.rs::set_outline_gives_one_gable_to_no_two_walls`
- Oracle: `crates/tectora-mcp/src/tests/outline_matching.rs::set_outline_turns_no_nearly_square_house`
- Oracle: `crates/tectora-mcp/src/tests/outline_matching.rs::set_outline_says_that_a_building_that_stands_is_not_mirrored`
- Oracle: `crates/tectora-mcp/src/tests/outline_matching.rs::set_outline_gives_the_gable_of_a_wing_that_is_gone_to_no_wall`
- Oracle: `crates/tectora-mcp/src/tests/outline_matching.rs::set_outline_keeps_a_gable_pushed_out_off_the_cheek_of_a_porch`
- Oracle: `crates/tectora-mcp/src/tests/outline_matching.rs::set_outline_finds_a_corner_written_to_the_centimetre`
- Oracle: `crates/tectora-mcp/src/tests/outline_matching.rs::set_outline_reads_a_mirrored_u_that_stands_in_place_from_every_corner`
- Oracle: `crates/tectora-mcp/src/tests/outline_matching.rs::set_outline_with_the_same_corners_in_another_order_saves_nothing`
- Oracle: `crates/tectora-mcp/src/tests/outline_matching.rs::set_outline_says_that_objects_stay_where_they_are`
- Oracle: `crates/tectora-core/tests/outline_anew.rs::a_moved_outline_that_drops_a_corner_is_the_one_in_place_moved`
- Oracle: `crates/tectora-core/tests/outline_anew.rs::a_moved_outline_with_a_corner_put_into_a_wall_is_the_one_in_place_moved`
- Oracle: `crates/tectora-core/tests/outline_anew.rs::a_moved_outline_with_a_corner_in_another_wall_is_the_one_in_place_moved`
- Oracle: `crates/tectora-core/tests/outline_anew.rs::a_t_with_a_wider_stem_keeps_the_gable_that_did_not_move`
- Oracle: `crates/tectora-core/tests/outline_anew.rs::a_t_with_a_wider_stem_continues_past_the_wall_that_did_not_move`
- Oracle: `crates/tectora-core/tests/outline_anew.rs::a_z_changed_in_place_keeps_the_wall_that_stands_and_its_gables`
- Oracle: `crates/tectora-core/tests/outline_anew.rs::an_l_changed_in_place_continues_past_the_gable_that_stands`
- Oracle: `crates/tectora-core/tests/outline_anew.rs::a_bay_put_into_a_terrace_leaves_the_other_bays_as_they_were`
- Oracle: `crates/tectora-core/tests/outline_anew.rs::a_wall_that_keeps_its_two_corners_keeps_its_roof`
- Oracle: `crates/tectora-core/tests/outline_anew.rs::a_house_moved_by_its_own_width_that_drops_a_corner_is_the_one_in_place_moved`
- Oracle: `crates/tectora-core/tests/outline_anew.rs::of_two_moves_that_land_as_many_corners_the_shorter_counts`
- Oracle: `crates/tectora-core/tests/outline_anew.rs::the_change_list_of_walls_changed_in_place_tells_no_flag_that_stayed`
- Oracle: `crates/tectora-core/tests/outline_anew.rs::a_gable_house_moved_lengthened_and_losing_a_corner_keeps_both_gables`
- Oracle: `crates/tectora-core/tests/outline_anew.rs::a_gable_house_moved_lengthened_and_given_a_corner_keeps_both_gables`
- Oracle: `crates/tectora-core/tests/outline_anew.rs::a_gable_house_moved_and_lengthened_continues_past_its_east_gable`
- Oracle: `crates/tectora-core/tests/outline_anew.rs::a_gable_house_moved_lengthened_and_losing_a_gable_corner_keeps_both_gables`
- Oracle: `crates/tectora-core/tests/outline_anew.rs::a_z_enlarged_in_place_with_a_corner_put_in_keeps_its_gables`
- Oracle: `crates/tectora-core/tests/outline_anew.rs::a_gable_house_lengthened_in_place_with_a_porch_cut_out_keeps_both_gables`
- Oracle: `crates/tectora-core/tests/outline_anew.rs::a_rectangle_moved_onto_corners_of_another_kind_is_moved`
- Oracle: `crates/tectora-core/tests/outline_anew.rs::a_house_moved_far_and_made_longer_keeps_every_wall_its_own_roof`
- Oracle: `crates/tectora-mcp/src/tests/outline_moved.rs::a_moved_and_changed_outline_tells_the_flags_as_in_place`
- Oracle: `crates/tectora-mcp/src/tests/outline_moved.rs::a_wider_stem_in_place_leaves_the_west_gable_and_its_verge`
- Oracle: `crates/tectora-mcp/src/tests/outline_moved.rs::walls_shifted_with_a_corner_deleted_tell_no_flag_that_stayed`
- Oracle: `crates/tectora-mcp/src/tests/outline_moved.rs::an_edit_of_the_walls_tells_only_the_flags_it_changes`
- Oracle: `crates/tectora-mcp/src/tests/outline_moved.rs::a_gable_house_moved_lengthened_and_losing_a_corner_keeps_both_gables`
- Oracle: `crates/tectora-mcp/src/tests/outline_moved.rs::an_outline_given_while_another_writer_changes_the_buildings_saves_nothing`
- Oracle: `crates/tectora-mcp/src/tests/special_roofs.rs::set_outline_moves_a_house_and_drops_a_corner_with_its_roofs`
- Oracle: `crates/tectora-mcp/src/tests/special_roofs.rs::set_outline_that_drops_a_corner_treats_a_window_as_a_plain_move`
- Oracle: `crates/tectora-mcp/src/tests/special_roofs.rs::set_outline_with_the_same_corners_changes_nothing`
- Oracle: `crates/tectora-mcp/src/tests/special_roofs.rs::set_outline_gives_a_new_wall_an_eave_and_names_it`
- Oracle: `crates/tectora-core/tests/tower_on_building.rs`
- Oracle: `crates/tectora-core/tests/lines_go_along.rs`
- Oracle: `crates/tectora-mcp/src/tests/special_roofs.rs::a_corner_turret_goes_with_its_house`
- Oracle: `crates/tectora-core/tests/same_place.rs::a_flatter_wall_that_pushes_one_window_into_another_is_refused`
- Oracle: `crates/tectora-core/src/own/tests.rs::a_window_past_its_face_is_named_in_a_building_of_two_rooms`

## DATA: job files and the library

### INP-006 No edit puts a roof object off the roof

A roof window, chimney or roof opening lies wholly on the calculated roof: its
plan (a window's as it is drawn on its face) lies within the plan of the faces
of the roof without dormers, chimneys, openings and windows, overhangs
included, up to 1 cm² for rounding and up to slivers narrower than 2 cm (the
gaps between the facets of a curved roof). A tower's shaft is no roof. A
dormer stands on its building's roof: no more than 2 cm of its front lie beside
the building, and it does not stand wholly off the roof (`DormerOffRoof`). Beside
the building lies what of the front is outside the plan of the roof, past a verge
or before an eave, also where the dormer is turned so that its lines run back
over the building: the calculation gives it a roof there (`MODEL-020`) and its
figures stay, but no edit puts a front in the air. A front less than 2 cm before
the edge it runs along is on the roof. What the calculation gives no roof
(`DormerBesideBuilding`) counts too. The 2 cm are
measured from the building, not from where the dormer stood: a stored one that
stands further out may stay, move along its building or come back, as below,
and no write gives it another 2 cm.

A stored fault may stay and be healed, never made worse. An edit of a window,
chimney or opening that lay partly off the roof is taken when it still lies
partly on the roof (by more than 1 cm²) and neither the area of it off the roof
nor the share of its plan off the roof grows (by more than 1e-6, the noise of
the arithmetic). So it can be brought nearer in steps or made narrower on its
outer side, not made smaller and put further out.

An edit of a dormer that stood more than 2 cm beside its building is taken when
it then stands within those 2 cm, or when all three hold: it is not wholly off
the roof (`DormerOffRoof`, also where no roof lies under the middle of its
front; or no more than 2 cm of its front on it), less than 1 mm more of its front lies beside the building, and the share
of its front that lies beside, that millimetre taken off, has not grown (by more
than 1e-6). So it can be brought nearer in steps or made narrower on its outer
side, not made narrower and put further out. The millimetre is for the rounding
of its corners to millimetres (up to 0.71 mm), so that it can be moved along the
edge of a turned building. It is measured from the job just before, so moves of
less than a millimetre outward can add up, until the dormer would be wholly off.
A window, chimney or opening has no such allowance: there the rounding of a move
along the edge can be refused.

An object wholly beside the roof has no nearer place there. A window, chimney or
opening stays as it is or is put wholly on the roof. A dormer wholly off the roof
keeps its place in plan, and its height, pitch and covering may still be edited
there, or it is put on its building, wholly or so that no more metres of its
front lie beside it than its front was wide; anywhere else off the roof it is
refused, nearer too.

A dormer whose whole front stood before an eave, with the roof behind the middle
of its front (one that names its wall, or one on an overhang since taken away),
can be healed: it may be edited, moved along the eave and brought nearer. Its
front then stands no farther before the eave, no more of it lies outside the
roof and no more of it past a verge, each up to the same millimetre, and the
calculation does not leave it out (`DormerOffRoof`) where it did not: one moved
so that it names no wall any more would lose all its roof. How far
before the eave it stands is measured square from the line of the eave behind its
middle, to the end farther from it; so an end on the line of a verge, or past it,
counts as on any other place. What lies past a verge is what is still outside
when the front is carried back by as much. A new
one or a copy is not put there.

Open: a dormer that names its wall and stands before the eave cannot be moved
along it or nearer by `transform_items`, `update_dormer` or in the editor unless
it then stands on the roof, for they move the wall it names along with it and the
calculation would leave it out (accepted limit, 2027-01-02, hunt whole-objects
D-2).

A window, chimney or opening is compared so on the same
walls only: in a write that changes a building too, it goes along with it or is
judged as a new one. What Undo puts back excuses only itself, as it was: one
edited since is judged against the job.

An edit that puts an object off the roof, or further off it than the job had
it, is refused with `object_off_roof`
(`edit::onroof`): in the editor (the place under the pointer is drawn in the
danger colour, the drop goes back, the dialog's field says why), at its save
and in every MCP write. Off the roof or over another object (`INP-005`), the
plan shows the place only in red: no words beside it, and a drop or click
where it was red goes back with no notice (owner 2026-12-29: "it only turns
red, people get it"); its reason is read to screen readers, from one live
region that is always in the page, outside the drawing, and empty while no
place is refused (it also reads why a wall being drawn is refused). While a
drag is under way the Results list the warnings from before it, so the drawn
place adds none. A drop or click
the plan had not yet shown red, and every other way in (a field, a dialog,
the arrow keys, MCP), still says why. Only what a write introduces is
judged, one for one (a stored object off the roof excuses itself and no copy
of it): a job stored with an object off the roof opens as it is, the
calculation keeps its warnings, and the object stays editable. An object or
dormer moved, turned, mirrored or copied as one with its building is not judged
anew: it lies as far off the roof as it did (`edit::motion`). A job none of
whose roofs is calculated (no building yet) judges nothing. A building
whose roof failed has no roof to judge against: an object within its walls or
its overhang is not judged, while the objects of the other buildings are. A
window across a ridge, hip or valley lies on the roof and is not refused
(owner decision 2026-12-22: the text export counts it whole).
A window whose foot lies up to 2 cm past the edge of a face, on whichever side of
the roof, is drawn, judged and deducted on that face (`MODEL-019`); the strip past
the edge is the sliver above, and nothing is deducted for it. A window with a
corner more than 2 cm past the edge, eave or verge, is off the roof on every side
and however the building is turned, also where the strip past the edge is a sliver
by its mean width; the one allowance is the rounding of the arithmetic, 0.1 µm
(`POINT_EPS`, as in `MODEL-019`). One whose foot lies farther than that from every
face is judged as if it stood on the nearest, so that a stored one comes nearer by
the same steps on every side; all of it past the edge counts then, slivers too.

A window's place as it is measured (wall, pitch, from the eave, from the sides:
`edit::position`, the editor's distance fields, `placements` and `place_item` over
MCP) is read on the building's face that holds its foot, the one the calculation
takes it off (`MODEL-019`), also where most of it reaches over a ridge, a hip or a
pitch break; only one on no face is read on the face under its middle. A distance
moves it on that face: its foot stays on it and its middle goes no farther past it
than it lay, so a window stands at most half its height below the ridge, and one
stored farther over it can be brought down, not up. A distance from the eave beyond
that is refused with the farthest one that is taken. Chimneys, openings and dormers
are read on the face under their middle.

- Status: enforced
- Kind: decision
- Source: owner decisions 2026-11-28 (objects stay on the roof), 2026-12-24 (the core refuses any placement that makes no real-world sense), 2026-12-26 (a window could be placed partly off the roof) and 2026-12-29 (a refused place is only red, without words); orchestrator decision 2026-12-31, hunt whole-objects PAIR-02, PAIR-04, PAIR-05, PAIR-07, R2A-02, R2C-02; orchestrator decision 2027-01-02, R3-TOOLS-06 (the face a window is measured on)
- Oracle: `app/e2e/audit-1229-r2-ui.e2e.ts`
- Oracle: `crates/tectora-core/tests/off_roof_edits.rs`
- Oracle: `crates/tectora-core/tests/window_edges.rs::a_window_typed_a_hair_past_an_edge_is_deducted_on_every_side`
- Oracle: `crates/tectora-core/tests/window_edges.rs::a_window_farther_past_an_eave_is_refused_on_both_sides`
- Oracle: `crates/tectora-core/tests/window_past_edge.rs`
- Oracle: `crates/tectora-core/tests/window_placement.rs`
- Oracle: `crates/tectora-mcp/src/tests/object_pairs.rs::a_window_over_the_ridge_is_placed_on_the_face_of_its_foot`
- Oracle: `crates/tectora-mcp/src/tests/object_pairs.rs::a_window_over_2_cm_past_any_edge_is_refused_and_not_saved`
- Oracle: `crates/tectora-core/tests/off_roof_with_building.rs`
- Oracle: `crates/tectora-core/tests/object_pairs.rs::a_dormer_does_not_creep_off_its_building`
- Oracle: `crates/tectora-core/tests/object_pairs.rs::a_stored_dormer_beside_its_building_may_come_back_and_not_go_out`
- Oracle: `crates/tectora-core/tests/object_pairs.rs::a_stored_dormer_moves_along_the_verge_of_a_turned_house`
- Oracle: `crates/tectora-mcp/src/tests/object_pairs.rs::a_dormer_nudged_past_the_verge_is_stopped_and_not_saved`
- Oracle: `crates/tectora-core/tests/object_pairs.rs::a_dormer_past_the_verge_is_not_put_off_the_building_by_making_it_narrower`
- Oracle: `crates/tectora-core/tests/object_pairs.rs::a_dormer_past_the_verge_is_made_narrower_on_its_outer_side_only`
- Oracle: `crates/tectora-core/tests/object_pairs.rs::a_dormer_wholly_beside_its_building_is_only_put_back_on_it`
- Oracle: `crates/tectora-core/tests/object_pairs.rs::a_dormer_past_the_verge_comes_back_in_steps`
- Oracle: `crates/tectora-mcp/src/tests/object_pairs.rs::a_dormer_past_the_verge_is_not_made_narrower_and_put_off_the_roof`
- Oracle: `crates/tectora-core/tests/object_pairs.rs::a_turned_dormer_whose_front_passes_the_verge_is_refused`
- Oracle: `crates/tectora-core/tests/object_pairs.rs::a_dormer_whose_front_stands_before_the_eave_is_refused`
- Oracle: `crates/tectora-core/tests/object_pairs.rs::a_stored_turned_dormer_past_the_verge_comes_back_and_not_out`
- Oracle: `crates/tectora-mcp/src/tests/object_pairs.rs::a_turned_dormer_past_the_verge_is_refused_and_not_saved`
- Oracle: `crates/tectora-core/tests/object_pairs.rs::a_stored_dormer_before_the_eave_moves_along_it_and_nearer`
- Oracle: `crates/tectora-core/tests/object_pairs.rs::a_stored_dormer_moves_along_the_eave_of_a_turned_house`
- Oracle: `crates/tectora-core/tests/object_pairs.rs::a_dormer_on_an_overhang_taken_away_moves_along_and_nearer`
- Oracle: `crates/tectora-mcp/src/tests/object_pairs.rs::a_stored_dormer_before_the_eave_is_moved_along_and_not_out`
- Oracle: `crates/tectora-core/tests/object_pairs.rs::a_dormer_before_the_eave_at_a_verge_goes_nearer_and_not_out`
- Oracle: `crates/tectora-core/tests/object_pairs.rs::a_dormer_past_the_verge_and_before_the_eave_comes_back_without_going_out`
- Oracle: `crates/tectora-mcp/src/tests/object_pairs.rs::a_dormer_before_the_eave_at_the_verge_of_a_turned_house_is_not_moved_out`
- Oracle: `crates/tectora-core/tests/object_pairs.rs::an_object_partly_off_the_roof_comes_nearer_and_goes_no_further`
- Oracle: `crates/tectora-core/tests/object_pairs.rs::a_chimney_a_wall_edit_left_off_the_roof_comes_back_step_by_step`
- Oracle: `crates/tectora-core/tests/object_pairs.rs::an_object_wholly_beside_the_roof_is_put_on_it_whole`
- Oracle: `crates/tectora-core/tests/object_pairs.rs::an_object_off_the_roof_is_no_nearer_on_other_walls`
- Oracle: `crates/tectora-core/tests/object_pairs.rs::an_object_past_the_verge_is_not_put_off_the_roof_by_making_it_smaller`
- Oracle: `crates/tectora-mcp/src/tests/object_pairs.rs::a_chimney_past_the_verge_is_not_made_smaller_and_put_off_the_roof`
- Oracle: `crates/tectora-mcp/src/tests/object_pairs.rs::a_chimney_past_the_verge_comes_nearer_and_goes_no_further`
- Oracle: `crates/tectora-core/tests/object_pairs.rs::a_stored_object_off_the_roof_excuses_no_copy`
- Oracle: `crates/tectora-core/tests/object_pairs.rs::undo_brings_back_two_equal_objects_beside_the_roof`
- Oracle: `crates/tectora-mcp/src/tests/object_pairs.rs::a_copy_of_a_chimney_stored_off_the_roof_is_refused_and_not_saved`
- Oracle: `app/e2e/no-overlap.e2e.ts`

### DATA-001 Every model change raises the format version and migrates

Every change of the model raises the format version in the code and has its
migration, so every file an older Tectora saved opens and is saved in the
current format. A job file stamped above the format a Tectora reads is
neither read nor overwritten by it (`newer_format`); it is listed as saved by
a newer Tectora. There is no read-only opening.

The versions kept beside the job, in its change log and in the review's
baseline file, are read through the same migration before they are compared
with the job or written back into it: a raised format is no difference, so a
review that waited when Tectora was updated ends once the job is as before.

- Status: enforced
- Kind: invariant
- Source: ADR-0004, ADR-0016; ADR-0007 (a review is open only while the job
  differs from its baseline; hunt 2026-12-31, WR-03)
- Oracle: `crates/tectora-core/src/store/tests/review_formats.rs::a_review_an_older_tectora_began_closes_when_the_job_is_as_before_again`
- Oracle: `crates/tectora-mcp/src/tests/review_moved.rs::a_review_of_an_older_format_closes_with_the_revert_over_mcp`
- Oracle: `crates/tectora-core/tests/schema.rs::a_job_saved_by_0_15_1_opens_and_is_saved_in_the_current_format`
- Oracle: `crates/tectora-core/tests/schema.rs::a_job_saved_by_1_0_0_opens_and_is_saved_as_format_7`
- Oracle: `crates/tectora-core/tests/schema.rs::every_model_change_has_a_format_version`
- Oracle: `crates/tectora-core/tests/schema.rs::an_older_format_migrates_and_a_newer_one_is_refused`
- Oracle: `crates/tectora-core/tests/schema.rs::files_saved_by_older_releases_open_resave_and_calculate`
- Oracle: `crates/tectora-core/tests/schema.rs::committed_schema_matches_the_model`

### DATA-002 No edit is dropped silently

Saves are compare-and-swap under the job's lock. A lock file that may only be
read (another user of the computer made it) locks as well; only where it can be
neither made nor opened does a save go on without a lock. No act waits for a
held lock without an end: the recalculation on open and the user's short acts
(Revert, Accept, the answer to a finding) wait 3 s (`REFRESH_LOCK_WAIT`), every
other write of a job or of a new job (save, delete, restore, copy, import, files,
check session) 10 s (`WRITE_LOCK_WAIT`), as the holder may be a save that
calculates a large roof. Then the recalculation is left for the next open, and
every other act answers `busy` and has done and left nothing. A revert merges onto the
current file and is refused as stale or on conflict; neither the user's nor
the AI's edits disappear without a message.

A merge (of a revert, of the user's edit onto the review's baseline, of two
writers) tells a wall, a building or a roof object by where it stands, not by
its number in the list. The walls of a building the user mirrored or turned are
followed to where they are now; a building that was only moved (one
vector for every corner) is never in doubt, and where a resize would explain the
corners as well as a mirror or a turn, and the two give different walls the value,
the list cannot be told apart. Where the items of a list cannot be told apart
without a guess (a building copied and another deleted, another one drawn in its
place, a corner deleted and another put in, a mirrored outline whose walls say
nothing of which is which), the whole
list is a conflict: the review stays open and the revert is refused
(`revert_conflict`) and writes nothing. A revert that says it undid a change
changed that and nothing else. An entry of Tectora 0.5 or older does not hold the
job it saved, so it is undone only while the job differs from the one before it by
the entry's own list of changes; after any other edit the revert is refused
(`revert_conflict`). Where that list does not say all of what the entry made (a new
building or corner, the evidence, a stored result), an edit made since cannot be
told and the revert is refused too.

A merge never makes a place nobody gave. A point is one value: its `x`, `y` and
`z` (a corner, the end of a dormer's walls, a roof window, a corner of a chimney, an
opening or a hand-drawn face, the centre of a tower, an end of a hand-drawn line, a
place on a drawing's sheet) are taken together from the side that changed it, and
both sides changing it, not to the same point, is a conflict there, also when one changed `x` only and the other `y` only. Of two
AIs that do so at once the second is refused (`edit_conflict`) and nothing of it is
written. An outline whose two sides moved different corners is merged corner by
corner and the job is judged again as a write (`INP-007`); whether it should be a
conflict too is an open question for the owner.

A job file that is there but cannot be read now (no permission, a lock of
another program) may hold such an edit: no save, revert, Revert all or take-back
of one writes over it. Each ends with the operating system's error and logs
nothing. Only a file that holds no job any more (damaged, or nested too deep to
open) is written over. The app's checked save (`Store::save_checked`), a logged
save (`Store::save_as_checked`), and a revert, Revert all and take-back say so
in their answer (`repaired`); a save that answers with the job's id only
(`Store::save`, `Store::save_as`, `jobcommands::save_project`) does not.

- Status: enforced
- Kind: decision
- Source: owner decision 2026-11-08; ADR-0006, ADR-0007; decision 2026-12-29 for
  the file that cannot be read; decision 2026-12-31 for the items of a list
  (hunt 2026-12-31, WR-01, WR-02; ADR-0007 R3) and for the lock file that
  cannot be written (hunt 2026-12-31, ERRJ-01); decision 2027-01-02 for entries
  of Tectora 0.5 (issue #150), for the bounded wait (hunt 2026-12-31, WR-08;
  2.6 to 3 s measured for a save at the limits of a job) and for the point
  (hunt 2026-12-31, OUTB-02: houses of 12 x 2 and 2 x 8 m given at once were
  stored as one of 2 x 2 m)
- Oracle: `crates/tectora-core/src/store/tests/revert.rs::an_entry_without_its_result_is_not_undone_over_a_later_edit`
- Oracle: `crates/tectora-core/src/store/tests/revert.rs::an_edit_in_what_an_entry_without_its_result_added_is_not_lost`
- Oracle: `crates/tectora-core/src/merge.rs::a_point_both_sides_moved_is_a_conflict_and_never_one_neither_gave`
- Oracle: `crates/tectora-core/src/merge.rs::a_point_one_side_moved_or_both_alike_is_taken`
- Oracle: `crates/tectora-core/src/merge.rs::two_outlines_that_move_one_corner_are_never_put_together`
- Oracle: `crates/tectora-core/src/merge.rs::different_corners_of_one_building_are_merged_and_judged_again`
- Oracle: `crates/tectora-core/src/merge.rs::a_new_outline_takes_the_other_sides_wall_values`
- Oracle: `crates/tectora-core/src/merge.rs::an_outline_listed_from_another_corner_is_the_same_outline`
- Oracle: `crates/tectora-core/src/store/tests/revert.rs::a_revert_of_a_corner_the_user_moved_on_is_refused_and_changes_nothing`
- Oracle: `crates/tectora-mcp/src/tests/two_outlines.rs`
- Oracle: `crates/tectora-core/src/store/tests/save.rs`
- Oracle: `crates/tectora-core/src/store/tests/fsio.rs::a_lock_file_that_cannot_be_written_still_keeps_a_second_writer_out`
- Oracle: `crates/tectora-core/src/store/tests/busy.rs`
- Oracle: `crates/tectora-mcp/src/tests/busy.rs::every_write_tool_answers_busy_while_another_program_holds_the_lock`
- Oracle: `crates/tectora-core/examples/ui_bridge.rs::the_apps_writes_answer_busy_while_another_program_holds_the_lock`
- Oracle: `crates/tectora-cli/tests/import_job.rs::an_import_ends_with_busy_while_another_program_holds_the_librarys_lock`
- Oracle: `crates/tectora-core/src/store/tests/review_moved.rs`
- Oracle: `crates/tectora-mcp/src/tests/review_moved.rs::a_revert_over_mcp_finds_the_wall_of_a_mirrored_building`
- Oracle: `crates/tectora-mcp/src/tests/review_moved.rs::a_revert_over_mcp_never_changes_the_copy_of_the_building_it_changed`
- Oracle: `crates/tectora-core/src/store/tests/unread.rs`
- Oracle: `crates/tectora-core/src/store/tests/revert.rs`
- Oracle: `crates/tectora-core/src/store/tests/review_baseline.rs`

### DATA-003 A delete goes to the trash for 30 days

Of two deletes of one job, or two restores of one entry, at the same moment the
second is refused `not_found`, leaves no entry and takes no id. A removed file
goes back only into the job it was removed from. While that job is in the trash
too the refusal says to restore it first (`file_job_in_trash`), also when another
job has the id by now; when it is no longer known which job it was, because the
file's note could not be updated (`DATA-004`), the file stays in the trash and
the refusal says where (`file_not_linked`). A trash folder that cannot be read,
or a link or a file in its place, is an error, never an empty trash; a missing
one is empty. A job whose file in the trash cannot be opened (damaged, or saved by
a newer Tectora) comes back as it is, as the file is the user's, and stands among
the library's broken files; the restore says so: to the app with the reason
(`unreadable`), to an AI with `restored_unreadable`, the reason's `code` and a
`note` that names the file, and by the live line `restored_unreadable`.

- Status: enforced
- Kind: decision
- Source: owner decision 2026-11-08; hunt 2026-12-31 LIB-04, ERRJ-05, ERRJ-06,
  SES-06; decision 2027-01-02 for the job that comes back unreadable (hunt
  2026-12-31, JOBS-R4-01)
- Oracle: `crates/tectora-core/src/store/tests/trash.rs`
- Oracle: `crates/tectora-mcp/src/tests/trash.rs`
- Oracle: `crates/tectora-core/src/store/tests/trash.rs::a_job_that_comes_back_unreadable_is_restored_and_said`
- Oracle: `crates/tectora-mcp/src/tests/trash.rs::a_restored_job_that_cannot_be_opened_is_told_with_its_file`
- Oracle: `crates/tectora-core/examples/ui_bridge.rs::the_apps_restore_says_that_the_job_cannot_be_opened`

### DATA-004 A sidecar file never blocks the user's own act

Save, Accept and Revert happen first; the sidecar (check file, baseline,
summary) is updated best effort and its failure is reported beside the
success. Tectora never writes a file its own reader would refuse.

A baseline file that could not be written is told as the check file is: by
the live line `baseline_not_written`, which names the file, and in the answer
of the write (`review_not_written`): of the editor's save, and of an MCP write
or revert, whose `note` names the file and whose own live line then stays away.
The act itself is done, and the
baseline is caught up at the next read (ADR-0007, R1, R4, R10). One act is
refused instead: a revert that puts back an AI change whose removal was accepted
(R8) opens a review that only the baseline file knows, so while that file cannot
be written the change is not put back and nothing is written.

The record of an offer's own figures (`.activity/<id>.result.json`) that could
not be written after a recalculation, or after the figures were put back, is told
the same way: by the live line `offer_record_not_written`, and in the answer
(`record_not_written`) of the recalculation and of MCP `restore_offer_result`. So
is the trash note of a file removed from a job that is then deleted or restored:
the live line `trash_note_not_written`, and `trash_note_not_written` in the answer
of MCP `delete_project` and `restore_project`.

The reader's limits hold for the job file as well: a job whose file would be
larger than the 64 MB a reader takes is refused (`too_large`) by every save,
import, copy and revert, and the file keeps the version before.

Where the baseline that was caught up cannot be told from the user's own later
edits, because he edited a value the AI had set, Revert all answers
`revert_conflict` with those places and keeps the job; Accept still settles the
review. A folder or a link in the place of the baseline file of an open review
is told as a file that could not be written. The summary,
the library card, is kept in memory and has no file.

- Status: enforced
- Kind: decision
- Source: lessons 2026-12-05; Fable decision 2026-12-29 (audit 2026-12-29,
  GAP-TEST-001: the baseline write is reported); hunt 2026-12-31 ERRJ-05,
  ERRJ-08, FILES-01
- Oracle: `crates/tectora-core/src/store/tests/recalc.rs::a_recalculation_whose_record_cannot_be_written_says_so`
- Oracle: `crates/tectora-core/src/store/tests/recalc.rs::a_put_back_whose_record_cannot_be_written_says_so`
- Oracle: `crates/tectora-core/src/store/tests/trash.rs::a_removed_file_whose_note_was_not_updated_never_goes_into_another_job`
- Oracle: `crates/tectora-mcp/src/tests/trash.rs::a_delete_says_that_the_note_of_a_removed_file_was_not_updated`
- Oracle: `crates/tectora-core/src/store/tests/save.rs::a_job_file_no_reader_would_open_is_never_written`
- Oracle: `crates/tectora-core/src/store/tests/sidecars.rs::a_baseline_that_cannot_be_written_is_told_beside_the_save`
- Oracle: `crates/tectora-core/src/store/tests/sidecars.rs::a_baseline_that_cannot_be_written_is_told_beside_accept_and_revert`
- Oracle: `crates/tectora-core/src/store/tests/sidecars.rs::a_baseline_that_is_written_tells_nothing`
- Oracle: `crates/tectora-core/src/store/tests/sidecars.rs::a_baseline_that_cannot_be_written_is_told_beside_a_plain_save`
- Oracle: `crates/tectora-core/src/store/tests/sidecars.rs::an_ais_save_answers_that_the_baseline_was_not_written`
- Oracle: `crates/tectora-mcp/src/tests/unread_log.rs::a_write_says_that_the_review_state_was_not_written`
- Oracle: `crates/tectora-core/src/store/tests/sidecars.rs::a_change_put_back_whose_review_cannot_be_written_is_not_put_back`
- Oracle: `crates/tectora-core/tests/check_file.rs`
- Oracle: `crates/tectora-core/src/store/tests/sidecars.rs::a_damaged_baseline_never_blocks_the_users_save`
- Oracle: `crates/tectora-core/src/store/tests/sidecars.rs::a_damaged_baseline_never_blocks_accept`
- Oracle: `crates/tectora-core/src/store/tests/sidecars.rs::a_damaged_baseline_never_blocks_a_revert`
- Oracle: `crates/tectora-core/src/store/tests/sidecars.rs::a_damaged_file_behind_the_library_card_never_hides_or_blocks_the_job`
- Oracle: `crates/tectora-core/src/store/tests/sidecars.rs::listing_the_library_writes_no_file`
- Oracle: `crates/tectora-core/src/store/tests/sidecars.rs::revert_all_without_a_baseline_never_takes_the_users_edits`
- Oracle: `crates/tectora-core/src/store/tests/sidecars.rs::revert_all_after_the_baseline_was_lost_never_takes_the_users_edits`
- Oracle: `crates/tectora-core/src/store/tests/sidecars.rs::revert_all_after_an_accept_of_the_first_step_never_takes_the_users_edits`
- Oracle: `crates/tectora-core/src/store/tests/sidecars.rs::a_save_tells_of_a_folder_or_a_link_in_the_place_of_the_baseline`
- Oracle: `crates/tectora-core/tests/properties.rs::any_sequence_of_check_calls_writes_a_file_that_reads_back`

### DATA-005 A new id and its file are taken under one lock

An id that still has leftovers is never reused.

- Status: enforced
- Kind: decision
- Source: lesson 2026-11-14
- Oracle: `crates/tectora-core/src/store/tests/ids.rs`

### DATA-006 A job becomes an offer or a price list only with a whole roof

One core check (`export::ready`) stands before the app's Export dialog
(`export_preview`), MCP `export_list`, the stored result and every step to `offer`,
`ordered` or `done` in the app and over MCP. It refuses a job without a
building, hand-drawn face or tower (`no_building`), one with a building
without a roof or with input left out of the calculation (`not_calculated`),
and one with a face that lost more than it has (`cut_exceeds_face`: the price
list would come out below zero). It says only whether there is an export,
never what is in it: the text of the list does not change (`GEO-009`). A
warning does not refuse, back to `draft` is always free, and a job of any
state may be handed over as a bundle (MCP `export_job` then says that it is
unfinished) and its plan sheet drawn.

What the calculation leaves out is no roof. A hand-drawn face of fewer than
three corners and a tower with a problem (`Project::problems`, `tower_size`)
give a job no figures: one that holds nothing else is refused as `no_building`,
and beside a roof they are input left out (`not_calculated`; the reason names
the face by its index from 0, `manual_face_too_few_corners`). `calc` in the CLI
and over MCP says the same in `roof_state`: `complete`, `partial` where a part
of the job is left out, `none` where nothing in it calculates though it holds a
building or a tower, `no_building` where it holds neither and no hand-drawn face
of three corners or more. `tectora calc` exits with 0, 2, 1 and 1. A face with a
pitch no face has (90 degrees, `INP-007`) is a problem of the job and leaves it
`partial`, alone too.

A write may not blank the job's name (`invalid_input`), take a job without
any building past the draft with no stored result (`no_building`), or store a
result with an area below zero (`not_calculated`): `store::jobrules`, for the
app's save and MCP, also after a merge with another program's save. A job
stored so opens and stays editable (`INP-003`), and
Undo back to it is never refused. A job with a building may still be saved
past the draft without a stored result; no command of the app or MCP does it.

A revert over MCP that changes the status or the stored result says so
(`job_state`), and says as any write when the stored figures differ from the
roof.

- Status: enforced
- Kind: decision
- Source: Fable decision 2026-12-26 (JOB-01, 04, 05, 06, 09), on the owner
  decision 2026-12-24 that the core refuses what makes no real-world sense;
  orchestrator decision 2026-12-31 (what is left out is no roof: CLI-02, READY-01)
- Oracle: `crates/tectora-core/tests/job_figures.rs::what_the_calculation_leaves_out_is_no_roof`
- Oracle: `crates/tectora-mcp/src/tests/job_answers.rs::what_is_left_out_gives_no_offer_and_no_list`
- Oracle: `crates/tectora-cli/tests/calc_cli.rs::a_job_of_left_out_items_alone_is_not_calculated`
- Oracle: `crates/tectora-cli/tests/calc_cli.rs::a_face_of_two_corners_is_no_roof`
- Oracle: `crates/tectora-core/tests/job_figures.rs`
- Oracle: `crates/tectora-mcp/src/tests/job_answers.rs::a_job_goes_past_the_draft_only_with_a_whole_roof`
- Oracle: `crates/tectora-mcp/src/tests/job_answers.rs::a_status_merged_onto_a_broken_roof_is_refused`
- Oracle: `crates/tectora-mcp/src/tests/job_answers.rs::a_revert_says_what_became_of_the_offer`
- Oracle: `crates/tectora-mcp/src/tests/job_answers.rs::an_unfinished_job_is_handed_over_with_a_word`

### DATA-007 A folder setting never opens a whole drive or Tectora's own folders

AI clients may read what lies in the jobs folder and the drawings inbox, so
the inbox cannot be the root of a drive, and neither folder can lie in the
library's `.files`, `.trash` or `.activity` (`folder_not_allowed`, before the
user is asked). The two folders are judged together, as they would be after
the change, whichever of them it names. An inbox in the settings file that no
change could set (written by hand, or before the rule) is not used: the
default one is, the value stays in the file, `get_settings` names it
(`effective.drawings_dir_refused`) and the app says so at its start
(`inbox_not_allowed`). A language that no build knows, written into the settings
file by hand, is dropped alone: the other settings stay and can be changed. A
folder there that is not absolute stays an error of the whole file
(`settings_unreadable`): each process would resolve it against its own working
directory. A job's files are the regular files in its folder: a link there is no
attached file, neither listed nor opened by its name (`foreign_entry`), as it
leads to where an AI client may not read. Rejecting
several changes an AI client made to one setting, in any order, puts back the
value from before the first.

- Status: enforced
- Kind: decision
- Source: Fable decision 2026-12-26 (JOB-11, JOB-15); decision 2027-01-02 for
  a link among the files (issue #149)
- Oracle: `crates/tectora-core/src/store/tests/files.rs::a_link_among_the_files_is_no_attached_file`
- Oracle: `crates/tectora-core/src/settings.rs::a_whole_drive_and_the_librarys_own_folders_are_refused`
- Oracle: `crates/tectora-core/src/settings.rs::the_two_folders_are_judged_together_whichever_comes_first`
- Oracle: `crates/tectora-core/src/settings.rs::a_stored_inbox_no_change_could_set_is_told_and_not_used`
- Oracle: `crates/tectora-core/src/jobcommands.rs::an_inbox_that_is_not_used_is_told_at_the_start`
- Oracle: `crates/tectora-core/src/settings.rs::a_bad_language_in_the_file_does_not_block_the_other_settings`
- Oracle: `crates/tectora-core/src/settings.rs::rejecting_two_ai_changes_in_either_order_puts_the_first_value_back`

### DATA-008 What a format version means, and what never needs one

`schema_version` is the lowest format whose reader reads and rewrites the
job with its change log and review baseline; it is the only version field.
Tectora stamps every job it saves with its own format.
A top-level key a Tectora does not know is kept and written back unchanged
wherever the job goes: open and save, a logged save and its revert, the
review baseline and Revert all, a trimmed change log, a copy, a bundle out
and in, an edit over MCP and the editor's own save. It is never read for
the roof and is left out of the input digest. Its bounds are 64 KB and 32
levels for all such keys together; `__proto__` is not kept.
A later change may therefore add a job note without raising the stamp of
the files it writes: a top-level key that is not roof input, changes no
figure, and stays true whatever an older Tectora edits or names the input
digest it belongs to. Roof input, and every key below the top level,
raises the format, and older versions refuse the job.
A key below the top level that a Tectora does not know is not kept; no
Tectora writes one into a file an older Tectora opens.
From format 5 on a raised format does not change the fingerprint of a design,
so what the versions of format 5 recorded for it (stored results, roof
checks) stays valid.

- Status: enforced
- Kind: decision
- Source: ADR-0016 (owner's message 2026-12-29: the format should be final
  or universal, so that later changes stay compatible)
- Oracle: `crates/tectora-core/tests/schema.rs::unknown_top_level_keys_survive_load_and_save`
- Oracle: `crates/tectora-core/tests/schema.rs::an_older_format_migrates_and_a_newer_one_is_refused`
- Oracle: `crates/tectora-core/src/store/tests/extra_keys.rs`
- Oracle: `crates/tectora-core/src/bundle.rs::unknown_top_level_keys_survive_a_bundle`
- Oracle: `crates/tectora-core/src/snapshot.rs::a_new_format_keeps_the_design_fingerprint`
- Oracle: `crates/tectora-mcp/src/tests/editor_tools.rs::an_edit_over_mcp_keeps_unknown_top_level_keys`

### DATA-009 The stored result holds the line rows by covering

A stored result has `figures`, further figures by key. Tectora writes
`covering:<material>:line:<code>`, in metres to the centimetre, rows under
5 mm left out: the lines of each covering the roof has, as the results show
them (`PROD-007`), of a single covering the line totals. They are rounded
from the exact lengths, so a tile row may differ by 1 cm from the price
list's, which rounds lengths printed to 5 decimals. The comparison with the current roof gives a
difference of that key for a row that differs by 5 mm or more, a missing
row counting as 0; when both results have the same single covering the rows
are the line totals and are not told twice. A result without
`figures` was stored by an older Tectora: its rows are not known and not
compared, and it is not completed on open or save. A key of a family this
Tectora does not know is kept and never compared. `figures` holds at most
1024 keys of at most 40 characters (`A-Z a-z 0-9 : _`, a letter first), each a finite
number of at most 1e9. Another key or value is a damaged stored result, which
is left out as one with any other impossible value; more than 1024 keys refuse
the job (`INP-003`). The review's figure differences (`get_review`) use the same
comparison.

- Status: enforced
- Kind: decision
- Source: ADR-0016 (owner's message 2026-12-29); `PROD-007`
- Oracle: `crates/tectora-core/tests/hand_covering.rs`
- Oracle: `crates/tectora-core/src/snapshot.rs::a_result_of_an_older_tectora_is_not_compared_by_covering`
- Oracle: `crates/tectora-core/src/snapshot.rs::figures_out_of_their_bounds_are_a_damaged_result`
- Oracle: `crates/tectora-core/tests/stored_result_values.rs::a_stored_result_with_an_impossible_value_is_left_out_and_the_job_opens`
- Oracle: `crates/tectora-core/tests/stored_result_values.rs::a_stored_result_over_its_counts_still_refuses_the_job`
- Oracle: `crates/tectora-core/src/snapshot.rs::figures_of_an_unknown_family_are_kept_and_not_compared`
- Oracle: `crates/tectora-mcp/src/tests/editor_tools.rs::a_covering_change_of_a_hand_drawn_line_is_in_the_review_figures`
- Oracle: `app/src/lib/changes.test.ts`

### DATA-010 A change log that cannot be read is not an empty one

Only a job without a change log has an empty one. A log that is there but
cannot be read now (no permission, another program's lock, a link, a folder
or a pipe in its place, a read that fails) is an error of the read, with
the operating system's reason, and is never taken for "no changes". The
history (`project_activity`, MCP `get_history`) and the review
(`review_status`, MCP `get_review`) answer with that error; the library
card says that the review is not known (`review_unread`) and never that
nothing waits; the editor keeps the banner it had, says once that it could
not find out and reads again. While it lasts, nothing that needs the log is
written: an MCP write, a revert, Revert all, Accept, the recalculation of a
stored result, an export and a copy of the job, the user's or an AI's, end with the
error and change no file. A copy is also not made, and nothing of it is left,
when the review that goes with it, or an AI's copy waits with, cannot be written. The editor's own save is written (`DATA-002`) and
leaves the review's baseline file as it is, so the review is open or closed
as before once the log can be read again, with that save in it as the user's
edit (ADR-0007, R10). A line of the log that is torn or no entry costs that
line only.

So does the record of the offer's own figures (`.activity/<id>.result.json`):
who asks for it (`result_recalculation`, MCP `get_history`, putting the offer's
figures back, a recalculation on opening, an export of the job by the user, an
AI or `tectora export-job`) gets the error, and it is not written over. A save and a revert of the
job go on and leave it alone. MCP `get_project` still answers the job, with
`offer_record_unreadable`, no `result_recalculation` and a note that names the
file.

The same holds for the review's baseline file that is there and cannot be
read now: the review answers with the error, an MCP write, Revert all and a copy
of the job end with it; the user's save and Accept go on and leave the file alone. A
baseline that is damaged or of another format is still taken as missing and
blocks nothing (`DATA-004`).

Nor is the user's Accept mark (`.activity/<id>.review.json`) that is there and
cannot be read, a torn or damaged one included, "nothing was accepted". Where
the review hangs on it, because the baseline file is missing or damaged and the
log holds an AI's change, the review is not offered as open: it answers with
the error, which names the file, and an MCP write, a revert and Revert all end with it
and change nothing. The user's save goes on, and Accept writes a damaged mark
anew. A baseline file that can be read needs no mark.

And for the job's attached files: only a job without a files folder has none.
A folder that is there and cannot be listed is an error of the listing (the
app's file list, MCP `list_files`), of an export of the job and of a copy with
its files; none of them goes without the drawings, and nothing is left of a
refused one. A copy without the files is made. MCP `get_project` still answers
the job, with `files_unreadable` and a note.

- Status: enforced
- Kind: decision
- Source: Fable decision 2026-12-29 (review 2026-12-27 ERR-002, GAP-ERR-001);
  ADR-0007; lesson 2026-12-05 (an unreadable file never leaves an AI freer
  than the user); decision 2026-12-31 for the Accept mark (hunt 2026-12-31,
  ERRJ-07) and for the attached files (hunt 2026-12-31, ERRJ-02)
- Oracle: `crates/tectora-core/src/store/tests/review_mark.rs::an_accept_mark_that_cannot_be_read_never_reopens_an_accepted_review`
- Oracle: `crates/tectora-core/src/store/tests/review_mark.rs::an_accept_mark_that_cannot_be_read_stops_nothing_that_does_not_need_it`
- Oracle: `crates/tectora-mcp/src/tests/review_moved.rs::a_review_over_mcp_says_that_the_accept_cannot_be_read`
- Oracle: `crates/tectora-cli/tests/export_job.rs::an_export_fails_while_the_record_of_the_offer_cannot_be_read`
- Oracle: `crates/tectora-core/src/store/tests/unread_log.rs`
- Oracle: `crates/tectora-mcp/src/tests/unread_log.rs::history_and_review_say_that_the_log_cannot_be_read`
- Oracle: `crates/tectora-mcp/src/tests/unread_log.rs::a_write_while_the_log_cannot_be_read_saves_nothing`
- Oracle: `crates/tectora-core/src/store/tests/unread_log.rs::no_copy_is_made_while_the_log_or_the_baseline_cannot_be_read`
- Oracle: `crates/tectora-core/src/store/tests/sidecars.rs::a_copy_whose_review_cannot_be_written_leaves_nothing`
- Oracle: `crates/tectora-mcp/src/tests/unread_log.rs::a_copy_is_not_made_while_the_log_cannot_be_read`
- Oracle: `crates/tectora-core/src/store/tests/sidecars.rs::a_record_of_the_offer_that_cannot_be_read_is_an_error_and_is_kept`
- Oracle: `crates/tectora-core/src/store/tests/sidecars.rs::the_apps_export_fails_while_the_record_of_the_offer_cannot_be_read`
- Oracle: `crates/tectora-mcp/src/tests/unread_log.rs::a_job_is_read_while_the_record_of_its_offer_cannot_be`
- Oracle: `crates/tectora-mcp/src/tests/unread_log.rs::the_history_and_an_export_need_the_record_of_the_offer`
- Oracle: `crates/tectora-core/src/store/tests/files.rs::a_files_folder_that_cannot_be_read_is_an_error_and_not_an_empty_one`
- Oracle: `crates/tectora-cli/tests/job_files.rs::an_unreadable_files_folder_stops_an_export_a_copy_and_the_listing`
- Oracle: `crates/tectora-mcp/src/tests/job_files.rs::a_job_is_read_while_its_files_cannot_be_listed`

### DATA-011 A change of the settings waits a bounded time and checks folders first

A change of the settings file, in the app and in every MCP server, waits
for the file's lock at most 3 s (`settings::LOCK_WAIT`). Then it ends with
`busy`, changes nothing and can be tried again. A folder the change names
is checked and made (absolute, a folder, writable) before the lock is
taken, so a drive that answers slowly or not at all holds nobody else's
change; under the lock the change is applied to the file as it is then,
and a folder is only compared there (`DATA-007`), not made or written to.
A change refused for its folder takes no lock. The values an older Tectora
kept outside the settings file are carried over into it only once a change
went through: after `busy` they stay in use, and the next start tries again.
Each of them (the language, the values for new roofs, "follow AI") is carried
over by itself: one the settings refuse (`out_of_range`, `invalid_value`) is
given up at once, the file's own is used from then on, and the others are
carried over. They are read before anything else sets them, so a change of the
settings by another program that arrives first does not take their place; only
a language already in the file wins over the older one. What is still to be
carried is kept apart from the values in use, so a later start carries only what
the older Tectora kept and the file has not taken: never the file's own values,
nor one that went over already.

- Status: enforced
- Kind: decision
- Source: Fable decision 2026-12-29 (review 2026-12-27 ARCH-001,
  GAP-ARCH-002); owner decision 2026-11-23 (the settings commands stay sync)
- Oracle: `crates/tectora-core/src/settings.rs::a_change_ends_with_busy_when_the_lock_is_held_too_long`
- Oracle: `crates/tectora-core/src/settings.rs::a_change_made_while_another_waits_inside_update_is_kept`
- Oracle: `crates/tectora-core/tests/settings_lock.rs::a_folder_is_checked_before_the_lock_is_taken`
- Oracle: `crates/tectora-core/tests/settings_lock.rs::a_change_refused_for_its_folder_takes_no_lock`
- Oracle: `crates/tectora-core/tests/settings_lock.rs::the_folders_are_judged_again_under_the_lock`
- Oracle: `crates/tectora-mcp/src/tests/core_tools.rs::update_settings_says_busy_when_the_settings_are_held`
- Oracle: `crates/tectora-mcp/src/tests/core_tools.rs::update_settings_refuses_a_bad_folder_while_the_settings_are_held`
- Oracle: `app/src/lib/settings.carryover.test.ts`

### DATA-012 A file given at a start is read from that start's folder

A relative path given to a start of the app is read from the folder that
start ran in, also when Tectora already runs and the running app opens the
file: never from the folder of the running one. An absolute path is taken as
it is. On Windows a path without a drive is on the drive of that folder, and
one relative to a drive's folder (`D:job.tectora`) is read only on the drive
the start ran on; the start tells no other drive's folder, so any other is
ignored. A path that names no Tectora file there is ignored, and a name that
is no valid Unicode does not stop the start.

- Status: enforced
- Kind: decision
- Source: orchestrator decision 2026-12-30 (audit 2026-12-29, issue #120, GAP-ARCH-010)
- Oracle: `app/src-tauri/src/lib.rs::a_second_starts_relative_path_is_read_from_its_own_folder`
- Oracle: `app/src-tauri/src/lib.rs::a_relative_path_of_an_unknown_folder_is_no_path`
- Oracle: `app/src-tauri/src/lib.rs::windows_paths_of_a_second_start`
- Oracle: `app/src-tauri/src/lib.rs::a_start_with_a_name_that_is_no_unicode_still_opens_its_files`
- Oracle: `app/src-tauri/src/lib.rs::file_args_take_tectora_files_in_any_case_and_nothing_else`

## PAR: MCP parity

### PAR-001 Everything the editor can do, an MCP tool can do

Every editor operation lives in `tectora_core::edit` and is called by both
the Tauri command and the MCP tool. Every value the UI shows is readable over
MCP. Exceptions are listed, with their reason, in `docs/ui-mcp-parity.json`.

- Status: enforced
- Kind: invariant
- Source: owner decision 2026-11-02; ADR-0005
- Oracle: `crates/tectora-mcp/src/tests/parity.rs::every_tauri_command_and_ui_module_says_how_the_ai_reaches_it`
- Oracle: `crates/tectora-core/tests/edit_parity.rs::every_operation_has_cases`
- Oracle: `crates/tectora-core/tests/edit_parity.rs::edit_cases_match_the_core`

### PAR-002 Every MCP write carries a non-empty summary

- Status: enforced
- Kind: invariant
- Source: owner decision 2026-11-08
- Oracle: `crates/tectora-mcp/src/tests/editor_tools.rs::every_write_tool_requires_a_summary`
- Oracle: `crates/tectora-mcp/src/tests/editor_tools.rs::an_empty_or_blank_summary_is_refused_by_every_write_tool`

### PAR-003 The browser preview answers every Tauri command

With the same functions of the core: what a command does beyond one call lives
in `tectora_core::jobcommands`, never in the app and the bridge apart. The
preview only stands in for the operating system, the AI apps' own files and
the network.

- Status: enforced
- Kind: invariant
- Source: `AGENTS.md` (browser preview)
- Oracle: `crates/tectora-core/tests/app_commands.rs::the_bridge_answers_every_tauri_command_with_the_same_arguments`
- Oracle: `crates/tectora-core/tests/app_commands.rs::the_bridge_answers_with_the_core_functions_the_app_calls`
- Oracle: `crates/tectora-core/src/jobcommands.rs::a_new_job_is_checked_as_a_stored_one`
- Oracle: `crates/tectora-core/tests/app_commands.rs::the_ui_calls_only_commands_the_app_has`

### PAR-004 A write over MCP says what `calc` would say about the roof

The answer of every tool that puts a design into the library (a write, a
revert, an import, a copy, a job back from the trash) carries the warnings of its buildings, those that belong to no
building, and `input_notices`, as `calc` gives them. An AI client that trusts
the answer hears of an overhang of 20 m at once. It also names, as
`get_project` does, each building whose own height lies under its highest eave
(`building_height_below_eave`): no roof figure depends on that height, so
nothing is refused. A height nobody set is the lowest eave and is not told.

An error of the job library begins with its code over MCP, never with the job's
id, unless the tool says it in its own words. `roof_helper` without `apply` runs
the checks of the save too and says what would be refused.

- Status: enforced
- Kind: invariant
- Source: Fable decision 2026-12-26 (JOB-03, WALL-09)
- Oracle: `crates/tectora-mcp/src/tests/job_answers.rs::a_write_answers_with_the_notices_and_warnings_of_calc`
- Oracle: `crates/tectora-mcp/src/tests/write_answers.rs::every_tool_that_writes_a_design_answers_with_what_calc_says`
- Oracle: `crates/tectora-mcp/src/tests/hunt_whole_r3_tools.rs::a_building_height_under_its_highest_eave_is_told`
- Oracle: `crates/tectora-mcp/src/tests/hunt_whole_r3_tools.rs::every_store_error_begins_with_its_code`
- Oracle: `crates/tectora-mcp/src/tests/hunt_whole_r3_tools.rs::a_helper_says_what_apply_would_refuse`

### PAR-005 The reading tools refuse what cannot be on a drawing

`set_evidence` takes a value only in the range of its kind (a pitch 0 to 90
degrees, an area or a length above zero, an overhang not below zero; a height
may be below the plan's zero) and a reading's `at_sheet_mm` only on the page of
its sheet, once the file is attached, and refuses others with `out_of_range`; a value out
of it in a job file is kept and not compared (`INP-003`). `measure_drawing`
refuses a dimension that is not above zero and two ends on one point,
`trace_outline` an outline no building can have: one that crosses itself
(`walls_cross`), runs back over itself (`walls_overlap`) or has a place under
5 cm wide, as with all corners on one line (`outline_too_thin`), also where
`offset_m` makes it so; without a scale it is judged as a plan 1:100.

- Status: enforced
- Kind: decision
- Source: Fable decision 2026-12-26 (JOB-10, JOB-14); round 3 of hunt 2026-12-31-whole-mcp (R3-DRAW-18)
- Oracle: `crates/tectora-core/tests/job_figures.rs::a_reading_no_drawing_can_have_is_refused`
- Oracle: `crates/tectora-mcp/src/tests/drawings.rs::nonsense_measures_and_outlines_are_refused`
- Oracle: `crates/tectora-mcp/src/tests/drawings.rs::an_outline_no_building_can_have_is_refused`
- Oracle: `crates/tectora-mcp/src/tests/hunt_whole_r3_check.rs::a_reading_outside_its_sheet_is_refused`

### PAR-006 The MCP server itself says how a roof is modelled

A client without any skill reads it from the server: in the `instructions` of
`initialize`, that a roof is modelled as buildings and what hand-drawn items are
for; in the first sentence of the description of `set_manual`, that it
calculates no roof and gives no 3D model; in the guide, the topic `roof-plan`
about a plan that shows only roof faces, named in the index and in the builder's
steps 2 and 3 and not appended to any step. A drawing overlay asked for a job
with nothing to draw is refused with the code `no_roof_to_draw`, what is missing
(a building, or the walls of the one there is) and what to do; a building that
did not calculate still shows its walls.

- Status: enforced
- Kind: decision
- Source: bug report 2026-12-30 (app 1.0.0: an AI client traced a roof plan as
  hand-drawn faces) and the trials of the same day (a client without a skill
  found no sentence against it); orchestrator decision 2026-12-30
- Oracle: `crates/tectora-mcp/src/tests/real_model.rs::the_initialize_instructions_say_a_roof_is_modelled_as_buildings`
- Oracle: `crates/tectora-mcp/src/tests/real_model.rs::set_manual_says_first_that_it_calculates_no_roof`
- Oracle: `crates/tectora-mcp/src/tests/real_model.rs::the_roof_plan_topic_is_in_the_index_and_named_in_steps_2_and_3_without_riding_with_them`
- Oracle: `crates/tectora-mcp/src/tests/real_model.rs::the_calc_description_the_guide_and_the_skill_name_the_new_codes`
- Oracle: `crates/tectora-mcp/src/tests/real_model.rs::an_overlay_on_a_job_without_a_calculated_roof_is_refused_with_a_code`
- Oracle: `crates/tectora-mcp/src/tests/real_model.rs::a_building_without_a_roof_still_shows_its_walls_in_the_overlay`
- Oracle: `crates/tectora-mcp/src/tests/real_model.rs::the_overlay_of_a_building_without_walls_is_refused_for_what_it_lacks`

### PAR-007 `null` for an optional MCP argument means left out

Also inside a nested object and a list of changes. `null` clears a value only
where the tool's schema says so: `half_hip` and `breaks` of a wall, the two
folders and `locale` of `update_settings`.

- Status: enforced
- Kind: decision
- Source: Fable decision 2026-12-31 (hunt 2026-12-31-whole-mcp: ERR-09, WALLS-08, DORM-08)
- Oracle: `crates/tectora-mcp/src/tests/hunt_whole_p1.rs::null_for_an_optional_argument_is_left_out`
- Oracle: `crates/tectora-mcp/src/tests/hunt_whole_p2.rs::a_null_eave_height_leaves_the_building_height_open`
- Oracle: `crates/tectora-mcp/src/tests/hunt_whole_p2.rs::a_null_replace_part_places_the_shape_beside_the_others`
- Oracle: `crates/tectora-mcp/src/tests/hunt_whole_p2.rs::settings_that_do_not_change_are_told_and_not_published`
- Oracle: `crates/tectora-mcp/src/tests/hunt_whole_p3.rs::null_for_a_dormer_argument_is_left_out`
- Oracle: `crates/tectora-mcp/src/tests/hunt_whole_p3.rs::null_for_an_object_argument_is_left_out`
- Oracle: `crates/tectora-mcp/src/tests/hunt_whole_p10.rs::null_clears_a_half_hip_pitch_breaks_and_the_language`
- Oracle: `crates/tectora-mcp/src/tests/hunt_whole_p2.rs::a_folder_request_that_is_replaced_or_has_no_effect_is_told`

### PAR-008 A whole number over MCP may be written with a point, and a bad number is refused in words

`1.0` is 1 wherever a tool takes a whole number (an index, a count, a limit, a
material, a time). A fraction is refused with "`<name>` must be a whole number,
not 1.5", a number out of its range with the argument, the bound and the value.
A refusal never names a type of the program's own (`usize`, `u32`).

- Status: enforced
- Kind: decision
- Source: Fable decision 2026-12-31 (hunt 2026-12-31-whole-mcp: ERR-08, WALLS-11, WALLS-12, OBJ-13, RES-18, RES-19, SES-05)
- Oracle: `crates/tectora-mcp/src/tests/hunt_whole_p1.rs::a_whole_number_written_with_a_point_is_taken`
- Oracle: `crates/tectora-mcp/src/tests/hunt_whole_p1.rs::a_number_that_is_not_whole_or_out_of_bounds_is_refused_in_words`
- Oracle: `crates/tectora-mcp/src/tests/hunt_whole_p2.rs::limits_and_steps_take_a_whole_number_with_a_point_and_refuse_others_in_words`
- Oracle: `crates/tectora-mcp/src/tests/hunt_whole_p3.rs::whole_numbers_of_the_object_tools_are_read_and_refused_in_words`
- Oracle: `crates/tectora-mcp/src/tests/hunt_whole_p4.rs::check_tools_read_whole_numbers_alike`
- Oracle: `crates/tectora-mcp/src/tests/hunt_whole_p4.rs::drawing_tools_take_a_whole_number_written_with_a_point`
- Oracle: `crates/tectora-mcp/src/tests/hunt_whole_p4.rs::a_revert_takes_a_time_written_with_a_point`
- Oracle: `crates/tectora-mcp/src/tests/hunt_whole_p4.rs::result_tools_name_a_bad_part_index`

### PAR-009 A required MCP argument is never made up

One that is missing or `null` is refused with "missing argument `<name>`" and
nothing is saved: the `width` of a standard roof (every shape but the pyramid,
which does not read it), the `value` of a round roof, the `resolved` of a
recheck (no fix round is used), the lengths of a measured dimension, the
`readings` of `set_evidence`, the `length` of a `set_length`, the numbers of a
transform, a wall operation and a shape. Nor is one of two contradicting answers
chosen: an item, a reading or a finding answered twice in `finish_check` is
refused with `checklist_mismatch`, and so is a reading with both a `value` and
`cannot_read: true`; nothing of the answers is saved and the check stays open.

A roof value of a new building that may be left out is taken from the user's
settings for new roofs (the covering: tiles), and the answer of
`create_project`, `add_part` and `set_outline` names it in `defaults_used`,
with a sentence that it is not from the drawing. Values the building's other
walls give a new wall are none of these.

- Status: enforced
- Kind: decision
- Source: Fable decision 2026-12-31 (hunt 2026-12-31-whole-mcp: ERR-01, ERR-02, WALLS-05, WALLS-10, OBJ-12, RES-03, RES-23; round 2: R2-W2, R2-C1)
- Oracle: `crates/tectora-mcp/src/tests/hunt_whole_p2.rs::a_standard_roof_needs_its_width_and_a_pyramid_does_not_read_it`
- Oracle: `crates/tectora-mcp/src/tests/hunt_whole_p2.rs::a_round_roof_without_its_value_names_the_missing_argument`
- Oracle: `crates/tectora-mcp/src/tests/hunt_whole_p4.rs::a_recheck_without_resolved_is_refused_and_uses_no_fix_round`
- Oracle: `crates/tectora-mcp/src/tests/hunt_whole_p4.rs::a_dimension_without_its_sheet_length_is_refused_by_name`
- Oracle: `crates/tectora-mcp/src/tests/hunt_whole_p4.rs::set_evidence_names_a_bad_whole_number_and_a_missing_value`
- Oracle: `crates/tectora-mcp/src/tests/hunt_whole_p10.rs::set_length_without_its_length_names_the_missing_argument`
- Oracle: `crates/tectora-mcp/src/tests/hunt_whole_r2_walls.rs::a_missing_number_is_named_as_a_missing_argument`
- Oracle: `crates/tectora-mcp/src/tests/hunt_whole_p9.rs::finish_check_refuses_an_item_answered_twice_and_stays_open`
- Oracle: `crates/tectora-mcp/src/tests/hunt_whole_r2_check.rs::finish_check_refuses_a_reading_answered_twice_and_stays_open`
- Oracle: `crates/tectora-mcp/src/tests/hunt_whole_p10.rs::finish_check_refuses_a_finding_answered_twice_and_stays_open`
- Oracle: `crates/tectora-mcp/src/tests/hunt_whole_r2_final.rs::finish_check_refuses_a_value_beside_cannot_read`
- Oracle: `crates/tectora-mcp/src/tests/hunt_whole_r3_tools.rs::a_new_building_names_the_roof_values_nobody_gave`
- Oracle: `crates/tectora-mcp/src/tests/hunt_whole_r3_tools.rs::an_outline_names_the_roof_values_no_wall_gave`

### PAR-010 An MCP argument the chosen shape, kind or operation does not use is named

The write is made, and the answer names the argument in `not_used`, with a
sentence in its `note`; its value is not judged. Where the write changed
nothing the note says so and names it, not that the job has the value already.
A place of a reading (`part`, `wall`, `pitch_deg`) that its kind does not read is
named the same way and not stored; only one that no job can have is still refused.
A tool may refuse such an argument instead (`update_opening` the `depth` of a
window); none drops it without a word. The pitch in the `defaults` of a building
whose `defaults` make its walls gables is that of every wall its own entry makes
an eave without a pitch, and is not used only where there is no such wall.

- Status: enforced
- Kind: decision
- Source: Fable decision 2026-12-31 (hunt 2026-12-31-whole-mcp: WALLS-04, ERR-06, OBJ-02, DORM-03, CUT-05, ERR-02; round 2)
- Oracle: `crates/tectora-mcp/src/tests/hunt_whole_p2.rs::every_argument_of_a_shape_is_read_or_named_as_not_used`
- Oracle: `crates/tectora-mcp/src/tests/hunt_whole_p2.rs::every_argument_of_a_transform_is_read_or_named_as_not_used`
- Oracle: `crates/tectora-mcp/src/tests/hunt_whole_p2.rs::every_argument_of_a_wall_operation_is_read_or_named_as_not_used`
- Oracle: `crates/tectora-mcp/src/tests/hunt_whole_p2.rs::every_argument_of_a_helper_is_read_or_named_as_not_used`
- Oracle: `crates/tectora-mcp/src/tests/hunt_whole_p3.rs::every_dormer_argument_is_read_or_named`
- Oracle: `crates/tectora-mcp/src/tests/hunt_whole_p3.rs::a_dormer_argument_of_another_kind_is_not_told_as_already_set`
- Oracle: `crates/tectora-mcp/src/tests/hunt_whole_p3.rs::every_tower_argument_is_read_or_named`
- Oracle: `crates/tectora-mcp/src/tests/hunt_whole_p3.rs::every_argument_of_a_placed_object_is_read_or_named`
- Oracle: `crates/tectora-mcp/src/tests/hunt_whole_p3.rs::every_transform_argument_is_read_or_named`
- Oracle: `crates/tectora-mcp/src/tests/hunt_whole_r2_obj.rs::a_turn_of_windows_alone_names_the_angle_as_not_used`
- Oracle: `crates/tectora-mcp/src/tests/hunt_whole_r2_obj.rs::follow_roof_is_named_where_no_listed_item_has_a_height`
- Oracle: `crates/tectora-mcp/src/tests/hunt_whole_r2_walls.rs::a_pitch_sent_for_a_gable_is_named_as_not_used`
- Oracle: `crates/tectora-mcp/src/tests/hunt_whole_r2_walls.rs::a_pitch_for_a_gable_of_a_new_building_is_named_by_its_place`
- Oracle: `crates/tectora-mcp/src/tests/hunt_whole_r2_final.rs::defaults_of_an_outline_without_a_new_wall_are_named`
- Oracle: `crates/tectora-mcp/src/tests/hunt_whole_r3_tools.rs::a_default_pitch_beside_default_gables_is_that_of_the_eaves`
- Oracle: `crates/tectora-mcp/src/tests/hunt_whole_r3_tools.rs::a_helper_says_why_an_argument_is_not_used`
- Oracle: `crates/tectora-mcp/src/tests/editor_tools.rs::update_opening_resizes_a_rotated_chimney_an_opening_and_a_window`
- Oracle: `crates/tectora-mcp/src/tests/hunt_whole_r3_check.rs::every_place_of_a_reading_is_read_or_named_as_not_used`

### PAR-011 A jobs folder that is gone is told over MCP, never shown as an empty library

Every tool that needs the folder is refused with the code
`jobs_folder_missing`, the folder's path and what to ask the user. The folder
is not made again, and the tools work once it is back. The settings, the guide
and the bug reports answer meanwhile. A server that opens the folder of the
settings, at its start or after a change, or the one of `--dir`, and has to make
it says so in `notice` of its first answer that can carry it, the default folder
of a first start included: the user's jobs may be on a share that is not connected.

- Status: enforced
- Kind: decision
- Source: Fable decision 2026-12-31 (hunt 2026-12-31-whole-mcp: ERR-03, SES-02; round 2: R2-W10)
- Oracle: `crates/tectora-mcp/src/tests/hunt_whole_p1.rs::a_jobs_folder_that_is_gone_is_told_and_never_made_again`
- Oracle: `crates/tectora-mcp/src/tests/hunt_whole_p1.rs::the_log_knows_the_missing_folder`
- Oracle: `crates/tectora-mcp/src/tests/hunt_whole_r2_walls.rs::a_jobs_folder_made_at_the_start_is_told_in_the_first_answer`
- Oracle: `crates/tectora-mcp/src/tests/hunt_whole_r2_final.rs::a_folder_of_the_command_line_that_had_to_be_made_is_told_once`

### PAR-012 An MCP answer says what it left out or cut

`list_drawings` lists the newest 500 files and says that there are more
(`truncated`, `total`), which folders it did not look into (`skipped_deeper`),
how many links it did not follow (`skipped_links`) and that the inbox is missing,
unreadable or empty, or that nothing is listed though something was skipped
(`inbox: nothing_listed`). `drawing_dimensions` says in `note` how many
dimension-like lines it left out, also beside chains it found, and marks a chain
that may be the side of a box (`possible_box_side`); `drawing_lines` names the
points where a line joined over a corner may really end (`joined_over`). A PDF cut off before its
end is told by every drawing tool (`file_truncated`), and `check_roof` measures
nothing on it (`drawing_not_checked`, reason `file_truncated`): lines lost with its
end are no fault of the roof. Files of a job that
cannot be listed are `files: null` with the reason in `files_error`, not an
empty list, and `attached: null` with `files_note` in `start_check`. A text of a
finding, a finished check or the evidence that is cut on saving is named in
`cut` with the characters kept and given. The edges past which the roof goes
on, which no total counts, are listed apart in `uncounted` of
`line_details`.

- Status: enforced
- Kind: decision
- Source: Fable decision 2026-12-31 (hunt 2026-12-31-whole-mcp: ERR-11, ERR-12, RES-06, RES-15, RES-22, TEST-09; round 2: CODE-002, R2-D3, R2-D4, R2-D8)
- Oracle: `crates/tectora-mcp/src/tests/hunt_whole_p4.rs::a_cut_list_of_drawings_keeps_the_newest_and_says_so`
- Oracle: `crates/tectora-mcp/src/tests/hunt_whole_p4.rs::folders_too_deep_in_the_inbox_are_told`
- Oracle: `crates/tectora-mcp/src/tests/hunt_whole_p4.rs::a_missing_unreadable_or_empty_inbox_is_told`
- Oracle: `crates/tectora-mcp/src/tests/hunt_whole_p4.rs::every_drawing_tool_tells_a_file_cut_off_before_its_end`
- Oracle: `crates/tectora-mcp/src/tests/hunt_whole_p2.rs::files_that_cannot_be_listed_are_told_by_get_project_and_list_projects`
- Oracle: `crates/tectora-mcp/src/tests/hunt_whole_p4.rs::start_check_says_that_the_files_cannot_be_listed`
- Oracle: `crates/tectora-mcp/src/tests/hunt_whole_p10.rs::report_finding_names_the_texts_it_cut`
- Oracle: `crates/tectora-mcp/src/tests/hunt_whole_p10.rs::finish_check_names_the_notes_it_cut`
- Oracle: `crates/tectora-mcp/src/tests/hunt_whole_p10.rs::set_evidence_names_the_texts_it_cut`
- Oracle: `crates/tectora-core/tests/hunt_whole_p9.rs::a_cut_text_of_a_check_is_named`
- Oracle: `crates/tectora-mcp/src/tests/hunt_whole_p4.rs::line_details_lists_the_uncounted_edges_apart`
- Oracle: `crates/tectora-mcp/src/tests/hunt_whole_r2_draw.rs::links_in_the_inbox_are_told`
- Oracle: `crates/tectora-mcp/src/tests/hunt_whole_r2_draw.rs::an_inbox_with_pdfs_only_too_deep_says_that_nothing_is_listed`
- Oracle: `crates/tectora-mcp/src/tests/hunt_whole_r2_draw.rs::dimensions_left_out_beside_a_found_one_are_told`
- Oracle: `crates/tectora-mcp/src/tests/hunt_whole_r2_draw.rs::the_note_counts_the_box_sides_left_out`
- Oracle: `crates/tectora-mcp/src/tests/hunt_whole_r2_draw.rs::a_dimension_that_can_be_a_box_side_is_listed_and_named`
- Oracle: `crates/tectora-mcp/src/tests/hunt_whole_r2_draw.rs::a_line_that_runs_on_over_a_corner_names_it`
- Oracle: `crates/tectora-mcp/src/tests/hunt_whole_r3_check.rs::a_roof_plan_cut_off_before_its_end_is_told_and_not_measured`

### PAR-013 The roof check warns of walls entered at the roof edge

On a roof plan the outer drawn line is the roof edge. Walls entered there with
their overhangs beside them give a roof bigger by the overhang, and every reading
can agree with it (a hall of 15 x 9 m at the roof edge: 176.53 m² for 155.88 m²).
`check_roof` warns of it with `walls_on_roof_edge`, one item per building and sheet
with the walls it means. The condition, per building, on a sheet the evidence
registers as `roof_plan`:

- Judged are the walls that have an overhang larger than the check's tolerance
  across a line (5 cm, at least 0.5 mm on the sheet: a smaller one cannot be told
  from its wall) and a piece of both the wall and its eave line outside the other
  buildings.
- A wall is *at the edge* when at least half of it lies on drawn lines and less
  than half of its eave line does. The walls at the edge are longer together than
  the walls with both lines drawn: a plan that draws the walls under the roof
  too, as a right job has it, is not meant, also where a recess the overhangs
  close has no eave line; and one dimension line along an eave does not hide the
  mistake.
- At least half of the length of the building's ridges, hips and valleys lies on
  drawn lines, or it has none: a sheet that does not draw them is a floor plan,
  whatever it is registered as, and its outer line is the wall.

A wall without an overhang is never meant (the roof edge modelled as the outline).
What stays: a roof plan that draws only the wall lines and the ridges, never the
roof edge, gets the warning for a right job; its text says to leave the walls when
the sheet calls the line the wall. The items `outline_on_drawing` stay as they are.

- Status: enforced
- Kind: decision
- Source: orchestrator decision 2027-01-02 (hunt 2026-12-31-whole-mcp, round 3: N-01)
- Oracle: `crates/tectora-core/tests/hunt_whole_r3_check.rs::walls_entered_at_the_roof_edge_are_told`
- Oracle: `crates/tectora-core/tests/hunt_whole_r3_check.rs::walls_at_their_place_are_not_called_walls_on_the_roof_edge`
- Oracle: `crates/tectora-core/tests/hunt_whole_r3_check.rs::a_floor_plan_is_not_taken_for_a_roof_plan`
- Oracle: `crates/tectora-core/tests/hunt_whole_r3_check.rs::a_recess_under_the_roof_is_no_wall_on_the_roof_edge`
- Oracle: `crates/tectora-core/tests/hunt_whole_r3_check.rs::a_right_job_on_the_plan_of_its_own_roof_is_never_warned_of`
- Oracle: `crates/tectora-mcp/src/tests/hunt_whole_r3_check.rs::a_hall_entered_at_its_roof_edge_is_warned_of`
- Oracle: `crates/tectora-mcp/src/tests/hunt_whole_r3_check.rs::the_right_hall_and_the_hip_get_no_warning_of_the_roof_edge`

### PAR-014 A reading is the job's value in the job's terms, and a finding follows all of its target

`extent_x`, `extent_y` and `wall_length` are the wall line, an eave height is the
roof plane's at the roof edge (`MODEL-002`), and `roof_area` and `plan_area` with a
`part` are that building's, compared with it alone. `start_check` gives the checker
what each reading measures and the builder's `note`, never its value; a dimension
of the roof edge is passed without the overhangs. An extent re-read with a
difference of exactly the overhangs (within 2 cm) stays a `reading_mismatch`, and
its text says which of the two is the roof edge and, where the job holds the wall
line, not to move the walls.

`target_state` of a finding is `changed` when any stored value of its wall,
building, object, reading or sheet is another one than when it was found, a
half-hip, a covering or a tower's tier too. A finding of a check file without the
digest of its target (an older Tectora's) is compared by its snapshot.

- Status: enforced
- Kind: decision
- Source: orchestrator decision 2027-01-02 (hunt 2026-12-31-whole-mcp, round 3: N-02, N-04, R3-TOOLS-04, R3-TOOLS-05)
- Oracle: `crates/tectora-core/tests/hunt_whole_r3_check.rs::an_area_read_for_one_building_is_compared_with_it`
- Oracle: `crates/tectora-core/tests/hunt_whole_r3_check.rs::an_area_of_one_building_needs_only_that_building`
- Oracle: `crates/tectora-core/tests/hunt_whole_r3_check.rs::a_mismatch_of_exactly_the_overhangs_says_which_value_is_the_roof_edge`
- Oracle: `crates/tectora-core/tests/hunt_whole_r3_check.rs::a_finding_sees_every_change_of_what_it_is_about`
- Oracle: `crates/tectora-core/tests/hunt_whole_r3_check.rs::a_finding_of_an_older_check_file_is_compared_by_its_snapshot`
- Oracle: `crates/tectora-mcp/src/tests/hunt_whole_r3_check.rs::the_checker_learns_what_each_reading_measures_and_never_its_value`
- Oracle: `crates/tectora-mcp/src/tests/hunt_whole_r3_check.rs::a_roof_edge_passed_for_the_wall_line_does_not_send_the_builder_out`
- Oracle: `crates/tectora-mcp/src/tests/hunt_whole_r3_check.rs::the_guide_says_everywhere_that_the_eave_height_is_at_the_roof_edge`
- Oracle: `crates/tectora-mcp/src/tests/hunt_whole_r3_check.rs::check_roof_compares_an_area_with_the_building_it_names`
- Oracle: `crates/tectora-mcp/src/tests/hunt_whole_r3_check.rs::a_fix_of_any_value_of_a_wall_changes_its_findings_target`

## PROD: product rules

### PROD-001 Every message exists in cs, sk, en and de, and none names DACAD

The UI never shows DACAD, COIN, a raw core error code or a German DACAD
string in another language. The price-sheet list export is the one intended
exception: its Slovak section heads, line and material names stay as TERRAN's
sheet reads them, in every UI language.
A warning names a tower by its own name, else by its number, in Results and
in the roof check; `objects_overlap`, which names the first two objects in
one place, and a problem of the input name it by kind and number.

- Status: enforced (`scripts/i18n_sweep.py` runs in `make sweeps`, which CI
  runs; `make check` does not)
- Kind: invariant
- Source: owner decision 2026-11-02; `crates/tectora-core/src/export/mod.rs`
- Oracle: `crates/tectora-core/src/export/mod.rs::the_list_is_terrans_dacad_list`
- Oracle: `crates/tectora-core/tests/ui_texts.rs::every_warning_error_and_problem_code_has_a_text_in_every_language`
- Oracle: `crates/tectora-core/tests/ui_texts.rs::the_ui_translates_every_error_code_of_the_core`
- Oracle: `scripts/i18n_sweep.py`
- Oracle: `app/src/lib/towers.codes.test.ts`
- Oracle: `app/src/lib/roofcheck.test.ts`

### PROD-002 A typed value reaches the object it was typed for

Number fields go through `use:numeric`, never a native `type="number"`. The
value is committed before the press that changes the selection, however the
field is left (`.claude/skills/tectora-review/edge-cases.md`, class 1).
A chimney's width and top typed one after the other both land, also while the
core still answers for the first. So do the type, length, label and covering of
a hand-drawn line and the values of a hand-drawn face: every edit from their bar
goes through the queue of the other bars, none is dropped because the core
answers slowly, and the type stored is the one chosen last.

- Status: enforced
- Kind: decision
- Source: lesson 2026-11-08
- Oracle: `app/src/lib/numeric.test.ts`
- Oracle: `app/e2e/fields.e2e.ts`
- Oracle: `app/e2e/audit-1229-ui.e2e.ts`
- Oracle: `app/e2e/audit-1229-r2-ui.e2e.ts`
- Oracle: `app/src/lib/manual.kind.test.ts`

### PROD-003 Colours only through the theme tokens, with contrast

- Status: enforced (`scripts/contrast.py` runs in `make sweeps`, which CI
  runs; `make check` does not)
- Kind: invariant
- Source: `AGENTS.md` (branding)
- Oracle: `scripts/contrast.py`

### PROD-004 Errors and notices are minimal and technical

Small status mark, neutral surface, monospace code and details. No tinted
panels, big icons or coloured side bars.

No message says that the data are safe where an edit was not saved: a save
that is refused or fails says that the edit is not saved and where it still
is.

- Status: partial (the oracle covers the text of a save that failed inside;
  the look of the notices is judged in review)
- Kind: decision
- Source: owner decision 2026-11-02; Fable decision 2026-12-29 (audit
  2026-12-29, question 6: `err.internal` on a save)
- Oracle: `app/src/lib/errors.test.ts`

### PROD-005 Both platforms are first-class

No API, path or shortcut that works on only one of macOS and Windows;
`window.confirm` is always awaited.

- Status: process
- Kind: decision
- Source: `AGENTS.md`

### PROD-006 What the editor shows is what it stores

- Undo and redo change the roof also with the focus on a checkbox, a radio
  button or a list; a number field without typed text always shows the
  stored value, never text the browser's own undo brought back.
- A dialog whose required number is empty cannot be confirmed, and leaving
  the field does not bring the earlier value back. Values that contradict
  each other are refused with the contradiction named.
- The plan does not move under the pointer while something is dragged: the
  place judged and stored is the one under the pointer at the release.
- An outline that crosses itself or runs back over a wall is red while it is
  drawn. A field is marked refused only until it shows a value accepted
  since, and its tooltip says why it was refused.
- Figures asked for by a panel that was closed meanwhile change nothing when
  they come: the panel opened again shows the roof as it is now. Nor does a
  closed tower dialog say that its preview, a preset or a tier's pitch failed.
- The bar of a hand-drawn line or face shows the values chosen last, also while
  they wait for the core and when it is left and selected again; one that is
  refused goes back to the stored value.

- Status: enforced
- Kind: decision
- Source: nonsense hunt 2026-12-26 (UI-01 to UI-10)
- Oracle: `app/e2e/editor-honest.e2e.ts`
- Oracle: `app/e2e/audit-1229-ui.e2e.ts`
- Oracle: `app/e2e/audit-1229-r2-ui.e2e.ts`
- Oracle: `app/src/lib/numeric.field.test.ts`

### PROD-007 On a roof of tiles and another covering, the line totals are the tiles'

When a roof has faces of tiles and of another covering (sheet metal, slate,
…), the price list's LÍNIE, the Results panel's line rows and the plan
sheet's line totals hold only the lines along tile faces. A line counts by
its length along the faces: an eave half beside tiles and half beside sheet
metal is half the tiles', and a line that only crosses a face is not that
face's. An edge (eave, verge, shed top) counts for the faces of its own
building, so a tile lean-to against a metal eave gets no eave from it; where
two buildings share one edge and the core gives it once (sheds back to back,
or side by side in one plane) it counts for both. An eave is shared only by
faces that rise from it and a shed top only by faces that fall from it,
however shallow or narrow they are: where a lean-to's top meets a house's
eave, that eave belongs to the house's covering alone. A face steeper than
about 89.94° shares no other building's eave or shed top. A level face shares
every one of its sides, as an eave and as a top. Any other line
(ridge, hip, valley, pitch break, abutment) counts for every covering it lies between.
The pitch break at the bottom of a tower's tier lies between that tier and the
nearest one below that has a size: a tier of no size between them, which a stored
job may have, has no roof the break lies along. A covering that only such a tier
has is none of the roof's: it gets no row, no area of 0 m² and no split (hunt
2026-12-31, TOW-02). The text list still prints the rows such a job had: the break
is the empty tier's there, until the owner decides otherwise.
Each other covering's lines are shown apart: in the Results panel under a
heading of their own, on the plan sheet in a foot row of their own with the
covering's area ("Plech: 23,59 m² · T 7,15 m · …") under a row of the tiles'
area ("Taška: 152,74 m²"), as the sheet's "A =" is the area of every
covering; the text list leaves them out. The legend under the Results' rows
names every code that has a length other than zero in any covering shown. A
roof of one covering keeps every line in its totals and gets no split. A hand-drawn line or face counts with its own covering (`PROD-008`). MCP `calc` gives the split as
`covering_lines_m`, the CLI as `covering_lines`. The Calculation tab (MCP
`calc_breakdown`) explains each line code's total of every covering; on such
a roof it names each covering's share of the total, the figure of the
Results' row, and each covering's length of every line (`coverings`).

- Status: enforced
- Kind: decision
- Source: owner decision 2026-12-22 (card "Jen tašky", text list); bug
  report 2026-12-29 (Batelov 134: the Results panel counted a metal
  lean-to's eave and verges as tiles), owner decision 2026-12-29 (tiles
  and sheet metal apart in the results too)
- Oracle: `crates/tectora-core/src/export/mod.rs::a_metal_roofs_lines_are_apart_from_the_tiles_in_results_and_the_sheet`
- Oracle: `crates/tectora-core/src/export/mod.rs::a_roof_of_one_covering_has_no_covering_lines`
- Oracle: `crates/tectora-mcp/src/tests/towers_and_arcs.rs::calc_gives_the_apps_line_rows_by_covering`
- Oracle: `crates/tectora-core/src/export/mod.rs::sheet_metal_faces_and_lines_stay_out_of_the_tile_rows`
- Oracle: `crates/tectora-core/src/export/mod.rs::the_sheets_foot_gives_each_coverings_area`
- Oracle: `crates/tectora-core/src/breakdown.rs::a_line_codes_total_names_each_coverings_share_as_the_results_rows`
- Oracle: `crates/tectora-core/src/breakdown.rs::a_roof_of_one_covering_has_no_shares_by_covering`
- Oracle: `crates/tectora-core/tests/covering_lines.rs::a_line_counts_for_each_covering_by_the_length_along_its_faces`
- Oracle: `crates/tectora-core/tests/covering_lines.rs::an_edge_a_centimetre_above_another_roof_is_not_its_edge`
- Oracle: `crates/tectora-core/tests/settled_figures.rs::a_towers_pitch_break_passes_over_a_tier_of_no_size`
- Oracle: `crates/tectora-core/tests/settled_figures.rs::a_towers_break_within_one_covering_counts_once`
- Oracle: `crates/tectora-core/tests/settled_figures.rs::a_tier_of_no_size_gives_no_covering_a_line_or_an_area`
- Oracle: `crates/tectora-core/tests/settled_figures.rs::an_empty_tier_beside_a_real_one_leaves_the_coverings_area`
- Oracle: `crates/tectora-core/tests/covering_lines.rs::the_split_is_the_one_derived_line_by_line`
- Oracle: `crates/tectora-core/tests/covering_lines.rs::a_shallow_lean_to_gets_no_eave_from_the_house_above_it`
- Oracle: `crates/tectora-core/tests/covering_lines.rs::a_shallow_tile_lean_to_gets_no_eave_from_a_metal_house`
- Oracle: `crates/tectora-core/tests/covering_lines.rs::a_shed_top_two_coverings_share_counts_for_both_at_any_pitch`
- Oracle: `crates/tectora-core/tests/covering_lines.rs::a_lean_to_falling_to_the_house_keeps_its_foot`
- Oracle: `crates/tectora-core/src/linecover.rs::a_faces_foot_and_top_are_told_at_any_pitch_and_depth`
- Oracle: `crates/tectora-core/src/linecover.rs::a_level_faces_sides_are_eaves_and_tops`
- Oracle: `app/src/lib/covering.test.ts`

### PROD-008 A hand-drawn line or face has a covering of its own

A face or line drawn by hand has a roof material, numbered as on walls
(`material`; tiles when it is not given, as every one in an older job). The
face's area counts in that material's area and in the Calculation tab's sum
of it; a counted line's length counts in that covering's line rows
(`PROD-007`). On a roof of tiles, one line or face of another covering is
enough for the split, so the text list leaves it out; its area stays in the
list's material rows. On a roof without tiles nothing is split, whatever
hand-drawn lines count with. The editor's bar of the selected line or face
sets it (a line that does not count has none to set), MCP `set_manual` takes
`material` and keeps the stored one of a line or face sent back unmoved
without it, one for one: of two in one place each keeps its own. A number the
job does not name is refused as on a wall (`material_unknown`, `INP-007`).
A face made into a building gives its covering to every wall. The figures
kept with an offer hold the line rows by covering (`DATA-009`), so a change
of a hand-drawn line's covering is told as a change since the offer. The
format version is 6: older releases refuse the file, as they would count the
sheet metal as tiles.

- Status: enforced
- Kind: decision
- Source: owner decision 2026-12-29 ("tu volbu krytiny udelej podle
  doporuceni"), after the bug report of the same day (Batelov 134, a job with
  faces drawn by hand and a sheet-metal lean-to)
- Oracle: `crates/tectora-core/tests/hand_covering.rs`
- Oracle: `crates/tectora-mcp/src/tests/editor_tools.rs::set_manual_sets_and_keeps_the_covering`
- Oracle: `app/e2e/covering.e2e.ts`

### PROD-009 In 3D a window or chimney sits on the face it lies on

The 3D view draws a roof window in the plane of one calculated face, its
height and its slope both from that face. That is a dormer's only where the
window's rectangle on the house's face (`MODEL-019`) lies wholly on that
dormer's roof, its overhang included and a strip up to 5 mm aside
(`INP-005`), or where the house has no roof under the window's corner; else
it is the house's, also where the window reaches under a dormer's overhang.
Until the view takes the window's face from the core, one difference stays: a
window whose corner is on a dormer, that is not wholly on it and that the
house's face does not hold whole, is drawn on the house, while the calculation
books it on the dormer (`MODEL-019`). A chimney stands through every roof: it starts 0.3 m under the lowest point of
the house's roof at its corners (a dormer's where the house has none), and
one that does not end above the roof seen from above at its corners, the
dormers' faces included, is drawn up to 1 m above the highest of those points.

- Status: enforced
- Kind: decision
- Source: orchestrator decision 2026-12-30 (audit 2026-12-29, issue #120, GAP-UI-001)
- Oracle: `app/src/lib/onface.test.ts`
- Oracle: `app/e2e/view3d.e2e.ts`

### PROD-010 The 3D view survives a lost graphics context and leaves nothing behind

When the browser takes the WebGL context away, the 3D view stops drawing and
shows one small technical line in place of the picture, in the user's
language, without a panel or a toast. When the context is back it builds the
scene again and draws it from the same side. A bug report made meanwhile
says that there is no 3D picture. A closed view frees its geometries,
materials, textures and renderer and removes its listeners.

- Status: enforced
- Kind: decision
- Source: orchestrator decision 2026-12-30 (audit 2026-12-29, issue #120, GAP-UI-002)
- Oracle: `app/e2e/view3d.e2e.ts`
- Oracle: `app/src/lib/webgl.test.ts`

### PROD-011 A job of hand-drawn faces without a building says that no roof is calculated

A job with no building and one or more hand-drawn faces that count gets the
notice `manual_only` (`value` the faces, `face` the first): they add their
area, no roof is calculated from them and they give no 3D model (the 3D view
shows them apart). Its texts speak of the hand-drawn faces alone, because a tower
in the same job has a roof, heights and lines of its own. Every route of the calculation tells it: the app's Results, the roof check, the CLI, MCP `calc` and
the answer of every MCP write (`PAR-004`). It changes no figure, and a flat
take-off stays possible. A job of hand-drawn lines or towers alone does not get
it. `manual_without_building` (`INP-007`) is about a job that has a building.

- Status: enforced
- Kind: decision
- Source: bug report 2026-12-30 (app 1.0.0: an AI client entered a roof as five
  hand-drawn faces, so there was no 3D and the line totals were those typed);
  orchestrator decision 2026-12-30
- Oracle: `crates/tectora-core/tests/manual_model.rs::a_job_of_hand_drawn_faces_without_a_building_is_told_once`
- Oracle: `crates/tectora-core/tests/roof_check_cases.rs::a_job_of_faces_only_gets_the_manual_only_notice`
- Oracle: `crates/tectora-mcp/src/tests/real_model.rs::set_manual_on_a_job_without_a_building_says_manual_only_in_its_answer`
- Oracle: `crates/tectora-mcp/src/tests/real_model.rs::manual_only_says_nothing_false_about_a_job_with_a_tower`
- Oracle: `app/src/lib/results.test.ts`

### PROD-012 A hand-drawn line round a face of another covering is told

A line runs along a covering when edges of faces of that covering together cover
it in plan, up to 5 cm beside it and with no gap over 5 cm: two faces in a row,
or a side with a corner in it, carry it as one edge does. An edge of 5 cm or
less carries no line. A counted hand-drawn
line that runs along another covering than its own by the edges of hand-drawn
faces, and not along its own, is named by the notice `manual_line_material`. Its
own covering is looked for in the hand-drawn faces and in the calculated roofs of
buildings, dormers and towers, so a tile line on the verge of a calculated tile
roof beside a hand-drawn metal face is not told. There is one notice for each
face and covering of its lines, with `lines`, `face` (the first of the faces that
carry it), `materials` (the lines', the face's) and `value` how many; of several
other coverings the one with the first face is told. A line that stands upright
runs along no edge. The texts name the coverings as the job does
(`material_names`). A job of over 50 million pairs of a line and an edge gets no
such notice at all, never one with a part of its lines. The line counts with its
own covering as before (`PROD-008`); no figure changes.

- Status: enforced
- Kind: decision
- Source: bug report 2026-12-30 (the lines round a sheet-metal face counted as
  tiles and `covering_lines_m.other` had none); orchestrator decision 2026-12-30
- Oracle: `crates/tectora-core/tests/manual_model.rs::a_line_on_the_outline_of_a_face_of_another_covering_is_told`
- Oracle: `crates/tectora-core/tests/manual_model.rs::a_line_lies_on_an_outline_within_5_cm_of_one_edge_with_both_ends`
- Oracle: `crates/tectora-core/tests/manual_model.rs::lines_of_other_coverings_are_told_by_face_and_covering`
- Oracle: `crates/tectora-core/tests/manual_model.rs::the_reported_roof_of_faces_only_is_told_with_its_metal_lines`
- Oracle: `crates/tectora-core/tests/manual_model.rs::a_line_along_several_edges_of_one_covering_runs_along_it`
- Oracle: `crates/tectora-core/tests/manual_model.rs::a_line_on_the_edge_of_a_calculated_roof_of_its_covering_is_not_told`
- Oracle: `crates/tectora-core/tests/manual_model.rs::a_job_too_large_for_the_check_gets_no_part_of_the_lines`
- Oracle: `app/src/lib/results.test.ts`
- Oracle: `app/src/lib/roofcheck.test.ts`
- Oracle: `crates/tectora-mcp/src/tests/real_model.rs::set_manual_names_the_lines_that_count_with_another_covering_than_their_face`

### PROD-013 Past a gable where the roof continues, the verge is not counted

A gable wall of a building may say that the roof goes on past it
(`roof_continues`): the building is a part cut out of a bigger roof. The roof is
the one of a plain gable there: every face, area, height and line is as without
it. Of the building's own verges (OL, OR, OS) and top edges of sheds (P), the
stretch on that wall's roof edge is left out of `geometry.lines` and listed in
`geometry.uncounted_lines` with its name and length, and so is the step between
two such walls (below); no other line and no area changes.

The wall's roof edge is the edge the core made there, whatever overhang it has:
the wall's own, that of a wall in line with it, or none (`MODEL-002`,
`MODEL-024`). It is the outer edge of the building's own roof, outward of the
wall, no farther than the widest overhang of the walls in line with it, from one
end of the wall to the other. Two walls beside each other are in line here where
they turn by no more than 10 degrees. They part the edge at the corner they
share, square to them (where they lean, halfway between square to the one and
square to the other), so each has its own stretch and never the other's. Where
the next wall turns away, the edge ends at the corner of the eave outline
(`MODEL-002`), at that corner itself and nothing beside it, at an inside corner
at the latest at that wall. A next wall too short for the edge to meet its edge
beside it ends it where that wall ends: the edge never runs on along the line of
a wall past that wall's own end.

Where walls that follow each other all continue, in line or turning, the pieces
of the building's own outer roof edge that join their edges at the corner they
share (the step) are left out with them, whatever their code: P, OL, OR, OS or T.
They are found by following the roof's outer boundary in plan from the end of the
one wall's edge to the start of the next one's. Where more than one edge starts at
a point (within `POINT_EPS`), the boundary goes on along the outermost, never
along one that runs back over a lower roof of the building, and of edges over each
other in plan along the continuing wall's own; so the step is left out in every
pose (decided 2026-12-31, MATH-R1-03: at the inside corner of a T house a step of
0.3 m was counted as drawn, T 37.2 m, and left out turned by 0.37 degrees, 36.9).
Walls follow each other as neighbours in the order of the building's outline, not
because they share a point, as two do where an outline touches itself. An eave (T)
is left out only as such a step, never one of a wall that does not continue. So a gable end stepped by
short walls that all continue counts no verge and no step. Where the core gave
the edge along such walls all to one of them, it is left out along the next one
too. With only one of the two walls continuing, the step is counted: a short wall
that alone continues leaves out only the verge and top edge of its own edge.

The edge a roof opening cuts into the building's own roof and the verge or top
edge of a dormer are never the building's own edge: they stay counted, also on
the wall's line or on its roof edge itself. An opening in another building or
beside the roof cuts nothing here and changes nothing, also where its side lies
on the building's edge. Which it is the roof without the openings tells; where
calculating that goes over its bound (`INP-004`), the edge on an opening's side
is taken as the opening's and stays counted, and the job calculates. A chimney, a
tower or an opening on the step takes its own stretch out of it, and the rest of
the step is left out all the same, also where it covers the whole edge of the wall
the step ends at. Chimneys and towers make no verge. A line that runs past an end of
the wall's edge is cut there; a stretch no longer than a line that is drawn
(`DRAWN_EPS`) is not cut off, the line goes whole to the side where most of it
lies. So counted and uncounted lengths together are the lengths without the flag,
code by code.

An uncounted stretch is in no total: not in the totals by code or by kind, a
building's or the job's, not in a covering's lines (`PROD-007`), also where a
building of another covering stands right beside it, the stored result
(`DATA-009`), the Calculation tab, the plan sheet's foot or the price list, which
does not contain it. It is drawn dashed and muted in the plan, in 3D and on the
plan sheet, and muted in a drawing overlay, without a length label (in the plan
it says under the pointer that it is not counted), and its lengths by code are
given once, apart (`uncounted`; MCP `uncounted_lines_m`).

What the join of two buildings makes of the edge stays (`MODEL-018`): a stretch
hidden under another roof is no line, one named an abutment is counted as one,
and another building's line along the wall is that building's.

The flag belongs to a plain gable of a building: without a half-hip, without a
pitch break (calculated as a half-hip, `break_on_gable`) and without cladding. A
write that newly puts it on an eave wall, a leaning wall, any other gable or a
dormer's wall is refused (`roof_continues_not_plain_gable`, `INP-002`). On such a
wall in a stored job, and on a flat roof, it means nothing.

No edit takes a verge out of the totals unasked. A wall made an eave loses the
flag, as it loses its half-hip. A stored flag that means nothing goes when an edit
makes its wall a plain gable (an eave made a gable; the half-hip, the breaks or
the cladding taken off), unless the same edit sets it. A wall cut in two gives the
flag to both halves where it meant something; of a wall where it meant nothing, a
half that is a plain gable does not get it. Two walls made one by deleting the
corner between them continue only where both had the flag and it meant something
on the one that goes. In an outline given
anew (`set_outline`) a wall continues only where it is made of old walls that all
continued: one, a piece of one, or several made one. Where the new wall lies along
old ones these are the ones it lies along; in an outline that was moved, widened or
scaled they are the ones it is matched to, and its walls keep their flags. So a
corner put into a continuing wall leaves both pieces continuing, a wall the call
adds never gets the flag of one that is gone, and where the match is unclear there
is no flag. A corner dragged onto its neighbour leaves
one of its two walls without a length: the wall that stays continues where the
other one, stretched to the neighbour, did, if it is a plain gable, and the flag
of the wall without a length goes with that wall. Where a continuing wall lost
the flag so, the changes say that the roof no longer continues there; an edit
that leaves the flag on the gable says nothing of it. Format 7
brings the flag: older releases refuse the file, as they would count the verge
again and drop the flag on their next save.

Open: the bound of 10 degrees is a jump where the overhangs of the two walls
differ, as the edge of the one may then lie on the other's side of the corner: a
gable end bent by 9.9 degrees leaves out 5.90 m, by 10.1 degrees 2.21 m
(GAP-MATH-004). A recess narrower than the overhang beside a continuing wall is
not checked. On a gable end of two or more walls bent out of line with unequal
overhangs, all continuing, part of the verge can stay counted: over 0.5 m on
0.7 % of random ends, up to metres, with two walls up to 0.40 m. Walls of such an
end that continue one by one can leave out the same stretch. With equal
overhangs or right-angled steps nothing stays counted. The error is to the counted
side. The change list compares walls by their number where an edit keeps the
count of walls (mirrored in place, one corner deleted and another added), so it
can name `roof_continues` on walls that only moved up, as every other value of a
wall. An outline that `set_outline` turns, mirrors or scales and gives other
corners in the same call is matched by the corners that happen to fit, and one
moved and changed so that another shift lands as many or more corners of the same
kind under that one (`INP-007`, "Open"), so a wall may get the definition of
another, the flag included, or lose the flag, which is then told. The same can
happen to one changed in place so that neither a wall nor a corner of the same
kind stays, and to a terrace moved by just one bay. After a turn the like gable of
a building that looks the same turned may be the one that continues.

- Status: enforced
- Kind: decision
- Source: owner decision 2026-12-30, after the bug report of that day (a part
  outlined on a plan of a bigger roof: the model gave OR 18.26 m, the roofer
  counts 13.17 m = 7.57 + 5.60; the cut edge of 5.10 m is no verge); closed
  forms of a gable rectangle
- Oracle: `crates/tectora-core/tests/roof_continues.rs::a_continuing_gable_loses_its_two_verges_and_nothing_else`
- Oracle: `crates/tectora-core/tests/roof_continues.rs::a_verge_is_cut_at_the_end_of_the_continuing_wall`
- Oracle: `crates/tectora-core/tests/roof_continues.rs::a_verge_at_a_corner_that_is_not_square_is_cut_square_to_its_wall`
- Oracle: `crates/tectora-core/tests/roof_continues.rs::no_sliver_is_cut_off_a_verge`
- Oracle: `crates/tectora-core/tests/roof_continues.rs::the_uncounted_verge_does_not_depend_on_the_pose`
- Oracle: `crates/tectora-core/tests/roof_continues.rs::the_part_cut_out_of_a_bigger_roof_has_the_roofers_verges`
- Oracle: `crates/tectora-core/tests/roof_continues.rs::no_total_and_no_export_holds_an_uncounted_verge`
- Oracle: `crates/tectora-core/tests/roof_continues.rs::the_tiles_line_rows_hold_no_uncounted_verge`
- Oracle: `crates/tectora-core/tests/roof_continues.rs::an_uncounted_edge_beside_another_covering_is_in_no_covering`
- Oracle: `crates/tectora-core/tests/roof_continues.rs::a_step_with_a_chimney_or_an_opening_on_it_is_left_out_too`
- Oracle: `crates/tectora-core/tests/roof_continues.rs::a_step_whose_end_wall_is_covered_whole_is_left_out_too`
- Oracle: `crates/tectora-core/tests/roof_continues.rs::an_eave_between_two_runs_stays_counted_whatever_stands_on_the_roof`
- Oracle: `crates/tectora-core/tests/roof_continues.rs::a_job_without_the_flag_has_no_trace_of_it`
- Oracle: `crates/tectora-core/tests/roof_continues.rs::the_join_decides_first_and_the_flag_speaks_for_its_own_building`
- Oracle: `crates/tectora-core/tests/roof_continues.rs::a_continuing_gable_against_a_higher_wall_keeps_its_abutment`
- Oracle: `crates/tectora-core/tests/roof_continues.rs::a_flag_on_a_wall_it_does_not_belong_to_means_nothing`
- Oracle: `crates/tectora-core/tests/roof_continues.rs::a_stored_flag_on_an_eave_is_carried_and_a_new_one_refused`
- Oracle: `crates/tectora-core/tests/roof_continues.rs::a_comb_of_continuing_gables_calculates_under_the_bound`
- Oracle: `crates/tectora-core/tests/roof_continues.rs::a_rectangle_whose_gables_all_continue_counts_no_verge`
- Oracle: `crates/tectora-core/tests/roof_continues.rs::each_of_two_walls_drawn_nearly_in_line_leaves_out_its_own_stretch`
- Oracle: `crates/tectora-core/tests/roof_continues.rs::an_opening_on_the_wall_line_keeps_its_edges`
- Oracle: `crates/tectora-core/tests/roof_continues.rs::an_opening_at_the_end_of_the_gables_edge_keeps_its_side`
- Oracle: `crates/tectora-core/tests/roof_continues.rs::a_dormer_on_the_wall_line_keeps_its_verges`
- Oracle: `crates/tectora-core/tests/roof_continues.rs::a_continuing_wall_at_the_top_of_a_shed_leaves_out_its_top_edge`
- Oracle: `crates/tectora-core/tests/roof_continues.rs::the_step_between_two_continuing_walls_is_left_out_with_them`
- Oracle: `crates/tectora-core/tests/roof_continues.rs::a_gable_with_a_pitch_break_does_not_continue`
- Oracle: `crates/tectora-core/tests/roof_continues.rs::an_edge_is_cut_at_the_corner_and_not_beside_it`
- Oracle: `crates/tectora-core/tests/roof_continues.rs::a_verge_beside_a_step_is_cut_at_the_corner_of_the_outline`
- Oracle: `crates/tectora-core/tests/roof_continues.rs::an_edge_does_not_run_along_a_short_walls_line_past_that_wall`
- Oracle: `crates/tectora-core/tests/roof_continues.rs::a_stepped_gable_end_is_parted_between_its_walls`
- Oracle: `crates/tectora-core/tests/roof_continues.rs::a_stepped_end_whose_walls_all_continue_counts_nothing`
- Oracle: `crates/tectora-core/tests/roof_continues.rs::a_step_along_an_eave_is_left_out_like_one_along_a_top_edge`
- Oracle: `crates/tectora-core/tests/roof_continues.rs::a_step_along_a_verge_is_left_out_too`
- Oracle: `crates/tectora-core/tests/roof_continues.rs::a_bent_end_of_unequal_overhangs_counts_nothing_when_it_all_continues`
- Oracle: `crates/tectora-core/tests/roof_continues.rs::a_step_beside_a_verge_at_its_end_is_left_out_in_every_pose`
- Oracle: `crates/tectora-core/tests/roof_continues.rs::a_step_of_swapped_overhangs_is_left_out_in_every_pose`
- Oracle: `crates/tectora-core/tests/roof_continues.rs::a_step_made_by_the_wall_beyond_the_wing_is_left_out_in_every_pose`
- Oracle: `crates/tectora-core/tests/roof_continues.rs::equal_overhangs_at_an_inside_corner_have_no_step`
- Oracle: `crates/tectora-core/tests/roof_continues.rs::the_eave_of_a_jog_that_does_not_continue_stays_counted_in_every_pose`
- Oracle: `crates/tectora-core/tests/roof_continues.rs::an_opening_that_does_not_cut_this_roof_changes_nothing`
- Oracle: `crates/tectora-core/tests/roof_continues.rs::walls_that_only_share_a_point_leave_out_no_eave`
- Oracle: `crates/tectora-core/tests/roof_continues.rs::a_job_near_the_work_bound_calculates_with_a_continuing_wall_too`
- Oracle: `crates/tectora-core/tests/properties.rs::no_eave_is_left_out_where_no_neighbours_both_continue`
- Oracle: `crates/tectora-core/src/own/continues.rs::a_second_calculation_costs_the_job_nothing`
- Oracle: `crates/tectora-core/tests/properties.rs::roof_continues_only_moves_verges_out_of_the_totals`
- Oracle: `crates/tectora-core/tests/properties.rs::roof_continues_on_any_wall_of_a_hostile_roof_loses_no_length`
- Oracle: `crates/tectora-core/tests/properties.rs::each_half_of_a_gable_of_two_walls_leaves_out_its_own_verge`
- Oracle: `crates/tectora-core/src/export/mod.rs::the_price_list_leaves_out_an_uncounted_verge`
- Oracle: `crates/tectora-core/src/edit/wallrules.rs::roof_continues_belongs_to_a_plain_gable_of_a_building`
- Oracle: `crates/tectora-core/src/edit/wallrules.rs::a_gable_with_a_pitch_break_does_not_newly_continue`
- Oracle: `crates/tectora-core/src/edit/wallrules.rs::a_flag_that_meant_nothing_goes_when_the_wall_becomes_a_plain_gable`
- Oracle: `crates/tectora-core/src/edit/corners.rs::a_merged_wall_continues_only_where_both_walls_did`
- Oracle: `crates/tectora-core/src/edit/corners.rs::a_dropped_corner_leaves_the_flag_of_the_stretched_wall`
- Oracle: `crates/tectora-mcp/src/tests/roof_continues.rs::an_outline_without_the_corner_between_two_halves_spreads_no_flag`
- Oracle: `crates/tectora-mcp/src/tests/roof_continues.rs::a_new_outline_puts_the_flag_on_no_other_edge`
- Oracle: `crates/tectora-mcp/src/tests/roof_continues.rs::a_new_outline_along_continuing_walls_keeps_the_flag`
- Oracle: `crates/tectora-mcp/src/tests/roof_continues.rs::a_half_stretched_over_the_other_keeps_its_own_flag`
- Oracle: `crates/tectora-mcp/src/tests/roof_continues.rs::an_edit_that_leaves_the_flag_says_nothing_of_it`
- Oracle: `crates/tectora-mcp/src/tests/roof_continues.rs::the_step_between_two_continuing_halves_is_given_apart`
- Oracle: `crates/tectora-core/tests/schema.rs::a_wall_where_the_roof_continues_is_in_format_7`
- Oracle: `crates/tectora-cli/tests/calc_cli.rs::an_edge_where_the_roof_continues_is_given_apart`
- Oracle: `crates/tectora-mcp/src/tests/roof_continues.rs::update_edges_sets_it_and_answers_with_the_uncounted_lines`
- Oracle: `crates/tectora-mcp/src/tests/roof_continues.rs::create_project_and_add_part_take_it_for_a_wall_and_in_defaults`
- Oracle: `crates/tectora-mcp/src/tests/roof_continues.rs::a_wall_that_is_no_plain_gable_is_refused_and_nothing_is_saved`
- Oracle: `crates/tectora-mcp/src/tests/roof_continues.rs::a_wall_made_an_eave_loses_it`
- Oracle: `crates/tectora-mcp/src/tests/roof_continues.rs::the_review_names_it_and_revert_puts_it_back`
- Oracle: `crates/tectora-mcp/src/tests/roof_continues.rs::a_continuing_wall_cut_in_two_continues_on_both_halves`
- Oracle: `crates/tectora-mcp/src/tests/roof_continues.rs::a_gable_with_a_stored_pitch_break_takes_no_flag`
- Oracle: `crates/tectora-mcp/src/tests/roof_continues.rs::a_stored_flag_does_not_come_to_life_with_another_edit`
- Oracle: `crates/tectora-mcp/src/tests/roof_continues.rs::deleting_the_corner_beside_a_continuing_wall_says_it_no_longer_continues`
- Oracle: `crates/tectora-mcp/src/tests/guide.rs::the_guide_says_how_to_enter_an_edge_where_the_roof_continues`
- Oracle: `app/src/lib/corners.test.ts`
- Oracle: `app/e2e/roofcontinues.e2e.ts`

### PROD-014 The plan sheet keeps the drawing between its head and its foot

Everything the plan sheet (preview, PNG, SVG, PDF) draws of the job lies between
the line under its head and the line over its foot: roofs, walls, dormers,
windows, chimneys, openings, hand-drawn faces and lines, and towers, also a tower
that stands past the roof or without a building. The scale is the largest at
which all of it fits. Every label (area, pitch, length) lies there whole and
inside the page's margins. The label of a face too small for it goes to the
nearest free place within 60 pt, or within 200 pt where only the head, the foot or
the margin takes the nearer ones. With no free place it keeps the one nearest to
the middle of its face that is inside, though it may cover another label there. A
line's length that would cover one, or has no place inside along its line, is left
out, as the foot counts it.

The box for the drawing is never lower than 150 pt, so the roof is never drawn
mirrored or squeezed to nothing. Where the rows of the coverings (`PROD-007`)
would leave it less, they are set in two or more columns, and in smaller letters
only where no number of columns up to 12 gives them room at the larger size. The
rows of one covering stay together in one column, its lengths under its name. A
row is measured as wide as it is in the PDF and in the SVG: a letter the PDF has
no form of and prints as `?` counts 1 em (CJK), a symbol or an emoji 1.4 em, as the
SVG shows them. No total and no covering is ever left out of the foot. A covering
with a name of which nothing can be seen has the name the sheet gives a covering
without one, the caller's, else the default; a line code named so is left out of
the legend like one without a name.

Placing the labels is bounded, counted in steps from the job alone (`INP-004`): so
many for a sheet and more for each label. Past the bound a label is tried at its
first place only and else takes the place it has when none is free. The sheet is
drawn, never refused, and the same on every machine. Jobs of up to 100 houses that stand apart
stay below the bound; one of 200 reaches it in some layouts.

Texts of the job, of the caller and the stamp are written so that every reader
takes the sheet. Characters XML 1.0 forbids (control characters other than tab,
line feed and carriage return, U+FFFE, U+FFFF) are left out of the SVG and of the
PDF, and so are the other control characters (U+007F to U+009F) and the invisible
format characters (zero-width ones, direction marks, the soft hyphen, the byte
order mark); U+0085, U+2028 and U+2029, which separate lines and paragraphs, are
spaces in both. The PDF composes a text (Unicode NFC) before it encodes it, so decomposed
accents print as their letters; a mark that makes no letter with its base and a
variation selector are left out, a line break is a space, and the capital sharp s (U+1E9E), which its fonts
lack, prints as `SS`.

- Status: enforced
- Kind: decision
- Source: orchestrator decision 2026-12-31 on the hunt of the export section
  (PLAN-01 to PLAN-04, PLAN-06, PLAN-07, ERR-08) and on its round 3 (R3-OUT-04 to
  R3-OUT-07); XML 1.0, production 2 (`Char`)
- Oracle: `crates/tectora-core/src/export/sheet/tests.rs::a_tower_past_the_roof_is_drawn_between_head_and_foot`
- Oracle: `crates/tectora-core/src/export/sheet/tests.rs::every_label_lies_between_head_and_foot`
- Oracle: `crates/tectora-core/src/export/sheet/tests.rs::many_coverings_leave_room_for_the_drawing_and_keep_every_total`
- Oracle: `crates/tectora-core/src/export/sheet/tests.rs::the_most_coverings_a_job_can_name_fit_the_foot`
- Oracle: `crates/tectora-core/src/export/sheet/tests.rs::a_coverings_lengths_stand_under_its_name_in_one_column`
- Oracle: `crates/tectora-core/src/export/sheet/tests.rs::covering_names_in_wide_letters_keep_to_their_column`
- Oracle: `crates/tectora-core/src/export/sheet/tests.rs::a_covering_named_with_nothing_to_see_has_its_default_name`
- Oracle: `crates/tectora-core/src/export/sheet/tests.rs::characters_nobody_sees_are_in_neither_the_svg_nor_the_pdf`
- Oracle: `crates/tectora-core/src/export/sheet/tests.rs::placing_the_labels_takes_a_bounded_number_of_steps`
- Oracle: `crates/tectora-core/src/export/sheet/tests.rs::ordinary_jobs_stay_far_below_the_bound_on_placing`
- Oracle: `crates/tectora-core/src/export/sheet/tests.rs::a_hundred_houses_stay_below_the_bound_on_placing`
- Oracle: `crates/tectora-core/src/export/sheet/tests.rs::a_text_with_characters_xml_forbids_gives_a_well_formed_sheet`
- Oracle: `crates/tectora-core/src/export/sheet/tests.rs::decomposed_accents_print_as_their_letters_in_the_pdf`
