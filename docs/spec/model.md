# The roof model

What a correct roof **is**, for Tectora's own core (`crates/tectora-roof`,
ADR-0013). Precedence and the rule format are in [`README.md`](README.md).
These rules define the surface from the walls and from nothing else; the
`GEO` rules of [`roof.md`](roof.md) are properties every result must have,
and [`deviations.md`](deviations.md) lists where DACAD's core differs from
this model.

A rule here is never written back from what the code does. Its source is
plane geometry, the published definition of the straight skeleton, roofing
practice or a dated decision, and its oracle's expected values are derived
by hand in the test.

Background: the roof over a polygon whose edges all rise at one pitch is the
straight skeleton of Aichholzer, Aurenhammer, Alberts and Gärtner, "A Novel
Type of Skeleton for Polygons" (1995). With a pitch per wall it is the
weighted straight skeleton, whose wavefront definition is ambiguous where
parallel edges of different speed become neighbours (Biedl, Held, Huber,
Kaaser, Palfrader, "Weighted straight skeletons in the plane",
<https://pmc.ncbi.nlm.nih.gov/articles/PMC4235777/>). `MODEL-008` and
`MODEL-009` are the decisions that make the definition complete.

## MODEL: the definition

### MODEL-001 A wall is a line with a profile

The input is one closed outline of straight walls, the building to the left
of each wall. Every wall has an overhang (a plan distance, zero or more) and
a profile: how far its surface has moved into the building at each height,
measured from its eave line. A profile is piecewise linear and never comes
back out past its eave line. Where it does not move the surface is upright
(a wall, a gable); where it advances `1 / tan(pitch)` per metre of height it
is a roof plane at that pitch; where it moves back out the wall leans
outward (`MODEL-023`).

- Status: enforced
- Kind: decision
- Source: Fable decision 2026-12-14 (ADR-0013); a wall's roof definition as the editor has it (`AGENTS.md`, product shape)
- Oracle: `crates/tectora-roof/src/profile.rs::offset_adds_up_the_segments`

### MODEL-002 The eave outline is the outline moved out by the overhangs

All walls move outward together, each reaching its own overhang at the same
moment. A recess no wider than the overhangs on its sides closes and is
roofed over where the eaves of its sides are level, within `DRAWN_EPS`; a wall
whose neighbours close in front of it has no eave and no plane. Between eaves
further apart the higher overhang goes on over the lower roof to the valley
with it (`MODEL-017`, a recess closed over a lower roof).
A back that is closed so is no eave to anything else either: its two sides do
not stand back for it (`MODEL-017`), however low it is drawn and whether or
not the walls beyond the mouth are one wall (decided 2026-12-23, math review
own-core-87, GAP-MATH-003: with sides at 3.497 and 3.5 and a back at 3.001 the
back of 3/21/2891 carried a plane under their overhangs, 125.196 m² for the
118.427 of the closed recess, and with the sides at one height the roof was
refused). Not where the eave of a wall beyond the mouth comes round its corner
in front of the longer side: such a roof stays refused.
Nor is a wall of a higher eave any less a wall beside such a recess: a plane of
a lower eave that comes to its line where it still stands upright ends on it,
and goes on only over what does not stand there (`MODEL-008`). Beside a recess
are its sides and the walls beyond its mouth that begin there, on either hand,
with those in one line with them; the plane and the wall both are. Of walls
elsewhere in the house a closed recess says nothing. (Decided 2026-12-24, math review
own-core-90, MATH-001: on 3/21/1159 a plane of 30 degrees came to the line of
two walls beyond the recess at 3.866 and went on through the one that stands to
4.004 for 5.5 m, 158.672 m²; by hand it goes on over the gable alone, 175.3008.
Gate against the roofs before: no house changed; of the 54,000 plates one is
newly refused; of the 30,000 mixed roofs 30 have other figures and 504 are newly
refused. 500 of the 505 can be compared with the roof of their walls: they lacked
up to 69.7 m² of it, half of them more than 6.8, and all but four more than
0.1. Scoped to the walls beside the recess the same day, math review
own-core-93, MATH-001: on 3/23/4389 a notch 8.5 m away had given the front of a
bump 40.73 m² where it has 0.3717 without the notch, or with it open; 172.5628
m² by hand, was 158.0951.)
In a house with such a recess the roof is refused by name if a lower plane still
runs in through a wall, wherever that is: over a stretch longer than `DRAWN_EPS`
where it lies on both sides of the wall's line below the wall's own plane and the
roof of the walls, built without the overhangs, has another surface just inside.
None does so

- away from the recess, where the wall's own plane has come up in front of it
  and the lower one has caught up with it there: that one goes on over it
  (`MODEL-008`);
- under the overhang of the wall round an inside corner, where that is no longer
  than a centimetre: the lower roof is drawn to its end;
- where the roof of the walls is not built, which shows nothing.

(Decided 2026-12-24, math review own-core-93, MATH-003. Of the 505 roofs refused
before 401 still are; 104 are built, 83 of them with a plane that catches up with
another, by the figures from before that refusal.)
What closing takes away is the plane of the back and nothing else. The front of
a wall beyond the mouth, and the zone round that wall's outside corner, are
asked as `MODEL-017` asks them: where the overhang of the side across the recess
is that of a higher eave, the lower plane is roof under it, from the hip with
its neighbour's plane to the valley with the sides', and the plan is there
twice. (Decided 2026-12-24, math review own-core-90, GAP-MATH-002: beside the
mouth of 3/21/2891 the plane from 3.0 lies under the overhang from 3.5 over
0.434998 m² of plan, by hand; the roof has 118.426908 m². Gate against the roofs
before: no house and no plate changed; 113 of the 30,000 mixed roofs have other
figures, all larger, by up to 1.63 m² (2/22/4259).)
So the roof is the same whatever eave the back is given, below its sides, level
with them or above, and also where it is a gable. Where the overhangs only just
close such a recess, its back and both sides come down to one point of the eave
outline, and none of them is left there. (Decided 2026-12-24, math review
own-core-90, MATH-002: they had stayed, and from an eave a millimetre above its
sides on the back had a plane; 3/23/470 had 117.10, 119.57, 119.26 or 118.67 m²
as its back's eave was drawn. That roof is refused now whatever its back, by the
rule above; a 12 x 8 m house with such a recess has 151.100894 by hand. Gate
against the roofs before: no house changed; of the 54,000 plates one refused one
is built and 5 have other lines on the same area; of the 30,000 mixed roofs 3 have other
figures (3/23/982 121.6686 m² for 124.0041) and 2 refused ones are built.)
Where the overhangs just close a recess, the eave lines of its two
sides lie on each other and neither is an eave: no side of the recess is
left in the outline, not even as a point (`MODEL-021` is about a side that
shrinks between the walls beside its own). Nor is the line where they meet a
loop of its own: a loop of the outline whose area is no more than
`POINT_EPS` times its length round is that line, in whatever pose it
comes out of the sweep, and is left out (until 2026-12-20 a turned plan
could keep it and was refused with an internal error, "the eave outline
is two outlines", or as a courtyard). Gate against the roofs before: none
of the 54,000 generated plates and none of the 30,000 mixed roofs changed
as drawn; the roofs whose figures depend on the pose went from 133 to 91
of the 30,000 checked (42 are now the same in every pose, none came in);
the five captured sets give every roof as before. Where the overhangs close only
the mouth of a recess, what is left of it is a courtyard: the eaves run
round it, the roof is the roof between the outline and the courtyard's
eaves, and its planes fall into the courtyard as they fall outward (the
sweep starts from both loops, and the two fronts become one where a corner
of one reaches the other, once: the two touch in that point still at that height
and part above it, which is no event). So it is with a slanted wall too: a 20 m
square with a triangular courtyard, legs `a` and `b`, drawn with a slit the
overhangs `o` close, has
`((20 + 2 o)² − a b / 2 · ((r − o) / r)²) / cos p` with
`r = a b / (a + b + √(a² + b²))`, 514.190 m² for 8, 8, 0.5 and 35 degrees. Until
2026-12-27 the two fronts were made one and parted again at one height until the
work budget was gone, and the house was refused as too complex (R3-WALL-04).
The two fronts are the courtyard's and the roof's, the courtyard's not the
larger; in the outline itself the piece that parts from a closed mouth touches
the outline there and stays apart from it, also where the overhangs of a pointed
mouth go past each other: a 12 x 8 m house with a bay of 45 degrees pushed in by
1 m, whose overhangs of 0.5 m meet in one point, has
`(13 · 9 − (1 − √½)²) / cos 35°` = 142.726 m². A courtyard on a roof with a wall that stands
back (`MODEL-017`) is still refused by name, and so is one whose roof the
sweep does not bring to an end or that fails its check (a refusal by
another name keeps that name; a part of the
plan between gables with no plane over it; known and not yet explained:
some courtyards with several pitches).
An overhang that reaches a facing eave line or the facing wall within
`DRAWN_EPS` meets it: within `DRAWN_EPS` is the same place, as everywhere
else in the model. Where the overhangs of a recess's two sides together
come that close to the distance between the sides, they are put on each
other (each in its share), so the recess is the same whether they were
drawn short of each other, on each other or past (by no more than
`DRAWN_EPS`), and the closure above decides; for such a roof the plate
oracle (`MODEL-017`) does not apply. Any two walls with overhangs that
face each other across open plan (nothing of the outline in the strip
between them over the stretch they share) are such sides, whatever the
back between them is (several walls in one line, a jog) and wherever
they lie along the recess (at its mouth, a wider part behind). Two
overhangs are put on each other before an overhang and a facing wall
without one (where a side faces both, as across a jog of the back, the
two overhangs decide), and a wall that faces two walls of one kind is
left as drawn, since which it meets would be the order's (decided
2026-12-20, math review own-core-47, MATH-003: with a back with a jog or
a facing pair at the mouth, a recess 1 µm to 4 mm short was built as a
recess, eaves 37 or 37.8 for the closed roof's 32 or 34.8; of a family of
288 such recesses 108 differed from the closed roof, now none). Gate against the roofs before (0b44b617): none of the 54,000 generated plates and 30,000 mixed roofs changed beyond the change of `MODEL-017` of the same day, the cut pose check (1,000 roofs each of four kinds) has the same 14 roofs that depend on the pose, and none of the five captured sets changed.
A recess or a courtyard that the overhangs
leave narrower than `DRAWN_EPS` is closed, in every pose (decided
2026-12-20; math review own-core-46, MATH-006: with a back of two walls
in one line, a slot from 2e-7 m to 5 mm wide was built as a recess or a
courtyard, eaves 35.9 or 36.8 where the closed roof has 32). Gate against the roofs before: none of 54,000
plates and 30,000 mixed roofs changed.
Exactly 5 mm is within `DRAWN_EPS` whatever the last digits of the corners say
(`LEVEL_SLACK`), and it is asked of the straightened drawing (`MODEL-026`): an 11 x 8 m
house, 35 degrees, overhang 0.5 m, with a recess 1.005 m wide and 2 m deep has
`12 · 9 / cos 35°` = 131.844 m², 42.0 m of eaves and no valley in every pose (decided
2026-12-31, MATH-R1-01: until then it was so as drawn and, moved or turned, had 46.0 m
of eaves and 9.46 m of valley). What storing a turned drawing to the millimetre takes
from such a distance only whole centimetres give back (`MODEL-026`): where the corners
are on them, and the 5 mm are in the overhangs, the recess is closed there too; where
the walls themselves stand 1.005 m apart they are stored 1.0044 to 1.0056 m apart, and
the roof is that of the drawing as stored.
An overhang of no more than `BESIDE_EPS`, the last decimal of a typed length, is
none (decided 2026-12-25 by the orchestrator; it is `BESIDE_EPS` of `MODEL-013`
and no constant of its own: the two sides of a line are
looked at that far beside it, so a wall with an overhang of 0.0002 to 0.1 mm left
the roof undecided (`MODEL-017`), 26.9966 m² for the 26.2300 it has by hand
without it and the 26.2306 with 0.101 mm).
Open: some roofs step there. It is the jump between the definition and the
sweeps that `MODEL-017` names, which lay at an overhang of nothing until
then: with an overhang of more than 0.1 mm at a raised wall the roof is undecided
and the sweep builds it, without one the definition does. Of 3,000 random
squares of 4 m 56 step by more than 0.05 m² between 0.100 and 0.102 mm at one
wall, one from 17.2804 m² (by hand, the west plane alone, `16 / cos 22.19°`) to
19.7675, for the `17.2804 + 4.32 o` the definition has with a small overhang
`o`; none does between 0 and 0.1 or between 0.102 and 5.2 mm (math review
own-core-104, GAP-MATH-002). Another, by the property of `MODEL-012`: 17.61644
and 20.38394 m² (walls from `(0, 0)`, `(4, 0)`, `(4, 4)`, `(0, 4)` at 48.430211,
10, 10 and 10 degrees, eaves at 2, 2, 5.368761 and 5.050252, overhangs 0, 0, the
one asked and 0.80034).
Open: within `DRAWN_EPS` of each other two facing overhangs close a recess, and
the strip of the higher one's is left out and named: sides at 2.0 and 4.287
whose overhangs just meet have 23.759761 m² with `overhang_left_out`, 5.1 mm past
each other 24.510817 and 5.1 mm short 24.502545 (GAP-MATH-003).
Every roof plane starts on its wall's eave line. With one pitch and
one eave height the roof is therefore the roof of the eave outline whatever
the overhangs are, and its area is the outline's area over the cosine.

The outline is one region: two walls with length that are not next to each
other along it (walls without length between them do not count) neither
cross nor come within `POINT_EPS` of each other. An outline whose walls
cross or touch is refused as input ("the walls cross or touch each
other"), in every pose. Until 2026-12-20 such an outline was refused with
an internal error ("the eave outline is two outlines") once its eave
outline had parted: 58 of the 54,000 generated plates and 20 of the
30,000 mixed roofs, all of them plans whose bays and notches the
generator laid over each other.

An outline that touches itself at exactly one corner is two rooms that
meet at a point, and is calculated (decided 2026-12-23): where two of its
corners are the same point within `DRAWN_EPS`, both loops between them go
round the way the outline does, and no other wall of the one loop comes
that near to one of the other, each loop is roofed as a building of its
own, the two are joined as buildings are (`MODEL-018`), and the result is
one building's roof under the walls as drawn. Two rooms of 5 x 5 m that
meet at a corner, at 35 degrees with 0.5 m of overhang, have eave outlines
of 6 x 6 m that share 1 x 1 m: 71 / cos 35 = 86.675 m2 and 44 m of eaves.
Eaves of the two rooms at that corner no more than `DRAWN_EPS` above the lowest
of them are level, in the groups of `MODEL-008` (3.0, 3.004 and 3.005 all three,
3.008 not; math reviews own-core-87, MATH-005, and own-core-90, GAP-MATH-001):
they are put on that one, and the rooms meet in the valley of the one outline (decided
2026-12-23: 4 mm of eave height had given 87.285 m2, a shared square roofed
twice and an overlap warning, where the corner drawn 7 mm open gave 86.7).
Further apart they are eaves at two heights and each overhang runs on as far
as the other room's wall. Where the two overhangs then pass through each other
no overlap is told, as none is of two buildings (`GEO-010`; until 2026-12-23
that sound roof carried the warning `OverlappingFaces`); faces of two rooms
through each other from level eaves are told, as there is one roof over a point
(math review own-core-90, MATH-008).
Walls cross where the ends of each lie on either side of the other's line,
more than 1 mm from it (`CROSSING_EPS`); nearer they are drawn on it, so two
rooms drawn up to 1 mm over each other at the corner are a valid job and the
same two rooms (decided 2026-12-23, tested on both sides of it).
Walls that touch along a stretch or cross (no valid
job), a corner that touches a wall between its ends, and rooms that meet at
more than one point stay refused. The job is parted before the kernel, which
itself takes one region only.

The outline of a flat roof (`flat_roof`) is this eave outline too, of the same
walls on their common lines (`MODEL-026`): its area is what the outline covers,
and every side of it is an eave (`T`), a step and the sides round a courtyard
included. At a joint in a straight wall between two overhangs the eave steps, by
a piece square to the wall as long as the overhangs differ, and never slants. So
its figures do not depend on the pose (`MODEL-012`), and what lies on it is
judged by the same outline (`MODEL-019`). A 9 x 6 m house with 0.3 m of overhang,
0.6 m on the front from the joint at 4 m on, has `9.6·6.6 + 5.3·0.3` = 64.95 m²
and `2·(9.6 + 6.6) + 2·0.3` = 33.0 m of eave; a 12 x 8 m one with 0.5 m, 0.8 m
from the joint at 6 m on, `13·9 + 6.5·0.3` = 118.95 m² and 44.6 m. No wall of a
flat roof stands back: it lies at the highest eave. Walls that cross or touch
are no outline to the kernel, but a flat roof is not refused for them. (Decided
2026-12-31, WALLS-01 and WALLS-02: each corner had been where the moved lines of
its two walls meet, with a slant at a joint in line and, turned by 30 degrees and
stored to the millimetre, 295.11 m² and 4822.93 m for the first house. The flat
roof takes the outline from the kernel, by way of `own::eave_outline`: where the
walls do cross or touch there is none, and each corner is where the lines of its
two walls, moved out, meet, with the same step at a joint in line.) The outline is
asked for alone (`tectora_roof::eaves`), so a flat roof depends neither on whether
the pitched roof on its walls comes out nor on the work that one takes. Any other
walls without an outline have no flat roof and carry the error a pitched one would
(decided 2026-12-31, FLAT-R1-01 and REV2-02: nine walls in a zigzag whose pitched
roof is refused had 45.08 m² and 69.89 m of eave for 53.85 m² and 41.15 m, and four
buildings of 500 walls each, 25,094.94 m², were too complex). Corners of the
outline within `POINT_EPS` of each other are one, and the pieces of an eave in one
straight line are one line (`MODEL-013`), so the count of the lines does not depend
on the pose either (decided 2026-12-31, REV2-01). Overhangs
that meet close on a flat roof as on a pitched one, so no plan is counted twice:
a 10 x 10 m house round a courtyard of 4 x 4 m drawn with a slit 0.5 m wide, with
0.5 m of overhang, has `11·11 - 3·3` = 112 m² and `4·11 + 4·3` = 56 m of eave
(decided 2026-12-31, FLAT-R1-01: it had 114 m² and 65 m), and two rooms of 5 x 5
m that meet at a corner have 71 m² and 44 m. The face of a roof with a courtyard
is drawn as one ring with a cut without width to the courtyard; the cut is no
line.

DACAD's core instead keeps each wall upright to its own wall top
(`DEV-001`); the own core does not follow it.

- Status: enforced
- Kind: closed-form
- Source: plane geometry; roofing practice (the roof is set out on the eave line); Fable decision 2026-12-14; orchestrator decision 2026-12-19 (an overhang within `DRAWN_EPS` of a facing eave line or wall meets it); orchestrator decision 2026-12-31 (the outline of a flat roof)
- Oracle: `crates/tectora-roof/tests/closed_forms.rs::mixed_overhangs_are_the_roof_of_the_eave_outline`
- Oracle: `crates/tectora-core/tests/flat_outline.rs::the_eave_of_a_flat_roof_steps_at_a_joint_between_two_overhangs`
- Oracle: `crates/tectora-core/tests/flat_outline.rs::a_flat_roof_with_a_joint_has_the_same_figures_in_every_pose`
- Oracle: `crates/tectora-core/tests/flat_outline.rs::a_joint_typed_off_the_line_leaves_a_sane_flat_roof`
- Oracle: `crates/tectora-core/tests/flat_outline.rs::a_recess_the_overhangs_close_is_closed_on_a_flat_roof`
- Oracle: `crates/tectora-core/tests/flat_outline.rs::a_flat_roof_of_walls_that_touch_steps_at_a_joint_too`
- Oracle: `crates/tectora-core/tests/flat_outline.rs::a_courtyard_whose_mouth_the_overhangs_close_is_open_on_a_flat_roof`
- Oracle: `crates/tectora-core/tests/flat_outline.rs::two_rooms_that_meet_at_a_corner_share_their_overhangs_on_a_flat_roof`
- Oracle: `crates/tectora-core/tests/flat_outline.rs::a_recess_a_hair_narrower_at_its_mouth_is_closed_on_a_flat_roof`
- Oracle: `crates/tectora-core/tests/flat_outline.rs::a_closed_recess_without_right_angles_has_its_figures_in_every_turn`
- Oracle: `crates/tectora-core/tests/flat_outline.rs::a_flat_roof_has_the_plan_of_the_pitched_roof_on_the_same_walls`
- Oracle: `crates/tectora-core/tests/flat_outline.rs::a_flat_roof_whose_pitched_roof_is_refused_has_its_eave_outline`
- Oracle: `crates/tectora-core/tests/flat_outline.rs::flat_roofs_of_zigzag_walls_have_their_plan_whether_or_not_a_pitched_roof_comes_out`
- Oracle: `crates/tectora-core/tests/flat_outline.rs::a_flat_roof_without_an_eave_outline_says_so_as_a_pitched_one_does`
- Oracle: `crates/tectora-core/tests/flat_outline.rs::a_flat_job_at_the_limits_of_its_walls_calculates`
- Oracle: `crates/tectora-core/tests/flat_outline.rs::the_eave_round_a_courtyard_has_the_same_lines_in_every_turn`
- Oracle: `crates/tectora-core/tests/turned_alike.rs::a_recess_whose_overhangs_close_its_mouth_is_roofed_round`
- Oracle: `crates/tectora-core/tests/turned_alike.rs::a_courtyard_with_a_slanted_wall_is_roofed_round`
- Oracle: `crates/tectora-core/src/own/tests.rs::an_outline_that_touches_itself_at_one_corner_is_two_rooms_in_every_pose`
- Oracle: `crates/tectora-core/src/own/tests.rs::the_figures_of_two_rooms_that_meet_at_a_corner_are_those_by_hand`
- Oracle: `crates/tectora-core/src/own/tests.rs::an_outline_that_touches_itself_within_drawn_eps_is_two_rooms`
- Oracle: `crates/tectora-core/src/own/tests.rs::rooms_drawn_over_each_other_are_a_job_up_to_a_millimetre`
- Oracle: `crates/tectora-core/src/own/tests.rs::rooms_whose_eaves_are_level_as_drawn_meet_in_one_valley`
- Oracle: `crates/tectora-core/src/own/tests.rs::a_steeper_rooms_overhang_from_a_level_eave_meets_the_other_roof_once`
- Oracle: `crates/tectora-core/src/own/tests.rs::faces_of_two_rooms_through_each_other_are_told_where_their_eaves_are_level`
- Oracle: `crates/tectora-core/src/own/tests.rs::eaves_of_two_rooms_are_level_with_the_lowest_at_the_corner`
- Oracle: `crates/tectora-core/src/own/tests.rs::an_outline_that_touches_itself_elsewhere_stays_refused`
- Oracle: `crates/tectora-core/src/own/tests.rs::two_rooms_are_one_building_to_its_windows_and_neighbours`
- Oracle: `crates/tectora-roof/tests/closed_forms.rs::a_recess_under_the_overhang_is_roofed_over`
- Oracle: `crates/tectora-roof/tests/closed_forms.rs::a_recess_the_overhangs_just_close_is_roofed_over`
- Oracle: `crates/tectora-roof/tests/recess.rs::a_recess_closed_between_level_eaves_is_filled_whatever_the_eave_at_its_back`
- Oracle: `crates/tectora-roof/tests/recess.rs::a_recess_is_filled_only_where_that_keeps_the_eave_outline`
- Oracle: `crates/tectora-roof/tests/overhangs.rs::a_recess_between_sides_level_as_drawn_has_no_plane_of_its_back_in_any_pose`
- Oracle: `crates/tectora-roof/tests/overhangs.rs::a_lower_plane_beyond_a_closed_recess_ends_on_the_higher_wall_in_every_pose`
- Oracle: `crates/tectora-roof/tests/overhangs.rs::a_lower_plane_through_a_wall_of_a_house_with_a_closed_recess_is_refused_in_every_pose`
- Oracle: `crates/tectora-roof/tests/overhangs.rs::a_closed_recess_does_not_change_the_walls_far_from_it_in_any_pose`
- Oracle: `crates/tectora-roof/tests/overhangs.rs::a_plane_that_only_goes_out_over_a_wall_does_not_run_in_through_it`
- Oracle: `crates/tectora-roof/tests/overhangs.rs::the_back_of_a_just_closed_recess_gives_one_roof_whatever_its_eave`
- Oracle: `crates/tectora-roof/tests/overhangs.rs::house_470_gives_one_answer_whatever_the_eave_of_its_back`
- Oracle: `crates/tectora-roof/tests/invariance.rs::a_recess_the_overhangs_just_close_from_every_corner`
- Oracle: `crates/tectora-roof/tests/invariance.rs::a_notch_the_overhangs_just_close_gives_the_same_roof_turned`
- Oracle: `crates/tectora-roof/tests/closed_forms.rs::an_overhang_that_reaches_the_facing_wall_closes_the_notch_within_drawn_eps`
- Oracle: `crates/tectora-roof/tests/overhangs.rs::a_recess_or_courtyard_narrower_than_drawn_eps_is_closed_in_every_pose`
- Oracle: `crates/tectora-roof/tests/overhangs.rs::a_recess_with_a_jog_or_a_facing_pair_at_its_mouth_closes_within_drawn_eps_in_every_pose`
- Oracle: `crates/tectora-core/tests/roof_layers.rs::overhangs_five_millimetres_short_of_each_other_close_a_recess_in_every_pose`
- Oracle: `crates/tectora-roof/tests/closed_forms.rs::a_courtyard_the_overhangs_close_is_roofed_round`
- Oracle: `crates/tectora-roof/tests/closed_forms.rs::a_courtyard_whose_roof_does_not_come_out_is_refused_by_name`
- Oracle: `crates/tectora-core/tests/own_cases.rs::a_courtyard_the_overhangs_close_is_roofed_round_by_the_own_core`
- Oracle: `crates/tectora-core/tests/scaled_and_moved.rs::an_overhang_of_a_tenth_of_a_millimetre_is_none`
- Oracle: `crates/tectora-core/tests/scaled_and_moved.rs::overhangs_that_pass_each_other_by_a_centimetre_close_a_recess`
- Oracle: `crates/tectora-roof/tests/closed_forms.rs::an_outline_whose_walls_touch_is_refused_as_input`

### MODEL-003 The roof is what the eave outline sweeps as it rises

At each height the cross-section of the roof is the eave outline with every
side moved in by its wall's profile at that height. A side that loses its
length disappears; sides that close onto each other end in a horizontal
line; a corner that reaches another side splits the cross-section in two.
The surface these cross-sections sweep is the roof. For walls of one pitch
this is the straight skeleton's roof.

- Status: enforced
- Kind: closed-form
- Source: Aichholzer et al. 1995 (definition); closed forms derived in the tests
- Oracle: `crates/tectora-roof/tests/closed_forms.rs::hip_rectangle`
- Oracle: `crates/tectora-roof/tests/closed_forms.rs::hip_rectangle_two_pitches`
- Oracle: `crates/tectora-roof/tests/closed_forms.rs::pyramid_regular_polygon`
- Oracle: `crates/tectora-roof/tests/closed_forms.rs::arms_of_one_width`

### MODEL-004 A wall stands until its eave height

Below its eave height a wall's surface is upright on its eave line; from the
eave height on its plane rises. Walls with eaves at different heights give a
roof whose lower planes run against the upright part of the higher walls.

- Status: enforced
- Kind: closed-form
- Source: plane geometry
- Oracle: `crates/tectora-roof/tests/closed_forms.rs::gable_asymmetric`

### MODEL-005 A gable is a wall that stays upright

A gable's profile never moves: the planes of its neighbours end on it in
verges. Its overhang moves the verge out like any eave. A plane that reaches
an upright face from the front ends there in a horizontal top line (a shed
roof).

A wall is upright within 0.001 degrees of 90 (`model::GABLE_PITCH_DEG`), as
the app and the exports read it: a job stored with 89.999 has a gable, not a
plane that rises 57 km for every metre it comes in.

- Status: enforced
- Kind: closed-form
- Source: plane geometry
- Oracle: `crates/tectora-roof/tests/closed_forms.rs::gable_rectangle`
- Oracle: `crates/tectora-roof/tests/closed_forms.rs::shed`
- Oracle: `crates/tectora-core/tests/own_refusals.rs::a_wall_within_a_thousandth_of_a_degree_of_upright_is_a_gable`

### MODEL-006 A pitch break changes the pitch at its height

From the height of a break on, the wall's plane continues at the break's
pitch from where it has got to. The line at that height is a break line, and
the parts below and above are two faces.

A break at the wall's eave has no part below it: the wall rises at the break's
pitch from the eave, without a break line. A stored break below the eave by no more
than `DRAWN_EPS` (with `LEVEL_SLACK`) is the break at the eave, for everything
that stands on the wall's profile (a new one is refused, `INP-002`). Taken at its own height
it would make the band up to the eave rise at the break's pitch and the roof
above it at the wall's, the two the wrong way round: a house of 10 x 8 m at 40
degrees with one long wall broken to 60 at the eave has 112.85 m², and had
104.44 with the break 2 mm lower.

- Status: enforced
- Kind: closed-form
- Source: plane geometry; orchestrator decision 2026-12-31 (MATH-R1-02)
- Oracle: `crates/tectora-core/tests/break_at_eave.rs::a_stored_break_a_hair_below_the_eave_is_the_break_at_the_eave`
- Oracle: `crates/tectora-core/tests/break_at_eave.rs::a_stored_break_five_millimetres_below_has_its_roof_at_every_eave_height`
- Oracle: `crates/tectora-core/tests/break_at_eave.rs::the_breaks_above_a_stored_one_at_the_eave_stay`
- Oracle: `crates/tectora-core/tests/break_at_eave.rs::a_dormer_on_a_wall_with_a_stored_break_at_the_eave_keeps_its_host`
- Oracle: `crates/tectora-roof/tests/closed_forms.rs::mansard_hip`
- Oracle: `crates/tectora-roof/tests/closed_forms.rs::gambrel`
- Oracle: `crates/tectora-roof/tests/gable_fronts.rs::a_break_of_the_wall_beside_a_gable_is_kept_in_its_overhang`

### MODEL-007 A half-hip is a gable that turns into a plane

A gable with a half-hip stands upright to the half-hip's height and rises from
there at the half-hip's pitch. The line at that height, on the gable's eave
line, is the eave of the clipped plane. Outside the walls the half-hip is an
eave wall with that eave and the gable's overhang, above the gable's upright
part (`MODEL-017`, H2): beside an eave wall at an inside corner the lower of
the two planes runs in under the other's overhang to the wall. (Until
2026-12-23 the gable stood upright on its eave line there too, which cut the
lower roof off; roofs out of the scope of `MODEL-017` or undecided there still
do, `OPEN-008`.)

A stored pitch break below the half-hip by no more than `DRAWN_EPS` (with
`LEVEL_SLACK`) is the break at the half-hip, as one at the eave (`MODEL-006`): the
plane rises at the break's pitch. One farther below starts the plane at its own
height, with the warning `break_below_half_hip`.

A gable drawn as several walls in one line is one gable. Gables in one line
with one overhang, next to each other or with only walls between them that
stay outside their line (a wing set against the gable), take the half-hip
that one of them has: given on one of the walls it clips the whole gable.
Where they have different half-hips each wall keeps what it was given.
A gable is cut into walls where a wing meets it, and no gable is built
clipped on one side of its ridge only. Two gables in one line with the
building's own outline between them (the ends of two arms) stay two gables.
DACAD gives the same on case C44 and on its sample roof TRAING01.

A half-hip belongs to a gable. Given on an eave wall it means nothing: the
wall's plane starts at its eave and no plane starts at the half-hip's
height. The port gives the same (it writes a half-hip for a gable only).

- Status: enforced
- Kind: closed-form
- Source: plane geometry; Fable decision 2026-12-14 (one gable from several walls)
- Oracle: `crates/tectora-core/tests/break_at_eave.rs::a_stored_break_a_hair_below_the_half_hip_is_the_break_at_it`
- Oracle: `crates/tectora-core/tests/break_at_eave.rs::a_stored_break_five_millimetres_below_a_half_hip_is_at_it_at_every_height`
- Oracle: `crates/tectora-roof/tests/closed_forms.rs::half_hip`
- Oracle: `crates/tectora-roof/tests/gable_fronts.rs::a_break_of_a_half_hip_in_its_overhang_is_kept`
- Oracle: `crates/tectora-roof/tests/closed_forms.rs::a_half_hip_on_one_wall_of_a_gable_clips_the_whole_gable`
- Oracle: `crates/tectora-roof/tests/closed_forms.rs::a_half_hip_on_one_arm_does_not_clip_the_other`
- Oracle: `crates/tectora-core/tests/own_cases.rs::a_half_hip_on_an_eave_wall_means_nothing`

### MODEL-008 Walls in line: one plane, a step, or one plane ends

Walls on one line with one overhang and one profile are one wall, and so are
any two walls whose eave lines and profiles are the same: where their
surfaces come to lie side by side they are one face.

Where two neighbours in the cross-section are parallel and their surfaces
differ, there are two cases.

- They part from one line (walls in line with different pitches or eave
  heights), or one of them is still upright and becomes a plane higher up:
  an upright step stands between them, square to both, and each plane ends
  on it in a verge. Planes that start on their line at one height part from
  it so however little they have moved when the front is looked at.
- A plane has caught up with the line of an upright face that never becomes
  a plane (a gable, a wall): the plane goes on over the top of that face,
  across the stretch no other plane has reached yet. The top is the plane's
  lower edge there, an eave on an upright face. A wall is higher than any
  plane, so this is the next case with the steepest wall there is (DACAD
  case C69 gives the same roof). As in the next case, priority turns it
  round: a plane whose wall has priority ends on the line, level against
  the upright face (`WV`), and the face goes on along its line across the
  plane's stretch, as a cheek between what lies on its two sides (DACAD's
  sample KRUPA006: a porch roof with priority ends under the verge of the
  house on the face of its gable, `MODEL-017`). It ends there only where
  other planes roof what lies beyond the face: where the roof would stay
  open (a shed roof whose only plane meets a jog in a gable's overhang),
  the plane goes on as one without priority does. Today this is decided
  for the whole roof at once: if the roof with such endings is refused
  for any reason, it is built again with none.
- One plane has caught up with the other (a notch or a bump whose wall has
  another pitch): the two are level along a horizontal line, and one of them
  ends there while the other goes on across both stretches. The line is a
  break. The plane that ends is the steeper one, unless exactly one of the
  two walls has priority: then that wall's plane ends.
  Where more than two walls come to lie in one line at one height they are
  settled together: one plane goes on, a wall without priority before one
  with it and then the flattest, and every plane it has caught up with, or
  that has caught up with it, ends on the line over its own stretch.
  It goes on from side to side: not beyond one that keeps its own, as a wall
  that is still upright there does; the sides beyond that one are settled by
  themselves (decided 2026-12-24, math review own-core-90, MATH-005: on
  generated roof 3/23/1123 the plane of a 0.5 m wall lay behind a gable 3 m
  from it, 4.55 m², beyond a wall between the two; now 62.762507 m², by
  hand from the planes as drawn 62.762485, the rest is the levelling. That piece is
  gone; 7.63 m² inside the walls still differ from the house without overhangs,
  where the plane of the wall 9 behind the gable 10 has 2.65 m² and not 15.21). Math review own-core-94, MATH-001, has two more by hand: a house
  `9 x 5` with a south side of three walls of 3 m, 45 degrees from 2.5 with
  0.5 m of overhang, 35 from 3.2 and 20 from 3.0 without, is 67.128535 m² (the
  20 degrees had gone on behind the first wall too, 63.965529); with 50, 35
  and 20 degrees at 3.0 over the line, the middle one 2 mm up, it is 68.499927 for
  65.887333. Upright
  faces of one line are one face, and so are the stretches of one wall, or of
  walls alike, that stand on both hands of a plane that ends on them: each side
  is asked from the nearest (`MODEL-012`; math review own-core-93, MATH-002: on
  2/23/1372 only the far stretch was asked as drawn, 126.335 m², 126.218
  mirrored; 3/23/3820 likewise). A plane that
  comes in between two walls that stand back (`MODEL-017`) ends on the one of the
  two that starts lower, also where a wall of the line that starts lower still
  stands beyond them (decided 2026-12-24, math review own-core-93, "to check": since the end at a
  parting side it had gone on into the house there, 17.7 m² for 0.76 on generated
  roof 2/21/2575, now 121.254594 m²; seven other mixed roofs have other
  figures, by up to 1.97 m², no house and no plate). Gate against the roofs before, with the end
  at the wall across of `MODEL-017`: no house and no plate changed; of the
  30,000 mixed roofs 80 did, by up to 21.2 m² (3/22/1421), 8 refused ones are
  built and 8 built ones refused. Of the 76 that can be compared with the roof
  of their walls alone 57 have more of it and 3 less (3/22/2850 by 1.8 m²).
  A wall whose own plane starts on the line at the height (within
  `SURFACE_EPS`) at which another plane arrives there has been caught up
  with: this case, and the steeper of the two ends on the line (decided
  2026-12-20, math review own-core-47, GAP-MATH-K2: between the limits of
  an eave a millimetre lower, this case, and a millimetre higher, the
  first case; mixed roof 2/23/167 has the event; oracle below).
  Where the wall caught up with was upright up to that height, the
  line is the lower edge of the plane that goes on on the top of its
  upright face: an eave on an upright face, as in the second case, not
  a break (decided 2026-12-20; on the oracle's house the edge `y = 6`
  at 4 over `x` in `[0, 5]`, eaves 20 as a millimetre below and above
  the tie, where it had no line and the eaves were 15). Gate against
  the roofs before: no plate changed; of the 30,000 mixed roofs 138
  changed, each in its eave length alone (a tie of the same kind, as
  on 2/21/32, where the plane `4 + y` of a bay's south wall with an
  overhang of 1.5 reaches the house's 60 degree south wall at its eave
  4); the pose check and the five captured sets are unchanged.
  On the walls' roof (`MODEL-017`), where every wall starts on its wall
  line, the same is asked there: two walls in line whose planes are at one
  height on the wall line are level on it, and the steeper of the two ends
  (decided 2026-12-24). At one height is within `SURFACE_EPS`, whichever
  construction builds the roof: the kernel puts such planes on one height
  before it begins, each eave with those at its height, as below
  (decided 2026-12-24, math review own-core-94, MATH-004: until then a sweep had
  the step from 0.1 µm below the tie on and the definition from 1 µm, and a house
  `8 x 5` with 20 degrees from 3 beside 35 that come in there jumped between
  65.423464 and 68.899294 m² where nothing was said). With hips too: on a `12 x 8`
  m house of 40 degrees with 25 on the second half of its south side, 142.614633 m²
  on the tie and 147.363582 from 1.0 um below it, the definition's roof was refused
  from 1.0 to 1.4 um below, for a crack of 2.7 um at the corner of the two wall
  lines, and the sweep gave the tie's (math review own-core-96, MATH-005). This is the case of a plane
  that comes in over its overhang at the height where another starts: on
  the house `[0, 10] x [0, 8]` of mixed roof 3/21/323 the wall of 1 m
  without overhang starts at 3.506 with 30 degrees and the one of 9 m comes
  in from 3.006 over 0.5 m with 45; the 45 degree plane ends on the line, by
  hand 150.930823 m². Two planes that both start on the line at one height,
  with no overhang in front of it, or that come in at one pitch, part at a
  step, the first case: a shed roof `8 x 5` whose eave wall is two halves
  of 20 and 35 degrees from 3 has the area `4·(5/cos 20 + 5/cos 35)` and the
  step between them.
  So the roof jumps at the tie: with the first wall of 3/21/323 a millimetre
  lower its plane is ahead of the other from the start, a step stands on
  `x = 1` and the roof has 143.2 m²; a millimetre higher it catches up with
  the other 2 mm behind the line and the roof is the tie's, round the corner
  beyond the other wall too (150.931307 m² for 150.930823 at the tie). A drawing does
  not say which is meant, so two walls in line whose planes are more than
  `SURFACE_EPS` and no more than `DRAWN_EPS` apart on their wall line, on either
  side, have the notice `WallsNearLine` with the `code` `eave_height`
  (`MODEL-017`), its value how far they are apart there. Within `SURFACE_EPS`,
  and at one height, the roof is the tie's and nothing is said: equal heights as
  typed are an ordinary drawing (decided 2026-12-24, MATH-004). Two that start on
  one line, on the wall line without an overhang or on one eave line, or that
  come in at one pitch, part at a step at one height; a flatter one a millimetre
  above goes on over both (the shed above has 42.568974 m² with the 20 degrees
  at 3.001 for 45.699047 level). They have the notice where they are less than
  a centimetre apart and not level, whichever is the higher (decided
  2026-12-24, math review own-core-92, MATH-004).
  Walls side by side in line are at one height there with the lowest of
  them: from the lowest up, each group is what lies within `SURFACE_EPS` of its
  lowest, so that neither small steps add up nor the hand of the plan decides. It is
  the height on the wall line that is asked, not the eave: planes of 50, 20 and 45
  degrees at 3, 0.7 um above and 1.4 um above have the first two at one height, and a
  `9 x 5` house 68.035174 m² with overhangs of 0, 0.3 and 0.8, 68.408761 with 0.8, 0.3
  and 0 (decided 2026-12-24, math review own-core-96, MATH-004: taken by the eaves from
  the lowest up, the 20 degrees had gone with the 45 in the first of the two,
  63.812261).

Eaves of walls side by side in one line with one overhang are level where they
lie no more than `DRAWN_EPS` above the lowest eave of their group, and lie on
that one; the groups are taken from the lowest eave of the line up, and pitch
breaks stay at their heights. So no eave moves more than `DRAWN_EPS`, and ten
walls each 4 mm above the last are five groups of two and not one eave (decided
2026-12-24, math review own-core-90, GAP-MATH-001: they were level from each to
the next, and all ten lay on the first). `DRAWN_EPS` is asked with `LEVEL_SLACK`,
here and wherever two eaves are compared: 3.005 above 3, 3.015 above 3.01 and
8.005 above 8 are level, though as binary numbers two of the three differ by
more than 0.005 (MATH-004). Eaves of one line that stay less than 1 cm apart are
told. Overhangs of eave walls side by side in one line that are one within
`DRAWN_EPS` are one eave line in the same way, on the shortest of them, and their
eaves are asked as above (0.5 and 0.501 gave 5.7 m² less with an eave 1 mm lower
than 2 µm lower; math review own-core-90, MATH-006). Gate of the levels against
the roofs before: no area of the 104,000 changed and none came
in or was refused, 7 mixed roofs differ in the last digits (no line of the
generated roofs has more than two eaves near each other).

The roof jumps as well where the plane of one wall reaches the eave line of a
wall behind it, parallel to it, at the height of that wall's eave and at another
pitch: below it one of the two planes goes on, above it the other. By hand and in
the oracles: 45 degrees from 3.0 on 0.5 m of overhang beside 30 degrees from 3.5
without, 147.27 m² with the second eave a little lower and 142.77 with it at 3.5
or higher; the front of a bay of 3 x 1 m and the house wall behind it, 157.06 and
172.51. Such heights are not drawn but follow from pitch and overhang, so
no eave is moved by more than the tie's `SURFACE_EPS`: the notice `eave_height` of `MODEL-017` names the two walls on
both sides within `DRAWN_EPS` of the tie, with the difference there. On the tie
itself nothing is told, as of equal eaves: walls of one wall top with other
overhangs are drawn so, 95 of 100 of the generated plates. The tie is
every height within `SURFACE_EPS` of the arrival: the kernel puts such an eave, and
the eaves level with it, on the arriving height and gives the tie's roof; the
notice begins just beyond, where the other roof does (decided 2026-12-24, math
review own-core-93, MATH-004: between a nanometre and a micrometre the roof had
been the other one, 15.45 m² more, and nothing was said).
Eaves anywhere in a building within `SURFACE_EPS` of each other, and wall tops
(where the planes pass the wall lines), are ties too, each kind in groups from its
lowest height up as walls in line are, those in line first: a plate at 45 degrees whose wall tops were
1 to 3 nm or 0.1 um apart step by step was refused by a failed self-check, and has
the 110.308658 m² of tops on one height since, for steps up to 0.3 um on its eight
walls (decided 2026-12-24, math review own-core-95, MATH-002; no figure of the
104,000 changed). With steps of 0.5 um to 0.3 mm, where the tops of some walls
are a tie and of others not or none is, that plate was refused as drawn and built
mirrored, and is built alike in every pose since: `√2 (78 + k)` m² with steps of `k`
metres, 110.308799 for eaves typed 0.1 mm apart and 110.310072 for 1 mm (decided
2026-12-24, math review own-core-96, MATH-002).
Asked are walls that look one way with nothing between them but walls in the
strip between their two lines or in a recess no deeper than the greater of their
overhangs; two walls whose pitches and breaks are the same there are one plane and
are not told (decided 2026-12-24, math review own-core-90, MATH-006).

Walls that then have one profile are one wall, and two with different pitches
part at the step above. Further apart
the question is asked on the wall line, as for all walls in line: each wall keeps
the plane of its pitch and a step stands between them, and a plane ends only
where it is caught up on that line, the steeper at a tie, with the notice beside it.
By hand, a 12 x 8 m house of 40 degrees with 0.5 m of overhang and eaves at 3 whose
south side has 25 degrees from its middle on: 147.0145 m² level, and with that eave
5.1 mm higher the planes are at `3 + 0.5 tan 40 = 3.4195` and `3.0051 + 0.5 tan 25
= 3.2383` on the wall line, neither catches the other up, and the 25 degrees go up to the north
plane at `(9 tan 40 - 0.0051) / (tan 40 + tan 25)` behind the eave line on their own
half: 147.024146 m². So the roof does not jump at 5 mm (decided 2026-12-24; from
2026-12-23, math review own-core-87, GAP-MATH-001, it was asked on the eave lines,
where the flatter plane caught up with the steeper 14 mm behind them and went on across
both, 141.296254 m²). The notice `eave_height` still tells of eaves of one line less
than 1 cm apart, on both sides of 5 mm: they are most likely meant level. Where the
definition of `MODEL-017` does not build the roof the sweeps still ask on the eave
lines, with jumps of 5.72 and 7.23 m² at 5 mm on two houses (`OPEN-008`, open). Gate of the levels against the roofs
before: no house and no plate changed; of the 30,000 mixed roofs, whose
generator draws eaves 1 to 6 mm apart, 1277 have the figures their level
eaves give, by up to 25.2 m² (3/23/4369), 28 refused ones are built and 14
built ones refused.

Walls in line whose planes are one plane in space (the same pitches and,
within `SURFACE_EPS`, the same height on the wall line) carry one plane:
inside the walls they are one wall, whatever their overhangs; different
overhangs only bound their strips outside the walls (`MODEL-017`, where
the overhangs pass one of them).
Such walls have caught up with the line of an upright face as one plane:
where one of them has come in sweeping and another has stood upright on
that line until its plane started there, at that height, the plane has
caught up and goes on over the face (the second case above), whichever
of them comes first in the front; the face keeps a step only where every
one of them moved with it before. They are alike also where a knot of
one lies within `HEIGHT_EPS` of the height they meet at, which the
arithmetic of a turned plan puts a little apart (math review own-core-46,
MATH-002: on mixed roof 2/23/1474 the plane `14.5 - x` of a house wall
that stood back on `x = 10` to 4.5 and of the bay's front that came in
from `x = 11` reaches the line of the gable `(10, 0)-(10, 1)` at 4.5;
as drawn it went on over the gable, mirrored and turned the house wall,
upright like the gable before, was asked alone and a step stood on
`y = 1`, 0.0906 m² more on the 60 degree south plane). Gate against the roofs
before: no plate changed; of the 30,000 mixed roofs 13 changed, 11 of
them depending on the pose before and the same in every pose now (four
built with other figures, among them 2/21/1422 with 119.2255 m² from
every pose where half its poses gave 124.1947; four refused before as
drawn and built now, 2/22/383, 560, 3604 and 2/23/3424, and 3/23/1722;
two built before as drawn and now refused by name in every pose,
2/23/167 and 2/23/4406, refused in 15 of 31 and 19 of 39 poses before;
2/21/140 refused by another name), and two alike in every pose before
and after with the same area and other lines (2/22/2012 and 2/23/3775:
the plane now goes on over the gable's top where a step stood).

"Every one of them moved with it" is asked so of a face that was
upright before. A wall that was sloping before and parts there from the
plane (its pitch breaks at that height, say) moved with the plane if a
sloping wall of the plane had its slope: it parts from one line, keeps a
step and goes on at its own pitch (decided 2026-12-20, math review
own-core-47, MATH-002: with the gable of 2/23/1474 an eave wall of the
plane's pitch that turns to 60 degrees at 4.5, its 60 degree plane above
the break was lost to the 45 degree plane in every pose, 0.0906 m² and
the break 0.4226 m long; oracle below). Gate against the roofs before (0b44b617): none of the 54,000 generated plates and 30,000 mixed roofs changed beyond the change of `MODEL-017` of the same day, the cut pose check (1,000 roofs each of four kinds) has the same 14 roofs that depend on the pose, and none of the five captured sets changed.

A lower plane runs in through a wall nowhere below the height at which that
wall's own plane is over its wall line: the wall still stands upright there
(`MODEL-004`), and a plane that goes on in a line beside it ends on the step at
its end. The core checks this of some walls only: where the sweeps cannot build
a roof with a wall standing back for the lower roof before it (`MODEL-017`) and
only give one in which it does not, that wall is asked, and the roof is refused
by name if such a plane goes through it ("a lower roof runs in through the wall
of a higher eave"); the planes round the wall's outside corners meet its own in a
hip and are not asked. A roof whose walls all stand back, or never had to, is
built unasked, so one with a plane through a wall can still be among those built
(math review own-core-90, MATH-003). In a house with a closed recess every wall
is asked (`MODEL-002`). (Decided 2026-12-23,
math review own-core-87, MATH-003: on generated roof 3/22/2685 a bay's plane
went on at 3.526 through a wall of 0.25 m that stands to 4.366, 118.175 m²
without a word. Of the 104,000 generated roofs 48 mixed ones are newly refused;
47 of them can be compared with the roof of their walls alone, and each lacked
0.05 to 36 m² of it. Building 3/22/2685 is open: with the strip of the wall
`y = 8` west of the bay ended at the next wall on its line, the slot's plane
still goes on through the wall `x = 8` round the corner, which does not stand
back.)

Open, not decided:

- Overhangs of one line no more than `DRAWN_EPS` apart are one, on the lesser of
  them, and nothing is told, while eaves as near each other are told
  (`eave_height` of `MODEL-017`): 0.5 and 0.504 m have the 152.7327 m² of 0.5 and
  0.5, where 0.5 and 0.506 have 152.7836 (math review own-core-93, GAP-MATH-002).
- The roof over a gable's overhang where a recess beside the gable is closed by it
  and the plane of a wall beyond the recess lies in one line with the one behind
  the gable: generated roof 3/22/2850, 110.616268 m². The west walls `x = 0` have
  60 degrees from 3.5 north of the recess `y` in `[3, 4]` and 45 from 3.505 south
  of it, the gable `y = 4` has 0.5 m of overhang. In the sweep of the eave outline
  the recess is closed, the flatter plane catches up with the other 7 mm in and
  goes on over it (`MODEL-008`), but only in the strip `y` in `[3.5, 4]`: inside
  the walls the roof is that of the walls, where the two never meet. So the strip
  lies up to 0.73 m under the roof behind the gable that it should continue, and
  1.26 m over the plane of the recess's own back wall. With the south eave at 3.5
  or lower the strip is the plane behind the gable, 113.469685 m². The roof before
  the recess was closed had a jump on that gable line too; 124 of the 5,000 roofs
  of that seed have one of more than 1 cm somewhere on a gable line, right or
  wrong, 126 before (math review own-core-93).
- Generated roof 3/23/4321, right as drawn with 89.35925 m² and refused since
  eaves within `DRAWN_EPS` are level. Its north walls `x` in `[5, 5.5]` and
  `[5.5, 6]` have 45 degrees from 2.997 and 30 from 3.0. As drawn the 30 degree
  plane takes both stretches; level, the two part at a step on `x = 5.5`. The
  wall `x = 5` beside them has its eave at 3.504 with 1 m of overhang, which now
  passes that step and ends in the air above the lower of the two planes: the
  limit "the overhang of a higher eave ends above a lower roof". With 0.5 m of
  overhang, up to the step, the level roof is built.

A step stands only between its two walls. Once one of them has ended and a
plane with a side of its own arrives in the step's line, that plane passes
over the step's top and goes on: the top is the plane's lower edge there,
an eave on an upright cheek.

This is the model's answer to the ambiguity of the weighted straight
skeleton. The second case is DACAD's rule (priority, DACAD.HLP; cases C18 to
C23), kept because both answers are valid roofs and users know this one.

DACAD's core joins walls in line before it compares their pitches
(`DEV-007`); the own core does not follow it.

- Status: enforced
- Kind: decision
- Source: Fable decision 2026-12-14; Biedl et al. (the ambiguity); DACAD priority as the model has it (`crates/tectora-core/src/model/mod.rs`, `EdgeDef::priority`)
- Oracle: `crates/tectora-roof/tests/closed_forms.rs::walls_in_line_with_two_pitches_part_at_a_step`
- Oracle: `crates/tectora-roof/tests/closed_forms.rs::walls_in_line_with_one_definition_are_one_plane`
- Oracle: `crates/tectora-roof/tests/closed_forms.rs::a_plane_that_catches_up_takes_over`
- Oracle: `crates/tectora-roof/tests/closed_forms.rs::a_plane_that_reaches_the_line_of_a_gable_goes_on_over_it`
- Oracle: `crates/tectora-roof/tests/closed_forms.rs::a_plane_with_priority_ends_on_the_gable_whose_line_it_reaches`
- Oracle: `crates/tectora-roof/tests/closed_forms.rs::a_plane_with_priority_ends_on_the_gable_under_whose_verge_it_runs`
- Oracle: `crates/tectora-roof/tests/closed_forms.rs::a_plane_with_priority_goes_on_where_nothing_else_roofs_beyond_the_gable`
- Oracle: `crates/tectora-roof/tests/closed_forms.rs::a_break_at_the_height_a_plane_passes_over_a_gable_is_not_counted_on_the_gable`
- Oracle: `crates/tectora-roof/tests/invariance.rs::walls_that_meet_in_one_line_at_one_height`
- Oracle: `crates/tectora-roof/tests/closed_forms.rs::a_plane_passes_over_the_cheek_of_a_lower_one`
- Oracle: `crates/tectora-roof/tests/invariance.rs::right_angled_outlines_with_walls_in_line_and_priority`
- Oracle: `crates/tectora-roof/tests/overhangs.rs::a_wall_beside_one_of_its_plane_in_line_comes_in_on_the_step_from_every_pose`
- Oracle: `crates/tectora-roof/tests/overhangs.rs::a_plane_of_two_walls_that_catches_up_with_a_gables_line_goes_on_over_it_in_every_pose`
- Oracle: `crates/tectora-roof/tests/overhangs.rs::a_wall_that_parts_from_a_plane_of_two_walls_at_its_pitch_break_keeps_its_pitch_in_every_pose`
- Oracle: `crates/tectora-roof/tests/overhangs.rs::a_plane_that_starts_on_a_line_at_the_height_another_arrives_is_caught_up_with_in_every_pose`
- Oracle: `crates/tectora-roof/tests/overhangs.rs::a_lower_roof_through_an_upright_wall_is_refused_in_every_pose`
- Oracle: `crates/tectora-roof/tests/overhangs.rs::eaves_in_line_within_drawn_eps_are_level_in_every_pose`
- Oracle: `crates/tectora-roof/tests/overhangs.rs::eaves_in_line_are_level_with_the_lowest_of_their_group_in_every_pose`
- Oracle: `crates/tectora-roof/tests/overhangs.rs::a_plane_does_not_go_on_beyond_a_wall_that_keeps_its_side_in_any_pose`
- Oracle: `crates/tectora-core/src/own/near_level.rs::overhangs_a_millimetre_apart_are_one_eave_line_in_every_pose`
- Oracle: `crates/tectora-core/src/own/near_level.rs::a_plane_that_comes_up_at_another_eave_of_its_line_is_told_in_every_pose`
- Oracle: `crates/tectora-core/src/own/near_level.rs::a_recess_between_two_eaves_of_one_line_hides_no_tie`
- Oracle: `crates/tectora-core/src/own/near_level.rs::a_bays_plane_that_comes_up_at_the_eave_behind_it_is_told_in_every_pose`

### MODEL-009 Everything that happens at one height is one event

All sides that lose their length, close or are reached at one height (within
`MODEL-013`) are resolved together from the cross-section at that height,
not one after another. The result does not depend on the order the walls are
stored in: the sweep starts from a wall fixed by the outline itself (of the
walls that begin a run of walls in line, the one from which the walls, read
in drawing direction, are least by what does not change when the plan is
moved or turned: length, the turn into the wall, overhang, profile and kind,
to a micrometre), and the result is labelled by the walls as drawn.

- Status: enforced
- Kind: closed-form
- Source: plane geometry (several planes through one point); Eder, Held, Palfrader, "On Implementing Straight Skeletons: Challenges and Experiences" (degenerate cases are where implementations fail)
- Oracle: `crates/tectora-roof/tests/closed_forms.rs::pyramid_regular_polygon`
- Oracle: `crates/tectora-roof/tests/closed_forms.rs::arms_of_one_width`
- Oracle: `crates/tectora-roof/tests/invariance.rs::right_angled_outlines_with_hips_only`
- Oracle: `crates/tectora-roof/tests/overhangs.rs::both_sides_of_a_notch_that_come_in_at_one_point_are_one_event_in_every_pose`
- Oracle: `crates/tectora-roof/tests/overhangs.rs::a_plate_with_a_notch_whose_sides_come_in_at_one_point_is_one_roof_in_every_pose`
- Oracle: `crates/tectora-roof/tests/overhangs.rs::the_wall_drawn_first_does_not_decide_the_roof`
- Oracle: `crates/tectora-roof/tests/closed_forms.rs::walls_in_line_with_two_pitches_part_at_a_step`
- Oracle: `crates/tectora-roof/tests/pitches_apart.rs::a_plane_that_comes_in_at_the_height_the_next_wall_starts_at_ends_on_the_line`
- Oracle: `crates/tectora-roof/tests/pitches_apart.rs::a_long_plane_that_ends_on_the_line_leaves_the_roof_to_the_short_walls`
- Oracle: `crates/tectora-roof/tests/pitches_apart.rs::a_tie_on_the_wall_line_holds_within_a_micrometre_on_either_side`
- Oracle: `crates/tectora-roof/tests/pitches_apart.rs::a_plane_caught_up_behind_the_line_keeps_no_strip_round_the_corner`
- Oracle: `crates/tectora-roof/tests/pitches_apart.rs::a_plane_going_on_round_the_corner_ends_at_the_one_from_the_other_corner`
- Oracle: `crates/tectora-roof/tests/pitches_apart.rs::a_caught_up_plane_takes_nothing_from_the_overhang_round_the_corner`
- Oracle: `crates/tectora-roof/tests/pitches_apart.rs::walls_in_line_are_levelled_with_the_lowest_of_them_on_either_hand`
- Oracle: `crates/tectora-roof/tests/pitches_apart.rs::a_plane_does_not_go_on_beyond_a_wall_that_stands_between`
- Oracle: `crates/tectora-core/src/own/near_level.rs::two_planes_that_start_on_one_line_a_few_millimetres_apart_are_told`
- Oracle: `crates/tectora-core/src/own/near_level.rs::two_planes_that_tie_on_their_wall_line_are_told_on_both_sides`

### MODEL-010 Lines are named by what meets in them

| line | where | DACAD code |
| --- | --- | --- |
| eave | the bottom of a plane, where its wall stops being upright | `T` |
| ridge | two planes close in a horizontal line | `F` |
| hip | two planes meet at a corner pointing outward | `G` |
| valley | two planes meet at a corner pointing inward | `K` |
| verge, left / right | a plane ends on an upright face, on its left / right seen from outside its eave | `OL` / `OR` |
| verge, oblique | a verge not square to its plane's eave in plan, by more than `SQUARE_TURN` | `OS` |
| wall valley | a plane runs along an upright face that rises above it; also level, where its top ends at the foot of a cheek (`MODEL-017`) | `WS` |
| break | a plane changes its pitch, or ends on a parallel plane that goes on (`MODEL-008`) | `c` |
| shed top | a plane's horizontal top against an upright face, but at the foot of a cheek (above) | `P` |
| gutter | the roofs of two buildings meet in a horizontal line and both rise away from it (`MODEL-018`) | `S` |
| wall abutment, front / rear | a plane ends level on the wall of another building, or below the edge of its overhang, at its top / at its bottom, where the water runs to the wall (`MODEL-018`) | `WV` / `WH` |

The codes are DACAD's, kept because TERRAN's offers and price sheet use
them. Two upright faces meeting are no roof line.

A line is horizontal for its name when its two ends differ in height by no
more than `FLAT_RISE` and it rises by less than `FLAT_GRADE` of its plan
length (`MODEL-013`): a hip that flat is a ridge, an oblique verge that flat
is a shed top, and a line of a join that flat is level. Walls are drawn to
the centimetre, so two eaves meant parallel can be a centimetre out of it,
and the ridge between them then rises by millimetres; it is covered as a
ridge. Only the name follows this; the line's ends, its length and the faces
are the planes' own.

A verge is square to its eave for its name within `SQUARE_TURN` (`MODEL-013`),
5 mm per metre: a house turned and rounded to millimetres has its walls up to
2.8 mm per metre out of square, and a rectangle is not straightened
(`MODEL-026`). Until 2026-12-27 it was 0.03 mm per metre, and a plain gable or
shed house had verges `OL` and `OR` as drawn and `OS` in most turns
(R3-WALL-03). Only the name follows this.

A plane's edge at the foot of a cheek, the upright step whose top is the eave
of the higher plane, is a wall valley also where it is level (decided
2026-12-24: `MODEL-017` names it so; until then a level one was a shed top on
one hand of the plan and a wall valley on the other, 0.2 m on mixed roof
2/22/4360). The hand of the plan and the wall drawn first decide no name.

A convex line between two planes whose eave walls do not meet at a corner is a
ridge also where it slopes, if in plan it runs along both walls: within
`asin 0.05`, 2.87°, of the direction of each (`RIDGE_TURN` in `predicates.rs`).
Two long sides out of parallel close in a line that rises a little, and it is
covered with ridge tiles. The pitch does not enter: a hip square between two
eaves is a hip on a roof of 3° too, where it rises only 3.7 % (Fable decision
2026-12-23, math review own-core-83, MATH-002; until then the rule asked the
line's grade, which at 45° is the same). A line at the limit is a hip in every
pose (`RIDGE_TURN_SLACK`). A hip starts at a corner of the eave outline where
the eave lines of its two planes meet, or crosses its walls' direction, as
where a lower ridge ends against a higher roof. (The port's departure,
`ridges_between_opposite_walls`, asks the grade, 5 %; no captured roof
changes.)

Two planes whose eaves are out of parallel by so little that, over the
line where they close, the one's side is off the other's by no more than
a point (`POINT_EPS`) close in that line like two parallel ones: it is a
ridge, in every pose (decided 2026-12-20; math review own-core-46,
MATH-006: a house with one corner raised 2e-8 to 1e-7 m, or with a step
wall that short in a side, had no ridge, because its two sides were not
parallel to `PARALLEL_EPS` yet closed at one point). Gate against the roofs before: none of 54,000
plates and 30,000 mixed roofs changed. Of the captured roofs one changed: golden roof
E009 books its shed top as DACAD does (DACAD 14.3948 m, own 14.3765
before, now equal within the comparison's tolerance), the
rest of it as before; its listed differences no longer name the shed top.

One edge is one line. Where two planes meet in a ridge on the line of a
wall that stands back, the top of that wall's upright face in a sweep
below the overhangs is that ridge, not a shed top as well (until
2026-12-20 the same stretch was booked under both names, math review
own-core-43 MATH-003). Gate against the roofs before: no plate changed
class; 112 of 30,000 mixed roofs lost shed top (0.25 to 6.25 m each)
lying on one of their ridges, with the same area and every other line
total the same; the captured roofs are the same.

Open: a small house typed to centimetres can still have other verge names in
another turn. Rounding to a grid `g` leaves the cosine between two walls of `L1` and
`L2` known only to `√2 · g · (1/L1 + 1/L2)`: 2.8e-3 for two walls of a metre to
millimetres, 2.4e-2 for 1.5 x 1 m to centimetres. Measured to centimetres: none
of 72 turns from 3 x 2.5 m up, 20 at 2 x 1.5 m, 28 at 1.5 x 1 m, 44 at 1 x 0.6 m (math
review nonsense-102b, GAP-MATH-002). Proposed there, not built: a verge `v` is square to
its eave `u` where `|u · v| <= max(SQUARE_TURN |u| |v|, √2 g (|u| + |v|))`, `g` the grid
`MODEL-026` reads the drawing with. Its price: a wall of 2 m typed 2 cm askew on
purpose would be a square one.

- Status: enforced
- Kind: decision
- Source: owner requirement 2026-11-08 (results by DACAD line code); coordinator note 2026-12-14
- Oracle: `crates/tectora-core/tests/turned_alike.rs::a_verge_is_oblique_from_five_millimetres_a_metre_on`
- Oracle: `crates/tectora-core/tests/scaled_and_moved.rs::an_eave_line_along_a_sliver_is_whole_in_both_hands`
- Oracle: `crates/tectora-core/tests/scaled_and_moved.rs::an_edge_over_a_lower_roof_is_one_eave_line_in_both_hands`
- Oracle: `crates/tectora-roof/tests/closed_forms.rs::gable_rectangle`
- Oracle: `crates/tectora-roof/tests/closed_forms.rs::shed`
- Oracle: `crates/tectora-core/tests/own_cases.rs::line_codes_of_the_own_core`
- Oracle: `crates/tectora-core/tests/roof_cases.rs::the_sloping_ridge_of_a_skewed_hip_roof_is_a_ridge`
- Oracle: `crates/tectora-core/tests/own_cases.rs::verge_sides_do_not_depend_on_the_way_round`
- Oracle: `crates/tectora-roof/tests/closed_forms.rs::a_ridge_between_eaves_a_centimetre_out_of_parallel`
- Oracle: `crates/tectora-roof/tests/overhangs.rs::a_line_that_rises_five_per_cent_is_a_hip_and_just_below_a_ridge_in_every_pose`
- Oracle: `crates/tectora-roof/tests/overhangs.rs::a_ridge_runs_along_both_its_walls_whatever_the_pitch_in_every_pose`
- Oracle: `crates/tectora-roof/tests/overhangs.rs::an_l_house_has_the_same_hips_and_ridges_at_every_pitch`
- Oracle: `crates/tectora-roof/tests/overhangs.rs::a_ridge_on_the_line_of_a_wall_that_stands_back_is_booked_once_in_every_pose`
- Oracle: `crates/tectora-roof/tests/overhangs.rs::a_ridge_between_eaves_out_of_parallel_by_less_than_a_point_is_kept_in_every_pose`
- Oracle: `crates/tectora-roof/tests/outside.rs::a_break_between_parallel_planes_goes_on_in_front_of_a_gable_as_a_break`

### MODEL-011 A face is one plane piece and its area is its polygon's

A face is a connected piece of one plane at one pitch. Faces of two walls
of one building and one material that lie in one plane (to `SURFACE_EPS`)
and share a side are one face, whatever eave line each rises from: no line
runs between them, so nothing parts them (a wing whose plane goes on into
the house's, or which stands flush with the house's side in the plane of
its back; 2026-12-22, until then only walls of one eave line were one). It
is reported under the wall that rises furthest in, from the highest eave
(the house's, not the wing's), the first of several, unlike walls in line
(`MODEL-025`). Pieces of one plane that touch only in a point are separate
faces, and so are pieces that together lie round a hole. A face's area is the
area of its polygon in space; no other figure is reported for it.

Where pieces of one plane that lie side by side are joined into one face,
its outline is traced turning furthest left at every corner, and it closes
where the side it started with is the next to take, not where it first
comes back to its starting point: an outline that passes one point twice
(round a hole in the plane that touches the outline there) is then the
same whichever piece and corner the joining starts from, and in either
hand (`MODEL-012`). Before 2026-12-20 the ring closed at its starting
point, so started at the point the hole touches it closed round the
outside alone and the pieces stayed apart, and started elsewhere they
were one face: plate 0/1/2469 had 21 faces as drawn and 14 mirrored (the
plane of the north bay's east side in ten pieces or in one face).
Gate against the roofs before: of the 54,000 generated plates one more
changed (0/1/2469, its face count, the plate oracle's verdict the same);
of the 30,000 mixed roofs three changed their face count alone (2/21/582,
2/21/2368, 2/22/1042, each with a face count that depended on the pose
before and is the same in every pose now); the roofs whose figures
depend on the pose went from 136 to 133 of the 30,000 checked (0/1/2469,
2/3/725 and 2/3/2136 are now the same in every pose, and none came in);
the five captured sets give every roof as before.

The outline of a face made of the strips of one sweep closes by the same
rule, and a side on which a corner of another side lies is parted at that
corner before the outline is traced, so a hole that touches the middle of
a side gives one face whose outline passes that point twice (math review
own-core-46, MATH-005: the strips of a face pinched at a point gave two
outlines, the hole counted twice, when the first strip started at that
point; the square `[0, 4]²` without a triangle whose corner lies on the
middle of a side, as three pieces, gave no face, and the pieces stayed
apart). Gate against the roofs before: 18 of the 54,000 generated plates
and 6 of the 30,000 mixed roofs changed, each in its face count alone
(fewer faces, pieces of one plane joined; 4/1/5822 from 48 faces to 27),
with the same area, the same plan roofed twice and the same line
totals.

DACAD's core takes a face's area from its edge list (`DEV-003`); the own
core does not follow it.

- Status: enforced
- Kind: closed-form
- Source: plane geometry
- Oracle: `crates/tectora-roof/tests/closed_forms.rs::arms_of_one_width`
- Oracle: `crates/tectora-core/tests/roof_cases.rs::a_wing_flush_with_the_house_side_in_the_house_plane_calculates`
- Oracle: `crates/tectora-roof/tests/faces.rs::pieces_round_a_hole_that_touches_their_outline_join_alike_from_every_start`
- Oracle: `crates/tectora-roof/tests/faces.rs::pieces_round_a_hole_that_touches_the_middle_of_a_side_join_from_every_start`
- Oracle: `crates/tectora-roof/src/sweep/tests.rs::a_face_pinched_at_a_point_is_one_outline_from_every_strip_order`

### MODEL-012 The figures do not depend on the pose

Moving the building, turning it by any angle, mirroring it or drawing it
from another corner changes no area, no line total and no face count by more
than 1e-6 of its value (1e-6 below one unit). This is `GEO-008` for one
building under the own core.

It holds in the whole range of coordinates the calculation takes (`MAX_COORD`,
1000 km); a job file with one beyond 100 km (`MAX_ABS_VALUE`) is refused before
that.
An area is a sum of products of two coordinates, so its last digit is 5e-7 m² at
50 km and 2e-4 m² at 1000 km: at 50 km the upright face of a gable, which has no
area in plan, had one of 2.4e-7 m², more than the 1e-7 the self-check allows it
(`MODEL-014`), and a sound roof was refused as `internal`; at 60 km dormers were
left out. So buildings that lie together (each
group that touches, where the job is spread over 5 km or more) are calculated with
the origin at the middle between them, to whole metres, and the roof is put back
(`own::far`), from the distance on at which the notice `FarFromOrigin` is told
(`FAR_ORIGIN`, 2500 m along x or y). Nearer nothing is moved: the last digits
of every figure stay as they were. The notice is about the input, a coordinate
probably mistyped, not about the figures.

Move, turn, mirror and start corner are exact invariances; scaling holds when no
drawn difference crosses a tolerance. The tolerances of `MODEL-013` are lengths
and do not scale with the drawing: scaling plan and heights by `k` scales the
area by `k²` only when no difference the model decides by is carried across
`DRAWN_EPS` by `k`: no `d` with `(d <= DRAWN_EPS) != (k d <= DRAWN_EPS)` between
two heights (eave, pitch break and half-hip heights), two overhangs or an
overhang and none, the lines of two parallel walls, their eave lines (each moved
out by its overhang) or the one's eave line and the other's wall facing it. The
scaling properties of `crates/tectora-core/tests/properties.rs`, run by the own
core, reject such drawings for the drawn `k` instead of measuring them, but for the
last kind (17 of 160,000 drawings).

Open: a roof steps with the scale in more ways, each by hand in
`scaled_and_moved.rs` (but the last row). The properties do not reject a drawing for
them, since one or two in a hundred of the drawings past such a limit step at most;
of those rejected for an overhang and the wall it faces 5 step and 6 scale (160,000
drawn roofs with mixed eaves; math review own-core-104, MATH-001). So
`mixed_eaves::scaling` finds about three steps in 20,000 cases (22 in 160,000
beside those 5).

That property is therefore a regression check and a finder, not a proof of an
invariance (decided 2026-12-25 by the orchestrator): it runs 256 cases with the
fixed seed whatever `PROPTEST_CASES` and `PROPTEST_RNG_SEED` say.
`TECTORA_SCALING_CASES` raises the number for a hunt, which takes its seed from
`PROPTEST_RNG_SEED`. A failure at a high count is a roof that steps, and not yet a
defect. To classify it: bisect the scale to the step, find what is as long as a
tolerance there, and derive that scale and the area on both sides by hand. Is it a
tolerance of this spec, the scale is pinned in `scaled_and_moved.rs`; is it
anything else, or a side not the area by hand, it is a defect.

| what passes a limit | rule | steps by hand at the scale | drawings past it that scale / step |
| --- | --- | --- | --- |
| what the eave line of a neighbour round an outside corner wider than a right angle cuts off a wall's strip | `MODEL-024` | 0.7311 | 890 / 4 |
| the stretch over which a plane stands at a wall's line | `MODEL-017` | 1.515, 0.840, 1.531, 1.0557, 1.0037 | 772 / 9 |
| the planes of two walls beside each other over an end of either | `MODEL-008`, `MODEL-017` | 1.435 | 623 / 6 |
| the plane of another wall above a wall's own over its line | `MODEL-017` | 1.682 | 125 / 1 |
| a piece of two roofs over each other where an overhang goes on past an inside corner over two lower planes | `MODEL-017` | 2.1611, 1.1497 | 308 / 5 |
| an overhang, over 0.1 mm | `MODEL-002` | none | 32 / 0 |

(The planes over an end: decided 2026-12-25 by the orchestrator, `DRAWN_EPS` as for
two eaves.) Behind these stand others of the same kind, a width the finished roof
has and no drawn one: a roof within 0.2 mm of the one laid over it (twice
`BESIDE_EPS`), an overhang of 0.40308 m in a recess 0.4 m deep, which passes the front
beside it by 3.08 mm, a wall that has lost its overhang and whose plane is
3.91 mm below its neighbour's eave at the wall. (The bound by a wall's own plane was
one more until 2026-12-25: looked at in 65 points, it saw a breach or not by the
scale; it is asked along the whole line now, `MODEL-017`.)
No property says instead that both sides are right, each for its own drawing, since
nothing on the test side says for these drawings which side of a step is right. The lattice oracle of the kernel
(`crates/tectora-roof/tests/support/outside.rs`) judges only outside the walls and is
given the walls' roof in closed form, has no refusals and no corner sharper than a
right angle, and its points lie 33 mm apart while the steps are pieces 5 mm wide. The
definition itself decides about 22 in a hundred of the generator's drawings, and 2 of
22 roofs that step at both scales; the rest are the sweep's.

A building turned by a general angle and then drawn to a grid (the
coordinates rounded to `g`, 1 mm or 1 cm) is not the same building: each
corner lies up to `r = g·√2/2` from where it was meant (0.71 mm, 7.1 mm).
Turning and rounding may change the figures by what those moved corners
change and by nothing else. How far that is follows from where `MODEL-026`
puts the lines of the walls:

- A line runs through the mean of its corners, which rounding moves by at
  most `r`. The frame it runs along is turned from the meant one by at most
  `e = 2r · Σl / Σl²`, `l` the lengths of its walls: the mean, weighted by
  `l²`, of the walls' own directions, each off by at most `2r / l`. A frame
  turned as a whole changes no figure, but it puts a line whose middle lies
  `a` along it from the middle of the house by `a·e` across. So a line lies
  at most `q = r + a·e` from where it was meant beside the others. In the
  test houses `a` is at most 2.5 m where `e` is 0.25 r per metre, and all of
  them stay within the bounds below with `q = r`, which is what the oracles
  ask.
- A wall line `q` off changes the plan of a roof by at most `q` times its
  length, so the area of a roof of one pitch `p` changes by at most
  `q · L / cos p`, `L` the length of all its eave outlines.
- An end of a line where two wall lines meet moves by at most `√2·q` in
  plan, so a line between two such ends changes by at most `2·√2·q / cos p`.
  The top of a hip is where three planes meet: along the ridge it moves with
  its end wall by `q` and with half the width of the house by another `q`,
  so a ridge between two hips changes by at most `4q` (it is level); the hip
  itself, over its half width, by at most `q·√(2 + tan² p)`. The sum of a
  code changes by the bounds of its lines.
- The codes, the notices and the warnings are the same, but for the notice
  `WallsNearLine` (`MODEL-026`), which is about the rounding itself, and for
  a line that has no length as meant: where a hip's top lies on the wall
  line behind it, rounding can draw the wing deeper than half its width and
  give it a level top, no longer than the bound of a line. No other line and
  no second face comes of a top a hair before or behind that wall line
  (`MODEL-011`).

A drawing on whole centimetres, turned and stored once to the millimetre, is
given back whole (`MODEL-026`, whole centimetres): it has the figures it has
as drawn, to 1e-6. A drawing without right angles is not given back whole: it
stays as stored and changes by what its moved corners change (two of its lines
that cross at an angle `a` meet up to `1 / sin a` times as far off as they are),
but a joint in a straight wall of it is one (`MODEL-026`, joints), so it has the
same codes. But where storing leaves an outline exactly square and of whole
steps to a micrometre (`SURFACE_EPS`) along each side, it is an exact drawing
and stays as stored: a corner is then up to `q = √2` µm off, the area up to
`q · L / cos p` and a line up to `2·√2·q / cos p` (the pyramid C06, stored to
a tenth of a millimetre: 1.3e-5 of 90.51 m² and 2.3e-6 of 32 m). The bounds above are for what is not given back. Open: a
drawing that is not given back (lengths typed to the millimetre, one rounded
coarser, one turned and stored twice, whose corners are up to `2r` off) still
gets other codes where a wall or a joint lies exactly under a ridge or on
another line that is no wall line; the notice `DoubledLine` says it where such a
line lies on one of another roof, else nothing does. Buildings turned
one after the other are given back as one (`MODEL-026`). A corner that went to a
whole centimetre by chance lies up to `2r` from where it was meant, the two
drawings laid on each other: `r` by its rounding and `r` by the move.

The rounded drawing itself is a drawing like any other: moved, also by less
than its grid, turned back by the exact angle, mirrored or drawn from
another corner, it gives the same figures. What it is rounded to is read
from its walls relative to each other (`MODEL-026`), not from where it lies.

The wall area is the figures' too: the stretches of a wall under the roof are
put in order along the wall. The port's wall stage puts them in order by x and
only then by y, a centimetre being nothing, and mixes them up on a wall a
degree or less off the y axis (254.87 m² for 229.61 in the test house). A
wall without a face of its own (a gable) stands under the lowest face that
covers it whole, whatever other face covers a part of it; the port takes the
faces in their order until one covers it whole, and which wall's face comes
first may change with a millimetre. The port keeps both.

- Status: enforced
- Kind: metamorphic
- Source: first principles (a roof is a rigid body); Segura et al., "A Survey on Metamorphic Testing"; orchestrator decision 2026-12-19 (scaling holds when no drawn difference crosses a tolerance)
- Oracle: `crates/tectora-core/tests/turned_alike.rs::a_turned_house_has_the_lines_it_has_as_drawn`
- Oracle: `crates/tectora-core/tests/joints_in_line.rs::a_joint_in_a_straight_wall_adds_no_hip_when_the_house_is_turned`
- Oracle: `crates/tectora-core/tests/joints_in_line.rs::a_joint_between_two_overhangs_is_one_in_every_pose`
- Oracle: `crates/tectora-core/tests/joints_in_line.rs::a_joint_between_two_kinds_of_wall_is_one_in_every_pose`
- Oracle: `crates/tectora-core/tests/turned_fixtures.rs::every_fixture_turned_and_stored_to_a_millimetre_keeps_its_roof`
- Oracle: `crates/tectora-core/tests/properties.rs::a_house_on_whole_centimetres_turned_and_stored_keeps_its_figures`
- Oracle: `crates/tectora-core/tests/properties.rs::a_house_on_whole_millimetres_turned_and_stored_stays_within_its_bounds`
- Oracle: `crates/tectora-core/tests/scaled_and_moved.rs::an_eave_line_along_a_sliver_is_whole_in_both_hands`
- Oracle: `crates/tectora-core/tests/scaled_and_moved.rs::an_edge_over_a_lower_roof_is_one_eave_line_in_both_hands`
- Oracle: `crates/tectora-core/tests/scaled_and_moved.rs::a_face_that_ends_in_front_of_a_gable_leaves_a_step_in_both_hands`
- Oracle: `crates/tectora-roof/tests/overhangs.rs::a_plane_between_two_stretches_of_one_wall_ends_on_it_in_every_pose`
- Oracle: `crates/tectora-roof/tests/overhangs.rs::a_plane_between_two_standing_walls_ends_on_the_one_beside_it_in_every_pose`
- Oracle: `crates/tectora-roof/tests/outside.rs::a_plate_whose_wall_tops_are_nanometres_apart_has_the_roof_of_one_height`
- Oracle: `crates/tectora-roof/tests/overhangs.rs::a_lower_eave_goes_on_under_the_overhang_beside_a_closed_recess_in_every_pose`
- Oracle: `crates/tectora-roof/tests/invariance.rs::general_outlines_with_hips_only`
- Oracle: `crates/tectora-roof/tests/invariance.rs::general_outlines_with_gables_and_breaks`
- Oracle: `crates/tectora-roof/tests/invariance.rs::right_angled_outlines_with_gables_and_breaks`
- Oracle: `crates/tectora-core/tests/own_joined.rs::a_cheek_line_through_a_corner_of_the_kept_plan_is_kept_wherever_the_job_lies`
- Oracle: `crates/tectora-core/tests/own_joined.rs::a_dormer_whose_front_middle_lies_on_the_eave_outline_has_its_host_in_every_pose`
- Oracle: `crates/tectora-core/tests/properties.rs::moving_a_dormer_job_changes_no_total`
- Oracle: `crates/tectora-core/tests/scaled_and_moved.rs::a_piece_beyond_a_lower_eave_line_is_missed_from_five_millimetres_on`
- Oracle: `crates/tectora-core/tests/scaled_and_moved.rs::a_plane_goes_on_over_a_raised_wall_from_five_millimetres_on`
- Oracle: `crates/tectora-core/tests/scaled_and_moved.rs::a_wall_carries_its_plane_from_five_millimetres_on`
- Oracle: `crates/tectora-core/tests/analytic.rs::far_from_origin_precision`
- Oracle: `crates/tectora-core/tests/far_away.rs`
- Oracle: `crates/tectora-core/tests/deviation_cases.rs::a_roof_moved_from_the_origin_keeps_its_area`
- Oracle: `crates/tectora-roof/tests/overhangs.rs::a_wall_that_comes_in_on_its_line_between_edges_in_line_does_so_in_every_pose`
- Oracle: `crates/tectora-roof/tests/overhangs.rs::notch_sides_of_two_pitches_that_come_in_at_one_point_give_one_roof_in_every_pose`
- Oracle: `crates/tectora-roof/tests/overhangs.rs::notch_sides_whose_overhangs_pass_each_other_give_one_result_in_every_pose`
- Oracle: `crates/tectora-roof/tests/overhangs.rs::a_side_two_planes_in_one_line_could_take_goes_to_the_nearer_in_every_pose`
- Oracle: `crates/tectora-roof/tests/overhangs.rs::planes_alike_in_one_line_are_judged_together_in_every_pose`
- Oracle: `crates/tectora-core/tests/turned_cases.rs::a_low_wing_turned_and_rounded_keeps_its_roof`
- Oracle: `crates/tectora-core/tests/turned_cases.rs::two_low_wings_turned_and_rounded_keep_their_roof`
- Oracle: `crates/tectora-core/tests/turned_cases.rs::a_wing_in_the_house_plane_turned_and_rounded_keeps_its_roof`
- Oracle: `crates/tectora-core/tests/turned_cases.rs::two_low_hipped_wings_turned_and_rounded_keep_their_roof`
- Oracle: `crates/tectora-core/tests/turned_cases.rs::a_hipped_house_turned_and_rounded_keeps_its_roof`
- Oracle: `crates/tectora-core/tests/turned_cases.rs::the_wall_area_of_a_turned_house_is_that_of_the_house`
- Oracle: `crates/tectora-core/tests/departure_cases.rs::a_departed_roof_does_not_depend_on_where_the_building_stands`
- Oracle: `crates/tectora-roof/tests/drawn.rs::a_hip_that_ends_a_hair_off_the_wall_line_leaves_no_line_in_the_plane_above`
- Oracle: `crates/tectora-core/tests/scaled_and_moved.rs::a_roof_steps_with_the_scale_where_a_drawn_difference_passes_five_millimetres`
- Oracle: `crates/tectora-core/tests/scaled_and_moved.rs::a_roof_steps_with_the_scale_where_a_drawn_width_passes_five_millimetres`
- Oracle: `crates/tectora-roof/tests/poses.rs::a_comparison_on_its_tolerance_is_decided_alike_in_every_pose`
- Oracle: `crates/tectora-core/tests/turned_fixtures.rs::a_house_and_its_wing_turned_one_after_the_other_keep_their_roof`
- Oracle: `crates/tectora-core/tests/turned_alike.rs::a_step_of_one_centimetre_is_on_one_side_of_the_limit_in_every_pose`
- Oracle: `crates/tectora-core/tests/turned_fixtures.rs::every_fixture_of_several_buildings_turned_one_by_one_keeps_its_roof`
- Oracle: `crates/tectora-core/tests/turned_fixtures.rs::a_box_turned_by_a_few_thousandths_of_a_degree_keeps_its_roof`
- Oracle: `crates/tectora-core/tests/turned_fixtures.rs::every_fixture_turned_by_a_hair_keeps_its_roof`
- Oracle: `crates/tectora-core/tests/turned_fixtures.rs::a_cross_gable_from_points_keeps_its_roof_however_far_out`
- Oracle: `crates/tectora-core/tests/turned_fixtures.rs::directions_that_are_said_keep_their_roof_however_far_out`
- Oracle: `crates/tectora-core/tests/turned_fixtures.rs::every_fixture_stored_finer_than_a_millimetre_keeps_its_roof`

### MODEL-013 One table of tolerances

Every geometric decision of the own core's kernel is made in
`crates/tectora-roof/src/predicates.rs` with these tolerances and no others:

| name | value | decides |
| --- | --- | --- |
| `POINT_EPS` | 1e-7 m | two points are one; in the eave outline the side of a wall without length is a point while it has not come to this length when the walls have taken their places (`MODEL-021`) |
| `HEIGHT_EPS` | 1e-9 m | two heights are one level; any two are that or one is above the other, by their difference (`height_above`) |
| `PARALLEL_EPS` | 1e-9 | two unit directions are parallel, two planes have one gradient; in the roof the side of a wall without length does not grow when it would by less than this per metre of height, less than `POINT_EPS` in 100 m (`MODEL-021`) |
| `SQUARE_EPS` | 1e-9 | the cosine of the angle between two walls: above it the angle is no right one (`MODEL-017`, scope) |
| `RATE_EPS`, `SLOPE_EPS` | 1e-12 | a rate is zero (but for the side of a wall without length, `PARALLEL_EPS`), two slopes are one |
| `SURFACE_EPS` | 1e-6 m | a point lies in a roof plane (`MODEL-017`, `MODEL-018`); two planes are at one height on the line of their walls, a tie (`MODEL-008`) |
| `BESIDE_EPS` | 1e-4 m | how far beside a line its two sides are looked at (`MODEL-018`); two pieces of the roof outside the walls are joined across a side they share at least this long (`MODEL-017`, rule 2) |
| `LEVEL_EPS` | 1e-9 m | two eaves are at one height: neither wall stands back for the other, and their overhangs are put on together (`MODEL-017`) |
| `ALIGNED_EPS` | 1e-7 | two edges of pieces of one plane lie on one line, when their ends do |
| `AREA_EPS` | 1e-6 | two areas are one, as a part of the larger or of 1 m²: the checks of what the faces cover (`MODEL-014`) |
| `FIGURE_EPS` | 1e-4 m | two roofs have the same lines of a kind, by their length together (`MODEL-017`, a recess closed over a lower roof) |
| `SQUARE_TURN` | 5e-3 | the cosine of the angle in plan between a verge and its plane's eave: up to it the verge is a left or a right one, above it oblique (`MODEL-010`); rounding to millimetres turns two walls of a metre by 2.8e-3 |
| `RIDGE_TURN`, `RIDGE_TURN_SLACK` | 5e-2, 1e-6 | the sine of the angle in plan between a wall and a convex line of its plane: below it to both its walls, which do not meet at a corner, the line is a ridge (`MODEL-010`); the sine of the angle between the eaves of two buildings up to which their faces of one pitch can be one surface (`MODEL-018`); the slack is for the rounding that differs from pose to pose |
| `FLAT_RISE`, `FLAT_GRADE` | 5e-3 m, 1e-2 | a line is horizontal for its name (`MODEL-010`): half the centimetre walls are drawn to, and below the grade of any line between two roof planes that are not nearly opposite |
| `SEAM_EPS` | 1e-4 m + `LEVEL_SLACK` | two faces on the two sides of an upright line are one plane (`MODEL-021`); heights and pitches come with four decimals, and two that differ by the last one are on this in every pose (decided 2026-12-24, math review own-core-94, MATH-002: on mixed roof 3/21/323 with its first wall at 3.5061 the 9 m seam of its two planes was no line as drawn, 3.615257 m of `WallValley`, and one once turned, 12.615257) |
| `DRAWN_EPS` | 5e-3 m | an overhang reaches a facing eave line or the facing wall (`MODEL-002`); two parallel faces are one plane as drawn where a line between them is at stake, and the eave line of a wall without length passes the corner of the two eave lines beside it (`MODEL-021`); an eave is lower than another only by more than this (`MODEL-017`); a stored pitch break this near below its eave or half-hip is at it (`MODEL-006`, `MODEL-007`); an eave or an overhang typed to the centimetre is up to half of one off |
| `LEVEL_SLACK` | 1e-9 m | what the last digits of two typed heights add to their difference, and far more: two eaves are level, two planes one or two facing overhangs on each other, up to a tolerance and this in every pose (`MODEL-002`, `MODEL-008`, `MODEL-012`); a pitch break that is written is below its eave by more than this (`INP-002`) |
| `EXACT_EPS` | 1e-9 m | what is drawn exactly is where it is meant to this: more than the arithmetic of turning a drawing leaves, and from there on the kernel tells two directions apart (`PARALLEL_EPS`, `MODEL-026`) |
| `GRID_EPS` | 1e-10 m | the products of the walls say that a drawing lies on a grid turned against its axes, to this times their length: what the arithmetic of moving or turning it leaves, and never to more than `GRID_PART` of the square of the step (`MODEL-026`) |
| `GRID_PART` | 0.02 | the most a product of two walls may be off a whole number of `g²`, of `g²`: from 50 m of walls on `GRID_EPS` times their length is half of the square of 0.1 mm, and every product would pass (decided 2026-12-30, math review whole-centimetres-r2, MATH-003; `MODEL-026`) |
| `CM_REACH` | √2 · `DRAWN_EPS` | how far rounding to centimetres moves a corner (`MODEL-026`) |
| `MM_ALIGNED` | 1.5e-3 m | the ends of every wall of a drawing rounded to millimetres are this near across it (twice 0.71 mm, and the error of the fitted frame, `MODEL-026`); a corner on one line that lies this near a whole centimetre along it is first tried there, and one that goes to none and is this near another wall of its outline stands on that; a window's corner this much nearer to one face than to another lies on the line between them (`MODEL-019`) |
| `JOINT_REACH` | √2 · 1 mm + `EXACT_EPS` | a corner this near the line through its two neighbours is a joint in a straight wall: `2r` of a drawing stored to the millimetre, which moves each of the three by up to `r` = 0.71 mm; a wall no longer than this says no direction there (`MODEL-026`, joints) |
| `MEANT_STEP` | 1e-2 m | what is drawn lies on whole numbers of this along its frame: the corners of a drawing that was turned and stored to a millimetre go back to them where all lie within half a step of its grid of them in each direction of that grid (`MODEL-026`) |
| `FINE_ALIGNED` | 3.75e-3 m | the ends of a wall of a drawing finer than centimetres that lies along its frame are this near across it: `√2` steps of 2.5 mm, the coarsest such grid, and the error of the fitted frame (`MODEL-026`) |
| `ONE_LINE_STEPS` | 1.1 | two lines of a centimetre drawing are one line when the means of their corners are nearer than so many steps of its grid (`MODEL-026`) |
| `FITTED_STEPS` | 0.1 | so many steps of the grid the error of the fitted frame puts between two lines over the length of a building: `ONE_LINE_STEPS` lies that far on the side of one line (`MODEL-026`) |
| `UNCLEAR` | 0.10 | from so much of the weight of the reading taken on, the other reading of two walls is said (`MODEL-026`): one in ten. These odds are a decision (orchestrator ruling 2026-12-23), a notice too many before a step lost without a word: at 0.25 up to 31 of 783 steps of 2 cm went unsaid, at 0.10 none, and about one turned centimetre drawing in twelve has the notice (`MODEL-026` has the rates) |
| `LEAST_LEFT` | 1e-3 | a run spread as wide as rounding spreads it, or wider, still has so much of that width left to lie in: a wall drawn askew says little, not nothing (`MODEL-026`) |
| `CM_SPREAD` | 1.8e-2 m | how wide the corners of one such line are spread across it: twice `CM_REACH`, and the error of the fitted frame (`MODEL-026`) |
| `CM_SHIFT` | 1e-2 m | the farthest a corner is moved back onto its lines (`MODEL-026`) |
| `CM_SHIFT_SLACK` | `POINT_EPS` | so much farther is no farther for a front turned along its house: 2 cm askew is 1 cm at each end, a figure a centimetre drawing has, in every pose (`MODEL-027`) |
| `MOVED_LEFT` | 0.03 | what a wall farther askew to a direction than rounding puts it says for that direction, as a part of the way rounding leaves a wall: one corner in eight may be moved by hand, over some five times that way (`MODEL-026`) |
| `MOST_STEPS` | 33,554,432 steps | the longest wall whose grid is looked for turned against the axes: the square of it still has a digit to spare in a float (`MODEL-026`) |
| `TRIED_SQUARES` | 1000 | so many whole numbers are tried as the smaller of the two squares that say how a grid is turned (`MODEL-026`) |
| `FRAME_WALLS` | 5 walls | so many walls near two directions square to each other are meant along them (`MODEL-026`) |
| `SQUARE_ENOUGH` | 0.1 | two walls whose directions cross by less have no corner of their own to go to (`MODEL-026`) |
| `MARKER_LEN` | 1e-2 m | a wall that says its direction and is drawn no longer is a wall without length (`MODEL-021`, `tectora_core::own`) |

The adapter `crates/tectora-core/src/own/` decides with these of its own,
each for one step it takes outside the kernel:

| name | value | decides |
| --- | --- | --- |
| `WindowPlan::REACH` | 2e-2 m | a roof window whose corner lies on no face stands on the one it is this near to (`MODEL-019`): the 2 cm of `INP-006`, `edit::onroof::MIN_WIDTH`; a test holds the two equal |
| `TOGETHER` | 2e-2 m | buildings whose boxes in plan are this near, or that stand this near once √2 times the two largest overhangs of the two buildings are taken off the distance, are put on common lines together: two corners rounded to centimetres that were one are up to 1.42 cm apart (`MODEL-026`) |
| `IN_LINE` (`check::planes`) | 1e-2 m + `LEVEL_SLACK` | two walls lie on one line, and two parallel walls are not two planes one before the other (`MODEL-027`): a step of a whole centimetre is on this limit in every pose |
| `MARKER_EPS` | 1e-7 m | a wall of a dormer, or a record of the wall it was placed on, has no length; a dormer's line crosses a side of the eave outline ahead of its front, and two such crossings are one (`MODEL-020`) |
| `KEEP_EPS` | 1e-9 m | a point lies on the border of the plan a dormer's roof is kept in, and a corner of that plan on a line cut by it (`MODEL-020`); the point a dormer's host is looked for lies on a face's border, and two faces are as high there (`MODEL-020`) |
| `HOST_PROBE` | 1e-3 m | how far behind the middle of its front a dormer's host is looked for (`MODEL-020`) |
| `SIDE_PROBE` | 1e-4 m | a hair before and behind that point, where the face under the front is told from the face behind it; either side of a dormer's end line, where its own face and the roof under the line are looked for (`MODEL-020`) |
| `SHORT_SHARE` | 0.025 | a stretch of a dormer's end line is read no farther beside it than this share of its length, where that is nearer than `SIDE_PROBE` (`MODEL-020`) |
| `SNAP_EPS` | 1e-6 m | a corner of what the plan clipping cuts is put back on the corner it comes from; a piece no wider is no piece; a dormer's line lies on its host plane and comes off the roof under it (`MODEL-020`) |
| `GABLE_EPS` | 1e-9 ° | a pitch is a gable |
| `CLAD_EPS` | 1e-6 m | a roof edge lies over a gable's eave line (`MODEL-022`) |
| `STRETCH_EPS` | 1e-6 m | a dormer's host plane stays on one stretch of its wall's profile (`MODEL-020`) |
| `OUTLINE_EPS` | 1e-9 m, relative | points of one face outline are one; a face lost nothing (`MODEL-025`) |
| `ROOF_EPS` | 1e-9 m² | a dormer with no more of its roof above its host plane, taken alone, has none (`MODEL-020`) |
| `JOIN_EPS` | 1e-4 m² | two buildings are joined (`MODEL-025`) |
| `CORNER_EPS` | 1e-7 m | two corners of the pieces of one face are one, and a corner lies on a side of another piece (`MODEL-025`) |
| `CELL` | 1e-6 m | the grid that finds those corners (it only speeds the search) |
| `LOST_NEAR` | 1e-6 m | how far beyond what a dormer cut a piece of the roof counts for its footprint, and a strip for that dormer (`MODEL-018`, `MODEL-025`) |
| `CROSS_EPS` | 1e-12, relative | two lines are parallel (the cross product of their directions against their lengths); a quadratic whose leading coefficient is that small against the others is linear |
| `NOISE_EPS` | 1e-12 m, fraction or m² | float noise: two breaks along a line or two points of a ring are one; a crossing this far past a side's end is on it; a face with no more plan is upright |
| `ALONG_EPS` | 1e-9, fraction of a side | a crossing this far past a side's end lies on it; a dormer's run is followed to this fraction short of where it leaves its walls (`MODEL-020`) |
| `RUN_FLOOR` | 1e-3 m/m | the slowest a dormer's line is taken to move: it only bounds how far the run is followed (`MODEL-020`) |
| `BORDER_EPS` | 1e-6 m | a side of what is kept of a dormer's roof lies on a side of the plan it is kept in; a wall's corner is the one a dormer's wall names; a footprint's corner is put back on a corner this near (`MODEL-020`, `MODEL-025`) |
| `UPRIGHT_EPS` | 1e-6 m | along a gable under its building's roof: two points, stretches and heights are one |

The dormer's run is followed without a tolerance of its own: no front
tolerance, no test for parallel cheeks and no tolerance behind the front
decide how a dormer ends (`MODEL-020`).

Where two lines are nearly parallel the point they meet in is known only
along them, to the tolerance over the sine of their angle. A corner of the
front between two such lines is judged by its distance from each of them,
not by its distance from that point: a plane may reach an upright face that
is parallel to it but for the rounding of a drawing.

Arithmetic is float64. The tolerances that decide geometry are far below
the centimetre the user types and far above float64 noise at building size;
`FLAT_RISE` decides only a name and is of the size of the user's rounding.
None is tuned to any other program's output.
Of two heights exactly one of three things holds: they are the same, or one is
above the other. The three are asked of the one difference `a - b`; asked as
`a > b + HEIGHT_EPS` the sum is rounded and an eave 1 nm above the others was
neither at their height nor above it: the area stayed and 13 of the 44 m of eaves
of a 12 x 8 m house were lost, 31 with the eave 1 nm below (math review
own-core-90, MATH-007).
Being lengths, they make the figures exact under moving, turning,
mirroring and the start corner, but not under scaling: a drawn difference
that a scale carries across one of them changes what the drawing means
(`MODEL-012`).

- Status: process
- Kind: decision
- Source: Fable decision 2026-12-14; CGAL, "Robustness Issues" ("Encapsulate basic arithmetic in predicates and constructions"), <https://doc.cgal.org/6.0/Manual/devman_robustness.html>
- Oracle: `crates/tectora-roof/tests/closed_forms.rs::a_ring_drawn_to_four_decimals`
- Oracle: `crates/tectora-roof/tests/closed_forms.rs::planes_reach_an_upright_face_nearly_parallel_to_them`
- Oracle: `crates/tectora-roof/tests/overhangs.rs::an_eave_a_nanometre_off_keeps_every_eave_line_in_every_pose`
- Oracle: `crates/tectora-core/tests/turned_alike.rs::a_step_of_one_centimetre_is_on_one_side_of_the_limit_in_every_pose`

### MODEL-014 A roof that fails its own check is never returned

Before a roof leaves the core it is checked: every number finite, every
plane with a positive plan area, and the planes covering the eave outline
exactly once (to 1e-6 of its area; a hole smaller than that, left where corners of
the faces lie a fraction of a millimetre apart, is none). Where the pieces of
one plane are joined to one face, sides left over within `BESIDE_EPS` of one
corner are no outline either, so they do not keep the pieces apart. An outline the model does not cover is
refused by name (a courtyard closed by the overhangs on a roof with a wall
that stands back, no plane at all, a
roof that never closes); the core never panics and stops at a bound of
events.

- Status: enforced
- Kind: invariant
- Source: first principles; owner decision 2026-11-14 ("an error is better than a wrong roof")
- Oracle: `crates/tectora-roof/tests/faces.rs::a_hole_smaller_than_the_cover_is_told_is_no_hole`
- Oracle: `crates/tectora-roof/tests/outside.rs::a_sliver_between_the_faces_of_one_hand_is_no_hole_in_the_outline`
- Oracle: `crates/tectora-roof/tests/outside.rs::the_pieces_of_a_plane_whose_corners_lie_micrometres_apart_are_one_face`
- Oracle: `crates/tectora-roof/tests/invariance.rs::general_outlines_with_gables_and_breaks`
- Oracle: `crates/tectora-roof/tests/invariance.rs::right_angled_outlines_with_gables_and_breaks`

### MODEL-015 Not yet in the model

Outside the model today and refused by name by the own core until a rule
defines them (what a refused building or dormer shows is `DEP-006`): a
courtyard closed by the overhangs on
a roof with a wall that stands back (`MODEL-002`), a wall that leans out past
its eave line above a plane, or leans outward above a plane with another
building, a dormer, a chimney or an opening under the leaning face or on a
roof with roof windows
(`MODEL-023`), and a clad gable that another building or a dormer stands
against (`MODEL-022`).

Also refused by name: an overhang of a higher eave that would lie below
the roof under it, a wall the roof closes below that comes to carry a
plane once its overhang is left out, and a roof put together from
several sweeps that fails its check (`MODEL-017`).

Not refused, and not yet as the model wants it: at the inside corner of a
gable with an overhang and an eave wall with an overhang, whose eave is
below the planes over the gable there but not below their eave, the two
overhangs meet at the corner of their eave lines instead of the lower one
running under the verge (`MODEL-017`).

- Status: proposed
- Kind: decision
- Source: Fable decision 2026-12-14 (ADR-0013, follow-ups)
- Oracle: `crates/tectora-core/tests/own_cases.rs::the_own_core_refuses_what_the_model_does_not_cover`

### MODEL-016 Every difference from DACAD is listed with its reason

The core is compared with DACAD's stored results on every fixture case
and with what the port of DACAD's core gave on 600 random plain roofs, frozen
in `tests/fixtures/port_frozen` before its removal (ADR-0015). A case is the same (line totals by
code and the area, to 6 mm against DACAD's files and 2 cm against the port's),
refused by name (`MODEL-015`), or stands in a closed list with the figures
that differ and one of three reasons: DACAD's figure is wrong, the model
decided otherwise, or not classified yet. A class of roof moves to the own
core only when none of its cases is unclassified.

The kernel is also compared with CGAL's weighted straight skeleton (CGAL
6.2.1, exact predicates), a program it shares nothing with, on 4000 random
outlines of eave walls without overhang
(`crates/tectora-roof/tests/cgal_oracle.rs`, built by
`scripts/cgal_oracle.sh`; it runs where `TECTORA_CGAL_ORACLE` is set). The two
must agree to 1e-6 except where parallel walls of two pitches meet
(`MODEL-008`), where the skeleton is ambiguous and CGAL decides its own way.
On 2026-12-14: 3880 the same, 120 of that one class.

State on 2026-12-14, 76 cases: 61 the same, 14 listed (7 DACAD defects, 7
decisions, none unclassified), 1 refused by name; 598 of 600 random plain
roofs the same, 2 listed as the port's point and level merge (`DEV-005`).

- Status: enforced
- Kind: dacad-fixture
- Source: `tests/fixtures/dacad_cases` (DACAD's own results); coordinator note 2026-12-14 (classify every difference)
- Oracle: `crates/tectora-core/tests/dacad_cases.rs::own_core_differs_from_dacad_only_where_listed`
- Oracle: `crates/tectora-core/tests/port_frozen.rs::own_core_agrees_with_the_frozen_figures_on_random_plain_roofs`

### MODEL-017 A lower roof runs under the overhang of a higher eave

Below its eave a wall stands on its wall line; its overhang is there from
its eave up. The eave of an eave wall is where its plane starts, on its
eave line. A gable has no plane of its own at its foot: its overhang is the
verge of the planes that pass over it, and its eave is the lowest eave of
those planes.

**The roof outside the walls** (decided 2026-12-21, math review
own-core-49, the overhang oracle). Inside the walls the roof is the walls'
roof: every wall upright on its wall line up to `h_i = e_i + v_i·tan q_i`
(`MODEL-003`, `MODEL-004`, `MODEL-008` on the wall outline, a recess that
`MODEL-002` closes filled); on a plate that is the plate oracle below. That
holds wherever two walls that meet at an inside corner or in line have
eaves apart by more than `DRAWN_EPS`, or have planes at one height over
their common corner (within `SURFACE_EPS`). Where their eaves are within
`DRAWN_EPS` of each other and their planes are not at one height over that
corner, the two planes meet from their eave lines (`MODEL-002`,
`MODEL-003`): the valley runs from the corner of the eave lines, and the
plane with the higher top lies over a part of the walls past its wall's
end, as the roof of the eave outline has it; no upright cheek stands on the
wall line there (decided 2026-12-21, overhang-build D1; `DEV-001` stays
declined). At the end of a wall that is not an outside corner (an inside
corner or a joint in line), where the wall's eave band is higher than the
walls' roof beside it, the band goes on past the wall's end along its eave
line, between its wall line and its eave line, over that roof while it is
above it. It is the lower end of the walls' roof's face of the band's plane,
going on over the upright step on the band's wall line (Fable decision
2026-12-22, review 67). Sideways it lies only in front of the stretches of
its wall line past the wall's end, up to the next wall on that line, just
inside which the walls' roof has a plane of the band (its own, or the
neighbour's that wraps round its other end), however short (decided
2026-12-24: `DRAWN_EPS` levels what is drawn, eaves and walls, not where two
planes meet; a stretch of 3.5 mm left out was 0.000014 m² on seven bays of
`tests/bays.rs` with two pitches; only one that reaches past the wall's end by
no more than `BESIDE_EPS_X4`, 0.4 mm, is left out, because the lines are asked
that far beside them: on h/2026/4905 0.22 mm of 2.5e-8 m² was there on one hand
of the plan and not on the other):
bounded by the squares to the wall line through the ends of each stretch, or
by the valley with the lower roof where that comes first; no path along the
band joins it beyond a stretch. The planes that take part are those of the
band and, beyond them, each plane that adjoins the one before it just
inside the wall line at equal height (`SURFACE_EPS`) in a hip, over the
step to the lower roof: there the two share a line that goes on out over
the step, so the band goes on to it and the plane beside goes on from it,
the lower of the two over every point (Fable decision 2026-12-22,
OPEN-008: mixed roof 2/21/5432, plan twice 0.240625, area 116.730868,
which withdraws the 0.066987 and 116.412726 of review 67; the wing above
the ridge, h/2026/2927 and an oracle below). The hip's foot may stand past
the wall's end or within the wall: where the plane beside the wall's own
adjoins it behind the wall itself and reaches past the end, it goes on in
front of the wall too, there also the lower of the two over every point and
in the place of the wall's plane (the walls' roof's own surface goes on over
the wall line, wherever the foot stands; Fable decision 2026-12-22, math
review own-core-71, MATH-002: 2/21/5432 with the wall's eave at 4.128 and
4.130 has 116.736169 and 116.736165 m², 0.257135 and 0.257350 twice; the
houses h/2026/7581, 12392 and 223 have 0.22, 0.31 and 1.97125 m² more of
plan roofed twice, the mixed roof 3/21/3503 1.073975). It is the run of
planes that has to reach past the wall's end, not each of them: a plane
beside the wall's own goes on in front of the wall also where it stands
behind the wall's other end only (decided 2026-12-24: mixed roof 3/21/3367,
where it ended on the wall line at a step of up to 0.294 m over
`0.294² / 2 = 0.0432` m² of plan). A run that ends at the wall's end, on a
step, does not reach past it, and the wall's own plane keeps its Front (Fable
decision 2026-12-24, math review own-core-94, GAP-MATH-002: mixed roof
2/21/3581 has 67.742179 m² by hand; with the plane beside in front of the wall,
as on the roof of the eave outline, it would have 66.814535). The definition
decides it only while the wall's own plane has a side on the wall line
(scope, not geometry: beyond that the roof is undecided and the sweep's,
which continues it without a step; math review own-core-75, MATH-001).
Where the plane beside stands
lower, behind an upright step, nothing is shared and the band ends square
at the end of its stretch, in a verge (below, "A lower front that runs
on"); where the lower roof itself comes up to the plane there, the band
ends at its valley with that roof. Two planes may adjoin there in
a valley too: one that starts at an inside corner behind the wall line can
come out on it past the band's end. Carried on as the walls' roof is, the
lower of the two goes on beyond a hip and the higher beyond a valley; but
hips and valleys behind one band meet again over it, and which is taken
first is then not said by the order of the planes on the line. So a band
beside such a valley is not built: the roof is undecided, (b) below (math
review own-core-71, MATH-001; none on 104,000 generated roofs, which put
one bay on a side). A valley on the line beyond where the band has ended does
not touch it: the band is built (h/2026/223, whose east band ends on the
ridge of the wing under it, 1.2 m before that valley: 204.698689 m²; math
review own-core-82, GAP-MATH-002). In depth it ends at that valley, at its own
eave line, or where the lower roof under it ends. What stands behind the band
decides its width; what lies under it does not end it, be it a gable, a
half-hip, an eave wall or a hip between two lower faces (in front of a
gable, and in front of a half-hip or an eave wall, below).
Over the band past the end lie the planes that lie over it in front of the
wall (its own,
and a neighbour's round its other end where that is the lower), each where
it is the lowest of them; the band is joined to its wall as a Front is
(rule 2), across its own wall line past the end where the walls' roof has
its plane just inside. The roof below the band stays under it, roofed
twice, where the band's wall's eave is higher than that roof's wall's by
more than `DRAWN_EPS` (rule 1: a plane lies under the overhang of a higher
eave), and ends at the valley elsewhere. Where the bands of two walls lie over it,
of one plane or two, it ends if it ends under either (P/3/21/1835, whose figure is the
same in every pose since 2026-12-24 but is not a derived one: a plane of it is carried by
no wall of its run, (b) below, and the test oracle differs on 2.14 m² of plan; open, math
review own-core-94, GAP-MATH-001). So a lower roof also stays under
the overhang of a wall whose band a neighbour's plane wraps into: that
overhang's eave is the wall's. The walls' roof's upright step beside such
an end (on the wall line of the wall whose top is lower, beside a notch)
stands only where no band goes on over it; the top of an upright cheek that
nothing lies over is the level lower end of the higher plane, an `Eave`
(`MODEL-010`), and the lower plane's edge at the cheek's foot is a
`WallValley`, cut where the two are level. So is the side of a face of the
walls' roof that ends under a band because its eave is not lower than the
band's (rule 1), inside the walls as outside them: on h/2026/257 the body's
north plane ends 1.48 m under the wing's verge over 5.425 m of plan, 4.625 of
them behind its own wall line (math review own-core-85, MATH-001; until then the
part inside the walls had no line and the house was refused for it). Two pieces outside the walls
that end on one line, one above the other, are closed by the upright of the
step, as inside: the lower piece's sloping side is a `WallValley` as far as
the higher piece's edge runs above it and a verge beyond; the higher side is
a verge (math review own-core-65, GAP-1: a rectangle `10 x 6` whose east
side is two walls in line, planes `14 - x` with an overhang of 0.5 and
`14.5 - x` with one of 1.5, has on the line between them a `WallValley` of
`0.5·√2` and the higher verge of `1.5·√2`). A level bottom edge of a piece
outside the walls is always an `Eave`, for its own reason: water leaves a
plane over its level lower edge, whatever stands beside it (decided
2026-12-21, math review own-core-57, GAP-1: the lower edge of a bay side's
piece in front of a gable, under the end side of the band above it, was
booked as a wall valley). Where a plane ends on its level
line with a plane that goes on beneath it the line is a `Valley`; a side is named by its own plane, whatever lies over
it: the eave of a plane is its eave also where a higher overhang lies over
it (decided 2026-12-21, overhang direct4 D2). A sloping lower side outside
the walls is a `WallValley` as far as a higher plane lies in plan across
it, whether that plane ends on the side's line or goes on over the piece as
well, and a verge beyond. A plane that lies over the piece and ends
straight above the side does not make it one: nothing stands beside the
side (0/3/1466, the side `y = 0` from `x = 10.5` to 11.5 under the wing's
south strip) (Fable decision 2026-12-22, OPEN-008; withdraws the sloping half of
D2, by which 0/31/27 had `0.7·√2` more verge). So the sweep names it, and
DACAD on R1_0787. Not so the verge of a roof in front of a gable, on the
gable's wall line or its eave line along its own Front and the Corner zones
at its two ends: there the roof itself ends, and the side is its verge
under whatever overhang it lies. On the same line further on the gable ends
nothing (math review own-core-71, MATH-003). A side is cut where
another face's edge crosses it, and named by what lies beside it along the
whole of the stretch; a side that goes on straight in one plane is one
line. It is one line also where two pieces of the plan end on it: the free edge
of a carried band over a lower roof is the band's eave and the top of the cheek
it stands on, and counts once (decided 2026-12-25: 0.4 m of it were in the
eave total twice as drawn and once mirrored, 28.833151 m for the 28.433151 by hand,
and 8 of 60,000 generated roofs had up to 1.11 m too much in both).
Outside the walls the roof is defined point by point from the drawn walls
alone. For an eave wall `i` with overhang `v_i > 0` and eave `e_i`, let
`d_i(p)` be the distance of `p` inward of its wall line (negative in front
of it), `s_i(p)` the position along it from its start, and `z_i(p)` its
plane: its profile over `d_i(p) + v_i` from its eave line. The candidates
over `p` are:

- **Front**: `p` in front of wall `i` itself, `0 ≤ s_i ≤ len_i` and
  `-v_i ≤ d_i ≤ 0`, and within the eave lines of its neighbours round outside
  corners. Round an outside corner wider than a right angle the eave line of
  the neighbour `k` with the smaller overhang cuts the end off the strip
  (`d_k ≥ -v_k`), whatever the heights of the two eaves and whether either is a
  gable: the eave outline ends there (`MODEL-002`), and no plane lies beyond an
  eave line. So it is with everything in front of wall `i`, a neighbour's Wrap and
  the faces in front of a gable among them (decided 2026-12-31, ROOF-R1-03: until
  then the strip had its whole length, and a `12 x 8` house at 35 degrees with the
  corner `(12,6)-(10,8)` cut off, overhangs 0.5 and 0.3 at the cut, was refused as
  soon as another wall had a half-hip or an eave 1 cm higher, or, without an
  overhang at the cut, had two triangles of `0.5² / 2` outside its eave outline; with a
  half-hip at 4.5 of 45 degrees it has 138.090, 139.534 and 140.375 m² with
  overhangs of 0, 0.3 and 0.5 at the cut. Of 20,000 random convex houses with cut corners and
  two eave heights 14,678 had been refused, now 173 are, and 18,835 of the
  19,036 in the scope have the lowest of their planes over the eave outline,
  before 2,322). An eave wall raised above the roof, with no plane in it, keeps its
  whole strip when what has no roof is looked for: where a lower eave line cuts it
  the roof is refused as before, from `DRAWN_EPS` on (157 of the 173). Otherwise outside the walls the strip is exactly as long as its
  wall: at an inside corner and at a joint in line it ends at the wall's
  end, whatever the neighbour is, and whether or not the neighbour has a
  side in the eave outline. The band carried past a wall's end (above)
  lies over the walls' roof and, outside the walls, only over that roof's
  pieces in front of a gable or of a wall that stands in the band; at a
  joint in line it is empty, since nothing of the walls' roof lies in front
  of the neighbour.
- **Corner**: round an outside corner of walls `i` and `k`, in front of
  neither and within both eave lines (`-v_i ≤ d_i ≤ 0`, `-v_k ≤ d_k ≤ 0`),
  whether or not `i` or `k` has a side in the eave outline. Round an
  outside corner sharper than a right angle the zone is past both walls'
  ends (`s_i ≥ len_i`, `s_k ≤ 0`) and within both eave lines (`d_i ≥
  -v_i`, `d_k ≥ -v_k`), with no bound "in front of both wall lines", so
  that it covers the eave outline's corner (decided 2026-12-21, overhang
  direct4 D4; not built: such roofs are out of the scope below).
- At an inside corner that is not a right angle, each strip goes on past
  its wall's end to the neighbour's wall line, so that the Fronts cover
  the eave outline's region there (decided 2026-12-21, overhang direct4
  D4; not built: such roofs are out of the scope below).
- Round an outside corner (Front of either wall, and Corner) only the lower
  of the two planes is a candidate: the hip; where the two are not level on
  the wall corner the lower one also lies in front of the neighbour and of the walls of its
  run in line beyond it, as
  `MODEL-002`'s roof of the eave outline has it.

A candidate plane `i` is a surface over `p` if and only if

1. **eave order**: no surface over `p` that is above `z_i(p)` has an eave
   that is not higher than `e_i` by more than `DRAWN_EPS` (a plane lies
   only under the overhang of a higher eave; parallel planes within
   `DRAWN_EPS` of each other are one plane, and where the pieces of two
   walls whose planes are one as drawn lie over each other they are one
   surface, roofed and counted once), and
2. **joined to its wall**: walls in one line whose planes are one plane in
   space (`MODEL-008`'s last paragraph: the same profile over the wall
   line, whatever their overhangs and however they are drawn) are one
   **run**; a single wall is a run of its own. The region of a run is the
   Fronts of its walls and the Corner zones at its ends, each where that
   wall's plane is the candidate (round an outside corner the lower of the
   two). A point `p` of the region is joined if a path in plan leads from
   `p` to the wall line of a wall of the run just inside which that wall
   carries the plane (always on a plate; otherwise the overhang would be
   the lower end of a plane that is not there; the hip clause below can
   join a Front of a run that carries its plane nowhere, and such a roof is
   not decided: undecided, (b)); the path stays in the
   region, and at each of its points rule 1 holds for a candidate plane of
   the run there. The path need not
   follow the fall line: it may go round a corner piece or along the run.
   A stretch of a wall line that carries the plane joins only where it is
   longer than `DRAWN_EPS`; a shorter one is not drawn (decided 2026-12-21,
   overhang R8).
   Two pieces are joined across a side they share at least `BESIDE_EPS`
   long; pieces that touch only in a point, or along less, are not (D9).

Round an outside corner where the planes are not level on the wall corner,
the lower plane's part in front of its neighbour (its **Wrap**: in the
Fronts of the neighbour's run in line beyond the corner, behind its own
wall line, where it is below the neighbour's plane) is a candidate like its Front and Corner and part of its
run's region, joined to its wall through the Corner zone; rules 1 and 2
apply to it as to every other candidate (D8). A wall without overhang has a
Corner zone without width: its Wrap is joined to it across its wall line
beyond the corner, the side that zone shrinks to, so the roof does not jump
as the overhang goes to nothing. Where the Wraps of both ends of a wall
lie over each other in front of it, only the lower of the two planes is a
candidate there, whatever their eaves, as round a corner. A wall's own
plane in its Front that is the lower beside a joined Wrap in front of it is
joined across their level line, the hip continued as `MODEL-002`'s roof has
it, and from there along its run. Where a wall in line with it catches its
plane up behind the wall line (`MODEL-008`), the wall at the corner has a Wrap
no farther behind its line than its plane is the roof there: from that point on
the plane that caught it up goes on in front of the neighbour, as far as it is
behind the neighbour's wall line and where it is below the neighbour's plane,
joined to its wall across that line (decided 2026-12-24, math review
own-core-92, MATH-003; before, a strip of the caught-up plane stood in front of
the neighbour up to 0.34 m over the roof just inside). The plane that ended takes
nothing more there from the neighbour's either, also where it would be the lower
again farther on (P/3/21/187), and over a plane that comes round the neighbour's
other corner the lower of the two is the candidate (3/22/2116). The level upper end of a piece that
nothing goes on from is a `ShedTop` (`MODEL-010`). A band carried past its
wall's end that goes on from a face of the walls' roof of its own plane
(two walls not in line with one plane in space) over the face beside that
face lies over the line between the two: the surface goes on across it in
one plane, so neither that line nor the band's side on it is a line of
the roof (`MODEL-010`), whatever order or hand the walls are drawn in
(review own-core-55, CODE-001).

**In front of a gable** (decided 2026-12-21, direct-gables G1 (a), G2 (b),
G4 scoped out). A gable carries no plane, so it has no candidate of its
own. A gable with an overhang `v` has a Front like any wall (`0 ≤ s ≤ len`,
`-v ≤ d ≤ 0`): every face of the walls' roof with a side on the gable's
wall line longer than `DRAWN_EPS` goes on over it as the same plane,
between the straight continuations of the two lines that bound that side
(a line where the face is level with the face beside it, or the gable's
end). A band carried past a wall's end (above) goes on over these pieces
as over the walls' roof behind them, across the gable's wall line: while it
lies above the piece of the face it lies over inside, down to its own eave
line, and to the gable's eave line where that comes first (its level end
there is an `Eave`); on the gable's wall line where the gable has no
overhang. It is no face of the walls' roof: the gable does not continue it,
so it never passes its own eave line, and the pieces under it are asked by
rule 1 as every other. (Fable decision 2026-12-22, own-core-64 decision 1;
withdraws "the band ends on the gable's wall line" of 2026-12-21,
own-core-57 MATH-001.) Why: the wall under the band cannot decide it, since
the lower roof lies between the two. House and bay at 45 degrees, the
house's south eave 4 and overhang 0.8 (`4.8 + y`), the bay's sides eave 3
and overhang 0.8 (`0.8 + x`), drawn twice: A the bay `[3, 7] x [-0.4, 0]`
with a gable overhang of 0.5, B the bay `[3, 7] x [-0.9, 0]` with a gable
without overhang. Both have the same planes over the same plan; only the
gable's wall under the bay's roof stands elsewhere. In B the band lies over
the walls' roof to its eave line, valley `(3.2, -0.8, 4) (5, 1, 5.8)`;
ending on the gable's wall line in A it lost 0.32 m² of plan and 1.386 m of
valley for a wall it lies above. The roof is continuous in the gable's
overhang `og`: at 0 the band ends on the wall line, and from there it grows
with `og` until its own eave line is reached (0.4 here). A face
whose side there is no longer than
`DRAWN_EPS` is not drawn and has no piece of its own: its neighbours on
the wall line take its width, two of them up to the line where their
planes are level (square at its middle where they are not level within
`DRAWN_EPS` of it), one at the gable's end up to that end; but such a face
at an end of the gable whose plane is that of the eave wall round that
corner goes on into that wall's Corner piece, its neighbour across the
end, so the line where it meets the face beside it goes on as it does
inside (decided 2026-12-21, math review own-core-57, MATH-004: with the
ridge 4.9 mm from the gables' end the strip was left bare and 0.6 m of
ridge booked as 1.2 m of shed top; given to the face beside it, it would
stand up to 9.8 mm above the Corner piece and book shed top and wall
valley instead of the ridge). Round an outside corner of a gable and an
eave wall the eave wall's plane is the candidate in the Corner zone: an
upright wall is never the lower of the two. Rule 1 asks these pieces with
the eave of the wall whose plane they are; rule 2 joins a piece in front of
a gable across the gable's wall line where the walls' roof carries its
plane just inside, and a Corner piece to the pieces beside it. Where the
continued lines of two faces cross inside the Front, or one leaves it
through an end, the roof is not decided here ("the roof in front of a
gable is not decided", G4). A pitch break is kept in the overhang: the same plane
goes on only as far as its segment of the wall's profile, and where that ends in
the Front the next segment goes on from there (`MODEL-006`), so a half-hip has its
eave at `H` also where its break lies in its overhang (`MODEL-007`; decided
2026-12-31, WALL-R1-01 and -02: until then a house `10 x 8` at 40 degrees with a
half-hip at 5.0 of 30 degrees and a break at 5.25 to 55 in an overhang of 0.44
had its eave at 4.632 and 130.211 m² for 129.125 by hand). Where the two lines
that bound the faces of one wall (two hips, not a hip and the wall's own break line)
meet on the gable's eave line, within the tolerance of one place (`POINT_EPS`, 16
of it), they count as lines that cross, in every pose; and where the line that bounds
the first or the last face runs in from the gable's end, the plane beyond it has
no side on the wall line and nothing here says how far it goes (but for a half-hip
carried past that end, below). In both the roof
is not decided here either, and the sweep's stands, given whole as below (decided
2026-12-31, WALL-R1-04: a house moved by whole metres had 54.334 or 54.234 m² for
54.327 by hand, and an L of `12 x 8` with a wing of `8 x 12` the triangle `0.5²/2`
of its gable's overhang without a face). No part of the plan inside the eave
outline is left without a face unnamed. A face that ends on the wall line of the eave wall
round the gable's end goes on to the Front's own end, square to the gable, not
along that wall line: where the corner is no right angle the line would cut a
triangle off the overhang that no other plane roofs (until 2026-12-27, R3-WALL-04:
beside the last wall of an arc 5.08 by 0.5 m of a 12 x 8 m house with a half-hip,
150.84 m² for 152.50 by hand). The outer side of a piece on the gable's eave
line is a verge (left, right or oblique by `MODEL-010`), and the walls'
roof's verge on the gable's wall line is no line where the plane goes on
from it. A gable without overhang has no Front: the verge of the walls'
roof on its wall line is the verge, and the end side of the Front of the
eave wall beside it continues that verge. A gable with a half-hip
(`MODEL-007`) stands upright on its eave line to the half-hip's height
`H`: outside the walls it is an eave wall with eave `H` and its overhang,
the neighbours' planes wrap into its Front where they are lower (their
side on its eave line below `H` is a verge), and its own level lower end
is its eave (decided 2026-12-21, direct-gables G3, H2). Its Front is roofed
as a gable's, by the faces
the walls' roof has on its wall line, going on between their continued
lines, its own plane among them (Fable decision 2026-12-22, OPEN-008): a
half-hip is a gable cut off by a plane, so its roof is the gable's where
the plane does not reach. A half-hip whose plane lies above the walls'
roof all along its wall line, but not all over its Front (its height
within one overhang below the top of the walls' roof there, so its
triangle lies wholly in its overhang), is the lowest of the planes there
too (Fable decision 2026-12-22, OPEN-008; until then undecided, math review
own-core-57, MATH-003). So the roof is continuous in `H`: at the ridge the
triangle has shrunk to nothing, and one overhang below it its tip reaches
the wall line. The house `10 x 6`, eaves 3, overhang 0.5, ridge 6.5, has
`77·√2` of roof at every `H`, and with `h = 6.5 - H` a ridge of `11 - 2h`
and hips of `4h·√3`. Two gables round
one outside corner, a gable without a half-hip at an inside corner and one in
line with another wall (whose pieces would go on past its end over the walls'
roof beside it, G2) are not built yet (direct-gables step 5).

A gable without a half-hip at an inside corner stands on its wall line inside the
walls too, and rule 1 says what that means for the wall beside it (derived
2026-12-23, math review own-core-85, GAP-MATH-002). The planes over the gable
have their verge on its eave line. Where their eave is higher than that wall's by
more than `DRAWN_EPS`, the wall's plane runs under the verge to the gable's wall:
on h/2026/257 with the wall `y = 9.25` at 5.55 instead of 5.95 over 6.005842 of
plan, 4.804674 m² of it twice, `301.782404` m². Where the eaves are level, as on
all 34 of the 20,000 generated houses that have such a corner and two eave
heights, nothing lies under the verge: the wall's plane ends on the gable's eave
line, with a wall valley there, and the roof is the one a gable upright on its
eave line gives (h/2026/257, 1548 and 2616: wall valleys of 5.425 / cos 19, 4.7 /
cos 38 and 4.6 / cos 50, each beside a face with the same eave). The sweeps build
both. So it is, inside the walls as in the overhang, where that wall has no
overhang and the gable is set back behind the wall beyond it by no more than the
gable's: its eave line reaches that wall's line (decided 2026-12-31, ROOF-R1-01). A
house of `12 x 14` m, every wall 30 degrees from 3.0 without an overhang, the
northern 6 m of its west side a gable 0.5 m further back with an overhang of 0.5,
has 193.990 m², 46 m of eaves, `6 / cos 30°` of verge and 6 m of shed top; with the
north wall at 50 degrees 207.978 m² and its highest point at `3 + 12 tan 30°` =
9.928. Until then the roof inside the walls was the one of the gable on its wall
line, with a ridge at 6.464, and only the strip of the overhang had the other's,
202.101 m² with a piece of roof 3.5 m above the house.
Open: where the eave of the wall between is not level with the planes over the gable
the two sweeps still give one roof inside the walls and another in the overhang
(in that house 202.445 m² with that eave at 2.8 and 202.101 at 3.5); and where
the gable is set back by more than its overhang from a wall without one, the plane
of the wall between still runs under the verge to the gable's wall.

So does a lower roof between two walls of one gable whose end plane comes to the
gable's eave line before its own ridge closes, but not to the gable's wall (decided
2026-12-31, ROOF-R1-02). The gable stands on its wall line inside the walls, and
the lower roof is whole up to it, under the verge; over it the planes over the
gable go out to the gable's eave line. In the sweep on the eave lines the end
plane is upright from that line on, as the gable is, and does not go on over it
(`MODEL-008`). A house of `10 x 8` m with its eaves at 4.0 and its gables' overhang
0.5, in front of one of them a wing of `5 x 2.6` m with a hipped end and its
eaves at 3.0, everything else 35 degrees and 0.5, has `(99 + 18.6) / cos 35°` =
143.563 m², 30.20 m of eaves and 9.10 m of ridge. Until then the end plane lay as a
band across the whole gable in its overhang only, with an eave of 38.06 m
together and 143.368 m². Where the end plane comes to the gable's wall too, it goes
on over the gable inside the walls as in the overhang, one roof, as it does where
the eaves are level (`MODEL-008`).
Open: beside a lower roof that runs on past the gable's end, flush with the side of
the house, the end plane still goes on over the gable in its overhang only (that
house with the wing `4 x 2.1` m in its corner has 35.13 m of eaves for 27.70).

**A half-hip at an inside corner** (Fable decision 2026-12-23, math review
own-core-83, GAP-MATH-002). There too the half-hip is an eave wall with eave
`H`, whatever the two pitches are: the plane with the lower eave runs under
the other's overhang to the wall, and the higher one's overhang goes on over
the lower roof to the valley with it, plan roofed twice. The bay of h/2026/18685
(66 degrees from 6.75, overhang 0.85) has its overhang over the wing's south
plane, 55 degrees from 4.2: 2.085835 of plan twice, `373.345396` m² where the
gable upright on its eave line gave `369.708854`. Inside, the gable stands on
its wall line as every wall of the walls' roof. With an overhang the corner is
a right angle, and `H` and the neighbour's eave are apart by more than
`DRAWN_EPS`. Gate: of 20,000 houses 20 have more area (0.33 to 3.64 m², and
4.43 on h/2026/8574) and 2 more are built (h/2026/3608, 14435), no plate or
mixed roof and no captured one changes. On 2 of the 20 (h/2026/8574, 12572) the
roof inside the walls is another too: the plane beside the gable is passed there
by the next one at the gable's line, which stands further in. On 12572 that
moves the upright step between the two (`MODEL-008`) by 0.35 m; on 8574 the
half-hip's plane is over the wall line 4.9 cm after the next plane has passed (a
step), over the eave line before (a break). So it is also where the half-hip's plane comes to
its wall line nowhere and lies wholly in its overhang (decided 2026-12-31,
GABLE-R1-01), if it is the roof at the gable's end there, on the square to the wall
through that end: over the band are then the faces on the gable's wall line beside its
own plane, each where it is the lowest; where the hip that bounds them runs in from
that end, the plane beyond it is the one the band goes on to past the end, so the roof
in front of the gable is decided there; and what is in front of the gable lies in an
overhang with the eave `H`, so a lower eave runs under it to the wall. An L at 40
degrees from 3.0, `12 x 9` with a wing of `8 x 11`, a half-hip at 9.8 of 45 degrees in
the wing's east wall and overhangs of 0.5 has 302.067 m², and with 0.30 and 0.35 in
front of the half-hip 297.982 and 299.004; until then the overhang over the lower roof
was lost from 0.33 on without a word (297.12 at 0.35), and with the house 8 m deep the
roof was refused (296.845). Where the planes beside come between the half-hip's and
the end, the end is a gable's, and nothing more goes on over the lower roof than
over a gable. Of 20,000 generated houses 179 more have a roof, 221 another area (211
of them more) and 10 none any more, whose second roof was short; none has a piece of its
overhang bare. Open: where the wall line meets a hip inside the gable's own length
(that L less than 8 m deep) the roof is refused as before. 9 of 32 such houses still
have the sweeps' roof, 0.21 to
3.16 m² below this one (`OPEN-008`).

Rules 1 and 2 refer to each other: rule 1 asks for the surfaces over `p`,
which rules 1 and 2 decide. The roof outside the walls is the fixpoint of
the two rules: a set `E` of pieces, each a candidate plane over a region,
such that `E` is exactly what rules 1 and 2 keep when the surfaces over
every point are those of `E`. Let `T(E)` be what the two rules keep when
asked of `E`. `T` takes less where `E` holds more, so from `E_0 = {}` the
rounds `E_(k+1) = T(E_k)` give a rising sequence `E_0, E_2, E_4, …` and a
falling one `E_1, E_3, …`, whose limits are the least and the greatest
fixpoint of what can be a fixpoint at all. Where the two are one, that is
the roof. Where they differ the roof is not decided and is refused by name
("the roof outside the walls is not decided"), never one of the two chosen.
The rounds and the pieces are bounded by the work bound of the calculation
(`MODEL-014`, `work`); a roof that would need more is refused by name, not
looped (D7).

**Undecided** (decided 2026-12-21, overhang direct4 D3, math review
own-core-54). The definition does not decide, and its construction refuses
the roof by name (`roof()` then gives the sweep's result, scope, below),
where

- (a) rule 2 drops a part of a wall's declared overhang, its Front or
  Corner zone, in which rule 1 keeps that wall's plane ("the roof outside
  the walls leaves a piece of an overhang without roof"): the overhang
  would have no roof there without a notice, and the roof would jump
  where the dropped part comes to share a side with what is joined
  (4/1/265: 2.5 m² of overhang without roof; 2 mm more on one wall,
  3.23 m² more roof); or
- (b) a plane is roof outside the walls that the walls of its run carry
  on no stretch of their wall lines longer than `DRAWN_EPS`, or a plane in
  front of a neighbour's run round an outside corner ends on the line
  square to that run at its end, with a surface beyond that line not
  level with it there: an upright step in the overhang ("the roof outside
  the walls has a plane its walls do not carry"; 2/21/1977, 2/23/5186,
  2/22/3331).

How such a roof is built is not decided; a notice for an overhang left
without roof (`MODEL-024`) and one continuous rule for a plane that ends
square under or beside another are open.

**A bay under the overhang beside it** (math review own-core-57, GAP-2;
fixed 2026-12-22). A gable-fronted bay wholly under the overhang of the
higher eave beside it has its own roof there, by rule 1. The house `[0, 10]
x [0, 6]` at 45 degrees, south walls eave 4 and overhang 0.8, north eave 4
and 0.5, gables east and west 0.3; the bay `[3, 7] x [-0.4, 0]` with sides
at eave 1 and overhang 0.8 and a gable front with overhang 0.3: the bay's
faces lie over `[2.2, 7.8] x [-0.7, 0]`, 3.92 of plan, all under the
house's band, which goes over the whole bay to the gable's eave line. Area
`80.9·√2 = 114.409877`, WallValley `5.6·√2`. The sweep builds no roof over
the bay's own walls (110.269060).

**An overhang whose own plane is no roof** (Fable decision 2026-12-22,
OPEN-008; math reviews own-core-75, GAP-MATH-001, and own-core-82). An eave
wall with an overhang may stand above the roof: the walls' roof carries the
plane of its run on no stretch of their wall lines longer than `DRAWN_EPS`,
so the wall's top is above every plane that stands behind its line, and its
plane is no face of that roof elsewhere either (one that a wall in its line
carries is that wall's). Where one of the planes behind its line rises to it,
that plane gone on with would cross the wall, and the rule below holds. Where
all of them pass along it nothing crosses it, and its own plane is roof
beside them as long as it is the lower one somewhere over its strip (a steep
half-hip whose hip lies wholly in the overhang): that is an ordinary overhang,
of a plane no wall line carries (undecided, (b)), and the rule below holds only
once the plane is nowhere lower.

By that rule the wall's own plane is no roof outside the walls either, not in
its strip nor round its corners, and its strip is roofed by the planes behind
its wall line alone, each going on in front of its own stretch of the wall
line, bounded by the squares to the wall line through the stretch's ends, down
to the wall's eave line:

- a plane that passes along the wall (level across its wall line, or falling
  away beyond it) goes on; where two of them adjoin in a hip the lower is
  the roof over every point;
- a plane that rises towards the wall ends on it (`ShedTop`), because beyond
  the wall it would end in a free top edge; in front of its stretch the wall
  has no overhang and is named (`MODEL-024`).

A stretch no longer than `DRAWN_EPS` is not drawn, here as in front of a gable,
and nothing goes on from it (written down 2026-12-25 from what the core does and
confirmed by the orchestrator as the rule for now). So the roof steps where a
neighbour's plane comes to stand at the wall over that length beside a plane that
rises to it, for its Corner piece goes on with it: a neighbour of 52.97 degrees
with an overhang of 0.453 m, 3.30 mm of it at a wall with an overhang of 0.377 m,
has `0.4568 · 0.3769 / cos 52.97° = 0.2858` m² more once the job is drawn 1.52
times as large.
Where a plane narrows to nothing in front of a gable, the two beside it meet where
it ended and go on from there straight out from the gable, in a step where their
heights there differ and level where not (decided
2026-12-25: until then as the first of its two edges along the gable had it, and
a house of 46.613991 m² by hand was refused mirrored).
Open: a roof the bound by a wall's own plane refuses (below) has an answer by the
definition where the walls are convex, which the core does not build: the lowest of
all the walls' planes over the eave outline. It has 24.860822 and 20.684601 m² for the two
houses of `a_roof_above_a_walls_own_plane_is_refused_wherever_along_the_wall` and 334.287057 and
175.503964 for two of the 60,000 generated roofs (`any` 2142 and 12010); without
the refused wall's plane they had 25.694124, 20.979055, 335.29271 and 182.71780. To
decide: build it instead of refusing, with these four as its oracles (math review
own-core-105, GAP-MATH-002).
Open: the hint `plane_over_wall` still names the south wall between the two gables of
the house with two recesses (`MODEL-027`), `[0, 6]` with 1.039 m, though its face lies
6 m west of the sixth wall: it is measured square to the wall only.
Open: so short a stretch decides more than itself. 5.95 mm of a plane at a wall
decide 1.6162 m² (the second house of
`a_plane_goes_on_over_a_raised_wall_from_five_millimetres_on`, 5 mm at the scale
0.840; math review own-core-104, GAP-MATH-001).

The pieces lie in the wall's overhang: rule 1 asks what lies under them with
its eave. The neighbour round an outside corner of the wall has its Corner
zone there, all of it, where its plane is the one that passes along the wall
up to that corner; where no plane goes on there, the neighbour's strip ends
square at the corner, as beside a wall without an overhang. Undecided, (b),
where two of the planes adjoin in a valley, or where another plane than the
neighbour's comes to the outside corner. Where the roof with these pieces is
not one outline, the strip is left out whole and the wall named.

A band carried past the wall's end (above) is of the planes that pass along
its line; one that rises to the line there is not carried, though no wall
stands there, and no wall is named for it, since the wall's own strip is
roofed (h/2026/13330 with its bay's east wall raised: 1.194 m² less). It lies
over all of the lower roof there, that roof's pieces in front of this wall
among them. Past the end of any wall, where one plane is the roof on both sides
of the wall line, nothing is carried out from it: the band ends there and does
not hang over another plane beyond a hip of its own (h/2026/1533 with the back
of its notch raised: not over the triangle `0.775² / 2 = 0.3003` of plan;
decided 2026-12-23, math review own-core-82, MATH-002). Nor does it go on beyond
the eave line of a plane that goes on from it behind the wall line in a hip:
where that plane, continued below its eave, would be the lower, no roof lies
(P/3/22/4810: 0.1235 m² of plan hung there up to 0.86 m over everything else;
decided 2026-12-24, 120.663306 m² by hand for 120.805916). What stands behind the
line is asked of the planes, not of the pieces a face is cut into (h/2026/17743
with one north wall raised to 6.75: `(188.14 + 6.847963)/cos 33° = 232.496490`
m² in every pose; until 2026-12-23 232.520337 as drawn and 232.496490
mirrored). The piece of a passing
plane is a canopy on the outer face of the wall: it may end square in a free
top edge beside the stretch of a rising plane (`ShedTop`), and no line is
given where the plane meets the wall that stands through it.

So the strip does not depend on how high above the roof the wall's eave is.
Where a plane rises to the wall the rule starts at the eave height at which
the wall's top (its plane on its wall line) passes the highest plane on that
line. Below it the wall's own plane is a face and its strip an ordinary one,
and there the roof steps, a consequence of the decision that a rising plane
ends on the wall. Where every plane passes along the wall the roof is
continuous there. Three worked examples. The L `(0,0) (10,0) (10,4) (4,4)
(4,10) (0,10)`, every wall 30 degrees, eave 3 and overhang 0.5, but the inner
wall `y = 4` at eave `e`: its top is `e + 0.5t`, the south plane on its line
`3 + 4.5t`, so the rule starts at `e = 3 + 4t = 5.3094`. Below, the whole
strip and the west plane's band are roof, `86.25/cos 30° = 99.592921` m².
Above, the south plane rises to that wall on `x` 4 to 6 and the east plane
passes along it from 6: `[6, 10.5] x [4, 4.5]` is roof, 2.25 of plan, in all
`84.25/cos 30° = 97.283520` m². The step is `2/cos 30° = 2.309401` m². Until
2026-12-23 the strip was left out whole at 6.5 (94.685444) and from an eave of
6.75 roofed whole by the east plane, up to 1.15 m above the top of the south
plane and without a notice (98.438221). The mixed roof 2/21/5432 with the wall
`(10,0)-(10,1)` at any eave above `6 - yn = 5.091276`: both planes behind it
pass along it, one of them going on past its end over the wing, plan twice
0.274519, area 116.631665, the limit of the roof as the eave comes up to that
height; it was 115.260171, and 116.270171 from an eave of 5.25. A pent roof
drawn with a high eave wall on its top side is such a roof too: its one plane
rises to that wall, so its top overhang is left out and the wall named; drawn
with a gable there it has it.

Outside the scope below the sweep still leaves the whole strip out and names
the wall.

**In front of a half-hip or an eave wall** (Fable decision 2026-12-22, math
review own-core-65, MATH-001; withdraws "the band ends on that wall's
line"). The band of a higher eave lies over the lower roof, every face of
it and its pieces outside the walls, while it is above it; it ends at the
valley where it meets that roof, at its own eave line, or where that roof
ends. So a half-hip or an eave wall as the lower wing's front does not end
the band on its wall line either. Why: as in front of a gable, the wall
stands under the lower roof and cannot decide what lies above that roof, and
the roof is continuous in the front's overhang `og` only so. On the gable
bay above (`[3, 7] x [-0.4, 0]`) with the bay's gable a half-hip at 4.6 the
half-hip's plane `5 + og + y` is above the house's `4.8 + y` everywhere, so
the band lies over the bay's sides alone and the figures of area are the
gable's: plan `77.06` at `og` 0, `78.38` at 0.2, `79.5599` at 0.39, `79.62`
at 0.4, `81.86` at 0.8. Where the front's plane lies below the band
everywhere (the bay hipped, its front eave 3 with an overhang `of < 1.4`:
`3.4 + of + y < 4.8 + y`) it comes in over its own wall and reaches `y = 0`
at `3.4 + of`, where the south walls on both sides still stand (to 4.8): it
ends there in a wall front `4.8 - 2·of` long and the house's plane runs
whole behind the bay (below, "the higher building lies behind it"). So the
band crosses the whole bay, joined to that plane, without a `ShedTop`: with
`of = 0.5` plan `82.42`, with `of = 1` `85.22`, `4.48` of it twice
(Fable decision 2026-12-22, review 67 round 2). In the walls' roof every
eave wall stands on its wall line, also one with an overhang; until then the
construction let only walls without an overhang and walls that stand back
end such a plane, and the front ran on through the house.

**A lower front that runs on** (Fable decision 2026-12-22, review 67). Where
the lower roof goes on past the band's end without coming back to the band's
wall line, the same rule bounds the band. The house `(0,0) (3,0) (3,-0.4)
(10,-0.4) (10,6) (0,6)` at 45 degrees, south eave 4 and overhang 0.8, the
side `x = 3` eave 3 and 0.8, the front `y = -0.4` eave 3 and 0.5, north eave
4 and 0.5, gables 0.3: the south plane stands behind `y = 0` only to `x =
3.1`, so the band is 0.1 wide, plan `78.91`, `0.72` of it twice, no
`ShedTop`. The front's plane beside the south plane behind `y =
0` stands 0.9 below it, so the band ends square there, in a verge
`3.65·√2` long with the south plane's side behind it. The sweep ends it on
the hip of the first face, `78.59`.

**A recess closed over a lower roof** (decided 2026-12-23, own core, R2).
`MODEL-002` closes a recess between two sides whose eaves are at one height
(within `DRAWN_EPS`). Where one side's eave is higher by more than that, the
recess is open below that eave: the lower side's plane, and the back's
beside it, run in under the higher overhang to the higher wall as at an
inside corner. The higher overhang is there from its eave up as everywhere,
also where it is wider than the recess and reaches over the wall line of the
lower side: a Front, Corner zone or Wrap that reaches over a wall line into
the building is a candidate there too, over the walls' roof, where its plane
is above that roof; what is below it is inside the building. Where the
overhangs of two walls in one line with one plane meet over a lower roof,
they are one surface, within which no line runs. A line on which the lower
plane is level with it is that plane's hip outside the walls, though the
surface goes on across it, and inside them no line, as under a carried band
(above). It ends at the
valley where the two are level, at its own eave line, or where rule 1 or 2
ends it, and is joined to its wall through its pieces outside the walls. Both
surfaces are roof, plan roofed twice, where its eave is higher than the lower
roof's. Two arms of a house at 45 degrees with overhangs of 1 and a recess
`[5, 9] x [4, 4.6]` between them, eaves 3 south and 4 north of it: the higher
overhang ends in the valley `y = 3.8` over the lower arm, 4.86 of plan roofed
twice, `135.06·√2` (oracle below).

The roof is therefore not continuous in the height of an eave where two eaves
stop being level: up to `DRAWN_EPS` neither side of the recess has a plane,
above it the lower plane is there under the higher one, over the whole recess.
The two arms above with the upper eaves `3 + d` give `184.130606` up to `d =
5 mm` and `186.429136` at 5.1 mm, 1.6253 of plan roofed twice (`1.61 + 3·d +
d²/4`); from there on the roof is continuous. That is a consequence of the
decision, of the kind every inside corner of two eaves has.

A recess that `MODEL-002` does close, between level eaves, has no wall with
an eave, whatever the eave of its back: nothing lower runs in under its sides
at the back's corners, and its sides do not stand back for it. The roof is
that of the walls with the recess filled to its mouth, the line square to its
sides at the end of the shorter; the wall beyond that end goes on along it to
the other side. That holds where the filled walls have the eave outline of the
drawn ones: the wall beyond the shorter side is square to the sides or, at a
notch of level sides, is one wall with the wall beyond the other, and the
longer side goes on past the mouth, with the overhang of the wall round its
end, at least as far as the overhang of the wall that goes on. Where it does
not, that wall's eave comes round the corner in front of the longer side's end
and the recess is not filled (h/2026/283 and 522 have such a corner and are
built so by the sweeps, h/2026/8547 and 9908 are refused).

The definition decides both kinds, not which construction gives a roof first
(decided 2026-12-23, math review own-core-81, MATH-001). The direct
construction builds the first where nothing else puts the roof out of the
scope below and every overhang that comes to another wall or its strip closes
by more than `DRAWN_EPS` between eaves apart by more than that (a gable's
eaves are those of the planes over it); an overhang that goes on round a
corner in front of a wall in its own line closes nothing. Where it refuses the
roof (it leaves a piece of an overhang without roof, a plane its walls do not
carry), the sweeps' roof is given only if the definition's, built all the same,
has the same figures: the area, the plan roofed twice (`AREA_EPS`) and the
length of the lines of every kind (`FIGURE_EPS`); otherwise the roof is refused
by name. The area alone does not tell: at one pitch it is the plan's whatever
planes lie over it, so a recess roofed over has the area of the open one (plate
4/9/2118: valleys 6.06 for 10.39, eaves 33 for 35.5).
Filled walls are built the same way: where they still close a recess over a
lower roof as above, their refusal then being the answer; by the direct
construction in its scope, and where it refuses them there by the sweeps, held
to the same reading as those of the drawn walls (no piece of an overhang left
without roof); by the sweeps with one eave height, and by them out
of the scope only where the definition's roof has the same figures. The filled
walls are asked before the drawn ones are given up to the sweeps: the sweeps of
the drawn walls lay one band into the recess and lose the roof under it
(H/2026/19222, 241.16 m² for 245.57). Where one of
these three refuses the filled walls by name, the drawn walls keep the sweeps'
result. No roof stands in for a calculation that failed (an internal
contradiction, cover against outline, no one outline, a bound on pieces or a
budget used up): that failure is the answer. Nor does the definition's refusal
stand in for sweeps that failed so when they were asked beside it: an internal
contradiction, a number not finite or a budget used up is named as it is.

Gate against the roofs before both (0c6c140c), the half-hips at inside corners
(above) among them. Of 20,000 houses 61 more are built (refused 115 before, 54
now, 0.27 %), none is newly refused, and 115 have another area, 106 more and 9
less: median 1.54 m², from -2.78 (h/2026/2193) to +8.07 m² (h/2026/1575, 2.1
%); 81 of them close over a lower roof, 14 between level eaves, where the
sweeps left out the band of a higher overhang beside the recess (0.07 to 1.33
m²) or a bare step (h/2026/9845, 0.05 m²), and 20 have a half-hip at an inside
corner. Of 54,000 plates 1,272 more are built, 992 are newly refused (the
definition has other figures than the sweeps, 29 of them lines only), 3,016
have another area (median 1.06 m², largest 13.07) and 113 other lines only. Of
30,000 mixed roofs one more is built, no other changed. Every roof newly built
or changed (4,577) is the same in eight poses.

**Scope** (overhang-build). The direct construction builds this definition,
with the walls' roof inside, for roofs on which every wall is an eave wall
with length or a gable, with or without a half-hip, whose two ends are
corners with eave walls (decided 2026-12-21, H2), outside ones or, with a
half-hip, also inside ones, every
profile segment rises and its overhang lies on its profile, no wall yields
or is drawn without length, there is more than one eave height among the
eave walls (eaves apart by more than `DRAWN_EPS`), no overhang reaches a wall or a facing eave line or the
strip of a wall facing it (`MODEL-002`'s closure and every touch, within
`DRAWN_EPS`, asked of the one overhang against the other as drawn; until
2026-12-25 both were looked at that much longer or shorter, 1 cm in all, and a
recess whose overhangs pass each other by 9.6 mm had 23.759760 m² for the
24.514404 by hand), and every
inside corner and joint in line is of the first kind above (eaves apart by
more than `DRAWN_EPS`, or planes at one height over the corner), whatever the
two pitches are (decided 2026-12-23 and 24, math review own-core-85:
`MODEL-008` asks its question on the wall lines, at the heights the walls end at, not on the
eave lines; until then two pitches were out of the scope and the sweep's, which
asks on the eave lines: on mixed roof 3/23/3468 the plane of a wall 2.25 m long
took over the 5 m of the wall in line with it because their overhangs of 1 and
1.5 m bring both eave lines to `x = 11`), no outside corner is
sharper than a right angle, and every inside corner with an overhang is a
right angle (both scoped out 2026-12-21, overhang direct3: the Corner zone
and the strips at such corners above are decided, D4, but not built). Other
gables, walls without length, leaning walls, priority,
courtyards, overhangs that touch or close another recess than the two above,
and the joints of the second kind above keep the construction of the paragraphs below until their own rule is
built (D2, D3). In this scope `roof()` builds the roof from the
definition wherever the definition decides it (Fable decision 2026-12-22,
OPEN-008; until then only where the construction of the paragraphs below
refused it for its geometry outside the walls, and for a bay without its
bands). Everywhere outside the scope, but for the recesses above,
the result is that construction's, roof or refusal. In the scope it is that construction's
only for two classes of failure of the definition's: where it leaves the
roof undecided (above: a piece of an overhang left without roof, a plane
the walls do not carry, a crossing in front of a gable, more than one
fixpoint), and where the roof it builds fails its own check (cover against
outline, or no one outline). In both the sweep's roof is given only whole:
where a piece of a declared overhang straight in front of a wall, wider than
`DRAWN_EPS`, lies under none of its faces and the roof does not name that
wall as taken without its overhang (as `MODEL-024` counts it: not what lies
beyond the eave line of a neighbour round an outside corner wider than a
right angle, where the eave outline ends), the roof is refused by name ("the roof
outside the walls leaves a piece of an overhang without roof"; decided
2026-12-23, OPEN-008: until then such a roof was given short). The back of a
recess that the overhangs of its sides close has no eave (`MODEL-002`) and is
not missed. A second measure tells whether one of two roofs over each other is
missing (decided 2026-12-23, OPEN-008). The definition's roof is built all the
same, and each of its faces looked for on the sweep's: where a piece wider than
`DRAWN_EPS` has no face of its plane on the sweep's roof and fewer roofs lie over
each other there, the sweep's roof lacks a roof: one of two where it has another
over the place, and none at all where the place is bare. (A bare place is the first
measure's: such a roof is not refused for it, but given with its wall named unless the
definition's has all of its faces, as on P/0/1/63; the plate P/0/1/2944 leaves the strip `[8, 9] x
[1.5, 2.3]` of a raised wall bare and names the wall, 98.005000 m²; until
2026-12-24 it was refused for a second roof, math review own-core-91, MATH-001.) Each piece is asked by itself,
for what the sweep has too much in one place does not make up for a roof missing
in another (math review own-core-88, MATH-001: until then the plan roofed twice
of the two was compared as a whole, and plate 4/9/1453 was given without 2 m² of
the lower plane under an overhang, as the sweep has 2.25 m² too much elsewhere).
The definition's is then
the answer if it leaves no piece of a declared overhang without roof and one of two
holds. Either one of two roofs is missing and only a piece of an overhang that rule 2
drops leaves the definition undecided: it decides over the sweeps, and what the sweep has more is no roof (decided
2026-12-24; plate 4/9/1453 is `(138.5375 + 6.14375)·√2 = 204.610186` m², refused
until then). Or it has every face of the sweep's, each piece wider than
`DRAWN_EPS`, for the two then agree wherever the definition leaves the roof
undecided and only the missing roof tells them apart. The second is asked where a
plane is roof that its walls do not carry and where two lines cross in front of a
gable: there what the definition has more or less than the sweep may be the very
piece it cannot decide. The measure of a piece is its width, not its area: the
widest circle that fits in what is missing of one plane, taken together and not
piece by piece, for how a plan falls into pieces depends on where the outline starts
and on its hand (`MODEL-012`; decided 2026-12-24, math review own-core-94, MATH-003:
on plate 1/9/5622 three strips 1 cm wide under an overhang of 1 cm fell into
pieces 5 mm wide on the mirrored plan, and were not missed there: 101.487501 m² for
101.331937). On
h/2026/13495 the sweep leaves out the wing's plane
under the overhang of the house, 0.261419 m² of plan (oracle below). Otherwise
neither roof is shown right and the roof is refused by name ("one of two roofs
over each other is missing where an overhang lies over a lower roof"), as
h/2026/1914 is, whose wing's overhang the sweep leaves out over `0.4 x 0.4` of the
house's lower roof. Nowhere else is the definition's tentative figure given
(`OPEN-008` lists where the two differ). Where the definition's roof fails its
own check, its figures are nothing to compare with, but its pieces are: the
definition is laid outside the walls round the sweep's own faces inside them (the
lowest where some lie over each other), what hangs from a wall line on which the
sweep's roof has no face of its plane left out, and the sweep's roof is refused by
the same name where it lacks one of two roofs over each other outside the walls or
straight in front of one (math review own-core-88, GAP-MATH-001: until then such a
roof was given short in silence, a house with a raised notch and a bay without
0.4 m² of plan). Otherwise it is given where
it passes its own checks (the two hipped wings turned by 1.6 degrees and
drawn to the centimetre, `MODEL-012`; none of the 104,000 generated roofs);
where both fail, the sweep's refusal is the answer, but for an internal
contradiction of it, which never takes the place of the name the definition's
refusal has. Where the comparison itself breaks off (the bound on pieces, a
budget used up, an internal contradiction of the definition's roof built all
the same) that is the answer, by its own name, and not the refusal by which the
sweep was asked. Every
other failure of the definition's (its bound on pieces and rounds, a refusal
of the walls' roof, that of its own check included, a budget used up, a
number not finite, an internal contradiction) is named and that construction
is not asked. The bound of the calculation (`MODEL-014`, `work`) runs over
both constructions together. On 104,000 generated roofs the definition fails
only by leaving a roof undecided (math review own-core-71, MATH-005).

Gate of that switch against 02ea7375. House-like roofs (20,000): 456 have
another area, 444 more and 12 less (median 0.25 m², largest 5.25), 43
other lines only, 2 refused are built (h/2026/9727 and 15667), none built
is refused; 115 stay refused (0.575 %, before 0.585 %), all of them out of
the scope. Plates (54,000): 10,305 have another area, 6,711 more and 3,594
less (median 0.28 m², largest 8.53), 2,948 other lines only; the 6,291
refused are the same. Mixed roofs (30,000): 2 have more area (0.32 and
1.32), 2 other lines. On the plates the ridges, hips and valleys of the
roof without overhangs come out right on 37,670 instead of 37,240 of the
39,666 with open notches, wrong on 849 instead of 1,279, refused on the
same 1,147; none went from right to wrong. Every house-like and mixed roof
that changed, and a sample of 527 plates, is the same in eight poses and
agrees with the test oracle outside the walls. Of the captured roofs one
moved, R2_0836 (`OPEN-008`).
On the roofs of the scope that both constructions build the definition and
the sweep now give the same roof on 3,789 of 4,313 houses (497 other area,
27 other lines), 21,881 of 33,154 plates (10,305 and 968) and 181 of 184
mixed roofs. What the area differs by on the plates: a lower or an upper
piece the sweep leaves out where two lie over each other (5,606 plates), a
piece it keeps that rule 1 takes away (3,675), overhang it leaves without
roof (2,531), another plane over the same plan (1,541), the walls' roof
itself (357), and strips under 0.02 m² (755); a plate can have several.

The surfaces over `p` are all such planes; plan roofed twice is where there
are two or more. Nothing else is roof outside the walls: no plane in front
of a wall without overhang, none past a wall's end other than round an
outside corner (and the band carried over a lower roof and that roof's
pieces outside the walls), none beyond an eave line. Every boundary is a wall line, an
eave line, a wall's end or a line where two planes are level, and no
order, start wall or hand enters. The roof moves continuously with every
drawn length but at `DRAWN_EPS`, at `MODEL-002`'s closure and where rule
2 drops or joins a piece through a neck that becomes a side, or a plane
ends square beside another that is not level with it: those roofs are the
undecided ones above (a, b). It jumps in one more way (math review
own-core-71): `roof()` has two constructions, so where a building passes
from decided to undecided or out of the scope, also by an eave that comes
within `DRAWN_EPS` of another, it jumps by the whole difference of the two
(on the generated roofs up to 8.53 m² on a plate and 5.25 on a house).
Rule 1 cannot be weakened to "what comes in under an edge stays": a plane
that enters another's zone just above its edge crosses it a little further
on and must end there, so if it stayed where it enters just below, the
piece would jump at level entry. "Only what comes in under the edge of an
overhang lies under it" is therefore no cut of its own: what it removed
that is roof, rule 1 keeps, and what it should remove is rules 1 and 2.
The test oracle is `crates/tectora-roof/tests/support/outside.rs`; it
calls no kernel code beyond the input and output types, and finds the
fixpoint on a lattice of about 0.033 m, where a side shared over one
lattice step stands for `BESIDE_EPS`. It is a lattice approximation of
this definition, not the definition: where a blocking piece narrows to a
corner its lattice erodes, and the oracle can join two pieces through a
point, as on 4/1/265 at `(7, 4)` and on the 54 plates of the gate where it
differs far from the kernel (math review own-core-54, MATH-002). The
exact recomputation of that review (polygons, rule 2 with point contact
not joined) agrees with the direct construction on all of them.

Where the paragraphs below, worded by labels (a wall that is passed, that
stands back, its own strip, readings A and B), give a different roof, this
definition decides; they describe how the roof is built today, and are
replaced as the steps below are built. Decided figures under it (the
earlier figure in brackets where it moved): plate 1/1/2970 116.608979, 0.13
roofed twice; 1/3/5799 99.413910, 0.23125; 4/3/2227 with the bay 2.251 wide
186.2869; 4/3/1779 111.1148, 2.37; 4/3/1771 185.642047, 0.71875 roofed
twice (185.465270, 0.59375: the bay's west plane `5 + x`, eave 4.5, also
lies over wall 0's plane `6 + y`, eave 3, on the triangle `(0, -1) (0.5,
-1) (0.5, -0.5)`, `+ 0.125·√2`); 4/9/4533 144.016437, 1.96 (143.9033: the
step on the south side at `x = 3.3` leaves wall 5's own strip
`[2.5, 3.3] x [-0.5, -0.4]` without roof, `+ 0.08·√2`); mixed roofs
2/22/3807 100.1899, 4.6080 (99.7101, then 100.1807: the strip of
`(6, 6)-(6, 7)` ends at its wall's end `y = 6`, and wall 9's plane runs to
its hip with wall 10 at `x = 2.7`, not to the old step at 2.85) and
3/22/635 194.0229, 0.7502, eaves 50.278 as built (194.2481: over wall 1's
strip the plane above is the bay front's `4.5 + y`, eave 3.000, which is
not more than `DRAWN_EPS` below wall 1's 3.001); q1_two_sites (`MODEL-018`)
186.4426, 3.7492. The notch sides that come in with the back at one point
keep `64·√2` and nothing twice, and the sides have no overhang piece at
all: below `y = 2.5 - x` the surface is the south wall's plane round the
outside corner, which is the back's plane, and above it the side's plane
(eave 3.5) lies under the back's (eave 3) and goes.

Built in steps. The direct construction builds all five for the roofs of
its scope (above), and `roof()` gives its roof there where the definition
decides it; on every other roof the sweep's figures stay and the tests
assert those, until the sweep is replaced there:

1. A strip is as long as its wall (the step of the eave outline at a
   wall's end).
2. No foreign plane in a strip (nothing in front of a wall without
   overhang or past a wall's end).
3. Each wall's own plane over its Front and Corner, point by point, from
   its eave line.
4. Rules 1 and 2 instead of the cut of what does not come in under an
   overhang's edge.
5. No whole-roof choice for a wall beside a short wall; the strips decide.

Where a roof whose eave is lower than that runs into such a wall at an
inside corner it does not stop at the wall's eave line. It runs on under
the overhang to the wall and ends there in an abutment (`WS`), up to the
height at which the higher wall's own plane is over its wall line: an eave
at height `e` with overhang `v` and pitch `q` reaches its wall line at
`e + v·tan q`. The overhang starts on its eave line all the same. So over
the strip between the wall line and the eave line two surfaces lie: the
lower roof and, above it, the overhang. The overhang ends where the lower
roof comes up to it: in a valley that starts on the eave line, where the
lower roof has the height of the higher eave, and has reached the wall line
where the higher plane is over it. Both surfaces are roof and both count;
`Roof::under_overhangs` is the plan area roofed more than once. Where
instead the lower roof comes up to a plane that goes on over it (under a
verge, where the plane beyond the lower ridge is the one above), it ends on
the underside of that plane and there is no line: a line is where a surface
ends on top of another or where two meet that both end there. As with
every upright face of the sweep (`MODEL-008`), the wall's face goes on
along its line past the end of the wall, as a cheek on the lower roof, as
far as that roof is below the higher plane; the abutment runs along it
(DACAD case C45: the abutment goes on 0.715 m past the end of the wall).
Under the verge beside a gable the lower roof runs to the gable wall in
the same way.

Over a gable the planes from round its outside corners pass, and they rise
along it. So at its other end, an inside corner, what counts is not their
eave but how high they are there: an eave wall round that corner whose
eave is below them comes in under the verge, however its eave compares
with theirs (but not a wall level with them that the gable's overhang covers, as
above). Where that wall has no overhang of its own the gable's face
goes on from the corner along its wall line, as the cheek between the two
roofs, and the verge goes on above it over the lower roof. Where it has
an overhang the two overhangs cross at the corner, and the wall still
counts by the eaves alone (open: `MODEL-015`).

An eave is lower than another only by more than `DRAWN_EPS` (and `LEVEL_SLACK`,
`MODEL-008`): an eave
height typed to the centimetre, or taken from a plane carried on to where
a wall was drawn, is millimetres off, and a roof that low under an
overhang is not built. The two planes then meet as planes from eaves at
one height do; each still starts at the height it was given (walls in one
line with one overhang on the lowest of theirs, `MODEL-008`).

So the roof jumps where two eaves of a building with an inside corner come
`DRAWN_EPS` apart: a bay of 0.5 m and 20 degrees before a house with its eaves
at 3 m has 136.53 m² with its own at 2.9951, where its front goes on over the
house, and 155.48 at 2.9949, where it runs under the house's overhang. Both
are the roof of their reading, and no threshold tells which was meant. A
drawing says heights to the centimetre, so two eaves less than that apart
(and not at one height, 1 µm) are told, on both sides of the threshold: with
the notice `WallsNearLine` (`MODEL-026`), its `code` `eave_height`, its value
the difference of the two heights, naming for every two such heights that
follow each other two walls that have them, those with an inside corner
between them first, then the nearest along the outline, then the longest.
Two walls side by side in one line with one overhang whose eaves are so near
are told too, before those and also in a building without an inside corner:
there the flatter plane goes on over the steeper one or parts from it at a
step (`MODEL-008`). Other eaves of a building without an inside corner have no
such jump and say nothing: its planes meet in hips, wherever they start. Two
buildings whose overhangs cross are told as `MODEL-018` says. (Decided 2026-12-23, math review own-core-86, GAP-MATH-003. Of the
20,000 generated houses none has two such eaves, so none has the notice.)

A lower roof that comes in under an overhang of its own building no more
than `DRAWN_EPS` below it, measured square to the two parallel planes, is
one plane with it as drawn (`MODEL-018`, `MODEL-021`): what of it lies
under that overhang is not built, so that plan is roofed once, by the
overhang, and the overhang's eave over it and the abutment the lower roof
would end in on the wall are no lines. The roof is the building joined
with itself (`MODEL-018`), whether it has objects or not. Farther below
the overhang, both surfaces are roof as above.

Two planes from eaves at one height at an inside corner only meet at the
corner of their eave lines: they never lie over each other (rule 1 of the
roof outside the walls), they meet in the valley from that corner. Round an
outside corner nothing runs under either: the lower plane is the candidate
and meets the other in the hip. (Until 2026-12-21 this paragraph also cut
what does not come in under the edge of an overhang; that cut is built
until step 4 above.)

The overhangs over one lower roof are laid over it by their eave heights,
the lowest first. What of a plane comes in under the edge of one goes on
under the next, higher one where the two pieces share a side: beside a bay
the house wall may have eaves at two heights, and the bay's plane runs to
that wall whether the higher overhang has an edge over it or not. Inside
the walls it goes on under whatever lies over it there as far as the wall
across from its own: to the ridge of the two planes, or to that wall's line
where the ridge lies past it (math review own-core-90, MATH-005: on generated
roof 2/22/4965 it went on over that wall's plane, 0.16 m²). So it does in a
recess that the overhangs close: a plane of an eave at its own height (within
`DRAWN_EPS`) closes the overhang of the higher eave there. Elsewhere outside
the walls it goes on only where it is roof at all, as a Front, a Corner or a
Wrap of its own wall (rule 2) or over a gable, not past the line of another
wall; and not under a plane that is roof there in the overhang of an eave at
its own height (rule 1), which never lies over it. A Wrap lies in the overhang
of the wall it wraps in front of, so what is under it is asked with that wall's
eave. (Decided 2026-12-23, math review own-core-87, MATH-001 and MATH-002:
before the bay's north wall of generated roof 3/23/1222 a plane at 3.2 stayed
under the house's wrap at 3.698 in front of a wall with an eave 4 mm higher,
0.196 m²; on 2/21/4858 the plane of a bay's north wall went on south of the
bay's south wall, 0.091 m². Of the 104,000 generated roofs 58 mixed ones
changed, by up to 1.31 m² (2/21/4842), no house and no plate, and none came in
or was refused.) (Until
2026-12-23 each eave height was asked alone, and the part under the higher
overhang was cut off: 0.36 m² of a bay's plane between eaves 3 mm apart on
generated roof 3/21/2408, 73.926 m² then and 74.290 now, by hand in the
oracle; math review own-core-86, MATH-002. Gate against the roofs before:
none of the 20,000 houses changed, 20 of the 54,000 plates and 258 of the
30,000 mixed roofs did, by up to 6.13 m² (3/21/2891), none came in or was
refused. Of these 278 inside the walls 146 have more of the walls' roof and
none has less; 6 depend on the pose, 7 before.)

A gable without length (`MODEL-021`) where the eave of a wall line steps
is such a wall too: the higher roof ends in a verge its overhang beyond
the step and the lower roof runs under that verge to the step. Under the
verge may lie a plane from an eave as low as the plane above it: where
the higher roof's far plane goes on past the lower ridge, the lower
plane on this side runs under it.

An eave wall without length there is such a wall as well: its plane starts
its overhang beyond the step, and below its eave it stands on the step, so
the lower roof runs under its overhang to the step and ends on it. Where
such a wall never comes to carry a plane (`MODEL-021`) nothing is refused
for it.

A wall that goes on in the line of a wall standing on its wall line, with
that wall's overhang and its eave at that wall's height, and with nothing
between the two or only walls without length, stands on the wall line with
it. Its overhang is put on from its eave like the other's. A cross wing
whose wall goes on in the line of a gable is such a wall: taken on its
eave line beside a gable on its wall line it would be parted from the
gable by a step, and a wall without length between the two, which carries
the main plane on, would have no point to start from. Such a wall is not
refused for having no plane where the roof closes below its eave: that
refusal is for a wall a lower eave runs into itself.

A wall with an overhang in the line of a wall that stands back, with a
wing between the two (walls that all stay on the outer side of that line)
none of whose eaves is above the lower of the two walls' eaves and at
least one of whose eaves is below it by more than `DRAWN_EPS`, stands back
too, whatever its own overhang and pitch: the house wall goes on above the
wing's roof from the one piece to the other, and a plane of the wing that
reaches the wall line between them ends on it. Its overhang is put on from
its own eave. Like the ending of a plane with priority (`MODEL-008`) this
holds on a roof that then comes out; on one that would be refused the wall
stays on its eave line as before. A wing whose eaves are all at the
height of the lower wall is no lower roof for the house wall to go on
above: that wall keeps its eave line and meets the wing in a valley. Two walls in one line that both stand
back and have one definition are one plane, and one of them that a lower
overhang passes still comes into the roof by itself. Two walls that both
stand back, with one definition and their eave lines on one line but
different overhangs, are one plane in space but stand on two wall lines:
below the overhangs each stands on its own until that plane is over it,
so there they are two walls, not one (mixed roof 2/22/1657: the bay's
west side on `x = 2`, overhang 0.8, and the notch's east side on
`x = 1.5`, overhang 0.3, both with the eave line `x = 1.2`; taken as one,
the corner of the one was put on the other's wall line and the sweep
stopped with an internal error, "a corner is not where its lines meet",
as drawn, while mirrored the roof was refused by name; now it is refused
by name in every pose, "the overhang of a higher eave has no plane").
Of 30,000 generated mixed roofs the 15 that stopped with that internal
error are now built (6; three of them, 2/21/384, 2/23/2512 and 2/23/4336,
with one face more mirrored and the same figures) or refused by name
(9), and one more was built differently (2/22/2998, 187.70 to 183.95:
math review own-core-46, MATH-001, below); no plate changed.

A wall stands back for the short wall beside it (the walls that are
asked last, after those across a wing) only where that keeps the lower
roof under the overhangs that the roof without it keeps. What lies under
an overhang is decided at that overhang, whatever another wall does, so
each such wall is decided by itself: it stands back where the roof with
it alone standing back for a short wall has no less plan roofed twice
(`AREA_EPS`) than the roof on which none does, and the roof is
calculated with the walls that pass; a roof that is refused, also by the
check that no roof is above a wall's own plane over its wall line, keeps
no wall standing back, and where the roof with the walls that pass is
refused, the roof on which none does is the roof (decided 2026-12-20, math review
own-core-47, MATH-001; until then all such walls stood back or none,
whichever roof had more plan roofed twice, so a roof with two such
places kept the lower roof under only one of them: with a bay on the
east wall of the smallest roof below, 0.4 m² in plan roofed twice and
0.5657 m² of roof went under the overhang beside the bay's short wall;
oracle below). This compares whole roofs one wall at a time: an interim
form of the geometric rule. Gate against the roofs before (0b44b617): of the 54,000 generated plates 128 changed: 126 built before and after, each with no less plan roofed twice to 1e-4 (89 right before and after, 28 closed courtyards, 7 wrong before and after, 2 from wrong to right), 4/9/4814 from refused to built (a closed courtyard) and 4/1/186 from refused to wrong: there the roof on which no wall stands back is wrong inside the walls (a bay `[-0.4, 0] x [2, 4]` with overhangs of 3 on its 0.4 m walls), and the roof was refused before only because the roof on which the wall does was above a wall's own plane (open). Of the 30,000 mixed roofs 5 changed, 3 of them from refused to built; 2/22/2998 is 187.70 as before. The cut pose check (1,000 roofs each of four kinds) has the same 14 roofs that depend on the pose; none of the five captured sets changed. Before the refused roof was taken as keeping no wall standing back, plate 1/9/1219 went from right to refused and 4/1/826 from refused to wrong; both are as before now. Standing back that way puts such a wall's face upright on its
wall line below the overhangs, and a lower plane that passes over its
outside corner is cut there; where the overhang of another wall at its
height lies over that plane beside it, no sweep then carries the lower
plane under that overhang (the sweep of their height has the other wall
upright on its eave line), and the lower roof under that overhang went
as roof that does not come in under its edge (math review own-core-46,
MATH-001). On mixed roof 2/22/2998 (and the smallest roof of its kind,
oracle below) the plane of a lower wall at an inside corner with the
bay's west wall (overhang 1.5) runs under that wall's overhang to its wall
line: 3.75 m² roofed twice that the roof had lost since the walls of one
plane were kept on their own wall lines (2026-12-20, above), 187.70 m²
again. Before that change the same roof came out only because the sweep
with the short wall's neighbour standing back stopped with an internal
error and the roof was calculated without it. Gate against the roofs
before: of the 54,000 generated plates 8 changed, each with more plan
roofed twice and none judged worse (7 right before and after, plate
4/3/610 wrong before and right now); of the 30,000 mixed roofs 8 changed,
each built before and after with more plan roofed twice (2/22/2998 among
them); the five captured sets give every roof as before. The pose
check, run once after this change and the four that follow it in the
math review (MATH-002, MATH-005, MATH-006 and the ridge between eaves
out of parallel by less than a point, `MODEL-010`): of the 30,000 roofs
checked 88 depend on the pose, 91 before; three are now the same in
every pose and none came in.

The roof is put together from sweeps of one building, each checked by
itself (`MODEL-014`):

- The roof below the overhangs: the sweep of the outline in which every
  wall that a lower eave runs into at an inside corner stands on its wall
  line until its plane is over it (a gable for good).
- The overhangs, eave height by eave height from the lowest: the sweep in
  which the walls of that height and of every lower one stand on their eave
  lines, and the higher ones on their wall lines. Of it the roof takes
  what lies between the wall line and the eave line of a wall of that
  height and is not part of the roof already: the wall's own plane down to
  its eave, and the verge strip of a plane that passes over the wall. An
  overhang lies above whatever is under it; where it would lie below, the
  roof is refused. Where the strip of a wall of that height is also the
  strip of a higher wall (two gables in one line with eaves at two
  heights), only the planes of the eave walls of that height are taken
  there; everything else is taken with the higher wall, from the sweep in
  which both stand on their eave lines. The strip of a wall reaches along
  its line as far as the sweep of its height has lines in it without a
  gap round the wall, no further.
- What then lies under an overhang without coming in under its edge is
  no roof and goes. The edge is where the overhang's sweep has a line on
  the eave line of a wall of that height.

The lines are those of the sweeps along the pieces taken from each; a line
with one plane going on on both sides is none. The roof put together is
checked again: every face lies within the eave outline, the faces cover all
of it, and where two lie over each other the upper one is an overhang and
lies above the lower one.

A wall that stands back and is shorter than the overhang of the lower
eave beside it has no side in the eave outline of that height: the lower
overhang ends square at the end of its own wall, on the line of the
higher wall, and passes that wall's end. Such a wall comes into the roof
where the corner of the planes beside it reaches its line, and from there
on it bounds the lower roof like any wall that stands back. Only such a
wall between two walls that have their sides does: a wall without a side
for another reason (a slot that the overhangs close, two such walls in a
row) is left as it was. Between two parallel walls, a short jog, the
planes beside such a wall have no corner that could reach its line: there
it comes in where the lower plane has come back to its end, on its own
line, and its face is the cheek the lower roof ends on. The step the
lower overhang leaves beside it lies on its wall line. A wall whose end
is drawn no more than `DRAWN_EPS` off that step's direction is along it. A waiting wall that
still never comes in makes the roof one without that wall: refused by
name.

The same holds for a wall that does not stand back: one without an
overhang, whose eave is on its wall line, and one with its eave at the
height of the eave that passes it (an inside corner of two walls with one
eave height, the one shorter than the other's overhang). It has no side in
the eave outline and comes into the roof where the corner of the planes
beside it reaches its line; only the refusal is not for it. A wall whose
side in the eave outline is a point is an edge of the sweep by itself,
also where a wall in its line is one plane with it: that wall has its
side, and the point is none of its.

The back wall of a notch whose overhang is deeper than the notch passes
both side walls this way: the overhang runs out of the notch between the
two higher eaves, each side wall's line goes on along it as far as a
higher plane is above it, and beyond that it ends in verges. Out there the
plane hangs in the open: it goes on to its own wall whatever lines it
crosses.

A plane that has come in over its own wall and reaches the line of walls
that stand back on both sides of it, while their faces are still upright,
ends on that line (`WV`): the higher building lies behind it, and the
face goes on across the gap between the two walls. That is the end plane
of a hipped wing so short or so wide that it reaches the higher wall
before the wing's sides have met; the sides end on the face in abutments
(`WS`). A higher wall without an overhang is such a wall as it is: below
its eave it stands upright on its line. With such a wall on one side only
(a step in a wall line) the plane has its own ground ahead and goes on
beside the wall. Walls in one line are one wall to the sweep only where
both stand back or neither does. Open: of two flanking walls whose planes
differ, the face across the gap is that of the one that starts lowest;
and the rule looks only at the two walls beside the plane, not at how far
the higher building reaches behind them. A house `[0, 8] x [0, 8]` with eaves at 5 and overhangs of 0.5 and
a bay `[-1, 0] x [4, 7]` whose north wall has the house's eave and no
overhang and whose other walls have eaves at 2 has its bay's end plane end
on `x = 0` in a `WV` whatever overhang the house wall north of the bay has
(until 2026-12-15 only without one; the cause of the three random roofs
that an earlier attempt turned wrong was the passed wall that did not come
in, above). Open: over the wing the eave of two pieces with different
overhangs is that of the piece a lower eave runs into, to the other piece's
end; nothing says which it should be. Open: of the
line of a passed wall the stretch beyond the wall's end that no higher
plane covers is booked as a verge although the lower roof ends on the
cheek there (5 cm in the oracle below, summed with the abutments there).

Over the lower roof between two such walls their overhang goes on (as in
front of a hipped bay, above), for the sweep of its height as well: a plane
whose own wall lies in front of the higher walls (by more than `DRAWN_EPS`)
and that comes up, between them, to the line of their overhangs before
those are over their wall lines is a lower roof coming in under them.
While they are still upright there, on their eave line, the plane ends on
that line for the sweep of the overhang; where they have started and it is
level with them, the overhang goes on across the gap, however steep it is,
because the higher building lies behind (`MODEL-008`'s question which of
two planes goes on is asked of two planes over one building, and here the
walls' roof has answered it: the lower plane ends on the wall). In both the
lower plane itself goes on beneath the overhang to the wall, and where it
dives under it the line is a `Valley`. A plane whose own wall lies behind
that line (a deep overhang out of a notch) still goes on to its own wall
(decided 2026-12-23: until then the flatter of the two took over the whole
front of the house, also the overhangs of walls it never comes near. A house
of 12 x 8 m at 40 degrees, eaves 3, gable ends, with a bay `[4.5, 7.5] x
[0, 1]`, eaves 2.5, 30 degrees, hipped, all overhangs 0.5, had the bay's
plane over a strip 13 m long and 0.2 wide, 5 cm under the house's own,
158.267 m² of roof for 158.9516 and 202.581 m² of wall for 177.577. Of
18,018 such bays, 20 to 45 degrees, eaves 2 to 3, 0.5 to 2 m deep,
overhangs 0 to 0.8, 1,704 had another area or other plan roofed twice than
by hand, now none; 57 steeper than the house whose front comes into its
roof stayed refused by name (built since 2026-12-24, below). The walls of 474
of them were wrong on 76, now on none; 54 of those had no overhang, where the end of the higher wall's run
over the lower roof was found on one side of the bay only). Gate against the
roofs before: of 54,000 plates none, of 30,000 mixed roofs and 20,000 houses
four each have another area, by 0.08 to 4.94 m², each the same in all poses.

Such a steep bay is the definition's (`MODEL-017`, its scope below, decided
2026-12-24): its front is under the house's plane on the house's eave line
and over it on the wall line, level with it at `u0` behind the eave line. The
house's overhang lies over the bay up to `u0`, but only in front of the two
stretches of the wall line behind which the house's plane stands, not in front
of the bay's front between them, `w` wide on the wall line, so `w·u0` of it is
not there. The bay of 42 degrees from 2.3, 0.75 m deep, with 0.5 m of overhang
before that house has `u0 = 0.402858`, `w = 1.513228` and 158.486357 m² of
roof, 1.234592 roofed twice; all 57 are the closed form in every figure.

A wall beside one that stands back keeps, below the overhangs, the side
it has in the eave outline: where it has a side there and its plane has
no region in the roof of the eave lines, the rest of its eave line, up to
the line of the wall that stands back, is a step and not its eave.
Otherwise the upright face between two parallel planes would stand on
that wall's eave line under the overhang and further out beyond it, with
a level edge between.

A wall without a region whose side the eave outline does not have at all
keeps its whole eave line below the overhangs: there the overhang of the
wall that stands back beside it has closed it (its eave line lies in
front of the eave line beside it, the back of a notch whose overhang is
deeper than the notch). Where its eave is lower than that wall's it runs
in under the overhang to the wall like any lower roof, and over it the
overhang is that wall's own plane, as far as that plane lies above it.
The sweep of the overhang's height puts there instead the plane of the
wall beyond, in the same direction, whose eave line the overhang
reaches out to or passes: that plane lies beside the overhang, not over
the lower roof. The wall beyond is one beside the overhang along the
outline: a wall in the line of the wall that stands back, or past the
sides that turn away from it (not back against it) the first wall in its
direction again. A wall in that direction further on stands elsewhere,
and its plane is not put there (before, the side of a step five metres
away put its plane over a notch, a face at 11 m on a roof 8 m high, by
start wall). The plane beyond lies beside the overhang, as it does where the lower wall still has its side and
parts the two. The overhang ends at the eave outline in an eave and
where the lower roof ends against the plane beyond in a verge over that
line. Over the lower roof's face that plane goes, whether it lies
above the wall's own plane or below it: the wall beyond meets the lower
wall round an outside corner and ends at its hip with the lower plane.
The wall's own plane is put only where it is above the lower roof,
segment by segment of its profile, the break line drawn where a pitch
break lies in the overhang (`MODEL-006`); where the lower roof is above
it, between that hip and the valley of the wall's plane with the lower
plane, the lower roof is open, and the side of the overhang on that
valley is a valley, not a verge. A plane beyond no more than
`DRAWN_EPS` from the wall's own (parallel) is that plane as drawn: it is
carried over the lower roof as it is, and no line lies between the two,
as where they are one plane. That holds for the surfaces, not for the
eave segments alone: a wall with a pitch break above its eave keeps its
own segments over the lower roof however close its eave segment is to
the plane beyond, and within its own strip, along the wall, its
overhang is its own surface, so a plane beyond that its steeper segment
rises over does not come in under it (with the back broken at 3.4,
before, from 5 mm on the plane beyond was carried unbroken: a level eave
of 1.4 m on the back's wall line and 1.0 m of break lost; and with the
wall west of the notch at 3.3 a strip 4 mm wide of its plane lay in the
back's strip with an eave of 1.0 m). A line of a plane is drawn only
beside a piece of that plane: one 5 mm above it, one as drawn, parts or
hides it but draws none of it (the eave of the plane west of the notch
ends at its hip, not under the back's piece). A line that ends under a plane going on over it is
hidden only under that very plane, asked from either side of the line,
so a roof and its mirror image get the same lines (`MODEL-012`; before,
with the plane east of a notch 1 mm or 4 mm above the back's, a valley
0.87 m or 2.08 m long was drawn on one hand only). Two planes exactly `DRAWN_EPS` apart may
fall either way by the noise of the arithmetic; that is accepted. The
overhang is built as drawn: the verge of the wall's plane over the hip
beyond is not cut by height, however far above the plane beyond it hangs
(0.46 m in the oracle below); it is a verge wherever the two planes are
more than `DRAWN_EPS` apart. So nothing jumps when the eave line of the wall that stands back
passes the one beside it. In the house of the oracle below with the
notch 0.29, 0.30 and 0.31 deep the low side keeps its plane under the
overhang, the area changes by hundredths of a square metre and the eaves
come to `24.5 m` plus the depth. The two planes 1 cm apart are parted
behind the wall's line by one upright face, on the line where the lower
roof reaches the wall's line: there the plane beyond has come up to the
wall's line while the wall still stands (`MODEL-008`). Taking the plane
beyond as the overhang instead would lose the lower plane (it would come
in under no edge) or end the overhang on the wall's line a centimetre
below the wall's plane, in a level edge; losing it changed the area by
1.1 m² between 0.29 and 0.30. Open: a lower wall that has a side in the
eave outline but no region there, beside a wall whose eave line lies
behind the eave line beyond it, still has only its side below the
overhangs (the west side of the second roof of that oracle). Open: where
the back's overhang reaches past the wall east of the notch, its plane
can end in a level eave on the back's wall line, over the roof east of
the notch, a few millimetres before it is one plane as drawn with that
roof. With the wall east of the notch at eave 3 like the west one, at
`d = 0.29` the roof has `Eave 25.56333`, of it `0.77333` level at
`y = 0.29`, `z = 3.8`, with a hip, an oblique verge and wall valleys of
13.55 m that are gone at `d = 0.2951` (`Eave 24.79510`); by hand the
eaves are about `24.79`. With the back's overhang 1.0 the same level
eave is 0.18 m at `d = 0.49` and 0.20 m at `d = 0.5`, gone at `0.5001`
(eaves 25.20 to 25.0001). Which plane is the roof over that strip is not
derived by hand yet.

The line of a wall that stands back runs on past the wall's end as far as
the next eave line. Round an outside corner that turns little (the sides
of a bay) it can cut a short wall there off: that wall has its side in the
eave outline and none in the roof below the overhangs. It comes into that
roof the same way, where the corner of the planes beside it reaches its
line; if it never does, it has no part below the overhangs. Open: what
such a roof must be is not derived by hand yet (11 of 40,000 random
roofs); the test only holds that it is not refused.

Several walls in one line that the overhangs beside them pass together
wait the same way, each between the walls that have a side and those of
the run that came in before it: the overhang that passes a wall is at
least as long as all of the run from its end to that wall's far end. Of several
walls waiting between the same two edges, one whose line the corner of
the two has reached comes in before one whose line the corner has
passed (a wall five metres away does not come in at a notch whose side
waits there), then of a run the one furthest from the overhang that
passes them, then the one whose line is nearest. Walls of a run that
are one plane are one edge, which comes in as the first of them,
whichever of them the outline names first: a notch's side in three walls
0.25 m from the corner comes in before the side of a step 4.25 m away
that waits between the same two planes, however the outline is
numbered. So the roof does not depend on the wall the outline starts at
(`MODEL-012`). Only an overhang round an
inside corner passes the run: the wall round an outside corner at its
other end moves away from the run's line, however long its overhang. A
run between two eave lines that are one line (a wing's side wall whose
overhang passes the run exactly, its eave line on the line of the house
wall beyond the run) has no corner to reach its line: the two planes part
from one line, and the upright step between them (`MODEL-008`) stands on
the line of the run's first wall, the one furthest from the overhang that
passes it. That wall comes in as the step: below its eave the step is its
face, above it its plane goes on from its wall line, as the roof without
overhangs has it. The walls of the run whose lines it has reached by then
lie in its face and do not come in. Before, the step stayed upright to
the top and the plane of the house wall went on over the wing. Only the
walls of that run come in with it: a second run passed exactly in the
same line elsewhere waits and comes in by itself (a wing `[0.5, 5.5] x
[8, 9]` on a house `[0, 6] x [0, 8]` with such a run at each end: hips
`17·√3`, valleys `5·√3`; before, every waiting wall of that plane was
dropped and they were `14.75·√3` and `2.75·√3`). Open: the step is also
taken where the run is not passed exactly (a 12-wall roof of the review,
repro 4702: ridge 2.5, by hand 3.0). Holding it to a waiting wall whose
step edge stands, or whose overhang is gone, turned 80 right plate roofs
refused and 33 wrong; holding it to a waiting wall that is at its wall
line turned 3 of 3,000 refused and 1 wrong (plate mode 1, seed 1, cases
2, 159, 1196, 1432). Open: where a bay's eave line falls on the eave line
of a house wall beside it, a wall of the bay squeezed to a point side
keeps that side as drawn and not mirrored, and mirrored it waits, never
comes in and the roof falls back to one without it (plate seed 3, mode 0,
case 1085: 97.6656 m² as drawn, 0.8 under, 96.5342 m² mirrored, neither
with the hip `(8.5, 1, 6)-(7, 2.5, 7.5)` of the roof without overhangs).
Accepting a woken wall of the same plane for the waiting one did not
change it.

A wall in the line of one that stands back, right beside it, stands back
with it in two more cases, both because the wall between has no side in
the eave outline otherwise. One: its own eave is lower and its overhang
is longer than that wall, so the overhang passes the whole wall. Two:
a lower eave meets that wall itself at an inside corner at its other end,
with an overhang longer than the wall and an eave below this wall's by
more than `DRAWN_EPS`, so the lower roof runs on past the wall and under
this wall's overhang too. The wall it meets may be one without an
overhang: it stands on its wall line, and the lower roof runs past it all
the same, on under this wall's overhang. In front of a wall drawn without
an overhang there is no roof but a lower roof's own overhang: this wall's
overhang ends square at the end of its wall, where the wall without an
overhang in its line begins, in a verge above the lower roof, and the
lower roof runs on under it to the wall; the wall without an overhang
keeps its eave on its wall line above the lower roof (a bay's south eave
past a stretch of the house wall without overhang, under the overhang of
the stretch beyond: that overhang ends at the stretch's end, plan 38.25,
eaves 25; before, its plane was carried on in front of the stretch
without overhang to its valley with the bay's south plane, plan 38.625,
eaves 24.5; the bay's east plane is not over the low side). Only the stretch in
front of the wall without an overhang is left out of the strip: beyond
that wall's far end the strip goes on as before, so a bay there keeps its
roof within the walls (its ridge 0.5 long, not 0.25: plate seed 3, mode
4, case 3725). The
pieces of one plane that lie side by side are one face. Within the walls
a lower roof under a higher overhang has two covers, the lower roof and
the overhang over it; that is right. What is wrong is a plane carried,
within the walls, into the strip of another eave wall of that height.
Open: no rule for that strip is in force. Taken all along the wall's
line, the strip takes out of 133 wrong plate roofs (seeds 1, 3, 9) the
plane that did not belong there, for example a house `[0, 8] x [0, 8]`
with a wing `[7, 7.5] x [8, 8.5]` (45 degrees, eaves at `6 - overhang`;
overhangs from `(0, 0)` anticlockwise 0.3, 0.3, 0.8, 0.5, 0, 0, 1.5,
0.8, 1.5), where the wing's east plane runs on over the strip of the
house wall `x` 7.5 to 7.75 to `(7, 8, 6.5)` and the wing's ridge is 0.25
long instead of 0.5 (plate seed 3, mode 0, case 2056); but it also takes
out the plane of a bay's front past the end of the bay's higher side
wall, where DACAD keeps it (R1_0077, R1_0155, R1_0179, R1_0368, R2_0813,
R2_0900), and a strip bounded by the wall and run on only past a
neighbour without overhang keeps neither. Open: the general rule for
passed walls. Inside the walls every eave wall would stand on its wall
line with its plane at `e + v·tan q` there, outside them each wall's own
plane would run over its drawn overhang, with `MODEL-002`'s closure and
the strip cut as above. Tried as it stands (every eave wall with an
overhang standing back, every strip ended at its wall's ends inside or in
line), on 1,500 plate roofs (seed 3, mode 0; 26 of them wrong before) it
turned 22 wrong roofs right but 68 right ones refused ("the overhang
...", not covered) and 10 right ones wrong, so it is not in force; the
refusals come from strips that then no sweep covers. The same strip
problem is why a strip ended for its whole band (not only in front of the
wall without an overhang) put 31 more wrong plate roofs right in the
gate of 54,000 but one right one wrong (the bay of plate seed 3, mode 4,
case 3725). Open: a wall without an
overhang that a lower eave meets passes standing back on only to the
wall beside it the lower roof runs to, and not where a wall in that
wall's line with its definition stands back already (plate seed 3, mode
0, case 3613: a west wing, walls `(0, 5.75)-(0, 5.5)` and
`(0, 1.5)-(0, 0)`, both 0.01 overhang, one plane edge across the wing;
standing back together they put the house's north plane over the wing);
what the roof is when both should stand back is not derived by hand. The
roof without overhangs that 0/3/3613 has inside its walls holds with the
rule and not without it (oracle below). The
rule is live: a house `[0, 8] x [0, 6]` with a west wing
`[-1.2, 0] x [2.2, 5.4]` (45 degrees, eaves at `6 - overhang`; overhangs
from `(0, 0)` anticlockwise 0, 0, 0, 0, 0.02 on `(0, 5.7)-(0, 5.4)`, 0.4,
0, 1.4 on the wing's south wall, 0, 0.02 on `(0, 1.2)-(0, 0)`) is
76.3902 m² with nothing under an overhang with it and 76.4295 m², 0.0278
under, without it, in every pose. By the rule for a wall drawn without an
overhang (above) neither is right: the strip of `(0, 1.2)-(0, 0)` ends at
`y = 1.2` in a verge over the wing's south overhang (0.008 under it), the
strip of `(0, 5.7)-(0, 5.4)` is there over the wing's north overhang (in
neither result), so plan `51.84 + 0.48 + 0.0058 + 1.68 + 0.024 = 54.0298`,
area `54.0298·√2 = 76.4093`, 0.0138 under. The kernel instead carries the
south strip on to `y = 2.18` in front of `(0, 2.2)-(0, 1.2)`, which has no
overhang, because both walls stand back (the strips of walls that stand
back come from the sweep, not from the bounded strip); this belongs to
the general rule for passed walls (open, above). Tried 2026-12-19, not
in force: the strips of `(0, 5.7)-(0, 5.4)` and `(0, 1.2)-(0, 0)` are
one band (one line, one profile), and the band of the first is not
bounded at its inside corner with the wing's north wall, so it runs on
along `x = 0` in front of `(0, 2.2)-(0, 1.2)`; merging only bands whose
stretches meet changes nothing here. Bounding every strip at an end
where its wall meets the next at an inside corner, with both walls
standing back and bands merged only where they meet, gives 76.4015 m²,
0.008 under: the south strip ends at `y = 1.2` as by hand, the strip of
`(0, 5.7)-(0, 5.4)` over the wing's north overhang (0.0058 in plan) is
still missing. That bound alone, screened on 18,000 plate roofs (modes
0, 1, 4, seed 1) and 15,000 mixed ones, turned 85 wrong plate roofs
right but 6 right ones wrong, changed 7,114 mixed roofs, 797 of them
from refused to built, with 56 more outline spikes. A wall that stands back for either reason, and
one that stands back with it as one eave, does not carry that on across a
wing. Like the wall beyond a wing, these two
hold only on a roof that then comes out: a roof that would be refused
with them is calculated without them, and without the wall beyond a wing
if it is refused again. A wall that waits is passed by an eave that
stands on its eave line in that sweep, whether or not it stands back in
another. Open: two roofs in 36,000 random ones that were right are wrong
with these rules (a wing whose side wall's eave line lies 1 cm from the
house's; a bay beside a wall 0.5 m long with overhangs of 1.5 and 2.5 m),
and of the roofs refused before about one in sixteen of those now
calculated is wrong.

A wall without length that waits this way (`MODEL-021`) and comes in where
the roof cannot be put together afterwards is refused by name ("the
overhang of a higher eave ends above a lower roof"): before, such a roof
was given without that wall's plane.

A wall with an overhang that a lower eave runs into and whose own eave is
so high that the roof closes below it carries no plane: the lower roof
has run along the whole of it before its plane would start. Its overhang
would be the lower end of a plane that is not there, so the roof is the
roof of that wall without its overhang: it stands on its wall line, the
planes that pass over it end there in a verge and the lower roof beside it
ends on its face. The eave outline has no strip for it; where the
overhangs of the walls beside it close the recess it is the back of, the
recess is roofed over as `MODEL-002` has it. `Roof::without_overhang`
names such walls. A recess counts as closed where the walls beside its
back face each other no further apart than their overhangs together and
each is at least as long as the back's eave line moves before theirs
meet (its overhang times their distance over their overhangs together).
Refused by name ("the overhang of a higher eave has no plane") stays a
wall that comes to carry a plane after all once its overhang is left
out, and one that carries none while the roof along it is not below its
plane's start (or no face lies along it) and its recess is not closed.
Before, every such roof was refused. Open: no closed form is known for a
roof that stays refused, so that refusal is held by random plate roofs
only (about 45 % of them stay refused). None of 36,000 plate roofs
(seeds 1, 3 and 9 of the plate generator) depends on the wall the
outline starts at (`MODEL-012`; the 37 that did until 2026-12-17 had
waiting walls come in at the wrong one of two corners or in the wrong
order, `MODEL-021` and the run above). Open: a run of three in one line
between two bays, passed round inside corners at both ends (outline
`(0, 0), (0, -0.5), (1, -0.5), (1, 0), (1.25, 0), (1.5, 0), (1.75, 0),
(1.75, -0.5), (2.75, -0.5), (2.75, 0), (6, 0), (6, 4), (0, 4)`, 45
degrees, eaves at `6 - overhang`, overhangs 0.5, 0, 2.5, 2.5, 1.5, 2.5,
0, 0, 0, 2.5, 0.8, 0.5, 0.8), gives one of three roofs by start wall and
hand (ridge 1.75 or 2.5), none of them the roof without overhangs that
the walls carry (ridge 3, valleys `1.5·√3` above the walls); and a run of
three in one line whose middle wall has another overhang but the same
plane as the two beside it (outline `(0, 0), (0.2, 0), (0.4, 0), (0.6,
0), (0.6, -0.5), (1.6, -0.5), (1.6, 0), (6, 0), (6, 4), (0, 4)`,
overhangs 2.5, 0.8, 2.5, 0.8, 0, 0, 0.5, 0.5, 2.5, 0) is refused as
drawn and from every start mirrored: the middle wall never comes in,
though its plane is the one the two beside it bring (math review
own-core-34). DACAD lets the plane
of such a wall start in mid-roof, on the extension of its wall line,
wherever it is below the planes there (captures R2_0236, R2_0850); no
wall is under that plane and the own core does not follow it.

Walls in line whose planes are one plane in space are one wall inside
the walls (`MODEL-008`), whatever their overhangs. Where the overhangs
pass one of them (it has no side in the eave outline) and the one beside
it in line has its side there, the passed wall waits between the
neighbours of the step in the eave outline that the different overhangs
make, and comes in on that step: where its line reaches the step's
upright face, the plane beside it in line (its own plane in space) is
there too, and from there the passed wall's plane is the roof on its side
of the step. The plane that reached the step ends on its top in an eave
and along its face in a wall valley; along the passed wall's line the
plane runs against the wall beside it in a wall valley (`MODEL-010`).
Built 2026-12-19 for the case of exactly one such wall in line on the
step's side of the run (the smallest plate, 1/1/5494, and 1/1/5935 are
derived by hand in the oracles below). Gate of 54,000 plate roofs: 126
wrong and 228 refused ones right (right 34,970 to 35,324), none right
wrong or refused, 9 refused ones now wrong and 2 wrong ones now refused
(by the other mechanisms of the table, among them 4/1/5147 and, by the
bound below, 4/1/2214); of 30,000 mixed roofs one changed (mode 2, seed
21, case 3023, built both times): the plane of the bump's south wall
`(8, 0.5)-(8.5, 0.5)` (eave 3.5, overhang 0.5) now roofs its strip from
its eave `y = 0` up to its hip with the bump's front `x = 8.5` and ends
in a verge on `x = 8`, the line of the two walls in line `(8, 0)-(8,
0.5)` (one plane in space, at 3.5 on their wall line); before, the
house's south plane ran on over that strip and the bump (verge on `x =
8.5` from `y = 0` to `1.232`), which no wall carries there; no outline
spike more. Not in force: the rule as decided, with the walls of one
plane in space standing back together as one wall (`stand_back`):
screened on 18,000 plate roofs and 15,000 mixed ones it refused about
260 right plates and put 4 right ones wrong, turned 3 wrong and 3 refused
ones right, changed 11 mixed roofs (5 from built to refused), and
refused 1/1/5494 itself ("the overhang of a higher eave ends above a
lower roof"); and dropping the passed wall from the run so that it waits
between the two parallel planes and comes in on its line as a run in
line does (103 wrong and 38 refused plates right, none right changed,
12 wrong ones refused, 3 mixed roofs changed) puts the plane in line in
front of the passed wall and the passed wall's plane in that wall's
strip, which the overhangs bound. Open: two walls of one plane in space
beside the passed one, or the passed one between two runs of it (90 of
the plates the second try put right and the step does not, among them
0/1/2369, 1/1/2970 and 4/1/2617); the faces of walls of one plane in
space keep their own labels.

Where the plane of the wall in line has come out already, below the
height at which the passed wall's line reaches the step, it is the plane
beside the step there (its own plane in space): the passed wall takes the
step's place, as a wall does whose run the overhangs pass exactly, and
the wall in line needs no side of its own. Not where that plane only
comes out at that height, on its wall line: there the passed wall's
plane would run on into the walls past the wall in line (mode 2, seed
22, case 3239, tried 2026-12-19). This holds whether or not the wall in
line shares its plane with another wall of that line elsewhere in the
outline, and whichever of them comes first from the start wall. Built
2026-12-19 (the smallest plate, 1/3/5799, and 1/1/2970 in the oracles
below; inside the walls only, the step's place outside them is not
derived by hand). Gate of 54,000 plates against the roofs above: 135
wrong and 56 refused ones right (right 35,355 to 35,546), none right
wrong or refused, one refused one wrong (4/1/5282, 20 walls) and two
wrong ones refused (4/1/5488, 4/3/446); none of 30,000 mixed roofs and
none of the captured roofs changed.

Outside the walls the passed wall's plane starts on the step's top, as
the plane that comes in on a step does elsewhere: its lower edge there is
an eave on the upright cheek (`MODEL-008`), from its valley with the
plane below to the end of the step. Until 2026-12-19 (math review
own-core-42, MATH-001) the place was taken with no line on the step's
top: on 1/3/5799 the eave from `(10 + 5/12, 1/12, 5.5 + 1/12)` to
`(11.3, 1/12, 5.5 + 1/12)` was missing (eaves 33.9033 for 34.7867 by
hand), on 1/1/2970 the one from `(6.25, 0.25, 5.75)` to `(7, 0.25, 5.75)`.
Open: on 1/1/2970 the plane below runs along the cheek as a verge from
`x = 7.5` to 6.5 and has no line from 6.5 to 6.25, where by hand it has
a verge only on the outline's step (7.5 to 7.0) and a wall valley from
7.0 to 6.25, where the cheek rises above it; on 1/3/5799 those lines
are right. Gate against the roofs before: 114 of 54,000 plates have
other lines (92 of them right before and after, the eave added; 2 wrong
before and after), none right wrong or refused, no mixed and no captured
roof changed.

A passed wall that waits to come in with an edge in line (on the step
between the two) comes in where that step has just lost its length at its
line, a step of no length being the corner itself: where the edges it
waits between meet in line on its line, at a corner its plane has reached,
and only where its own plane has come out below that height (math review
own-core-42, MATH-002, decided 2026-12-19). While its plane is still
upright there it waits for the step. On plate 1/1/5494 with the bay
front's overhang 0 the bay's west plane `5.5 + x` (overhang 1.5) reaches
the step `x = 0.25` at 5.75 just as the step loses its length (the front
is upright on `y = -0.25` to 6): the wall comes in at `(0.25, -0.25)` at
5.75 and the bay has its ridge `(0.75, 0)-(0.75, 0.25)` at 6.25 and the
valley `(0.5, 0, 6)-(0.75, 0.25, 6.25)`, as with the overhang 0.001.
Until 2026-12-20 the wall never came in there and the roof was built
without its plane (area 114.540621, the front's plane from `x = 0.25`,
ridge `(0.5, 0.25)-(0.5, 0.5)` at 6.5). Tried and not kept: letting every
such wall come in at the corner it has reached refused 22 right plates
("the overhang of a higher eave has no plane", 4/1/4406: the bay's west
wall, still upright below its eave at 5, came in at 4.75 where the house
wall in line and the bay's north wall meet); asking also that the two
edges be in line refused the same 22. Earlier (2026-12-19) refusing
wherever such a wall is still waiting at the end of a sweep refused 27
right plates. Gate against the roofs before, judged by the surface inside
the walls (every sample of a grid of 0.083 m inside the walls under
exactly one face, at `6 +` its Chebyshev distance to the outline, and the
plan of the faces the eave outline plus what is roofed twice): 29 of
54,000 plates wrong to right (none in a closed recess), none right to
wrong or refused, 43 changed in all (12 of them with every notch closed
by its overhangs, which the oracle does not judge); none of 30,000 mixed
roofs and none of the captured roofs changed; of the 125 pose-dependent
roofs of the pose check 124 still are and 0/3/1583 (one of the 29) is
now one roof in every pose, no new one.

Decided 2026-12-20 for reading B (math review own-core-42, MATH-004)
and since 2026-12-21 decided by the roof outside the walls above: on
plate 4/3/1771 (the house `[0, 10] x [0, 8]`, the bay `[1, 2] x [-0.5,
0]`; overhangs 3, 0.25, 1.5, 0.5, 2.25, 3, 1.5, 1.5, 2, 1, 0.4 from `(0,
0)`) the plane `6 + y` of `(2, 0)-(3, 0)` (eave 3) lies under the bay's
front and east planes on the triangle `(2, -1) (3, -1) (2, 0)` (0.5), and
the bay's west plane `5 + x` (eave 4.5) lies over wall 0's plane `6 + y`
on `(0, -1) (0.5, -1) (0.5, -0.5)` (0.125): with the house wall's piece
built (0.09375), 0.71875 roofed twice, `130.55·√2 + 0.71875·√2 =
185.642047`. Built today: 184.758163 (reading A, the cut of what does not
come in under an overhang's edge). The back of
`notch_sides_that_come_in_with_the_back_at_one_point_keep_their_overhangs_in_every_pose`
(GAP-MATH-001 of math review own-core-43, decided the same day) keeps
`64·√2 = 90.509668` and nothing twice, the sides without an overhang
piece (above).

Open, to be decided (math review own-core-43, GAP-MATH-002): the
north-west corner of mixed roof 2/21/3133. Reading A (built, asserted):
63.905400, 0.862139 roofed twice: wall 12's plane lies 6.7 cm above wall
10's on `[2, 3] x [2, 5.75]` with a step on no line, and wall 10's
overhang runs west past its wall's end over wall 11's plane to a level
eave on `y = 6.5` at 3.933. Reading B (a single sweep of the eave outline
there): 62.886866, nothing twice.

Decided, not built (math review own-core-43, MATH-002, decided
2026-12-20): two notch sides' eave lines lie on each other when they are
within `DRAWN_EPS` in plan and their eaves within `DRAWN_EPS` in height,
as everywhere in `MODEL-012`; the rule above now asks 1.6e-6 m and
1e-9. Beyond `DRAWN_EPS` the roof is right or refused by name, never an
overhang with no plane behind it. On 3133 the west side's overhang 1.496
gives 63.9049 and 1.5 gives 63.9054 (taken without its overhang), but
1.494 gives 64.4283 with wall 1's face wholly outside its wall line and
no plane of its own behind it, and the east side's eave 3.501 gives
65.3517 (1.5132 twice); with both sides' overhangs 1.6 (passing each
other by 0.1, MATH-004 of that review) the roof is built from 2 of 28
poses, also at base (refused by name in every pose since 2026-12-20,
below).

Decided 2026-12-20 for reading B (math review own-core-42, GAP-MATH-001
and 002) and since 2026-12-21 part of the roof outside the walls above: a
strip ends at the end of its own wall, and a passed wall's overhang is
built from its eave line over the plane below where it is higher. On
1/3/5799 the long overhang of `(10, 0)-(10, 0.25)` ends at `y = 0.25`
rather than at the step `y = 1/12` that `MODEL-002` puts beside the bay's
south wall, and the passed walls' overhangs come in from their eave lines:
99.413910, 0.23125 roofed twice (built today 99.039733, nothing twice). On
1/1/2970 the bay's south wall (overhang 0.3, eave line `y = 0.2` at 5.7)
adds the strip between `y = 0.2` and 0.25 roofed twice, bounded by its
valley `x = 6.5 - y` and its wall's end `x = 7`, `∫ (0.5 + y) dy` over
`[0.2, 0.25]` = 0.03625, to the house wall's piece under it (0.09375,
built, below): 116.608979, 0.13 roofed twice (built today 116.557714,
0.09375). Open as before:
- The step rule asks that the eave that passes the wall is no higher than
  the passed wall's. On 1/1/5494 with the bay's west wall at 60 degrees
  (its plane still at 6 on its wall line, its eave 3.402 below the 3.5
  of the eave that passes it, the reviewer's G2) the wall is not put to
  wait and the roof is built without it, 0.25 m above the walls' roof at
  19 of the review's samples in both hands; with the south walls at 30
  degrees as one plane (G3) the same, 0.34 m. Both readings give the
  walls' roof inside the walls (the plate oracle), so the roof is wrong
  either way; what is open is the rule for the eave order.

Decided 2026-12-20 and built (math review own-core-47, item 6a):
reading B above for a lower wall that a higher overhang passes. On mixed roof 2/22/3807 the wall `(8, 6)-(6, 6)` (45 degrees,
eave 3, overhang 0.5) is beside `(6, 6)-(6, 7)` (30 degrees, eave 3.5,
overhang 2.5, eave line `x = 8.5`, one plane with `(8, 0)-(8, 1)`) at an
inside corner. That plane lies over the lower wall's roof east of the
hip `y = 7.5 - (8.5 - x)·tan 30` with the plane of `(6, 7)-(3, 7)`; its
edge is on `x = 8` up to the step `y = 6.4` and on `x = 8.5` from there,
so the lower plane's strip `y` in `[6.4, 6.5]` east of that hip goes as
roof that does not come in under the edge (reading A, built): the
quadrilateral `(8.5 - 1.1·√3, 6.4) (8, 6.4) (8, 6.5) (8.5 - √3, 6.5)`,
plan 0.131865. By reading B (the wall's own overhang is built from its
eave line) the lower face is `(6, 6.5) (6, 4.5566) (7.3170, 5.3170) (8,
6) (8, 6.5)`, plan 2.633466, area 3.724284, its eave 2.0 on `y = 6.5`
and a verge from `(8, 6.5, 3)` to `(8, 6, 3.5)`; the roof 99.5236 +
0.131865·√2 = 99.7101 (the decided target), roofed twice 4.4502 + 0.1319
= 4.5821, eaves 44.7040. Built so, in every pose: what of a lower
wall's plane lies in that wall's own strip (between its wall line and
its eave line, along it as far as the overhangs of the walls beside it)
is not cut where the overhang above it is that of a wall with a higher
eave whose strip holds the whole of the lower wall's eave line; and a
roof in which a wall stands back for a short wall is chosen only if it
is not above the own plane of such a passed wall over its wall line
(the bound below, asked of passed walls too), which keeps plate 4/3/610
right (the plane `12 - y` of `(3.5, 6)-(0, 6)` standing back for the
short wall `(0, 6)-(0, 5.5)` would lie at 6.418 at `(0.028, 5.582)`
over that wall's line, where the walls' roof is at 6.028). The bound
judges a choice only by what the choice makes: a place over a passed
wall's line where the roof on which no wall stands back is above that
wall's plane as well does not refuse it (decided 2026-12-21, math
review own-core-48, MATH-002: on mixed roof 2/21/4393 the bay's south
wall `(10, 0.5)-(10.75, 0.5)` stands back for the short wall beside it
and its plane `3 + √3·y` runs in under the gable's verge and the
overhang beside it to the house wall `x = 10`, up to its hip at `y =
0.25·(√3 + 1)`, roofed twice `0.125·√3 = 0.216506`, 104.6206 m² in
every pose; the choice had been refused for the place `(10.75, 1.5)-
(10, 1.5)` at 4.3747 over its own 4.3661, which the roof without it has
too, and built with nothing twice, 104.0819 m²). Gate against the roofs
before (ef5b2fc1): of the 54,000 generated plates 38 changed, all built
before and after, none right before and wrong or refused now; of the
30,000 mixed roofs 6 changed, all built before and after; all 19 roofs
that lost area or plan roofed twice with the bound asked of passed
walls have their figures from before it again (among them plate
4/9/4533 at 144.1579 m², 2.14 twice, which by hand is 143.9033 m² with
1.96 twice: 0.18 of plan of the plane `14 - y` beyond the eave line `y
= 8.4` of `(4.5, 8)-(3.5, 8)`, open), and mixed roof 2/23/4609 is again
111.2197 m² (111.9186 with the bound, not derived by hand); the cut pose
check has the same 13 roofs that depend on the pose. On plate
1/1/2970 this puts the house wall's piece `(6, 0.25)-(6, 0.5)` (eave
5.5, overhang 0.5, plane `12 - x`), whose eave line `x = 6.5` lies
wholly in the strip of the bay's south wall (eave 5.7, overhang 0.3),
under that overhang from their valley `x = 6.5 - y` east to its eave
line for `y` in `[0.25, 0.5]`: plan `∫ y dy = 0.09375` roofed twice,
area `116.425132 + 0.09375·√2 = 116.557714` (until then 116.425132 with
nothing roofed twice; decided by the orchestrator of the kernel work as
right and consistent with 3807 and the first paragraph of this rule).
Gate against the roofs before (5054e476): of the 54,000 generated plates
788 changed, all built before and after, none right before and wrong or
refused now, two wrong before and right now (0/1/5316, 0/3/2380); of
the 30,000 mixed roofs 822 changed, all built before and after; ten of
them read by hand (plates 0/3/1505, 4/1/5957, 4/9/5890, 1/3/2087, mixed
3/21/920, 2/22/4123, 3/23/1751, 2/21/4973, 3/22/635, 3/23/3156) add
exactly the lower wall's plane under the passing overhang in its own
strip; the cut pose check has 13 roofs that depend on the pose (4/1/952
no longer does), and none of the five captured sets changed.
Tried and not kept: counting as the edge of an
overhang the eave line of a lower wall that the overhang of a wall
standing back beside it passes (shorter than that overhang), for what
of the lower wall's plane lies within its own strip, gives that roof in
all 36 poses, but changes 524 of the 54,000 generated plates and 254 of
the 30,000 mixed roofs, nearly all with more plan roofed twice, among
them 4/3/610 from right to wrong inside the walls (the plane of `(3.5,
6)-(0, 6)` over `(0.028, 5.582)` at 6.418 where the plate has 6.028) and
4/1/4559 and 4/1/4974 from refused to wrong; limited to the overhang of
that wall and the walls of its plane, the same. The rule needs the
reach of the passing overhang decided before it is built.

Decided 2026-12-21 (the roof outside the walls, above): the overhang of
`(6, 6)-(6, 7)` ends at its wall's end `y = 6`, not on the step at
`y = 6.4`, and the step of `(3, 6)-(0, 6)` moves from `x = 2.85` to 3:
100.1899 m², 4.6080 roofed twice (step 1 and step 4 above).

A wall that waits between two edges in line and comes in on its own
line takes the place of the steps between them, and the piece of the
edge in line at whose end it comes in has no length left: that piece
goes, and the steps beside it with it, whether it lies before the
waiting wall in the front or after it (`MODEL-012`). Until 2026-12-19
only the piece after it went at once; a piece before it stayed and took
the waiting wall's face with it, so plate 4/3/1771 (oracle below) was
right as drawn and refused mirrored once the step above put it right.
Gate with the step: right 34,970 to 35,355 (126 wrong and 259 refused
ones right), none right wrong or refused, 13 refused ones wrong and 2
wrong ones refused; 4 of 30,000 mixed roofs changed, 3023 as above and
three that went from built mirrored and refused as drawn to the reverse,
not from refused to built as written here first (mode 2, seed 21, case
3133; mode 2, seed 22, case 2279; mode 3, seed 23, case 4082; the math
review own-core-42 ran them from every start: 3133 was built from drawn
starts 0, 1, 2 and 5 to 13 and mirrored starts 11 and 12 only, 2279 from
drawn starts 0 to 4 and 7 to 15 and mirrored 11 and 12, 4082 from every
drawn start and no mirrored one). In each both sides of a recess come in
at one point. Traced 2026-12-19 on 3133: at 3.5 the back's eave comes
into the line of the walls beside the notch and both sides' eave lines
meet at `x = 2`, so both sides come in on their own line at one point in
one event; the cleanup after the second took out the back's piece (no
length at that moment, though it grows as the sides part) and the first
side with it, and which side was second depended on the start and the
hand.

Decided 2026-12-19 and built: all waiting walls that come in on their own
line at one point and one height are one event (`MODEL-009`,
`MODEL-012`). Each is in the front before the sides without length there
are cleared, and a side between two of them whose eave lines lie on each
other (the sides of a recess whose overhangs just close it, `MODEL-002`,
the back's eave having gone out past the eaves beside the recess first)
is not cleared if it grows from there, judged by the directions of the
three edges and not by its length at that height; whichever of the two
came in first. Every other side without length there goes as before. The
smallest roof of the kind is derived by hand in the oracles below: a
notch `[2, 4] x [0, 1.5]` in a house `[0, 8] x [0, 6]` whose sides'
overhangs of 1 meet on `x = 3` at their eave height 3.5, where the back's
plane (eave 3, overhang 2.5) comes into the line of the south eaves:
before, it was refused in every pose ("the overhang of a higher eave has
no plane"); now each side's overhang meets the back's plane in a valley
from `(3, -0.5, 3.5)` to the side's wall line, area `64·√2`. Where one
of the two sides has no face in the roof below the overhangs (the roof
along its wall line closes below the start of its plane there), it has
no plane its overhang would be the lower end of: it is taken as if it had
no face in the sweep of its height and so without its overhang, where the
rule above holds (the roof without it is below its plane's start all
along it). On 3133 that is the west side (60 degrees, over its wall line
`x = 0.5` at `3.5 + 1.5·tan 60 = 6.098`, where the house's west plane
`3.8 + x` is at 4.3 and the back's `4 + y` at 4 to 5.5); the east side
(30 degrees, over its wall line at 4.366) keeps its overhang, which meets
the back's plane in a valley from `(2, -0.5, 3.5)` to
`(3.5, 0.366, 4.366)`. Round the west side the west plane ends on
`x = 0.5` in a shed top at 4.3 from `y = 0.3/tan 60 - 0.5` to 0.3, the
back's plane runs along the wall below it in a wall valley, and the west
plane meets the south wall's plane in a hip from `(0.2, -0.5, 4)` and the
back's on `y = x - 0.2` (the review's reading, re-derived; oracle
below). It is built so from every start and in both hands (63.9054 m²,
0.8621 under, the west side without its overhang; the totals are
measured, not derived by hand). With only the first step (both sides
kept) it was built in every pose with the west side's overhang (64.4316
m²): the west plane `3.8 + x` and the south wall's eave then ran on
past the wall's end over the notch to a ridge with that overhang at
`x = 1.158`, a plane of a wall that its own wall line never carries.
Gate of this second step against the roofs before both: plates as with
the first alone (none right wrong or refused); of 30,000 mixed roofs the
same three changed and one refusal more by another name (mode 2, seed
22, case 559: refused in every pose as "the overhang of a higher eave has
no plane", before refused as drawn as an overhang ending above a lower
roof); the five captured sets the same figures for every roof. Asked of
any two such sides, also ones on one line that do not face each other
across a recess, it changed two more mixed roofs (2/23/2672 built with
10.4 m² less, 3/21/1241 built from refused): it is asked only of sides
whose walls overlap along the line.
The side between the two is kept also where only one of the two comes
in there and the other stood on that line already (decided 2026-12-20,
mutant N01 of the plate probe): the west side of a notch drawn without
an overhang stands on its wall line from the start, and the east side,
whose overhang reaches that line exactly, comes in on it at its eave,
where the back's plane has come into the line of the wall beside the
notch; the back's side between them grows from there and stays. Before,
it was kept only where both came in at that point at that height, so
the back's side went and the roof was refused ("the overhang of a higher
eave has no plane", plate 1/1/5427, oracle below) or built with a plane
of the house over the back's place inside the walls (plate 4/1/2388: a
ridge `(2.875, 4.5)-(2.875, 5)` at 8.875 where the walls' roof has none,
ridges 4.25 for 3.75; oracle below). Gate against the roofs before:
of the 54,000 generated plates 32 changed, 11 refused before and right
now, one wrong before and right now (4/1/2388), four right before and
after with other lines, 16 that the plate oracle does not judge (nine
refused before and built now, three refused by another name, four built
otherwise), and none right before and wrong or refused now; none of the
30,000 mixed roofs changed; the roofs whose figures depend on the pose
are the same 136 of the 30,000 checked; the five captured sets give every
roof as before.
Where the roof without such a side's overhang does not meet the rule
above (it carries a plane, or the roof along it is not below its plane's
start all along it), the side keeps its face and the roof is built with
its overhang: so on mixed roof 2/1/2345 (oracle below), whose north
notch side (45 degrees, over its wall line at 5) has the plane of the
wall beside it at 4.87 to 5.56 just inside, and only the south side
(60 degrees, start 4.366, the roof just inside at 4.02 to 4.08) is taken
without its overhang, in every pose; taking both refused it.
Holding the side between any two such walls, also where their
eave lines do not lie on each other, put the back's plane of a notch
that the overhang of one side closes behind the notch, above the walls
(the oracle `walls_waiting_between_the_same_planes_come_in_nearest_first`
in half its poses); holding any growing side at a single wake in line
broke that oracle and the bay of 1/9/2905 in every pose. Gate against
the roofs before: plates right 35,546 to 35,547 (4/3/5000, a touch,
from refused), none right wrong or refused, refused 3,417 to 3,416; of
30,000 mixed roofs four changed (written here first as three; math
review own-core-43, MATH-001): 3/21/2135, built alike in all 102 poses
before, is now built in 51 and refused by name in 51 (drawn starts 8 and
9 and every mirrored start but 9 and 10; its east notch has both sides'
eave lines on `y = 2.5`, eaves 3.5 and 3.501), and plate 4/3/5000 is
built in 63 of its 126 poses: open, the event still depends on the
order the edges are met; and the three above: 3133 now built in
every pose (as drawn before), 2279 and 4082 now refused in every pose ("the overhang of a
higher eave has no plane"), no outline spike more; the five captured
sets give the same figures for every roof. Of the 125 pose-dependent
roofs of the pose check (modes 0 to 4, seeds 1 and 3, 3,000 each) it
explains none: the same 125 depend on the pose after it (80 mirrored, 28
at another start, 28 turned, 18 turned by 90 degrees, 8 mirrored at
another start), no new one. Open: 2279 and 4082
are refused although a roof exists. In 2279 the sides of an east notch
`[7.75, 8] x [2, 4]` (eave lines on `y = 3.5`) come in where the back's
plane (60 degrees, eave 3 on `x = 8.05`) reaches the line `x = 8.01` of
the walls beside the notch at 3.069, below the sides' eave 3.5; between
the two heights the sides stand and the back's piece between them moves
on, a slit between two sides on one line, and the front is parted at the
slit's mouth and the slit dropped, with the sides' faces. By hand the
sides' overhangs lie above the back's plane over the notch (both sides'
planes start at 3.5 on `y = 3.5`, the back's plane is below 3.52 over the
whole notch), but the south side's roof runs at 3.51 to 3.76 along it,
below its eave 5.0, so by this rule that side has no overhang and the
north side keeps its own: valley `(7.7613, 3.5, 3.5)-(7.4726, 4, 4)`,
0.196506 roofed twice, area 88.081859 (math review own-core-43,
MATH-005; until 2026-12-20 this said the roof has both overhangs over
the back's). Built in every pose since 2026-12-20 (oracle below): a
wall taken without its overhang together with walls for which that
holds, that then carries a plane or along which the roof is not below
its plane's start, keeps its overhang, and the others stay without
theirs; before, all were taken back at once only where the wall had a
face in the sweep of its height, and 2279's north side has none there
(its plane comes out only above the back's at 3.069), so the roof was
refused. Gate against the roofs before: no plate changed; of 30,000
mixed roofs 18 refused before are now built (2279 among them) and none
built before is refused; the pose check and the captured roofs are
unchanged.

One event in every pose (math review own-core-43, MATH-001, built
2026-12-20): of the walls that come in on their own line at one height,
one whose line the corner has passed (it comes in where its line crosses
the two edges in line, past the corner) waits within that height for one
whose line a corner has reached at the point where it would come in; the
ones that waited then come in nearest first, which is the same in every
pose. Before, the one the sweep met first came in alone and cleared the
side between it and the point where the other was to come in, so the
side never came. In the east notch of mixed roof 3/21/2135 both sides
come in at `(8, 2.5)` at 3.297, the south one (overhang 0.5, eave line
`y = 2.5`) past the corner `(8, 2)`, the north one (no overhang) at the
corner: the back between them grows from there and stays, and the roof
is refused by name ("the overhang of a higher eave has no plane") in
every pose, as the same notch with all pitches 45 degrees always was
(the oracle below; 2135 was built in 51 of its 102 poses, area 100.7196,
which no hand reading backs: whether that roof is right is open). Plate
4/3/5000 is built in all 126 poses (105.89101, 0.93875 twice; 63 before).
Gate against the roofs before: no plate changed; of 30,000 mixed roofs
one, 2135, built as drawn before and now refused.
Tried and not kept: two passes in one event, first the walls whose line
a corner has reached, then those whose line a corner has passed; the
second pass also brought in walls at that height that the event before
had left to the next one, and 8 plates judged right were judged wrong
(0/9/24, 0/1/1675, 4/1/5510 among them). Waiting only where a reached
wall comes in at the same point, as built, changes no plate.

Notch sides whose overhangs pass each other (math review own-core-43,
MATH-004; one result in every pose built 2026-12-20, which reading is
right still open): of two sides facing each other that come in on their
own lines at one height past their corners, the one whose line the
corner has passed by less comes in first, the same in every pose; where
both have their eaves at that height, the other does not come in beyond
the end of the back that the first ends. On mixed roof 2/21/3133 with
the sides' overhangs 1.6 and 1.5 (eave lines `x = 2.1` and `x = 2`) or
1.5 and 1.6 (`x = 2` and `x = 1.9`) the roof is now refused by name in
every pose ("the overhang of a higher eave has no plane"); before, it
was built from drawn starts 3 and 4 only (63.9054 and 63.8786), the
back between the two having been turned the other way by whichever came
second. With the eaves at different heights the sides come in as before:
the east notch of mixed roof 2/23/3085 (the south side's plane out since
3.5, the north side still upright at 3.933 where their lines pass by
0.05) is built 90.3207 in every pose, before and after. Gate against the
roofs before: no plate and no mixed roof changed.
Tried and not kept: nearest first alone left 3133 depending on the
pose (the back turned the other way when the front was put in order,
not when the sides came in). Not coming in beyond the end of the back
for every passed side turned 73 plates from refused to built and judged
wrong, and 1/1/153 from right to wrong; limited to sides beyond which the edge came in at that height
it still refused mixed roof 2/23/3085, built in every pose before; with
both eaves at that height, as built, nothing changed.

One start for every pose (math review own-core-43, built 2026-12-20,
`MODEL-009`): the sweep starts from a wall fixed by the outline, so the
wall drawn first no longer decides the roof; the hand (an outline drawn
the other way round) still can. Of the 124 pose-dependent roofs of the
pose check 108 remain: the 16 that depended only on the start are one
roof from every start, the 87 that depend on the hand and the 21 turned
ones stay. 32 more now differ when turned by 33 degrees: each of them was
refused today from 2 to 5 starts of its turned plan (mostly "the eave
outline is two outlines", an internal refusal), which the check had not
tried, and the start fixed by the outline is one of those. Gate, each
roof against its own result from its drawn start: of 54,000 plates and
30,000 mixed roofs 32 differ by more than 2e-5 or in the judgement,
every one depending on the start before (31) or differing only in the
last digit of a refusal's figures (1). Plate 1/3/3927, wrong before, is
right: what it roofs twice differs by 1e-6 between its starts, and only
one of the two values matches its plan.
Plates refused as drawn and now built: right 19 (1/1/2508, 1/9/3892,
4/1/669, 735, 1966, 2385, 4839, 4/3/1633, 1724, 3547, 3654, 4023, 4126,
5244, 5712, 4/9/1972, 2469, 2534, 3163), wrong 5 (1/1/1295, 1/1/5867,
4/1/3103, 4/9/554, 4/9/677, each built wrong from other starts before);
refused before and after by another name: 1/3/2826, 4/1/57, 4/9/1747,
4/9/5100; mixed 2/22/1657 refused by another name (internal), 2/22/4109
built with other line lengths (as from its other starts before); no
plate right before is wrong or refused, no mixed roof built before is
refused. Plate 4/3/1625 (oracle above) was built from 2 of its 20 starts
and is refused by name from every one. Of the five captured sets one roof
changes: 3D_TIF_O's valleys 3.814038 to 3.814059 (the value from its
other starts before; DACAD 3.8077).
The hand is still read where the front is cleaned up and woken in the
order it runs: in `wake` the front is walked once from its first corner
and changed at once, and of edges coming in at one point after waiting
those at the same distance go in the order of their numbers; in `reduce`
sides without length go and folded sides close in the order of the
front, and a step its two neighbours could both pass over goes to the one
before it; in `normalize` the first of several pinches parts the front,
and in `take_over` the upright face that ends a plane is the first of
the run; in `settle` loops are joined in the
order they come. Tried 2026-12-20 and not kept: the step that both
neighbours could pass over going to the one `take_over` would choose
(the one before it where they are alike) changed no plate, no mixed roof
and no case of the pose check.
A side that ends where planes alike by every key lie in one line went to
the last of them in the order of the front; it now goes to the one of
them nearest to it along the line, then to the one with the longer side
(mixed roof 2/1/2393: the gable between the bay's front and the house
wall north of it, both the plane `14 - x`, went to the house wall as
drawn, a triangle of its plane that touched none of its face, four faces;
to the front mirrored, three). Of 54,000 plates and
30,000 mixed roofs 25 change. 23 of them depended on the pose before and
21 of those are alike in every pose now: plate 0/9/382 (wrong before and
after) and 19 mixed roofs in their face count only, 2/22/3807 in its
figures too (area 99.4693 to 99.5236, those of its mirror image before);
2/23/1474 and 2/23/3793 still depended on the pose through another
decision (1474 since then no more, MODEL-008). Of the other two 2/23/3101 has one face less and 2/21/3950
changes below 1e-4. No plate right before is wrong or refused, and no
mixed roof built before is refused.
Planes alike by every key were judged by the last of them in the order of
the front: whether the plane had come in over its own wall up to walls
that stand back, and whether those lie on both sides of it. They are now
judged together: the plane has come in only where each of them has, and
the walls that stand back lie before the first of them and after the last
(mixed roof 2/1/2960: the plane `10 - x` of a bay's front and of the house
wall beside it, which starts on that wall's line; as drawn the bay's,
which had come in, ended it on the house wall line and a wall front stood
across the bay, mirrored and turned the house wall's, which had not, let it
go on). No plate and no mixed roof of
the gate (54,000 and 30,000) changes; of the 140 roofs the pose check
found depending on the pose, 2/1/2960 and 2/3/2994 no longer do.

Judged by the surface (math review own-core-42, MATH-005, 2026-12-20):
the plate oracle above compared lines only, so a roof with the right
lines and a face where none belongs inside the walls counted as right
(4/3/5919 and 4/3/2121). The plates are now judged by sampling a grid of
0.083 m inside the walls: exactly one face over each sample, at `6 +`
its Chebyshev distance to the outline of the walls (of the walls with
the closed recess filled where `MODEL-002` closes one), and the plan of
the faces equal to the eave outline plus what is roofed twice. At the
roofs of 2026-12-19 that gives right 35,498, wrong 752, refused 3,416
(by lines 35,547, 703, 3,416): 49 more wrong, not yet put in the classes
of the table, whose counts are by lines. The 38 plates the review found
wrong and the probe did not are wrong by this oracle too; 5 of them only
by plan, each by 2.3e-5 m2 on plates with overhangs of 0.01 (not read
further). Not built: the review's bound for walls whose eave line is not
a side of the eave outline. Asking the bound at every sample just inside
a wall line wherever it lies fails 4 tests
(`a_courtyard_whose_roof_does_not_come_out_is_refused_by_name`,
`a_wall_does_not_stand_back_across_a_wing_as_high_as_itself`,
`a_wall_that_stands_back_with_its_neighbour_is_not_refused_for_having_no_plane`,
`an_overhang_stays_inside_the_eave_outline`): there a plane of another
pitch or height is above the wall's own just inside its line (1.6 m on
the wing); asking it only of walls with a sided stretch, or of walls
without a face all along, failed 4 and 6 tests (2026-12-19).

Open, by mechanism: of the 54,000 plate roofs (modes 0, 1 and 4, seeds
1, 3 and 9, 6,000 each) 39,666 have a notch, bay or wing; 34,344 of
them are right, 1,763 wrong and 3,559 refused (2026-12-19). Every plate
has its eaves at `6 - overhang` and 45 degrees, so every plane is at 6
on its wall line and the roof inside the walls is the roof of the walls
without their overhangs; that is the plate oracle. Each wrong or refused
roof was put in the first class below whose trace (an instrumented copy
of the kernel, not kept) fits it. The example is the one with fewest
walls; outlines run anticlockwise, overhangs follow the walls from the
first point. The lines given are those of the walls' roof, derived by
hand as a wavefront from the walls (heights above ground):

| Mechanism | Wrong | Refused | Smallest example (mode/seed/case) | The walls' roof by hand |
|---|---:|---:|---|---|
| A wall taken without its overhang (the roof closes below its eave in its sweep) still carries a plane ("the overhang of a higher eave has no plane") | 0 | 1,238 | 4/1/1557: `(0,0) (8,0) (8,6) (0,6) (0,4) (-1,4) (-1,3.5) (0,3.5)`, overhangs 0.5, 0.4, 0, 1, 3, 0, 0, 1.5 | ridge `(3,3)-(5,3)` at 9; wing ridge `(-0.75,3.75)-(0.25,3.75)` at 6.25 (1.0 long), valleys from `(0,3.5)` and `(0,4)` to `(0.25,3.75)` |
| An overhang reaches exactly to a facing eave line or to the building: `MODEL-002`'s closure decides (judged below) | 82 | 482 | 1/3/1412: `(0,0) (3,0) (6,0) (6,8) (5.5,8) (5.5,7.6) (5,7.6) (5,8) (0,8)`, overhangs 0, 1.5, 2.5, 2.5, 0.5, 2.5, 0, 0.3, 0.5 | the east side's eave line meets the west side's wall line `x = 5` as the back's eave (at `y = 10.1`) has passed the west main wall's (8.3) but not the east one's (10.5); with the eaves of `MODEL-017` under the notch not derived |
| An overhang would lie below the roof under it ("ENDS", refused as outside the model, below) | 0 | 1,061 | 4/3/1396: `(0,0) (10,0) (10,6) (0,6) (0,4) (-0.25,4) (-0.25,2) (0,2)`, overhangs 1.5, 3, 0, 2, 2.25, 0.25, 0.75, 3 | ridge `(3,3)-(7,3)` at 9; bay ridge `(0.75,3)-(1,3)` at 7 (0.25 long), hips from `(-0.25,2)`, `(-0.25,4)` and valleys from `(0,2)`, `(0,4)` to its ends |
| A wall taken without its overhang carries no plane, but its recess is not closed and the roof along it is not below its plane's start | 0 | 340 | 1/1/351: `(0,0) (10,0) (10,8) (9,8) (9,8.4) (8,8.4) (8,8) (7,8) (0,8)`, overhangs 2.5, 1.5, 0.8, 0.01, 0, 2.5, 0.5, 2.5, 1.5 | ridge `(4,4)-(6,4)` at 10; bay ridge `(8.5,7.5)-(8.5,7.9)` at 6.5 (0.4 long) |
| A wall without a side in the eave outline is not put to wait (passed by an overhang that is not beside it, or by a run not in one line) | 128 | 11 | 4/9/4024: `(0,0) (0.5,0) (1,0) (1,-0.4) (2,-0.4) (2,0) (6,0) (6,8) (0,8)`, overhangs 0.4, 0, 1.5, 0, 0.5, 0.4, 0, 0.5, 1 | ridge `(3,3)-(3,5)` at 9; bay ridge `(1.5,0.1)-(1.5,0.5)` at 6.5 |
| A piece of an overhang's sweep is taken inside the walls, in the strip of a wall that stands back | 329 | 9 | 4/1/697: `(0,0) (0.5,0) (0.5,-1.5) (2.5,-1.5) (2.5,0) (6,0) (6,8) (0,8)`, overhangs 2, 1, 1.5, 1, 0.4, 0, 0.25, 0 | ridge `(3,3)-(3,5)` at 9; bay ridge `(1.5,-0.5)-(1.5,1)` at 7 (1.5 long; ridges 3.5 in all, the kernel gives 3.35) |
| A passed wall that stands back waits and never comes in (refused) | 0 | 136 | 0/3/4364: `(0,0) (0.25,0) (0.5,0) (0.5,-3) (2.5,-3) (2.5,0) (8,0) (8,6) (0,6)`, overhangs 1.5, 0.5, 0.8, 1.5, 0, 1.5, 0.8, 0.5, 0.01 | ridge `(3,3)-(5,3)` at 9; bay ridge `(1.5,-2)-(1.5,1)` at 7 |
| A wall with a side in the eave outline loses it to the overhangs before its plane is over its wall line | 11 | 72 | 1/9/2905: `(0,0) (8,0) (8,0.5) (9,0.5) (9,3.5) (8,3.5) (8,4.5) (8,6) (0,6)`, overhangs 0.5, 1.5, 1.5, 0, 1.5, 0.8, 0, 0.01, 0 | ridge `(3,3)-(5,3)` at 9; bay ridge `(6.5,2)-(7.5,2)` at 7.5 |
| A passed wall waits and never comes in, and the roof is built without it | 148 | 64 | 0/3/1466: `(0,0) (10,0) (10,0.25) (10,0.5) (13,0.5) (13,2.5) (10,2.5) (10,6) (0,6)`, overhangs 0, 1.5, 0, 0.5, 1.5, 1.5, 0.5, 0.01, 0.5 | ridge `(3,3)-(7,3)` at 9; wing ridge `(9,1.5)-(12,1.5)` at 7 (the kernel's ridges come to 7.25 in all) |
| The roof below the overhangs is right at the walls' height, but its lines are put together wrong | 5 | 0 | 1/9/5121: `(0,0) (0.25,0) (0.5,0) (0.5,-1) (1.5,-1) (1.5,0) (2.5,0) (8,0) (8,2) (8.75,2) (8.75,5) (8,5) (8,6) (7,6) (0,6)`, overhangs 0.5, 0.01, 0.5, 0.01, 0.5, 2.5, 0.01, 0.5, 2.5, 1.5, 0.8, 2.5, 0.5, 0.5, 0 | ridges `(3,3)-(5,3)` at 9, `(1,-0.5)-(1,0.5)` at 6.5, `(6.5,3.5)-(7.25,3.5)` at 7.5 (3.75 in all; the kernel gives 4) |
| Other refusal of a wall taken without its overhang | 0 | 1 | 4/1/2040 (18 walls) | not derived |
| Refused by the bound below, right without it | 0 | 2 | | |

The counts are those after the step that a wall of one plane in space
comes in on, the wake in line on either side, the step a passed wall
takes where the plane in line has come out and the wakes at one point
as one event (above, 2026-12-19; the last put one refused roof of the
second class right, 4/3/5000: of 54,000 now 703 wrong, 3,416 refused). Of
the 124 roofs whose passed wall waits since the first and never comes
in, 36 are right now; 85 still wait (with 30 more not put to wait before
that wait now). Of the 95 refusals that moved to the waiting class with
the first (91 of them from a wall taken without its overhang that still
carries a plane), 36 are right now and 45 are refused as an overhang
below the roof under it: the same roofs, refused one step later. Before
these three, they were 1,388; 90 and 491; 1,006; 553; 494 and 51; 324 and 9; 123; 12 and 71; 31 and 48 (3,741 of the
3,742 refusals then; of 54,000: 954 wrong, 3,742 refused; now 703 and
3,417). Of the walls not put to wait, 124 wait now
and never come in (the roof as before): they moved to that class. The
refusals the bound below makes are counted in the class the roof falls in
without it. The first three classes are refusals that a closure or a wall taken
without its overhang leads to, the next five the general rule for passed
walls (above). Tried on 2026-12-19 and not in force: a band whose pieces
run past the ends of its own eave walls keeps there, inside the walls,
only its own plane (and a plane beside it parallel to its own), and gives
the rest up. On the plates it put 327 wrong roofs right, none right
wrong or refused, one refused wrong (mode 0, seed 3, case 1916, 17 walls);
but it changed 6,125 of the 30,000 mixed roofs (area down in 4,691, up in
494), gave 81 more of them a spike in the outline, and gave 11 captured
DACAD roofs other lines (R1_0077, R1_0155, R1_0179, R1_0368, R1_0402,
R1_0543, R2_0170, R2_0467, R2_0813, R2_0900, R2_0989), among them the
plane of a bay's front past the end of the bay's higher side wall, which
DACAD keeps (above).

Open, the first class (a wall taken without its overhang that still
carries a plane, 1,238 refused), split 2026-12-19 by what the carrying
wall does in the sweep of all eave lines: it waits and comes in on its
own line between edges in line (783; smallest 4/1/1557, 8 walls), it has
no side and is not put to wait (411; 4/9/3879, two walls in a row both
lose their sides and the first is not put to wait), it has a side (22),
it waits and comes in at a corner (13), it waits and never comes in (7),
mixed (2). Of the 783, by where its line meets the run in line: on the
side before it (255; 4/3/2395), past the start of that side (248;
1/9/2160), on the side after it (155; 1557), past the end of that side
(121; 1/1/729), elsewhere 43 (the other 416 of the 1,238 come in at no
point in line). 234 have their eave line on the eave line of a wall
facing the same way (in 1557 the bay's front `x = -1` and the wing's
west wall's eave line), which the cleanup takes for a side that does not
grow. By hand on 1557 the wing wall's overhang is the part `x + y > 4`
of its strip, with a valley from `(-1, 5, 5)` to `(0, 4, 6)` and the
bay's north plane `10 - y` under it; on 729 the wing's north wall
(eave 4.5 on `y = 6.5`, past the main north eave line `y = 6.3`) carries
the triangle `(10, 5) (11.5, 5) (11.5, 6.5)` east of the valley `y = x - 5`
with the east wall's plane `16 - x`, from `(11.5, 6.5, 4.5)` to
`(10, 5, 6)`. In both the sweep of all eave lines never has that wall's
eave as a side: the east walls on one line (`x = 12.5`) are joined into
one edge and the wing's north wall waits between it and the wing's east
wall, then comes in at 4.2 on the line of that edge 0.2 past the end of
its piece. No sub-class has been tied to a change local to the wake: the
roof the walls want needs the eave outline to keep the passed eave as a
side from the start, not a different wake.

Decided 2026-12-19 for the class of an overhang that reaches exactly to a
facing eave line or to the building: within `DRAWN_EPS` it meets it
(`MODEL-002`), and the plate oracle does not apply. Such a plate is
judged by the roof of its outline with the closed recess filled (its
mouth bridged in line), the walls' roof that the closure gives where
every plane is at 6 on its wall line; where the eave of the recess's
back reaches out past the nearer main eave line before its sides meet,
the sides vanish and the back's overhang stays out, and the plate is
judged by the walls' roof as before. So judged, of the 1,427 such open
plates 846 are right (642 closed, 204 with the back out first), 93 wrong
(74 neither roof, 19 the walls' roof where the closed one is wanted)
and 488 refused; before, by the plate oracle alone, 720 were counted
wrong and 219 right. Of all 39,666 open plates that makes 34,971 right,
1,136 wrong and 3,559 refused. The smallest right ones, 1/3/2907 and
1/9/2406, are derived by hand in the oracle named in `MODEL-002`, with
the overhang drawn 3 mm short, on and 3 mm past the facing wall: before
2026-12-19 a notch whose sides' overhangs fell 3 mm short stayed open
(ridges 2.75 instead of 2 in the first). The wrong ones are not local
to the closure: in 1/3/1412 the back's eave passes one main eave line
and not the other, and the eaves under the overhangs (above) decide.

A finished roof is bounded by its walls' own planes over their wall
lines: just inside an eave wall's wall line, wherever its eave line is a
side of the eave outline, no face is above that wall's own plane (its
plane at `e + v·tan q` there) by more than `DRAWN_EPS`, but the wall's own
overhang over its own strip (along it as far as the overhangs of the
walls beside it). It is asked of the whole line: every face from where it
begins to lie over the line to where it ends, at whose ends it is highest
(decided 2026-12-25 by the orchestrator; until then in 65 points of each
wall, so a breach between two of them was built, and refused or not by the
scale: a house of five walls whose third wall has another plane 14.8 mm
above its own 39.5 mm along it, and one of four with 23.7 mm at 0.36 m, each
within 30 mm, were built with 25.6941 and 20.9791 m² and are refused). The line is looked at
0.1 mm beside the wall, so a stretch no longer than four times `BESIDE_EPS`
may be none on the wall line and is not asked. Every plane is swept in from its eave line, so the
first plane to reach a point of a wall's line is at most that wall's
own. The bound is not asked within `DRAWN_EPS` of a wall's ends, at a
point that two faces lie over (an overhang over a lower roof: roof
twice), along the edge of a face, of a wall that a parallel plane
of another pitch takes over (`MODEL-008`), of a wall with priority or a
lean, of a wall taken without its overhang, nor of the back of a recess
the overhangs close and its sides (`MODEL-002`). Nor is it asked where
the wall's plane ends on a gable's upright face before it gets to the wall
line: from an inside corner of the two the gable stays on its line while
the eave moves in (`MODEL-003`, `MODEL-005`), and where a corner is drawn
1 cm beside the line of a gable and an eave, the face goes on at a flat
angle through the eave's strip; the wall's plane is the sliver in front of
it, and behind it another plane rightly comes down to the wall line. The
stretch is left out only where that sliver, a face of the wall itself, is
there (2026-12-22, item "gable in line with an eave": the house `7.5 x
12.2` of the oracle with the corner 6 mm to 30 cm out was refused;
2 mm out is in line, `MODEL-026`). It is the same where the wall's plane ends
on the way on the upright face of an eave wall with an overhang, which below its eave
stands on its wall line: behind it that wall's plane is the roof. Three things say
that such a face stands there (decided 2026-12-25 by the orchestrator, math review
own-core-105, GAP-MATH-001): that wall has an inside corner at its end, the way
crosses its line past that end, and the wall's own plane is there more than
`DRAWN_EPS` below the top of the face, that wall's plane on its own line. On the house of
`an_overhang_stays_inside_the_eave_outline`, 218.949154 m² by hand, such a wall's plane
is 0.78 m above over 11 mm of the line (the 65 points had missed it). Of 6,000 houses
around that one 492 are built for this only and meet all three. Of 240,000
drawings with bays, notches and deep overhangs 7 are built for it, and 12 more were by a first form
that asked only which face lies on which side of the line: past an outside
corner, or where the plane goes on above the face. No generated roof of the 60,000 below
needs it. It is asked of a wall
without a face of its own as of any other: a passed wall's eave line is
no side of the outline, so nothing is asked of it there, and where its
eave line is a side the argument holds whatever plane came to lie
there (decided 2026-12-20, the principle that a silently wrong roof is
refused by name or built right: until then a wall without a face was
not asked, and plate 4/1/186, a bay `[-0.4, 0] x [2, 4]` whose 0.4 m
north side has an overhang of 3, was built with neither that side nor
the house wall `(0, 6)-(0, 5)` beside it carrying a face, the bay's west
plane at 6.2 at `(-0.2, 3.9)` where the walls' roof is at 6.1 and the
north plane `12 - y` at 6.5 at `(0.05, 5.5)` where it is at 6.05; it is
refused by name in every pose now). Gate against the roofs before
(cfa7c8b0): of the 54,000 generated plates 29 changed, each from wrong
to refused by name; of the 30,000 mixed roofs 6 changed, from built to
refused by name, each with a face above a wall's own plane on its wall
line by 8 mm (2/22/1729) to 4.2 m (2/21/503); the cut pose check (1,000 roofs each of four kinds) has the same 14
roofs that depend on the pose, and none of the five captured sets changed. Gate for the
whole line (2026-12-25): of 60,000 generated roofs 3 are newly refused, by 8.9, 10.2 and
17.5 mm, 2 are refused for this instead of a missing piece of an overhang, and
none of the five captured sets changed. A roof that breaks it is refused by
name ("the roof is above a wall's own plane over its wall line"); it
holds for any pitches and eave heights. Measured 2026-12-19 on the plate
roofs it refuses 182 of the 1,136 wrong ones (by mechanism: 71 of 83 that
lose a side before the plane is over the wall line, 48 of 79 whose passed
wall never comes in, 51 of 545 not put to wait, 9 of 333 with a piece of
an overhang's sweep in the strip of a wall that stands back, 3 of 93 of
an overhang that reaches exactly) and one counted right by the plate
oracle that is wrong: plate 4/1/4559, where the front of a bay `[0.5, 1]
x [-0.25, 0]` lies at 6.25 on the house wall `(0, 0)-(0.5, 0)` just west
of the bay, where the walls' roof is at 6 along every wall line (decided
2026-12-19: an oracle miss, the plate oracle asks only that the walls'
roof's lines appear, and the refusal stands); of the
30,000 mixed roofs it refuses 73, among them 2/22/1363, whose west plane
rises to 14.4 m over a north wall whose plane is at 8.33 on its line. No
captured roof and no oracle of the repository is refused by it. The 73
mixed roofs it refuses were all read on 2026-12-19, at the point where
the face lies highest above the wall's plane: none is right. By what
lies there they are a neighbour's plane round the wall's corner (26), a
plane of a wall in another direction (23), a parallel plane of the same
pitch from a wall further out (19) and the plane of the wall opposite
(5). Read by hand in full: 2/21/1460 (a 1 m bay whose east side's plane
runs across to the west corner of its front, 3.995 there where the
front's is 3.8 and the west side's 3.009), 2/21/1402 (the house's north
plane runs 0.47 m west over the north wall of a wing, 0.5 above that
wall's plane, which is the lowest there), 2/22/1888 (the east wall's
plane lies at 6.5 over the south wall `(3.5,0)-(4.5,0)`, whose own plane
is at 4.44), 2/21/3732 (a 30 degree side of a bump runs across it over
the 60 degree side opposite, 0.75 above), 2/23/604 (a 30 degree plane
runs 1.7 cm past the hip where it should meet the wall line, 1 cm
above), 2/23/1155 (two walls in one line with planes 1 cm apart, the
higher running past the notch between them over the lower's line,
where `MODEL-008` puts a step), 3/21/1225 (the 60 degree south side of a
0.5 m bump runs over its front, which is lower, and so is the north
side). In 24 of the 73 the wall's own plane is the lowest of all walls'
planes there, in the other 49 the face is above the wall's plane and
another wall's plane is lower still. No exception was added.

Measured and not taken, 2026-12-19: a second bound, that every face lies
in the band of a wall of its plane (between the perpendiculars at the
ends of its eave line, open past an inside corner, within its eave line,
5 mm allowed). On the 54,000 plate roofs it fires on 4,280 of the
34,970 right ones (and 2,773 of the 9,089 closed ones), where an edge
of the wavefront has collapsed and the faces beside it run on past
their walls' ends, as the walls' roof has them; it catches 187 of the
954 wrong ones. Which collapses a rule carries a plane past is the
roof itself, so the bound is no cheaper than building it again. Tried
first without the exceptions for two faces, for a face's edge, for a
wall's ends and for a closed recess, it refused oracles of the
repository (the notch whose back's overhang lies over the low side 1 cm
above it; skyline roofs under overhangs, in turned poses only). A wall's
faces are those labelled with its plane's label (walls in one line with
one profile carry one plane, labelled with the first of them): asked by
the wall's own number, the bound depended on the wall drawn first and
made 11 more of 30,000 roofs depend on their pose; a plane taken over
within `DRAWN_EPS` is no breach up to `DRAWN_EPS` plus `SURFACE_EPS`,
which made 2 more depend on a turn.

Refused by name, as outside the model for now: an overhang that would lie
below the roof under it and a roof put together that fails that check.

- Status: enforced
- Kind: closed-form
- Source: Fable decision 2026-12-14 (Jakub: the own core is to replace the port in full; tested on every roof at hand); geometry of two planes and a wall, derived in the tests named below; DACAD cases C45, C57, C58, C74, C75 give the same lines and area
- Oracle: `crates/tectora-roof/tests/gable_fronts.rs::a_break_of_a_half_hip_in_its_overhang_is_kept`
- Oracle: `crates/tectora-roof/tests/gable_fronts.rs::a_break_of_the_wall_beside_a_gable_is_kept_in_its_overhang`
- Oracle: `crates/tectora-roof/tests/gable_fronts.rs::hips_that_meet_on_a_gables_eave_line_give_one_roof_in_every_pose`
- Oracle: `crates/tectora-roof/tests/gable_fronts.rs::no_part_of_a_gables_overhang_is_bare`
- Oracle: `crates/tectora-roof/tests/gable_fronts.rs::a_break_line_that_ends_on_a_gables_eave_line_is_kept_in_every_pose`
- Oracle: `crates/tectora-core/tests/gable_front_cases.rs::a_gables_overhang_is_roofed_the_same_in_every_pose`
- Oracle: `crates/tectora-core/tests/roof_layers.rs::a_half_hips_overhang_goes_on_over_the_lower_roof_at_every_overhang`
- Oracle: `crates/tectora-core/tests/roof_layers.rs::a_hipped_wing_runs_under_the_verge_of_the_gable_behind_it`
- Oracle: `crates/tectora-core/tests/roof_layers.rs::a_gable_set_back_by_no_more_than_its_overhang_has_one_roof`
- Oracle: `crates/tectora-core/tests/roof_layers.rs::a_cut_corner_has_the_roof_of_the_eave_outline_with_eaves_at_two_heights`
- Oracle: `crates/tectora-core/tests/turned_alike.rs::a_slanted_wall_beside_a_gable_roofs_its_whole_overhang`
- Oracle: `crates/tectora-roof/tests/overhangs.rs::a_wall_cut_off_below_the_overhangs_that_never_comes_in_does_not_refuse_the_roof`
- Oracle: `crates/tectora-roof/tests/closed_forms.rs::a_lower_roof_runs_under_the_overhang_of_a_higher_eave`
- Oracle: `crates/tectora-roof/tests/closed_forms.rs::the_valley_of_a_higher_eave_starts_under_its_overhang`
- Oracle: `crates/tectora-roof/tests/overhangs.rs::a_wing_runs_under_the_verge_of_the_gable_it_meets`
- Oracle: `crates/tectora-roof/tests/overhangs.rs::a_higher_eave_between_an_inside_and_an_outside_corner`
- Oracle: `crates/tectora-roof/tests/overhangs.rs::eaves_at_one_height_do_not_run_under_each_other`
- Oracle: `crates/tectora-roof/tests/overhangs.rs::a_lower_roof_runs_under_the_verge_at_a_step_in_the_eaves`
- Oracle: `crates/tectora-roof/tests/overhangs.rs::a_wall_without_length_at_a_step_in_the_eaves_stands_back`
- Oracle: `crates/tectora-roof/tests/overhangs.rs::the_cheek_beyond_a_gable_stays_on_its_wall_line`
- Oracle: `crates/tectora-roof/tests/overhangs.rs::two_gables_in_line_with_eaves_at_two_heights_share_one_verge`
- Oracle: `crates/tectora-roof/tests/overhangs.rs::a_gable_without_length_keeps_the_verge_of_the_higher_eave_beside_it`
- Oracle: `crates/tectora-roof/tests/overhangs.rs::a_wall_in_line_with_a_gable_that_stands_back_stands_back_with_it`
- Oracle: `crates/tectora-roof/tests/overhangs.rs::a_wall_that_stands_back_with_its_neighbour_is_not_refused_for_having_no_plane`
- Oracle: `crates/tectora-roof/tests/overhangs.rs::a_plane_passes_over_a_higher_wall_beside_it`
- Oracle: `crates/tectora-roof/tests/overhangs.rs::an_overhang_stays_inside_the_eave_outline`
- Oracle: `crates/tectora-roof/tests/overhangs.rs::a_wall_shorter_than_the_overhang_of_a_lower_eave_beside_it_comes_into_the_roof`
- Oracle: `crates/tectora-roof/tests/invariance.rs::a_wall_without_a_side_in_the_eave_outline_from_every_corner`
- Oracle: `crates/tectora-roof/tests/overhangs.rs::a_wall_passed_by_a_lower_overhang_comes_in_as_the_cheek_the_lower_roof_ends_on`
- Oracle: `crates/tectora-roof/tests/overhangs.rs::a_deep_overhang_out_of_a_notch_runs_between_two_higher_eaves`
- Oracle: `crates/tectora-roof/tests/overhangs.rs::a_notch_drawn_millimetres_askew_keeps_its_deep_overhang`
- Oracle: `crates/tectora-roof/tests/overhangs.rs::an_overhang_out_of_a_shallow_notch_goes_on_to_its_own_wall`
- Oracle: `crates/tectora-roof/tests/overhangs.rs::a_hipped_wing_that_reaches_the_higher_wall_before_it_closes_ends_on_it`
- Oracle: `crates/tectora-roof/tests/overhangs.rs::a_hipped_wing_ends_on_a_higher_wall_without_an_overhang`
- Oracle: `crates/tectora-roof/tests/bays.rs::a_bays_front_that_ends_under_the_houses_plane_stays_before_the_house`
- Oracle: `crates/tectora-roof/tests/bays.rs::a_hipped_bay_before_a_house_is_the_roof_by_hand`
- Oracle: `crates/tectora-roof/tests/bays.rs::a_steep_bays_front_between_two_ends_of_the_overhang_is_the_roof_by_hand`
- Oracle: `crates/tectora-roof/tests/bays.rs::the_closed_forms_are_the_roof_told_point_by_point`
- Oracle: `crates/tectora-core/tests/roof_cases.rs::walls_beside_a_wing_have_the_area_by_hand`
- Oracle: `crates/tectora-core/tests/roof_cases.rs::walls_beside_a_bay_with_a_hipped_front_have_the_area_by_hand`
- Oracle: `crates/tectora-roof/tests/overhangs.rs::a_side_wall_under_the_overhang_beside_it_has_no_plane_below_it_either`
- Oracle: `crates/tectora-roof/tests/overhangs.rs::a_low_side_closed_by_the_overhang_of_the_back_keeps_its_plane_under_it`
- Oracle: `crates/tectora-roof/tests/invariance.rs::a_low_side_closed_by_the_overhang_of_the_back_from_every_corner`
- Oracle: `crates/tectora-roof/tests/overhangs.rs::the_plane_beyond_a_notch_above_the_backs_ends_at_its_hip_with_the_low_side`
- Oracle: `crates/tectora-roof/tests/overhangs.rs::the_backs_plane_over_a_low_side_keeps_its_pitch_break`
- Oracle: `crates/tectora-roof/tests/overhangs.rs::a_broken_back_one_plane_as_drawn_with_the_wall_beside_it_keeps_its_break`
- Oracle: `crates/tectora-roof/tests/overhangs.rs::a_back_as_drawn_one_plane_with_the_wall_beside_it_draws_no_line_between`
- Oracle: `crates/tectora-roof/tests/overhangs.rs::a_lower_eave_past_a_wall_without_overhang_runs_under_the_overhang_beyond`
- Oracle: `crates/tectora-roof/tests/overhangs.rs::the_backs_plane_over_a_low_side_ends_in_a_verge_however_high_it_hangs`
- Oracle: `crates/tectora-roof/tests/overhangs.rs::a_run_passed_exactly_between_eave_lines_in_one_line_comes_in_on_its_wall_line`
- Oracle: `crates/tectora-roof/tests/overhangs.rs::walls_waiting_between_the_same_planes_come_in_nearest_first`
- Oracle: `crates/tectora-roof/tests/overhangs.rs::a_plane_beside_an_overhang_is_that_of_a_wall_beside_it_not_one_far_off`
- Oracle: `crates/tectora-roof/tests/invariance.rs::waiting_walls_give_the_same_lines_from_every_start`
- Oracle: `crates/tectora-roof/tests/overhangs.rs::a_plane_goes_on_beside_a_single_wall_that_stands_back`
- Oracle: `crates/tectora-roof/tests/overhangs.rs::walls_in_line_of_which_one_stands_back_give_one_roof_from_every_wall`
- Oracle: `crates/tectora-roof/tests/overhangs.rs::a_house_wall_goes_on_above_a_bay_whatever_the_overhangs_of_its_pieces`
- Oracle: `crates/tectora-roof/tests/overhangs.rs::a_wall_does_not_stand_back_across_a_wing_as_high_as_itself`
- Oracle: `crates/tectora-roof/tests/overhangs.rs::a_wall_shorter_than_the_overhang_beside_it_comes_into_the_roof`
- Oracle: `crates/tectora-roof/tests/overhangs.rs::a_wall_passed_by_an_eave_at_its_own_height_comes_into_the_roof`
- Oracle: `crates/tectora-roof/tests/overhangs.rs::walls_side_by_side_in_one_line_do_not_stand_back_for_each_other`
- Oracle: `crates/tectora-roof/tests/overhangs.rs::a_passed_wall_in_line_with_another_that_stands_back_comes_into_the_roof`
- Oracle: `crates/tectora-roof/tests/overhangs.rs::an_overhang_past_the_whole_wall_that_stands_back_beside_it_stands_back_too`
- Oracle: `crates/tectora-roof/tests/overhangs.rs::walls_in_one_line_that_overhangs_pass_together_all_come_into_the_roof`
- Oracle: `crates/tectora-roof/tests/overhangs.rs::a_wall_stands_back_for_a_short_wall_beside_it_only_where_the_roof_needs_it`
- Oracle: `crates/tectora-roof/tests/overhangs.rs::a_wall_stands_back_for_the_short_wall_beside_it_whatever_meets_that_wall`
- Oracle: `crates/tectora-roof/tests/overhangs.rs::a_wall_that_waits_is_passed_by_a_wall_that_stands_back_elsewhere`
- Oracle: `crates/tectora-roof/tests/overhangs.rs::walls_of_one_line_come_in_alike_from_every_start`
- Oracle: `crates/tectora-roof/tests/overhangs.rs::a_run_passed_round_an_inside_corner_comes_in_alike_from_every_start`
- Oracle: `crates/tectora-roof/tests/overhangs.rs::a_roof_the_sweep_refuses_is_built_from_the_definition`
- Oracle: `crates/tectora-roof/tests/overhangs.rs::a_roof_above_a_walls_own_plane_the_definition_leaves_undecided_is_refused`
- Oracle: `crates/tectora-roof/tests/outside.rs::a_bump_the_sweep_refuses_is_built_from_the_definition_in_every_pose`
- Oracle: `crates/tectora-roof/tests/outside.rs::a_roof_whose_overhang_rule_2_leaves_bare_keeps_the_sweeps_refusal`
- Oracle: `crates/tectora-roof/tests/outside.rs::a_roof_with_a_plane_its_walls_do_not_carry_keeps_the_sweeps_refusal`
- Oracle: `crates/tectora-roof/tests/outside.rs::a_sloping_side_of_a_lower_strip_under_a_higher_plane_is_a_wall_valley`
- Oracle: `crates/tectora-roof/tests/outside.rs::a_band_on_the_hip_of_a_plane_shared_by_two_parallel_walls_is_named_alike_in_every_pose`
- Oracle: `crates/tectora-roof/tests/outside.rs::a_roof_that_fails_the_self_check_of_both_constructions_is_refused`
- Oracle: `crates/tectora-roof/tests/outside.rs::gables_between_two_eave_heights_from_the_definition_have_the_eave_walls_planes_in_front`
- Oracle: `crates/tectora-roof/tests/outside.rs::a_gable_with_or_without_overhang_from_the_definition_continues_the_verges`
- Oracle: `crates/tectora-roof/tests/outside.rs::a_gable_fronted_bay_under_a_higher_eave_is_built_from_the_definition`
- Oracle: `crates/tectora-roof/tests/outside.rs::an_l_shaped_hip_roof_with_a_gable_fronted_bay_is_built_from_the_definition`
- Oracle: `crates/tectora-roof/tests/outside.rs::a_gable_fronted_bay_whose_sides_have_no_overhang_is_built_from_the_definition`
- Oracle: `crates/tectora-roof/tests/outside.rs::half_hips_from_the_definition_are_eave_walls_at_their_height`
- Oracle: `crates/tectora-roof/tests/outside.rs::roofs_in_front_of_a_gable_agree_with_the_oracle`
- Oracle: `crates/tectora-roof/tests/outside.rs::a_ridge_within_drawn_of_a_gables_end_from_the_definition_goes_on_in_front`
- Oracle: `crates/tectora-roof/tests/outside.rs::a_half_hip_only_in_its_overhang_is_the_lowest_plane_there_and_goes_on_through_its_ends`
- Oracle: `crates/tectora-roof/tests/outside.rs::a_band_over_a_gables_front_grows_with_the_gables_overhang_to_its_eave_line`
- Oracle: `crates/tectora-roof/tests/outside.rs::a_gables_wall_under_the_lower_roof_does_not_decide_the_band_above_it`
- Oracle: `crates/tectora-roof/tests/outside.rs::a_band_over_a_bay_with_a_half_hip_grows_with_its_overhang_to_its_eave_line`
- Oracle: `crates/tectora-roof/tests/outside.rs::a_house_band_runs_across_a_hipped_bay_whose_front_ends_on_the_house_wall_line`
- Oracle: `crates/tectora-roof/tests/outside.rs::a_band_past_a_lower_front_that_runs_on_is_as_wide_as_the_plane_behind_it`
- Oracle: `crates/tectora-roof/tests/outside.rs::a_band_past_its_walls_end_goes_on_to_the_hip_it_shares_with_the_plane_beside_it`
- Oracle: `crates/tectora-roof/tests/outside.rs::a_band_of_a_wing_above_the_ridge_goes_on_to_its_hip_with_the_houses_far_plane`
- Oracle: `crates/tectora-roof/tests/outside.rs::a_band_beside_a_valley_that_comes_out_on_its_wall_line_is_not_decided`
- Oracle: `crates/tectora-roof/tests/outside.rs::the_planes_that_pass_along_a_wall_above_the_roof_go_on_over_its_overhang`
- Oracle: `crates/tectora-roof/tests/outside.rs::a_plane_that_rises_to_a_wall_above_the_roof_ends_on_it_in_every_pose`
- Oracle: `crates/tectora-roof/tests/outside.rs::a_band_whose_plane_runs_across_its_wall_line_is_whole_in_every_pose`
- Oracle: `crates/tectora-roof/tests/outside.rs::roofs_over_a_wall_above_the_roof_agree_with_the_oracle`
- Oracle: `crates/tectora-roof/tests/outside.rs::a_band_and_the_plane_beside_it_go_on_wherever_the_foot_of_their_hip_stands`
- Oracle: `crates/tectora-roof/tests/outside.rs::a_band_in_the_place_of_a_bays_side_is_counted_once`
- Oracle: `crates/tectora-roof/tests/outside.rs::a_band_beyond_a_hip_and_a_half_hip_in_its_overhang_agree_with_the_oracle`
- Oracle: `crates/tectora-roof/tests/outside.rs::a_bay_under_the_overhang_beside_it_has_its_own_roof`
- Oracle: `crates/tectora-roof/tests/recess.rs::a_higher_overhang_wider_than_the_recess_ends_on_the_lower_roof_beyond_it`
- Oracle: `crates/tectora-roof/tests/recess.rs::ends_in_one_line_across_a_recess_are_one_surface_over_the_lower_arm`
- Oracle: `crates/tectora-roof/tests/recess.rs::the_sides_of_a_notch_end_on_the_plane_of_its_lower_side`
- Oracle: `crates/tectora-roof/tests/recess.rs::a_closed_notch_with_a_low_back_leaves_the_plain_hip_roof`
- Oracle: `crates/tectora-roof/tests/recess.rs::a_bay_beside_a_lower_arm_has_its_overhang_over_that_arms_roof`
- Oracle: `crates/tectora-roof/tests/recess.rs::a_low_overhang_runs_under_the_eave_beyond_a_notch_it_closes`
- Oracle: `crates/tectora-roof/tests/recess.rs::a_notch_beside_a_higher_wing_does_not_cut_the_roof_under_its_overhang`
- Oracle: `crates/tectora-roof/tests/recess.rs::a_notch_closed_between_level_eaves_does_not_change_the_roof_beside_it`
- Oracle: `crates/tectora-roof/tests/recess.rs::the_roof_beside_a_closed_recess_jumps_where_its_eaves_stop_being_level`
- Oracle: `crates/tectora-roof/tests/recess.rs::two_plates_built_in_one_hand_only_are_one_roof_in_both`
- Oracle: `crates/tectora-roof/tests/recess.rs::a_notch_roofed_over_is_not_the_definitions_roof_though_its_area_is`
- Oracle: `crates/tectora-roof/tests/recess.rs::a_filled_recess_beside_an_open_one_is_refused_with_it`
- Oracle: `crates/tectora-roof/tests/recess.rs::a_half_hip_at_an_inside_corner_has_its_overhang_over_the_wings_roof`
- Oracle: `crates/tectora-roof/tests/recess.rs::a_half_hip_over_a_lower_eave_runs_to_the_valley_with_its_roof`
- Oracle: `crates/tectora-roof/tests/recess.rs::a_plane_gets_to_a_half_hips_wall_before_the_half_hip_starts`
- Oracle: `crates/tectora-roof/tests/recess.rs::a_half_hips_plane_ends_on_the_step_where_the_plane_beside_it_arrived`
- Oracle: `crates/tectora-roof/tests/recess.rs::a_wall_that_ends_under_a_gables_verge_has_its_foot_named_inside_the_walls`
- Oracle: `crates/tectora-roof/tests/recess.rs::a_lower_wall_runs_under_a_gables_verge_and_a_level_one_ends_there`
- Oracle: `crates/tectora-roof/src/roof/search.rs::no_roof_stands_in_for_a_calculation_that_failed`
- Oracle: `crates/tectora-roof/src/roof/search.rs::sweeps_that_broke_off_are_named_beside_a_refusal`
- Oracle: `crates/tectora-roof/tests/outside.rs::roof_is_the_definitions_where_it_is_decided_and_the_sweeps_elsewhere`
- Oracle: `crates/tectora-roof/tests/outside.rs::an_undecided_roof_stops_the_definition_and_both_constructions_are_metered`
- Oracle: `crates/tectora-roof/tests/outside.rs::a_roof_the_sweep_builds_short_of_a_declared_overhang_is_refused_by_name`
- Oracle: `crates/tectora-roof/tests/outside.rs::a_lower_roof_the_sweep_leaves_out_comes_from_the_definition`
- Oracle: `crates/tectora-roof/tests/outside.rs::a_piece_the_sweep_leaves_bare_is_the_definitions_in_every_pose`
- Oracle: `crates/tectora-roof/tests/outside.rs::a_named_bare_strip_is_no_second_roof_missing_in_every_pose`
- Oracle: `crates/tectora-roof/tests/outside.rs::a_roof_that_lacks_an_overhang_over_a_lower_roof_is_refused_in_every_pose`
- Oracle: `crates/tectora-roof/tests/outside.rs::a_stretch_shorter_than_a_millimetre_is_named_alike_in_every_pose`
- Oracle: `crates/tectora-roof/tests/outside.rs::roofs_in_front_of_a_half_hip_or_an_eave_wall_agree_with_the_oracle`
- Oracle: `crates/tectora-roof/tests/overhangs.rs::a_roof_above_a_walls_own_plane_is_found_whichever_wall_labels_the_plane`
- Oracle: `crates/tectora-roof/tests/overhangs.rs::only_the_plane_that_passes_a_high_wall_roofs_its_overhang`
- Oracle: `crates/tectora-roof/tests/outside.rs::a_wall_is_above_the_roof_from_where_its_top_passes_the_planes_on_its_line`
- Oracle: `crates/tectora-roof/tests/outside.rs::a_wall_above_the_roof_takes_nothing_from_the_plane_round_its_corner`
- Oracle: `crates/tectora-roof/tests/outside.rs::a_wall_whose_plane_is_a_face_elsewhere_keeps_its_overhang`
- Oracle: `crates/tectora-roof/tests/outside.rs::a_passed_wall_whose_strip_would_part_the_outline_is_left_out_whole`
- Oracle: `crates/tectora-roof/tests/outside.rs::the_band_of_a_high_wall_ends_where_its_plane_is_the_roof_on_both_sides`
- Oracle: `crates/tectora-roof/tests/outside.rs::a_band_that_ends_on_the_ridge_under_it_is_not_asked_of_a_valley_beyond`
- Oracle: `crates/tectora-roof/tests/outside.rs::a_band_ends_where_its_plane_is_the_roof_on_both_sides_however_faces_are_cut`
- Oracle: `crates/tectora-roof/tests/overhangs.rs::a_short_wall_whose_eave_the_roof_closes_below_has_the_fronts_plane_over_its_overhang`
- Oracle: `crates/tectora-roof/tests/overhangs.rs::a_recess_closed_by_its_sides_overhangs_is_roofed_over_whatever_its_depth`
- Oracle: `crates/tectora-roof/tests/invariance.rs::right_angled_outlines_with_overhangs_above_lower_roofs`
- Oracle: `crates/tectora-roof/tests/overhangs.rs::a_wall_beside_one_of_its_plane_in_line_comes_in_on_the_step_from_every_pose`
- Oracle: `crates/tectora-roof/tests/overhangs.rs::a_wall_beyond_one_of_its_plane_in_line_comes_in_on_the_step_from_every_pose`
- Oracle: `crates/tectora-roof/tests/overhangs.rs::a_passed_wall_takes_the_step_where_the_plane_in_line_has_come_out`
- Oracle: `crates/tectora-roof/tests/overhangs.rs::a_passed_wall_takes_the_step_beside_a_narrow_bay_from_every_pose`
- Oracle: `crates/tectora-roof/tests/overhangs.rs::twin_walls_in_the_line_of_a_wing_do_not_stand_back_together`
- Oracle: `crates/tectora-roof/tests/overhangs.rs::notch_sides_that_come_in_with_the_back_at_one_point_keep_their_overhangs_in_every_pose`
- Oracle: `crates/tectora-roof/tests/overhangs.rs::the_notch_side_its_roof_closes_below_has_no_overhang_in_every_pose`
- Oracle: `crates/tectora-roof/tests/overhangs.rs::of_two_notch_sides_only_the_one_its_roof_closes_below_loses_its_overhang_in_every_pose`
- Oracle: `crates/tectora-roof/tests/overhangs.rs::the_plane_beside_a_step_lies_over_the_long_overhang_from_its_own_eave`
- Oracle: `crates/tectora-roof/tests/overhangs.rs::a_gable_in_line_with_a_strips_end_elsewhere_does_not_make_it_a_verge`
- Oracle: `crates/tectora-roof/tests/overhangs.rs::the_plane_of_a_narrow_bay_lies_over_both_strips_beside_it_from_its_own_eave`
- Oracle: `crates/tectora-roof/tests/overhangs.rs::a_passed_wall_whose_step_has_no_length_where_its_line_reaches_it_comes_in_at_the_corner`
- Oracle: `crates/tectora-roof/tests/overhangs.rs::a_passed_wall_still_upright_where_the_edges_beside_it_meet_in_line_waits_for_the_step`
- Oracle: `crates/tectora-roof/tests/points.rs::an_eave_millimetres_below_another_is_no_lower_roof_under_its_overhang`
- Oracle: `crates/tectora-core/tests/dacad_cases.rs::own_core_differs_from_dacad_only_where_listed`
- Oracle: `crates/tectora-core/tests/own_joined.rs::a_wing_plane_millimetres_under_the_house_overhang_is_one_plane_with_it`
- Oracle: `crates/tectora-roof/tests/overhangs.rs::a_notch_side_that_carries_a_plane_without_its_overhang_keeps_it_in_every_pose`
- Oracle: `crates/tectora-roof/tests/overhangs.rs::walls_of_one_plane_that_stand_back_on_two_wall_lines_are_two_edges_in_every_pose`
- Oracle: `crates/tectora-roof/tests/overhangs.rs::notch_sides_whose_eave_lines_leave_the_notch_open_keep_their_overhangs_in_every_pose`
- Oracle: `crates/tectora-roof/tests/overhangs.rs::a_back_between_sides_whose_eave_lines_lie_on_each_other_keeps_its_plane_in_every_pose`
- Oracle: `crates/tectora-roof/tests/overhangs.rs::a_back_between_sides_whose_eave_lines_lie_on_each_other_stays_under_the_house_roof`
- Oracle: `crates/tectora-roof/tests/overhangs.rs::a_lower_roof_runs_under_an_overhang_beside_a_wall_that_stands_back_for_a_short_wall`
- Oracle: `crates/tectora-roof/tests/overhangs.rs::an_overhang_beside_a_short_wall_is_decided_at_that_overhang_in_every_pose`
- Oracle: `crates/tectora-roof/tests/overhangs.rs::a_wall_does_not_stand_back_for_a_short_wall_on_a_roof_that_is_refused_in_every_pose`
- Oracle: `crates/tectora-roof/tests/overhangs.rs::a_lower_walls_own_strip_lies_under_the_overhang_that_passes_it_in_every_pose`
- Oracle: `crates/tectora-roof/tests/overhangs.rs::a_wall_does_not_stand_back_for_a_short_wall_whose_plane_it_would_cover_in_every_pose`
- Oracle: `crates/tectora-roof/tests/overhangs.rs::a_wall_stands_back_for_a_short_wall_whatever_a_defect_at_another_wall_in_every_pose`
- Oracle: `crates/tectora-roof/tests/overhangs.rs::a_plane_goes_on_from_under_one_overhang_to_the_next_in_every_pose`
- Oracle: `crates/tectora-roof/tests/overhangs.rs::a_plane_does_not_go_on_under_the_overhang_of_a_level_eave_in_any_pose`
- Oracle: `crates/tectora-roof/tests/overhangs.rs::a_plane_does_not_stay_under_the_wrap_of_a_level_eave_outside_the_walls_in_any_pose`
- Oracle: `crates/tectora-roof/tests/overhangs.rs::a_plane_past_another_walls_line_is_not_carried_on_in_any_pose`
- Oracle: `crates/tectora-roof/tests/overhangs.rs::a_plane_goes_on_no_farther_than_the_wall_across_in_any_pose`
- Oracle: `crates/tectora-core/src/own/near_level.rs::eaves_less_than_a_centimetre_apart_are_told_in_every_pose`
- Oracle: `crates/tectora-core/src/own/near_level.rs::a_gable_between_the_eaves_is_told_and_a_rectangle_is_not`
- Oracle: `crates/tectora-core/src/own/near_level.rs::eaves_in_line_less_than_a_centimetre_apart_are_told_in_every_pose`
- Oracle: `crates/tectora-roof/tests/outside.rs::a_rectangle_with_four_overhangs_agrees_with_the_definition`
- Oracle: `crates/tectora-roof/tests/outside.rs::an_l_shaped_plate_agrees_with_the_definition`
- Oracle: `crates/tectora-roof/tests/outside.rs::a_plate_with_a_bay_agrees_with_the_definition`
- Oracle: `crates/tectora-roof/tests/outside.rs::a_rectangle_with_two_pitches_agrees_with_the_definition`
- Oracle: `crates/tectora-roof/tests/outside.rs::a_jog_with_a_straight_eave_from_the_definition_is_one_plane_counted_once`
- Oracle: `crates/tectora-roof/tests/outside.rs::a_hip_continued_outside_the_walls_from_the_definition_is_one_line`
- Oracle: `crates/tectora-roof/tests/outside.rs::a_cheek_top_from_the_definition_ends_at_its_walls_end`
- Oracle: `crates/tectora-roof/tests/outside.rs::a_higher_band_from_the_definition_goes_on_past_its_walls_end_over_the_lower_roof`
- Oracle: `crates/tectora-roof/tests/outside.rs::a_higher_band_of_a_lower_eave_from_the_definition_goes_on_and_the_roof_below_ends`
- Oracle: `crates/tectora-roof/tests/outside.rs::a_strip_against_a_higher_strip_in_line_from_the_definition_has_its_wall_valley`
- Oracle: `crates/tectora-roof/tests/outside.rs::the_step_between_two_strips_in_line_is_a_wall_valley_under_the_higher_verge`
- Oracle: `crates/tectora-roof/tests/outside.rs::overlapping_wraps_from_the_definition_give_the_lower_plane`
- Oracle: `crates/tectora-roof/tests/outside.rs::a_front_beside_joined_wraps_from_the_definition_is_joined_across_their_hips`
- Oracle: `crates/tectora-roof/tests/outside.rs::an_inside_corner_of_two_pitches_is_built_from_the_definition`
- Oracle: `crates/tectora-roof/tests/outside.rs::a_wrap_from_the_definition_lies_in_front_of_its_neighbours_run`
- Oracle: `crates/tectora-roof/tests/outside.rs::a_strip_on_a_carried_stretch_shorter_than_drawn_is_not_roofed_from_the_definition`
- Oracle: `crates/tectora-roof/tests/outside.rs::wraps_past_a_corner_from_the_definition_agree_with_the_oracle`
- Oracle: `crates/tectora-roof/tests/outside.rs::planes_caught_up_behind_the_line_agree_with_the_oracle`
- Oracle: `crates/tectora-roof/tests/outside.rs::a_valley_across_a_joint_of_a_run_from_the_definition_is_kept_in_every_pose`
- Oracle: `crates/tectora-roof/tests/outside.rs::an_eave_that_ends_on_the_gable_beside_it_is_no_breach`
- Oracle: `crates/tectora-roof/tests/pitches_apart.rs::a_band_goes_on_over_a_wing_of_another_pitch_as_far_as_its_plane_stands_behind_it`
- Oracle: `crates/tectora-roof/tests/pitches_apart.rs::a_band_does_not_go_on_beyond_the_eave_of_the_plane_beside_it`
- Oracle: `crates/tectora-roof/tests/pitches_apart.rs::two_bands_go_on_over_a_bay_of_another_pitch_to_the_step_between_them`
- Oracle: `crates/tectora-roof/tests/pitches_apart.rs::a_higher_bay_of_another_pitch_ends_at_a_step_over_the_house`
- Oracle: `crates/tectora-roof/tests/pitches_apart.rs::a_steeper_bay_ends_at_its_ridge_on_the_houses_plane`
- Oracle: `crates/tectora-roof/tests/pitches_apart.rs::a_lower_building_of_another_pitch_runs_in_under_the_higher_overhangs`
- Oracle: `crates/tectora-roof/tests/pitches_apart.rs::a_flatter_wing_runs_in_behind_the_wall_line_of_the_steeper_house`
- Oracle: `crates/tectora-roof/tests/pitches_apart.rs::a_steeper_bay_under_the_eave_beside_it_is_built_from_the_definition`
- Oracle: `crates/tectora-roof/tests/pitches_apart.rs::a_level_top_at_a_cheeks_foot_is_named_alike_on_both_hands`
- Oracle: `crates/tectora-roof/tests/pitches_apart.rs::a_plane_does_not_take_over_a_wall_that_only_its_eave_line_is_in_line_with`
- Oracle: `crates/tectora-roof/tests/pitches_apart.rs::walls_in_line_at_two_heights_part_at_a_step_on_two_sides_of_a_house`
- Oracle: `crates/tectora-roof/tests/pitches_apart.rs::walls_in_line_a_few_centimetres_apart_on_their_line_part_at_a_step`
- Oracle: `crates/tectora-roof/tests/pitches_apart.rs::a_plane_beside_a_walls_own_goes_on_before_it_where_the_run_passes_its_end`
- Oracle: `crates/tectora-core/tests/scaled_and_moved.rs::a_plane_goes_on_over_a_raised_wall_from_five_millimetres_on`
- Oracle: `crates/tectora-core/tests/scaled_and_moved.rs::a_wall_carries_its_plane_from_five_millimetres_on`
- Oracle: `crates/tectora-core/tests/scaled_and_moved.rs::overhangs_that_pass_each_other_by_a_centimetre_close_a_recess`
- Oracle: `crates/tectora-core/tests/scaled_and_moved.rs::an_edge_over_a_lower_roof_is_one_eave_line_in_both_hands`
- Oracle: `crates/tectora-core/tests/scaled_and_moved.rs::a_face_that_ends_in_front_of_a_gable_leaves_a_step_in_both_hands`
- Oracle: `crates/tectora-core/tests/scaled_and_moved.rs::a_roof_above_a_walls_own_plane_is_refused_wherever_along_the_wall`
- Oracle: `crates/tectora-core/tests/scaled_and_moved.rs::a_plane_that_ends_on_an_upright_face_is_not_asked_behind_it`
- Oracle: `crates/tectora-core/tests/scaled_and_moved.rs::a_plane_above_a_walls_own_past_an_outside_corner_is_refused`
- Oracle: `crates/tectora-core/tests/scaled_and_moved.rs::a_roof_steps_with_the_scale_where_a_drawn_difference_passes_five_millimetres`
- Oracle: `crates/tectora-core/tests/check_cases.rs::a_gable_drawn_beside_an_eave_line_is_built_as_drawn`

### MODEL-018 Several buildings are one roof

Every building is a solid: its walls, filled up to its roof. Its overhangs
are surface only, also the overhang of a higher eave over a lower roof of
the same building (`MODEL-017`): there the solid ends at the lower roof. Each building's roof is the roof it has alone
(`MODEL-001` to `MODEL-017`), and of it there stays:

- A point of a roof stays unless it lies inside the solid of another
  building: inside that building's walls and below its roof.
- A roof that runs under the overhang of another roof stays, as far as the
  other building's wall (`MODEL-017`). Only where two overhangs from eaves
  at one height, within `DRAWN_EPS`, cross each other (over the plan they share each is the
  higher one somewhere) does each end on the other: they meet in a valley
  from the corner of their eaves, the way they do on one building, and in a
  gutter where they meet level. Higher is by more than `DRAWN_EPS`, measured
  square to the steeper of the two: nearer they lie on each other as drawn, and
  two that only touch along a line do not cross because corners rounded to
  millimetres put one a hair through the other (math review nonsense-102b,
  MATH-001: a gable house of 12 x 8 m and a hipped garage of 5.8 x 4 m, 1.2 m apart,
  fronts in one line, 40 degrees, 0.8 m of overhang, have
  `(13.6 · 9.6 + 7.4 · 5.6 − 0.08) / cos 40°` = 224.427 m²; in 12 of 72 turns
  2.3 m² and 4.8 m of eave were gone. So a wing on the house's corner has the
  same roof 0.3 or 4 mm beside it, GAP-MATH-001 there). Two overhangs
  whose walls face each other are measured in plan instead: over the gap between the walls each
  rises above the other by the gap times its slope, and they cross where that is
  more than `DRAWN_EPS` of plan (half the difference of the two slopes, times
  `DRAWN_EPS`), so where their walls are more than `DRAWN_EPS` apart; nearer the
  gutter lies on the walls, and further apart there is one, halfway between them
  (math review nonsense-102c, MATH-001: hipped roofs of 25 degrees with 0.8 m of
  overhang on walls 8 mm apart have one gutter of 3.008 m; measured square it was
  booked beside each wall, 6.02 m). Inside that tolerance, where neither of the
  two is higher by more than it anywhere, they are one surface as drawn: each ends
  on the other, it is counted once, and the line where they meet is one line. So of the
  two overhangs: both higher somewhere, they cross; neither, they are one
  surface; only one, it runs over the other. The last is a step still, at that
  tolerance instead of at nothing. Overhangs from eaves at two heights cut
  nothing: each runs on under the other as far as that building's wall,
  and its eave is counted there (DACAD's sample 3D_TIE: a turret's roof
  under the verge overhang of the house beside it). Of two dormers see
  below. Of two buildings that stand corner to corner, as the two rooms of
  `MODEL-002` do, each ends on the other also as far as the higher overhang
  comes in over the walls: with other pitches the valley runs there, and the
  roof under it was counted a second time (decided 2026-12-24, math review
  own-core-90, MATH-008: rooms of 35 and 50 degrees with 0.5 m of overhang,
  0.0268 m² of plan twice; two buildings that share more than a corner are as
  they were). So the roof jumps where the eaves come `DRAWN_EPS` apart: two gable
  houses of 12 x 8 and 12 x 6 m, 1.2 m apart, with 40 degrees and 1 m of
  overhang have `14 * 17.2 / cos 40 = 314.342` m² level and
  `14 * 18 / cos 40 = 328.963` further apart. Of more than two eaves, of two
  buildings or of several side by side whose overhangs cross, the groups of
  `MODEL-008` say which are level: of three such houses at 3.0, 3.004 and 3.008 the
  first two meet in a gutter and the third, 8 mm above the lowest, runs under and
  over its neighbour (decided 2026-12-24, math review own-core-93, MATH-005: two
  by two all three were level, and of two rooms at 3.0 / 3.004 and 3.008 one pair
  of walls was and the other not, 86.980 m² for 71.5 / cos 35 = 87.285). As on one building
  (`MODEL-017`) eaves less than a centimetre apart are told on both sides of
  it, by each of the two buildings with its own wall: of all the pairs of
  walls whose overhangs cross and differ so, the two nearest to each other,
  then the longest (decided 2026-12-23, math review own-core-87,
  GAP-MATH-002: the jump was at 1 µm, and nothing told it).
  The overhang of a wall is one overhang, whatever planes pass over it (decided
  2027-01-02, hunt JOIN-R1-01): of two buildings of one pitch with level eaves it is
  asked of the two overhangs as wholes whether they cross, over each piece of plan
  they share, not plane by plane. Where they do, the overhang before a stretch of wall
  that stands in the other building, or within `DRAWN_EPS` of its wall, ends under all
  the planes of the other overhang: the roof behind it is in that building, and no
  strip of it hangs alone under the verge. So where nothing of one building comes out
  of the other's roof again the two have the area of the one building with their common
  outline. A wing of 5 m before a house of 12 x 8 m, its west wall in line with the
  house's west gable, all at 40 degrees with 0.5 m of overhang, has `(13 · 9 + 6 · 5) /
  cos 40` = 191.895 m² and `T` 30 m from 2.5 to 5 m deep into the house, and again
  drawn through it; past the house's ridge it had up to 2.6 m² and 3.5 m of eave more.
  At the other depths its own north gable stands out of the house's slope, and its
  verge overhang and the slope below are both roof (first sentence above): `((d -
  5)² - max(d - 5.5, 0)²) / cos 40` more for `d` from 5 to 7.5 m, 194.179 at 7 m. An
  overhang whose own roof goes on behind it under the other's verge is asked plane by
  plane as before, and so are two pitches, two buildings with a gap between their walls
  and two corner to corner.
  Where a level overhang ends so and the other roof's edge above it stands more than
  `DRAWN_EPS` higher somewhere along it, it ends there as on a wall: the edge is the
  wall abutment of `MODEL-010`, `WS` on a slope, `WV` at the top of its plane, `WH` at
  its bottom (decided 2027-01-02, hunt GAP-JOIN-R1-01; DACAD books such edges `WS`
  on captured M3_0127 and M3_0327 and none on M3_0020 and M3_0195). A hipped house of 11 x 7 m, 25 degrees, 1 m beside the
  gable of a garage of 4 m, 30 degrees, 0.8 m of overhang, has `WH` `5.6 - 2 · 0.6 tan
  25 / tan 30` = 4.631 m below the garage's verge. An edge that the other roof covers on
  both sides is in the roof and no line, and one no higher than that is one surface with
  the other as drawn.
- Where faces of two buildings are one plane as drawn, the common part is
  counted once: with the building whose face lies within the other's in
  plan (a box drawn in the house's own roof plane keeps its face, and the
  house's face is what lies around it), and where neither lies within the
  other (or each does: the same face twice), with the building that comes
  first. No line runs between them. A line both have is counted once, with
  the building that comes first. Two parallel
  faces no more than `DRAWN_EPS` apart, measured square to them, are one
  surface as drawn (`MODEL-021`: an eave height typed to the centimetre),
  and a line of one building that lies that close to such a surface with
  the surface on both sides of it is no line. So are two faces of two
  buildings (not of a dormer) that are not parallel but of one pitch, their
  eaves turned against each other by no more than a ridge is against its wall
  (`RIDGE_TURN`), where over all the plan they have in common they are nowhere more
  than `DRAWN_EPS` apart and the houses stand beside each other (the centre of the
  walls of neither inside the walls of the other; a building on top of another keeps
  the old count: open, below): the fronts of two houses in one line, one of them drawn a little askew (math review nonsense-102c, MATH-002: gable houses of 12 x 8 and
  6 x 5 m, 0.6 m apart, 40 degrees, 0.8 m of overhang, have `176.76 / cos 40°` =
  230.744 m² in one line and 230.71 with the second askew by 0.1 degrees; the
  overhangs' common plane was counted twice, 235.04). Planes of one pitch askew by
  no more than that and farther apart than `DRAWN_EPS` somewhere end on each other
  where they cross at all (open, below). Lines of two buildings are
  one line only where they lie on each other, or where two of them that
  are no edges of a roof run side by side within `DRAWN_EPS` of each
  other (one roof meets the other within that of the other building's
  wall). Each of the two is taken as its whole line: all its pieces of
  its building and kind that lie on it and touch, however the join parts
  it. Over the stretch the two whole lines share, if it is longer than
  `DRAWN_EPS`, they are one line where their distance in space stays
  within `DRAWN_EPS` everywhere on it, whether they cross in it, meet at
  an end of it or neither; where it exceeds `DRAWN_EPS` anywhere on it
  they are two lines over all of it. (Both are straight, so the distance
  at the two ends of the stretch decides.) Where they are one, the strip
  between them is narrower than drawn and is not built (a face the
  strips take whole is not built, and what a chimney or opening took of
  it is not listed: the openings list what the faces lose), and of the two
  the line of the kind named first in `MODEL-010` stays (a gutter, not
  the rear abutment 1.7 mm beside it); the line that goes goes to its
  end where no more than `DRAWN_EPS` of it is left beyond the stretch.
  So too within one building, between a line its roof has alone and a
  line where a face of it ends on another (a dormer's ridge and the
  gutter, micrometres beside it, where the next dormer of the same
  building passes it: one ridge, not a ridge and a gutter); of one kind
  the line its roof has alone stays. Two lines a roof has alone are its
  own (`MODEL-010`), and two lines where its faces end on others bound a
  strip of its own roof: both stay where that strip is roof as drawn.
  Abutments of two roof faces that each end on a wall, at lines within
  `DRAWN_EPS` of each other with the roof faces on their outer sides (two
  roofs meeting on one wall line), are one line, as above. Two upright
  faces facing each other with only a slot of roof narrower than
  `DRAWN_EPS` between them (two dormer walls 3 mm apart, a wall beside
  the upright face under a raised dormer end) carry none: the slot is no
  roof (the strip rule below) and no roof meets either wall there, so
  neither has an abutment, for every gap up to `DRAWN_EPS`; at a gap of 0
  they are wall to wall. It is the rule by which a wall within
  `DRAWN_EPS` inside an eave takes that stretch of eave (`MODEL-020`).
  Lines
  that lie on each other, within `SURFACE_EPS`, are one over any length,
  also over less than `DRAWN_EPS`, of two buildings or of one. An edge
  of a roof (an eave, a verge) is not compared with a line beside it farther than
  `SURFACE_EPS` off: what lies between it and the wall of another building, a chimney,
  an opening or a tower's shaft within `DRAWN_EPS` of it is a strip that is no roof,
  and the edge goes with it (below). Two eaves side by side within `DRAWN_EPS` are
  one line (below).
  What is drawn farther apart is built as drawn. A strip of roof
  narrower than `DRAWN_EPS` that the join leaves of a face is no roof and
  carries no lines (review own-core-45 GAP-MATH-002 and MATH-003,
  decided): between two sides of what is left of the face that face each
  other and run side by side within `DRAWN_EPS` in plan, measured as lines
  are above (whole sides, within it at both ends of the stretch they
  share, over more than `DRAWN_EPS`), at least one of them where another
  roof or wall took the face, the face is not built, and the lines on the
  strip's two sides are one line, the other roof's. So too beside
  a chimney, an opening or a tower's shaft (`MODEL-019`; decided 2026-12-31, hunt
  MATH-01): a block whose side lies within `DRAWN_EPS` of an eave, a ridge, a hip, a
  valley, a break or a verge, of a wall the face ends on or of another block is flush with
  it. What lies between is not built, whatever bounds it on the other side, and
  carries no line; a strip beside which the roof goes on in one plane (a house given
  as two buildings, cut 3 mm from the chimney) is none. A face narrowing to a
  corner of more than a degree is no strip (its two sides meet at an end
  of what they share), and a strip no wider than `PIECE_EPS` is the
  join's rounding, not drawn. Nor is a strip both of whose sides end on
  another roof or the host: what is booked there is what the lines side
  by side above give. A strip both of whose sides end on upright faces
  (walls, or the upright face under a raised dormer end) is a slot
  between two walls: it is not built and carries nothing, no abutment
  on either side and nothing carried over it (decided, replacing the
  earlier decisions of review own-core-43 GAP-MATH-003 and own-core-45
  GAP-MATH-002 for this case: the harness job 62, two dormer walls 3 mm
  apart, kept an abutment in the slot; review own-core-48 GAP-MATH-003;
  `own_joined.rs::two_walls_facing_each_other_across_a_slot_narrower_than_drawn_carry_no_abutment`:
  two shed dormers' upright cheeks 0 to 5 mm apart carry no line along
  their feet, 6 mm apart each its `WS` of 1 / cos 35 = 1.220775 m). So a dormer's cheek strip left 0.1 mm wide
  beside the verge overhang of another dormer above it has no eave and
  no abutment, as with no strip (the harness job 68743: 1.81 m of eave
  and 1.87 m of front abutment came and went with 0.1 mm of sideways
  shift), and a face of another building in the plane of the roof on a
  line's other side, across such a strip, is one surface with it: a hip
  of a dormer whose front lies a fraction of a millimetre above another
  dormer's cheek face beside it is no line (the harness job 4645). That
  is asked of lines where faces meet, not of an abutment, which has roof
  on one side only (the harness job 15316: asked of it too, one pose lost
  2.7 cm of a dormer's wall on another dormer's cheek;
  `own_joined.rs::an_abutment_beside_another_dormers_overhang_is_the_same_in_every_pose`).
  It is asked only across an edge of the other face that runs along the
  line within a degree: what lies between the line and an edge turning from it by more
  is a face narrowing to a corner, built, and the line beside it stays
  (review own-core-47 MATH-002; the harness job 65765: a verge of
  0.14489 m beside a cheek face narrowing at 6.98 degrees lost 3.8 cm
  where a chimney's side cut it in one pose;
  `own_joined.rs::a_verge_beside_a_face_narrowing_to_a_corner_is_whole_in_every_pose`).
  A face is one surface with
  an earlier building's only where that building's face is counted, so
  that no plan is left without a roof; a face that lies within a later
  building's is cut by the whole of that face. Open: where three buildings give
  one plane step by step, each within the tolerance of the next and the
  first and last not, the area is right but which of them is counted
  where, and so which of their lines are left, depends on their order.

The lines follow from what stays. Where a roof ends on another roof the line
is a valley; level, with both planes rising away from it, a gutter (`S`),
and with one plane going on at another pitch a break. Whether such a line
is level is asked of the whole line (`MODEL-010`): all its stretches on one
line in space that touch, from the faces on both its sides, taken
together, however the join cuts the faces into pieces (a valley falling
4.9 mm per metre was a gutter in its pieces under a metre, which lay
otherwise in another pose); so too where a dormer meets the roof it
stands on (`MODEL-020`), and where a roof ends on another building's
wall (a wall abutment rising 6 mm over 6 m is `WS` in every pose, not
level in pieces). Such a line is level as its two outermost points
are. Two stretches are on one line where each lies on the line
through the other: a piece a few tenths of a micrometre long where a
valley leaves the end of a gutter lies on both, but neither lies on it,
and it joins nothing (it is named as the longest line it lies on).
Lines where two planes meet within `DRAWN_EPS` of each other are one
line here too: two such whole lines (each its stretches on one line in
space, from its outermost points), each longer than `DRAWN_EPS`, in line
within a degree, each within `DRAWN_EPS` of the line through the other,
that touch or overlap, are named together; wall abutments are not
named so (above) (decided; the harness job 89580: a second dormer's
0.2001 m of valley with the house, 0.1 mm beside the first one's 8.2614 m
and going on from its end, was named a level gutter alone; together they
fall 6.35 cm: one valley;
`own_joined.rs::a_valley_of_two_dormers_in_one_surface_is_named_as_a_whole_in_every_pose`). A
line takes the name of a longer one only where that one's line passes
through both of its outermost points (review own-core-47 MATH-003; the
harness job 88500: a level gutter of 0.956 m with a piece 0.35 um long
at the corner of a valley was a valley as drawn and a gutter moved;
`join/tests.rs::a_gutter_with_a_piece_at_a_valleys_corner_keeps_its_name`). Where a roof ends on
another building's wall the line is a wall abutment: `WS` on a slope, level
at the top of the plane `WV`, level at its bottom `WH`. It is that along the
whole of every wall, also where two walls of that building lie on one line and
from whichever corner its outline starts (`MODEL-012`): the triangles an
outline is cut into for the join each have an area. Three corners in line (the
sides at the middle one span no more than `POINT_EPS` times their length
together) make no triangle, and no triangle's new side passes another corner
within `POINT_EPS` while the outline can be cut without one (decided 2026-12-31, hunt
JOIN-R1-05: a triangle of 1e-14 m² between two walls in line took the wall, the
real one beside it had none, and a wing with a Z for its outline lost 1.53 m of
6.71 m of `WS` from one of its eight corners). So is an eave that
lies on the wall of another building where that building stands above it
(just outside the eave is inside its walls, under a roof that is more
than `DRAWN_EPS` above the eave on the eave's own line): a rear abutment, no eave.
An eave that ends no more than `DRAWN_EPS` short of the wall lies on it. DACAD books an
eave there. So too a dormer's eave on the wall of another dormer that
stands above it (a dormer 0.2 m higher wall to wall, or the upright
cheek of a shed dormer, review own-core-44 GAP-MATH-002), and a
dormer's eave on the wall of another building that stands above it,
where the wall shows above the eave by more than `DRAWN_EPS` (review
own-core-45 GAP-MATH-003, decided: a gable dormer's eave of 0.7321 m on
the wall of a building whose roof stands 2 m above it was an eave). So
too a dormer's raised level end (`MODEL-020`) on the wall of another
dormer, over the stretch where that wall stands above it by more than
`DRAWN_EPS` (a wall lower than that is no wall): `WH` where the end is an
eave, `WV` where it is a shed top, and the rest of the end named as
before; and a verge of another part against the upright face under a
raised end is a sloped abutment `WS` on that face where the face stands
above it by more than `DRAWN_EPS` (decided, review own-core-51 MATH-001
and GAP-MATH-002; the harness job 41753: a gable dormer's raised end
0.025 mm in front of another gable dormer's front, `WH` 1.015950 between
`T` 1.447025 and 4.420025, and that front's verges `WS` 0.149362 each
below `OR` / `OL` 0.732527;
`own_joined.rs::a_raised_dormer_end_on_the_wall_of_a_higher_dormer_is_a_rear_abutment_in_every_pose`,
`own_joined.rs::a_verge_against_the_upright_face_under_a_raised_dormer_end_is_a_wall_abutment_in_every_pose`).
The abutment runs as far as the end stands above the roof, wherever that
wall's own host lies (the harness job 40770: `WH` 1.139925 up to the hip
where the end meets the roof, not 1.0 up to the wall's ridge;
`own_joined.rs::a_raised_end_on_a_higher_dormers_wall_is_an_abutment_as_far_as_it_stands_above_the_roof`).
Of two
dormers an overhang is counted only where no roof of the other dormer
lies above it, whatever the heights of their eaves and whether or not
the two overhangs cross; where they cross they meet in a gutter or a
valley (review own-core-45 MATH-001 and GAP-MATH-001, decided). So two
dormers wall to wall whose eaves differ meet in one gutter over the
whole length their roofs meet, and neither eave runs on under the
other's overhang (review own-core-44 MATH-001). What stays is the roof
seen from above, so it changes continuously with the dormers' heights
and positions: before, it was asked face pair by face pair whether two
overhangs cross, and a gable dormer nested in a shed dormer on common
cheek lines kept 3.5 m2 of overhang under the shed's with eaves at
4.999 m and lost it at 5.001 m (the harness job 62473); a lower
dormer's front strip stopped in the air under the higher one's ridge,
and an island of the higher one's overhang stayed beyond the gutter
(5119). Two gable dormers on one first cheek, A 2 m wide from 4.0 m and
B 1 m wide from 4.4 m, cheeks at 35 degrees with 0.2 m overhangs: A's
first cheek strip lies 0.4 m under B's all along and is not built (no
eave, valley or front abutment of its own), A's front strip is under B
up to where B's second face crosses A's first, x_g = 2.5 + 0.2 / tan 35
from the common cheek, and B's strip beyond the second face's cheek
lies 0.3 m under A and is not built either
(`own_joined.rs::a_dormer_overhang_under_another_dormers_roof_is_not_built_in_every_pose`).
Another dormer's roof is there only where that dormer has a roof, above
the roof it stands on: under its cheek overhang as drawn where it lies
below that roof, a dormer's overhang and its lines stay (review
own-core-45 MATH-005, decided; the harness job 65160, a verge OR of
3.4068 m that went under the other dormer's alone roof by 39 mm while
the face beside it was kept; the same question moved 16 harness jobs by
centimetres with the pose;
`own_joined.rs::a_dormer_overhang_is_hidden_only_where_the_other_dormer_has_a_roof`).
Nor is a line under another building's face that is one plane as drawn
with the line's own face: the two are one surface, and a line of a face
that is built is booked (review own-core-46 MATH-001; the harness job
14649, two dormers 0.5 m apart along their run whose south cheek faces
lie 0.026 mm apart in height, lost the 7.6577 m eave of the lower one in
every pose while the face that carries it was whole;
`own_joined.rs::an_eave_under_another_dormers_face_in_one_surface_with_its_own_stays_in_every_pose`).
So too a line where the face ends on another roof: taking out a strip
narrower than drawn leaves no face edge without a line, and the line
the strip's face had there is the line of the face that remains beside
it (decided; the harness job 89580, a dormer drawn 0.2 m along its run
and 0.1 mm sideways from another, its cheek face 0.1 mm higher: the
strip of it the first one's face left beside the house was taken, and
the first one's valley with the house, 8.0614 m, lay under the second's
solid, so the face edge had no line in any pose;
`own_joined.rs::a_valley_beside_a_strip_taken_of_a_dormer_drawn_along_another_stays`).
Where the strip's other side is a cut that is no line, with a face of the
roof beyond it, the line on the strip's side goes over to that face's
edge, in that face's plane, as far as nothing else books it there, over a
stretch longer than `DRAWN_EPS` (a shorter one is no line as drawn, and
the harness job 89787 moved a verge's end by 4.2 mm with the pose); where
the other side is an edge of the roof or itself a line, nothing goes over,
also where another roof has a line of its own on that side (in plan,
and within `DRAWN_EPS` of the face square to it), whatever face the join
leaves beyond it (review own-core-48 MATH-006; the
harness job 6816: two gable dormers at 55 degrees from 4.393 m with
0.2 m overhangs, their fronts on one line and the second starting 1.34
mm before the first one's end; the second's verge on a strip 0.45 mm
wide was carried onto the first one's front verge and took 1.17 mm of it
in one pose; that verge runs from the ridge down to where the two cheek
planes meet, half of the second's cheek's distance along the front from
the first one's other cheek, 0.749538 / cos 55 = 1.306780 m;
`own_joined.rs::a_line_is_not_carried_onto_a_face_edge_with_its_own_line_in_every_pose`)
(decided; the harness job 67: a shed dormer with upright cheeks 1 mm
beside the cheek wall of a gable dormer, and a second gable dormer drawn
0.2 m along the first in one plane with it, whose cheek keeps a strip
1 mm wide under the shed's front overhang; taken, its eave of 0.1963 m is
booked on the first one's face edge, which had no line;
`own_joined.rs::an_eave_on_a_strip_taken_goes_to_the_face_beyond_it_in_every_pose`).
Of two buildings, and of a dormer and another building, overhangs from eaves at two heights still cut nothing. Two eaves of two
buildings on one line, facing each other, are one gutter. A face that
ends on another building's wall exactly where the roof that starts from
that wall meets it (two dormers whose walls touch: each face ends on the
other's wall at the height of the other's face) shows no wall there: the
line is where two planes meet, a gutter over the walls and the overhangs
alike, as it is a millimetre either way (review own-core-43 MATH-001,
decided). Of two buildings that is so while the roof that goes on over its
wall is there no more than `DRAWN_EPS` above or below the face. So too an eave on
that wall: a hipped house with its eave at 3.0 m on the wall of a garage whose
roof at 40 degrees from 2.5 m comes over it at 3.0035 m ends in 4.5 m of gutter. But
where the roof over the wall comes down below the face again within `DRAWN_EPS` of plan
behind that wall, the face goes on there: the strip between is no roof as drawn, nothing
ends on the wall and no line runs on it, no break either. The two roofs have the one
line where they meet, whichever building is given first (decided 2026-12-31, hunt
JOIN-R1-04: a shed of 5 m with 0.3 m of overhang whose plane falls into a house's slope and
meets it 1.4 mm behind its own wall has one gutter of 5.6 m; it had 5.0 m of `c` beside
it, and with the shed given first 0.6 m of `S`). So on a wall two buildings have in common, where the
roof falls to the line from both sides (each face comes down to the wall
at the height the other roof starts from it, both rise away, no wall
shows), the line is a gutter (`S`): nothing stands above either face to
flash against, and the water of both runs to it. Five of the captured
sets of two buildings are this case, hip and gable roofs at 22 to 48
degrees with 0.3 or 0.5 m overhang on the common wall, one with a
chimney on it; by hand each is one gutter over the stretch where both
faces reach the wall (review own-core-44 MATH-003 and GAP-MATH-003).
DACAD books three of them as a gutter on the wall (and a rear abutment
for what lies over a verge overhang beyond its corner), one as a rear
abutment and one not at all (a line type no group of its list books): it
gives two answers for one cross-section. The own core departs from it on
the last two, decided: the gutter, of the same length and place (the
survey of the captured sets lists them by kind as a level line on a
common wall). Only on such a wall: elsewhere a side of a face that lies on the
line where two planes meet stays the side it is, so a hip where a dormer
leaves the roof ends where it does in every pose. An eave that
lies on the roof of another building, no more than `DRAWN_EPS` above it
and level along it, where that roof rises away from it is a gutter too: a roof drawn to the
centimetre to end on another one (DACAD's sample TRAING07, 3 mm above);
over a roof that goes on down from it, or farther above it, it stays an
eave. A line of a roof
stays where it is not inside another solid (a line on the wall or on the
roof of another solid lies on it, not in it) and where the joined roof does
not go on in one plane on both of its sides with no other plane ending on
it: a house cut in two has no line on the cut. A line with no roof left
beside it is gone. Roof beside a line is the roof of its plane within
`BESIDE_EPS` of it on either side, asked of that whole band along the
line, not at a point: a run of it counts where the roof reaches across
the band, and beyond that where it is narrower over no more than
`DRAWN_EPS` along the line (a face narrowing to a corner of more than a
degree on the line); a sliver narrower than `BESIDE_EPS` over more than
that is no roof beside it (review own-core-45 MATH-004: asked 0.1 mm
beside the middle of each stretch, 1.04 mm of eave at a corner of 10.65
degrees went in one pose, where the join happened to cut the eave near
the corner). Of two lines of two buildings that lie on each other one stays:
the edge of a roof on a line within another roof is that line; of a left
and a right verge (`OL`, `OR`) the verge of the face with the larger area
as built, and of two faces as large (within `AREA_EPS`) the lower face's
(the height of its middle), so that the name does not depend on the pose
(a dormer's verge on the verge of a dormer hidden under a third one was
`OL` in every pose, the kind named first); otherwise the line of the kind
named first in `MODEL-010`. Lines that lie on each other are compared
whatever building they belong to and however they were found, as built
(review own-core-43 MATH-004 and GAP-MATH-002, decided): a line beside
which a face it is a line of is built nowhere is gone where the other has
all of its faces (an eave whose roof another dormer covers whole; a gutter
of a face hidden in a third roof, where the other face ends on that roof's
wall: the abutment stays). So a wall of a higher building on a line where two
planes of one building meet, a ridge, a hip, a valley or a break, or within `DRAWN_EPS`
of it, stands on that line (decided 2026-12-31, hunt JOIN-R1-03): the plane behind the
wall is not built, and the one that is left ends on the wall, an abutment (`WV`, `WH` or
`WS`), as far as the other building's roof just inside its wall is more than `DRAWN_EPS`
above the line; beside it the line remains. That the line of the kind named first
in `MODEL-010` stays never turns an abutment under a wall into a ridge. A house of 12 x 8 m,
40 degrees, eaves at 3 m, 0.5 m of overhang, and a building of 8 x 8 m with its eaves
at 6 m whose gable stands on the house's ridge have `WV` `8 - 2 · 0.9247` = 6.15 m and `F`
`21 - 6.15` = 14.85 m, from 5 mm before the ridge to 5 mm behind it. Farther behind it
the strip between is built: the ridge is whole and the strip ends on the wall (`WH`).
Of an edge of a roof and a line where two faces
meet or a face ends on a wall, both with their faces, the edge goes (an
eave on the line where another roof rises away from it is one gutter),
but an eave stays where the other roof goes on rising from it at another
pitch. So too an edge of a roof none of whose faces is built beside it
(it is booked because its face is one surface as drawn with another
building's face there) within `DRAWN_EPS` of a gutter whose faces are
built: one edge of that surface is one line, the gutter (review
own-core-48 MATH-007, from the one-surface rule of review own-core-46
MATH-001; the harness job 58822: two hipped dormers on one cheek line,
and a third drawn 0.2 m along the first in one surface with it, booked
the first one's cheek eave, 4.2676 m, on the gutter where the third
one's face meets the second's, micrometres beside it;
`own_joined.rs::an_eave_of_a_face_not_built_on_a_gutter_of_its_surface_is_that_gutter_in_every_pose`).
Two eaves within `DRAWN_EPS` of each other over more than
`DRAWN_EPS` lie on each other as drawn: facing each other one gutter, else
one eave, and what is left of one beyond the other's end, no more than
`DRAWN_EPS`, goes with it. A dormer's end raised above the roof and named
an eave (`MODEL-020`) is such an eave: it is named before the lines are
paired, so a raised level end and another dormer's cheek eave facing it
within `DRAWN_EPS` in plan and height are one gutter (decided; the harness
job 3406: two gable dormers side by side whose raised end and cheek eave
lie 3 mm apart over 5.695 m are one gutter of 5.695 m, and the slot below
carries no abutment;
`own_joined.rs::a_raised_dormer_end_facing_another_dormers_eave_is_one_gutter_in_every_pose`).
They are asked as a slot is, within `DRAWN_EPS` in plan and in height
(not in space), and an end the join names a gutter already is paired
the same way: the eave facing it is that gutter (decided, review
own-core-51 MATH-004 and GAP-MATH-001: a dormer's end 0.09 mm in plan
and 2.99 mm in height from another dormer's eave was a gutter and an
eave of 5.695 m beside it; 4.99 mm and 2.99 mm, 5.82 mm in space, two
eaves; both are one gutter `S` 5.695 m in every pose;
`own_joined.rs::an_end_and_an_eave_within_drawn_in_plan_and_height_are_one_gutter_in_every_pose`).
A gutter never has an eave on it, whatever the order the dormers were
drawn in and the lines named in: an eave within `DRAWN_EPS` of a gutter
in plan and in height, over more than `DRAWN_EPS`, is that gutter there
(decided, review own-core-53 MATH-002: the harness job 56791, two
dormers' cheek eaves 1 mm apart over a lower dormer's face, was one
gutter `S` 9.065110 m drawn one way and that gutter with an eave `T`
9.065040 m beside it drawn the other; 19 harness jobs booked 36.66 m of
eave on a gutter;
`own_joined.rs::a_gutter_of_two_dormer_ends_has_no_eave_on_it_whatever_their_order_in_every_pose`).

Within a tolerance, in this rule, is no more than the tolerance and
`SURFACE_EPS`: a roof drawn exactly the tolerance apart (two eaves 5 mm
apart, an eave 5 mm above a roof, two lines side by side 5 mm apart, a
wall step of 5 mm, a dormer end 5 mm above the roof or a dormer top
`DORMER_ABOVE_TOL` above its building's, `MODEL-020`) lies within it, so
rounding, which differs from pose to pose, does not decide it (review
own-core-43 GAP-MATH-001, decided). So does `FLAT_RISE` wherever a line
is named (`MODEL-010`): a wall abutment whose ends differ in height by
exactly 5 mm is level in every pose (review own-core-44 MATH-002: a
house's plane `3 + y` ending on a wall from (8, 1) to (2, 1.005) was `WV`
6.000004 m in five poses and `WS` turned by 37 degrees).

The buildings may be given in any order: only what two roofs share is
reported with the first of them.

Open, not decided (math review own-core-93, GAP-MATH-001): two buildings back to
back on one wall line, each with its overhang over the other, count the plan
between that line and the valley of their planes twice, and nothing is told.
Gable houses of 12 x 8 and 12 x 6 m on either side of `y = 8`, 40 and 30 degrees,
level eaves and 0.5 m of overhang: the planes are level on `y = 8.0924`, so
`12 * 0.0924 = 1.1088` m² of plan are there twice. With 40 and 55 degrees and 1 m
of overhang it is 3.1177 m². Buildings that only share a corner are asked over the
walls too (above).

Open: a random probe of two to four overlapping L- and T-shaped buildings
with roofs of `MODEL-017` (2026-12-14, 9600 sets) still finds about seven
sets whose wall abutments or valleys depend on the order, all with three
buildings on each other or one building standing inside another; and two
hip roofs wall to wall with overhangs report the line over the shared wall
as `WH` where without overhangs it is a gutter. Both are to be settled
before the join is switched on (`MODEL-016`).

Against DACAD's join on 350 captured sets of two and three buildings
(2026-12-15) the survey `own_core_on_roofs_outside_the_repository` counts
by kind what differs and is decided here: lines where the roofs of two
buildings lie over each other, under the overhang of one and under the
overhang or within the walls of the other (DACAD lets both overhangs run on
to the other's wall and counts both, and draws on a line that lies below
the other roof); a level line on another building's wall, which DACAD books as
a gutter, a rear abutment, an eave or not at all and the own core as the
rear abutment it is; a line DACAD draws without a code and so counts
nowhere; a line it draws on through a chimney (`MODEL-019`); an eave it
draws out of level through a point its join moved, compared within what it
is out of level by; and the sets where DACAD's join leaves an oblique verge
inside the roof, on a line the own core has between two faces or from one
of its lines to another, which is no closed roof to compare with. Also an
eave up to a centimetre above another building's roof, which DACAD's merge
in height makes a gutter and the own core only within `DRAWN_EPS`. The
area is compared with a roof window taken off whole, as DACAD does
(`MODEL-019`). Ten more are listed one by one, each with the hand
calculation or the decision behind it. None of the 350 is open.

Faces of two buildings that are one plane as drawn and lie side by side
no more than `DRAWN_EPS` apart in plan are one surface too: the edge
between them is no line of the roof, as far along it as an edge of the other
face runs along it (turning from it by no more than 1 in 2) within that
distance, measured square to the edge asked. A face that only meets the
edge's end round a corner is not beside it (sample 3314_A: a canopy that goes on
as the second building's lean-to, the two drawn up to 3 mm apart; DACAD
books a verge there).

This is what DACAD's join of several roofs builds (cases C46 to C56, C60 to
C66), and per building what the port gives where a box lies in the house's
plane: C60 125.32 / 3.92 m², C63 117.49 / 11.75 m², C66 126.30 / 2.94 m²
(a box across the ridge, C64 and C65, lies within no face of the house and
is counted with the house). It differs in one figure: DACAD drops the eave
under a second building that lies in the plane of the first once that
building reaches the ridge (C63 to C65), and keeps it when the building is
shorter (C60, C66); the roof ends at that eave in both.

Open: a verge that lies on the wall of another building standing above it, or on
that building's verge, has no rule. Drawn on it, both are booked as they
are alone; a millimetre into the other building the wall makes it `WS`, and the
other's overhang hides it. A gable house of 12 x 8 m at 35 degrees and a hipped
building of 7.6 x 6.2 m at 48 degrees with its eave at 3.5 m, 0.8 m apart with 0.8 m of
overhang, have 1.44 m of `OR` as drawn and of `WS` in 40 of 72 turns rounded to
millimetres; two gable houses at 50 degrees, 1.2 m apart with 0.6 m each, the second from
the first one's back wall on, have 25.98 m of `OL` as drawn and 24.11 in 36. The area is
the same. Proposed: a verge on a wall that stands above it by more than
`DRAWN_EPS` is `WS`, as an eave there is `WH`; of two verges within
`DRAWN_EPS` of each other in plan the lower one is hidden.

Open: two fronts in one line, one askew, whose planes come more than
`DRAWN_EPS` apart over the plan they share (from about half a degree on). They are two
surfaces: where they cross each ends on the other, and where one lies above
the other both are counted as far as the wall. Gable houses of 12 x 8 and 10 x 8 m,
0.2 m apart, 40 degrees, 1 m of overhang, have 324.08 m² at half a degree, and
316.43 with what lies within `DRAWN_EPS` counted once; 1 m apart with 0.8 m of overhang
they have 315.80 at 1 degree for 312.28.
Such fronts do not all have the area they had before the one-surface rule: in a band
just past the tolerance they have more (math review nonsense-102c, MATH2-002). Gable houses of
12 x 8 and 6 x 5 m, 0.6 m apart, 40 degrees, 0.8 m of overhang, have 230.74 m² parallel,
230.56 at 0.5 degrees, 231.89 at 0.6, 231.86 at 0.7 (230.57 to 231.90 when turned) and
230.75 at 0.8, where the core had 230.76 to 230.78 over all of it before. The review puts
it on the house's front against the second house's back face, where one side is deep and
the other at the tolerance.
At the angle where the planes come `DRAWN_EPS` apart the roof steps by all of the
common part, and a turn rounded to millimetres decides on which side it is: 315.55 to
323.33 m² at 0.4 degrees for the houses 0.2 m apart (GAP-MATH2-002 there).

Open: two eaves exactly on one line in plan whose heights are 0.5 to 4 mm apart lose their
gutter in half of the turns (math review nonsense-102c, MATH2-001). A hipped building of
8 x 7 m and a gable house of 7.5 x 3 m, 40 degrees, 0.3 m of overhang, walls 0.6 m apart,
eaves at 3.0 and 3.003 m, have `S` 7.6 m and `T` 33.4 m as drawn, and `T` 41.0 m without `S` in
36 of 72 turns rounded to millimetres; 16 of 72 at 4 mm, none at one height, at 4.9 mm or
with the eave lines 2 mm beside each other. The area is the same. Once turned, the two
overhangs share no strip of plan to be measured in. Proposed: decide such a pair by the distance
of the eave lines in plan.

Open: a building that stands with its centre inside the walls of the other one and has its
front a little askew to it is counted twice as before the one-surface rule, and its lines
have other names than before (math review nonsense-102c, GAP-MATH2-001). At 0.1 degree
an annex of 3 x 3 m has 153.71 m² for 152.73, one of 5 x 5 m 176.71 for 173.45; with
the centre 0.2 m outside the walls it is right, 175.02. Between 3.3 and 6.5 m that were `WS` are
`K`: the annex of 5 x 5 m has `K` 10.44 and `WS` 3.92 m, before `K` 3.92 and `WS` 7.18, and
parallel `WS` 3.92 alone. No rule says which is meant.

A building whose centre of area lies outside its own walls (an L or a U with
thin wings) is never taken as standing on another one: the test above has no centre to ask
(`join/prepare.rs`, `middle`). It counts as beside the other wherever it stands, unless the
other's centre lies inside its walls.

Open: pitches a hair apart are not one pitch (math review nonsense-102c, GAP-MATH2-003): the
fronts of two houses in one line at 40 and 40.02 degrees have 231.42 m² for 230.76.

Open: a level overhang of one pitch that lies under the other building's without
crossing it stays, also before a wall that stands in that building: an annex of 6 x 5 m
with gables east and west, its front 0.3 m before the front of the house above and 2 m
from its corner, has 160.761 m² with 6 m of the house's eave under its own. One
building with the common outline has none. Drawn askew it is one of the two fronts of the
entries above. So too two pitches: the wing above at 35 degrees keeps its strip behind
the house's ridge, `1.5 · 0.5 / cos 35` m² at 5 m. And where a level roof goes on under a
verge inside its own walls but its overhang beyond them crosses that verge's, a slot
is left between its wall line and the verge's edge, however narrow, and the edge is an
abutment: on the wing above `WV` has `2 (d - 5)` m more from just past 7.5 m deep to 8.

Open: at which angle a garage's strip under a house's verge ends. A hipped
garage of 3 x 5 m and 20 degrees 0.8 m beside a gable house of 14 x 9 m and 35
degrees, overhang 0.8 m, turned about its front corner, keeps its eave under the
verge up to 1.0 degree (234.18 to 233.86 m²) and ends on the house's overhang at
2 degrees (229.43 m²), where the two cross by more than `DRAWN_EPS` on both
sides (math review nonsense-102c, GAP-MATH-002). No rule says which roof is meant between.

Open: which roof two level buildings have at one shared corner. The eave
of the wing runs on under the house's verge overhang to the house's wall:
185.284 m² for the house and wing of `turned_alike.rs`. Read as one surface
everywhere they have 184.973: the overhangs' common square counted once
(0.25 m² of plan), and a sliver of 0.0052 m² where the house's plane lies above
the wing's inside its walls (GAP-MATH-001 there). The first is built.

- Status: enforced
- Kind: closed-form
- Source: plane geometry (the union of solids); Fable decision 2026-12-14; DACAD's results on its own cases as the second opinion; orchestrator decision 2026-12-18 under the owner's delegation (a face within another of one plane is counted with its own building)
- Oracle: `crates/tectora-core/tests/turned_alike.rs::a_garage_beside_a_house_keeps_its_eave_in_every_pose`
- Oracle: `crates/tectora-core/tests/turned_alike.rs::an_eave_on_the_wall_of_a_higher_building_is_an_abutment_in_every_pose`
- Oracle: `crates/tectora-core/tests/turned_alike.rs::a_gutter_on_a_wall_is_a_gutter_in_every_pose`
- Oracle: `crates/tectora-core/tests/turned_alike.rs::a_shared_corner_drawn_a_millimetre_off_has_the_same_roof`
- Oracle: `crates/tectora-core/tests/turned_alike.rs::walls_millimetres_apart_have_one_gutter_between_them_in_every_pose`
- Oracle: `crates/tectora-core/tests/turned_alike.rs::a_front_drawn_a_little_askew_is_counted_once_in_every_pose`
- Oracle: `crates/tectora-core/tests/own_joined.rs::a_raised_ends_upright_face_and_a_wall_across_a_slot_carry_no_abutment_in_every_pose`
- Oracle: `crates/tectora-core/tests/own_joined.rs::an_end_and_an_eave_within_drawn_in_plan_and_height_are_one_gutter_in_every_pose`
- Oracle: `crates/tectora-roof/tests/join.rs::two_hip_roofs_cross_in_four_valleys`
- Oracle: `crates/tectora-roof/tests/join.rs::a_roof_ends_on_the_wall_of_a_higher_building`
- Oracle: `crates/tectora-roof/tests/join.rs::overhangs_of_two_buildings_are_level_within_drawn_eps`
- Oracle: `crates/tectora-core/src/own/near_level.rs::eaves_of_two_buildings_less_than_a_centimetre_apart_are_told`
- Oracle: `crates/tectora-roof/tests/join.rs::two_eaves_on_one_line_are_one_gutter`
- Oracle: `crates/tectora-roof/tests/join.rs::an_eave_on_the_wall_of_a_higher_building_is_a_rear_abutment`
- Oracle: `crates/tectora-roof/tests/join.rs::a_building_given_twice_is_counted_once`
- Oracle: `crates/tectora-roof/tests/join.rs::a_wing_given_as_a_second_building_is_the_roof_of_the_whole_outline`
- Oracle: `crates/tectora-roof/tests/join.rs::the_pieces_are_the_points_the_definition_keeps`
- Oracle: `crates/tectora-roof/tests/join.rs::a_building_far_from_an_eave_leaves_its_length`
- Oracle: `crates/tectora-roof/tests/join.rs::an_eave_lying_on_another_roof_that_rises_away_from_it_is_a_gutter`
- Oracle: `crates/tectora-roof/tests/join.rs::a_house_cut_in_two_is_the_roof_of_the_whole_house`
- Oracle: `crates/tectora-roof/tests/join.rs::a_building_with_walls_above_its_roof_given_twice_is_counted_once`
- Oracle: `crates/tectora-roof/tests/join.rs::faces_of_one_plane_side_by_side_millimetres_apart_have_no_line_between_them`
- Oracle: `crates/tectora-roof/tests/join.rs::faces_of_one_plane_whose_gap_widens_have_a_line_only_where_they_are_apart`
- Oracle: `crates/tectora-roof/tests/join.rs::the_order_of_the_buildings_does_not_change_the_roof`
- Oracle: `crates/tectora-roof/tests/join.rs::random_buildings_give_the_same_roof_in_any_order`
- Oracle: `crates/tectora-core/tests/dacad_cases.rs::own_core_differs_from_dacad_only_where_listed`
- Oracle: `crates/tectora-roof/tests/join.rs::a_plane_given_again_millimetres_above_another_buildings_is_that_plane`
- Oracle: `crates/tectora-roof/tests/join.rs::planes_given_again_step_by_step_leave_no_plan_without_a_roof`
- Oracle: `crates/tectora-core/tests/own_joined.rs::a_gutter_millimetres_beside_a_rear_abutment_is_one_line`
- Oracle: `crates/tectora-roof/src/join/tests.rs::lines_that_meet_at_an_end_and_stay_within_drawn_are_one_line`
- Oracle: `crates/tectora-roof/tests/join.rs::a_box_in_the_house_plane_is_counted_with_the_box`
- Oracle: `crates/tectora-core/tests/dacad_cases.rs::a_box_in_the_house_plane_is_counted_with_the_box_by_the_own_core`
- Oracle: `crates/tectora-core/tests/own_bound.rs::a_comb_of_long_buildings_is_held_in_bounded_memory`
- Oracle: `crates/tectora-roof/src/join/tests.rs::lines_are_paired_as_the_sweep_paired_them`
- Oracle: `crates/tectora-roof/src/join/tests.rs::lines_that_meet_and_run_apart_in_pieces_are_not_side_by_side`
- Oracle: `crates/tectora-roof/src/join/tests.rs::lines_that_cross_are_one_line_only_where_they_stay_within_drawn`
- Oracle: `crates/tectora-roof/src/join/tests.rs::lines_within_drawn_of_each_other_are_one_whether_or_not_they_cross`
- Oracle: `crates/tectora-roof/src/join/tests.rs::lines_side_by_side_do_not_depend_on_where_the_join_parts_them`
- Oracle: `crates/tectora-core/tests/own_joined.rs::a_line_where_two_planes_meet_is_level_or_not_as_a_whole_in_every_pose`
- Oracle: `crates/tectora-core/tests/own_joined.rs::a_level_gutter_stays_level_where_a_short_valley_leaves_its_end_in_every_pose`
- Oracle: `crates/tectora-core/tests/own_joined.rs::a_wall_abutment_is_level_or_not_as_a_whole_in_every_pose`
- Oracle: `crates/tectora-core/tests/own_joined.rs::a_ridge_two_dormers_of_one_building_share_is_booked_once`
- Oracle: `crates/tectora-core/tests/properties.rs::no_two_lines_of_a_roof_lie_on_each_other`
- Oracle: `crates/tectora-core/tests/own_joined.rs::of_a_left_and_a_right_verge_on_one_line_the_larger_faces_stays_in_every_pose`
- Oracle: `crates/tectora-core/tests/own_joined.rs::two_dormers_wall_to_wall_have_a_gutter_between_them_in_every_pose`
- Oracle: `crates/tectora-core/tests/own_joined.rs::a_hip_where_a_dormer_leaves_the_roof_over_a_ridge_is_the_same_in_every_pose`
- Oracle: `crates/tectora-core/tests/own_joined.rs::an_eave_on_the_line_where_another_roof_rises_away_is_one_gutter_in_every_pose`
- Oracle: `crates/tectora-core/tests/own_joined.rs::an_eave_with_no_roof_left_beside_it_is_gone_in_every_pose`
- Oracle: `crates/tectora-core/tests/own_joined.rs::two_eaves_of_two_roofs_a_micrometre_apart_are_one_eave_in_every_pose`
- Oracle: `crates/tectora-core/tests/own_joined.rs::two_eaves_drawn_apart_exactly_drawn_eps_are_one_eave_in_every_pose`
- Oracle: `crates/tectora-core/tests/own_joined.rs::an_eave_exactly_drawn_eps_above_a_roof_is_a_gutter_in_every_pose`
- Oracle: `crates/tectora-core/tests/own_joined.rs::a_gutter_whose_face_is_not_built_gives_way_to_the_wall_abutment_in_every_pose`
- Oracle: `crates/tectora-roof/src/join/tests.rs::of_two_verges_with_faces_as_large_the_lower_faces_stays`
- Oracle: `crates/tectora-roof/src/join/tests.rs::lines_side_by_side_over_less_than_drawn_stay_two`
- Oracle: `crates/tectora-roof/src/join/tests.rs::of_two_lines_of_one_building_beside_each_other_its_own_stays`
- Oracle: `crates/tectora-core/tests/own_joined.rs::what_a_chimney_takes_of_a_strip_not_built_is_not_listed`
- Oracle: `crates/tectora-core/tests/own_joined.rs::a_wall_abutment_rising_exactly_flat_rise_is_level_in_every_pose`
- Oracle: `crates/tectora-core/tests/own_joined.rs::dormers_wall_to_wall_at_two_eave_heights_have_one_gutter_in_every_pose`
- Oracle: `crates/tectora-core/tests/own_joined.rs::a_dormer_eave_on_the_wall_of_a_higher_dormer_is_a_rear_abutment_in_every_pose`
- Oracle: `crates/tectora-core/src/own/tests.rs::eaves_of_buildings_in_a_row_are_level_with_the_lowest_of_them`
- Oracle: `crates/tectora-core/tests/own_joined.rs::a_dormer_eave_under_the_upright_cheek_of_a_shed_dormer_is_a_rear_abutment_in_every_pose`
- Oracle: `crates/tectora-core/tests/own_joined.rs::an_eave_on_a_break_stays_in_every_pose`
- Oracle: `crates/tectora-core/tests/own_joined.rs::a_dormer_overhang_under_another_dormers_roof_is_not_built_in_every_pose`
- Oracle: `crates/tectora-core/tests/own_joined.rs::a_dormer_overhang_is_hidden_only_where_the_other_dormer_has_a_roof`
- Oracle: `crates/tectora-core/tests/own_joined.rs::hips_of_a_dormer_in_another_dormers_cheeks_are_no_lines`
- Oracle: `crates/tectora-core/tests/own_joined.rs::overhangs_of_two_dormers_change_continuously_with_their_eave_heights`
- Oracle: `crates/tectora-core/tests/own_joined.rs::a_line_keeps_its_roof_where_its_face_narrows_to_a_corner_in_every_pose`
- Oracle: `crates/tectora-core/tests/own_joined.rs::a_strip_narrower_than_drawn_left_beside_another_dormers_overhang_has_no_lines`
- Oracle: `crates/tectora-core/tests/own_joined.rs::hips_of_a_dormer_drawn_beside_another_dormers_cheeks_are_no_lines`
- Oracle: `crates/tectora-core/tests/own_joined.rs::two_walls_facing_each_other_across_a_slot_narrower_than_drawn_carry_no_abutment`
- Oracle: `crates/tectora-core/tests/own_joined.rs::an_abutment_beside_another_dormers_overhang_is_the_same_in_every_pose`
- Oracle: `crates/tectora-core/tests/own_joined.rs::a_dormer_eave_on_the_wall_of_a_higher_building_is_a_rear_abutment_in_every_pose`
- Oracle: `crates/tectora-core/tests/own_joined.rs::an_eave_under_another_dormers_face_in_one_surface_with_its_own_stays_in_every_pose`
- Oracle: `crates/tectora-core/tests/own_joined.rs::a_valley_beside_a_strip_taken_of_a_dormer_drawn_along_another_stays`
- Oracle: `crates/tectora-core/tests/own_joined.rs::an_eave_on_a_strip_taken_goes_to_the_face_beyond_it_in_every_pose`
- Oracle: `crates/tectora-core/tests/own_joined.rs::a_valley_of_two_dormers_in_one_surface_is_named_as_a_whole_in_every_pose`
- Oracle: `crates/tectora-roof/src/join/tests.rs::a_gutter_with_a_piece_at_a_valleys_corner_keeps_its_name`
- Oracle: `crates/tectora-core/tests/own_joined.rs::a_verge_beside_a_face_narrowing_to_a_corner_is_whole_in_every_pose`
- Oracle: `crates/tectora-core/tests/own_joined.rs::a_dormer_overhang_under_another_buildings_overhang_from_another_height_keeps_its_eave`
- Oracle: `crates/tectora-core/tests/own_joined.rs::an_eave_of_a_face_not_built_on_a_gutter_of_its_surface_is_that_gutter_in_every_pose`
- Oracle: `crates/tectora-core/tests/own_joined.rs::a_line_is_not_carried_onto_a_face_edge_with_its_own_line_in_every_pose`
- Oracle: `crates/tectora-core/tests/own_joined.rs::a_raised_dormer_end_facing_another_dormers_eave_is_one_gutter_in_every_pose`
- Oracle: `crates/tectora-core/tests/own_joined.rs::a_raised_dormer_end_on_the_wall_of_a_higher_dormer_is_a_rear_abutment_in_every_pose`
- Oracle: `crates/tectora-core/tests/own_joined.rs::a_verge_against_the_upright_face_under_a_raised_dormer_end_is_a_wall_abutment_in_every_pose`
- Oracle: `crates/tectora-core/tests/own_joined.rs::a_raised_end_on_a_higher_dormers_wall_is_an_abutment_as_far_as_it_stands_above_the_roof`
- Oracle: `crates/tectora-core/tests/own_joined.rs::a_wing_with_two_walls_in_one_line_has_one_roof_from_every_start_corner`
- Oracle: `crates/tectora-roof/src/geom/poly.rs::walls_in_one_line_are_cut_into_triangles_that_have_an_area`
- Oracle: `crates/tectora-roof/src/geom/poly.rs::five_hundred_corners_with_joints_are_cut_into_triangles`
- Oracle: `crates/tectora-core/tests/lines_on_walls.rs::a_wall_on_the_ridge_of_a_lower_house_is_an_abutment_in_every_pose`
- Oracle: `crates/tectora-core/tests/lines_on_walls.rs::a_wall_stands_on_the_ridge_up_to_drawn_eps_beside_it`
- Oracle: `crates/tectora-core/tests/lines_on_walls.rs::a_wall_on_a_pitch_break_is_an_abutment_of_the_plane_that_is_left`
- Oracle: `crates/tectora-core/tests/lines_on_walls.rs::a_chimney_beside_a_seam_in_one_plane_keeps_its_side`
- Oracle: `crates/tectora-core/tests/lines_on_walls.rs::a_chimney_before_the_wall_a_roof_ends_on_leaves_no_abutment_between`
- Oracle: `crates/tectora-core/tests/lines_on_walls.rs::roofs_that_meet_just_above_a_common_wall_have_one_gutter_in_every_pose`
- Oracle: `crates/tectora-core/tests/lines_on_walls.rs::a_shed_across_a_gable_has_one_gutter_in_every_pose`
- Oracle: `crates/tectora-core/tests/lines_on_walls.rs::a_shed_that_rises_into_a_slope_just_above_its_wall_has_one_break_in_every_pose`
- Oracle: `crates/tectora-core/tests/lines_on_walls.rs::a_wall_shows_where_the_roofs_meet_further_behind_it_than_drawn`
- Oracle: `crates/tectora-core/tests/lines_on_walls.rs::a_level_wing_flush_with_a_gable_has_no_strip_under_the_verge_at_any_depth`
- Oracle: `crates/tectora-core/tests/lines_on_walls.rs::a_level_wing_under_the_roof_of_the_house_has_the_area_of_one_outline`
- Oracle: `crates/tectora-core/tests/lines_on_walls.rs::a_flush_wing_is_level_a_millimetre_off_and_not_six`
- Oracle: `crates/tectora-core/tests/lines_on_walls.rs::a_flush_wing_of_another_pitch_keeps_its_strip_and_its_valleys`
- Oracle: `crates/tectora-core/tests/lines_on_walls.rs::the_roof_behind_an_overhang_keeps_it_under_the_verge_of_another`
- Oracle: `crates/tectora-core/tests/lines_on_walls.rs::a_level_overhang_ends_below_the_verge_over_it_in_an_abutment`
- Oracle: `crates/tectora-core/tests/lines_on_walls.rs::every_edge_of_two_level_buildings_carries_a_line`
- Oracle: `crates/tectora-core/tests/lines_on_walls.rs::a_valley_on_the_diagonal_of_a_square_building_is_whole`

### MODEL-019 Chimneys, openings and roof windows

A chimney is an upright solid over its plan outline that stands through
every roof: of the joined roof (`MODEL-018`) there stays what lies outside
it, and a roof line stays outside it. Where a plane ends on a chimney the
line is a wall abutment as on another building's wall: `WS` on a slope,
`WV` level where the plane rises towards the chimney, `WH` level where it
falls towards it. A chimney on a ridge has two `WV` and no `WH`. One that
stands against a ridge, a hip, a valley or a break from one side, on it or within
`DRAWN_EPS` of it, leaves no such line along its side: the plane on the other side
ends on its wall there (DACAD's sample TRAING05: `WV` along a chimney whose side is
the ridge), also where the line is one between two buildings or between a dormer
and its roof (`MODEL-018`). One flush with an eave or a verge takes that edge along its
side; no strip of roof lies before it. On a gable house of 12 x 8 m, 40 degrees,
without overhangs, a chimney of 1 x 1 m leaves `95 / cos 40` = 124.0137 m²; flush with
the eave `T` is 23.0 with `WH` 1 and no `WV`, flush with the ridge `F` is 11.0 with `WV` 2
and no `WH`, flush with a verge that verge is `1 / cos 40` shorter with no `WS` beside
it, turned by any angle and stored to the millimetre (decided 2026-12-31, hunt MATH-01:
from 0.1 mm beside the line on `T` was 24.0 with `WV` 1.0, in 40 of 89 turns). Chimneys
that overlap are one. A chimney's height changes nothing. A side of a
chimney or an opening is named as one line in each plane it lies in: level
or sloped as the whole side is in that plane (`MODEL-010`), however the
join cut the face along it, so that a side that rises a few millimetres is
named the same in every pose (`MODEL-012`).

An opening is a hole with the same cut, but its sides are edges of the
roof: the lower edge of the roof above it is an eave, the top of the roof
below it a shed top (`P`), the roof beside it ends in a verge (left or
right as seen from the eave of its plane, `MODEL-010`). An opening whose
side is the ridge leaves the top edge of the other plane there, a shed top; on a
hip or a valley the other plane ends in a verge. It is flush with a line as a
chimney is.

A roof window cuts nothing and has no lines. It lies on the face that holds
its lower corner at the start of the eave, `width` along the eave and
`height` up the slope, both in the roof plane, and what of that rectangle
lies on the face is taken off the face's area. A corner that lies on no face,
but no farther than 2 cm past the edge of one (`WindowPlan::REACH`, the distance
of `INP-006` up to which it is on the roof), stands on the nearest: the window is
laid on that face's plane, and the part past the edge is no roof and takes
nothing. Farther off it is on no face. Where the corner lies on a line of the
roof, a ridge, a hip, a valley or a pitch break, the face is the one of those
meeting there that holds most of the window, so the corner a building is drawn
from changes nothing (`MODEL-012`); it lies on the line where it is no more than
`MM_ALIGNED` farther from the one face than from the other, for a turned building
is stored to the millimetre. So a window with its foot on an eave, a verge or a
pitch break is deducted in every pose: on a gable house of 12 x 8 m at 45 degrees
with 0.5 m of overhang one of 0.78 x 1.18 m on the eave leaves
`117·√2 - 0.9204` = 164.5426 m² turned by any angle, to 0.001 m² (0.002 m² where
its foot is on a corner of the face), and as well past the south eave as past the
north one. The editing rules, the warnings and the plan sheet lay it on
that same face (`planar::window_face`). A level face, a flat roof's,
reaches as far. A window without a size, or of which nothing lies on a
face, is no window. No face loses more to its windows than it has beside its
other cuts; what a face is short of stays on the roof and is told (`GEO-005`). The face is taken as it is without the dormers, chimneys
and openings: a window that lies in a chimney or an opening, partly or as a
whole, or runs under a dormer is deducted as if that object were not there,
so what the two share is taken off twice, and the roof is smaller than what
is built by that much. No roofer places a window there, and an edit that puts
it there is refused, also where the window's middle lies on the dormer
(`INP-005`: only a window wholly on a dormer's own roof is the dormer's, and
it is deducted there alone). A stored job that holds such an overlap carries
the warning `objects_overlap` and keeps the roof area and the price-sheet list it has by the port (`GEO-009`; on a 10 x 6 m hip roof at
45 degrees, `60·√2` m², a chimney of 1 m² in plan and a window of `0.3·√2` m²
half in it leave `58.7·√2` m², and one of 0.09 m² wholly in it leaves
`59·√2 - 0.09` m²; a window of 0.8 x 0.8 m that begins 0.3 m beside a dormer
takes its 0.64 m² off, though 0.5 x 0.8 m of it lie under the dormer).

A window has one place in plan, whatever lies there: the rectangle laid as
above on the face of the building under its corner, which the editor draws, the
plan sheet prints and `INP-005` judges. On a dormer it is that same rectangle,
not one turned to the eave of the dormer's face (that one's only where the
building has no roof under the corner). A window is the dormer's where it lies
wholly on the dormer's roof, the overhang included, by the rule and the function
that make it so for an edit (`INP-005`); on the overhang before the front wall it
is the dormer's too, and the house below loses nothing to it. Any other is the
house's and is deducted from the face under its corner as above, whatever dormer
it reaches over. Only where that face does not hold it whole and the
roof seen at its corner is a dormer's is it, too, taken off all that lies under
it. There every point is one roof's, the one seen from above, and each face loses
its share of the `width x height` by its share of the rectangle, so nothing is
taken off twice and never more than the window: between two shed dormers with
overhangs on a house of 20 degrees one of 0.78 x 1.0 m that begins under the one,
ends under the other and reaches over the house's ridge takes 0.2, 0.28 and 0.3
m² off the two and the house, 0.78 in all. On a 12 x 8 m gable house at 40
degrees with a gable dormer of 45 degrees from (4, 1) to (6, 1), a window of
0.3 x 0.4 m at (4.3, 1.05) takes its 0.12 m² off the dormer's west slope, and
one at (4.8, 1.3) takes 0.08 m² off the west slope and 0.04 m² off the east. What
is taken off is the window's own size, not the piece of a steeper or flatter
dormer face over the rectangle (0.130 m² there), so the roof is the port's
and the window the size the list books it at (`GEO-009`). DACAD
takes the whole `width x height` off also where the window reaches over a ridge, hip or
valley; on its own cases every window lies on its face and the two agree.
The price-sheet list export keeps booking the whole `width x height`, so
its faces may then add up to less than the roof area (`GEO-009`, owner
decision 2026-12-22).

On a flat roof an object takes off what of its plan lies on the roof, its
eave outline (`MODEL-002`), and no place twice but for windows on each other,
each of which takes its own as on a pitched roof (decided 2026-12-29). A chimney
or an opening that reaches past the outline is cut to it; those that overlap
are cut out once, listed in their order. The chimneys' lines are `WV` along the
outline of all of them together, and only where the roof goes on within
`DRAWN_EPS` beside it: none along the edge of the roof or between two that
touch, also when their corners are rounded to millimetres. An opening has no
lines there (DACAD's case FD2 has a chimney only). A roof window takes off what
of it lies on the roof beside the chimneys and openings, not twice as on a
pitched one, and no more than is left (`GEO-005`); one whose corner is not on
the roof takes nothing. Its corner is on the roof up to `WindowPlan::REACH` past
the edge, as on a pitched one (decided 2026-12-31, WIN-R1-01): with its foot on
the eave, a house turned by every 5 degrees and stored to the millimetre lost the
window in 30 of 72 turns. Where the corner is at the edge of two flat roofs, no
farther than `MM_ALIGNED` from both, the window is the one's that holds most of
it; well within two that lie on each other it is taken off both. On 11 x 9 = 99 m² from (-0.5, -0.5): a window of 2 x 2
m at (9.5, 7.5) leaves 98 m², one of 20 x 20 m at (1, 1) leaves
`99 - 9.5·7.5` = 27.75 m²; two chimneys of 2 x 2 m that share 2 m² leave 93 m²
with 10 m of `WV`, one entered twice 95 m² with 8 m; one of 2 x 2 m half over
the eave leaves 97 m² with 4 m. Open: the eave of a flat roof stays whole where
a chimney or an opening covers it, which on a pitched roof takes it away; a
side of a chimney in an opening keeps its `WV`.

An object without plan area is no input for the roof.

By the own core a chimney or an opening may have inward corners: it is cut
out as drawn. The port refuses such an object and says so. One whose
outline crosses itself, or has a corner on another of its sides, encloses
no one area: it is no input for the roof (`DEP-007`), the job
names it (problem `outline_crosses`, chimney or opening and its index), and
the roof, pitched or flat, is calculated without it.

A tower's shaft stands through the roofs as a chimney does: its plan
outline (the tower's own outline as a convex polygon of the same area) is
cut out of the joined roof with a chimney's lines, and a tower beside the
roofs cuts nothing. A tower that has a problem of its own is no input for
the roof. The tower's own roof is not part of the roof core.

What a chimney or opening takes off a face is what of the face lay in it
and in none of the objects before it; it is told per object and deducted
on its face.

Open: a window across the seam of two buildings joined in one plane is deducted
only on its own building; the joins of a roof with many objects are not
bounded in time beyond the limit on their number.

Every chimney and opening is listed with what it takes off the faces,
of a building or of a dormer it stands on (booked with the building the
dormer stands on), and with the strips of `MODEL-018` it leaves beside a
line of the roof closer than drawn: a strip goes to the objects that took
off its face, by what they took, else to the object near it. So what the
openings list adds up to what the faces lose (`GEO-009`).

This is what DACAD gives on all of its cases with objects (C24 to C28, C32
to C38).

- Status: enforced
- Kind: closed-form
- Source: plane geometry; Fable decision 2026-12-14 (a window is deducted as far as it lies on its face); DACAD's results on its own cases as the second opinion; orchestrator instruction 2026-12-24 (a window in a chimney, an opening or under a dormer, partly or as a whole, is booked so that the list of a stored job stays as it is); orchestrator decision 2026-12-29 (objects on a flat roof, issues #104, #105 and #120)
- Oracle: `crates/tectora-roof/tests/objects.rs::a_chimney_in_a_plane_is_cut_out_with_abutments_all_round`
- Oracle: `crates/tectora-core/tests/special_roofs.rs::a_window_takes_off_a_flat_roof_what_lies_on_it`
- Oracle: `crates/tectora-core/tests/flat_outline.rs::objects_on_a_flat_roof_follow_the_step`
- Oracle: `crates/tectora-core/tests/flat_outline.rs::a_window_on_the_eave_of_a_flat_roof_is_on_it_in_every_pose`
- Oracle: `crates/tectora-core/tests/flat_outline.rs::a_window_stands_on_a_flat_roof_up_to_2_cm_past_its_eave`
- Oracle: `crates/tectora-core/tests/flat_outline.rs::a_window_is_told_off_a_flat_roof_only_where_it_is_not_deducted`
- Oracle: `crates/tectora-core/tests/flat_outline.rs::a_window_on_the_line_between_two_flat_roofs_is_taken_off_one_of_them`
- Oracle: `crates/tectora-core/tests/special_roofs.rs::a_window_in_a_chimney_is_not_taken_off_a_flat_roof_twice`
- Oracle: `crates/tectora-core/tests/special_roofs.rs::objects_on_each_other_are_taken_off_a_flat_roof_once`
- Oracle: `crates/tectora-core/tests/special_roofs.rs::an_object_past_the_edge_of_a_flat_roof_is_cut_to_it`
- Oracle: `crates/tectora-core/tests/special_roofs.rs::a_chimney_across_the_notch_of_an_l_is_cut_to_the_flat_roof`
- Oracle: `crates/tectora-core/tests/special_roofs.rs::a_chimney_at_the_end_of_a_notch_has_no_abutment_along_it`
- Oracle: `crates/tectora-core/tests/special_roofs.rs::a_tower_shaft_over_the_edge_of_a_flat_roof_is_cut_to_it`
- Oracle: `crates/tectora-core/tests/special_roofs.rs::chimneys_on_a_flat_roof_do_not_depend_on_its_direction`
- Oracle: `crates/tectora-core/src/flat.rs::flat_roof_matches_dacad_fd2`
- Oracle: `crates/tectora-roof/tests/objects.rs::a_chimney_on_the_ridge_has_two_fronts_and_no_rear`
- Oracle: `crates/tectora-roof/tests/objects.rs::a_chimney_on_the_eave_takes_the_eave_it_covers`
- Oracle: `crates/tectora-roof/tests/objects.rs::chimneys_that_overlap_are_one`
- Oracle: `crates/tectora-roof/tests/objects.rs::an_opening_is_cut_out_with_roof_edges_all_round`
- Oracle: `crates/tectora-roof/tests/objects.rs::a_roof_window_takes_what_lies_on_its_face`
- Oracle: `crates/tectora-roof/tests/objects.rs::a_window_with_its_corner_on_a_hip_does_not_depend_on_the_start_corner`
- Oracle: `crates/tectora-roof/tests/objects.rs::a_window_a_hair_past_the_edge_stands_on_the_face_behind_it`
- Oracle: `crates/tectora-roof/tests/objects.rs::a_window_a_hair_beside_a_hip_lies_on_the_same_plane`
- Oracle: `crates/tectora-core/tests/window_edges.rs::a_window_on_an_eave_or_a_verge_is_deducted_in_every_pose`
- Oracle: `crates/tectora-core/tests/window_edges.rs::a_window_on_a_pitch_break_is_deducted_from_the_upper_plane_in_every_pose`
- Oracle: `crates/tectora-core/tests/window_edges.rs::a_window_on_a_hip_is_deducted_from_one_plane_in_every_pose`
- Oracle: `crates/tectora-core/tests/window_edges.rs::a_window_typed_a_hair_past_an_edge_is_deducted_on_every_side`
- Oracle: `crates/tectora-core/tests/window_edges.rs::a_window_is_drawn_on_the_face_it_is_deducted_from`
- Oracle: `crates/tectora-roof/tests/objects.rs::a_window_without_a_size_is_no_window`
- Oracle: `crates/tectora-roof/tests/objects.rs::a_window_lies_on_every_face_under_its_place`
- Oracle: `crates/tectora-core/tests/own_list.rs::a_window_on_a_dormer_is_deducted_where_it_is_drawn`
- Oracle: `crates/tectora-core/tests/own_list.rs::a_window_over_a_dormers_ridge_is_taken_off_both_slopes`
- Oracle: `crates/tectora-core/tests/own_list.rs::a_window_beside_a_dormer_is_deducted_from_the_house`
- Oracle: `crates/tectora-core/tests/same_place.rs::an_accepted_window_is_deducted_as_it_is_drawn`
- Oracle: `crates/tectora-core/tests/own_list.rs::a_window_on_a_dormers_overhang_is_the_dormers`
- Oracle: `crates/tectora-core/tests/own_list.rs::a_window_between_two_dormers_is_deducted_once`
- Oracle: `crates/tectora-core/tests/own_joined.rs::a_window_inside_a_chimney_is_deducted_whole`
- Oracle: `crates/tectora-core/tests/own_joined.rs::a_window_partly_in_a_chimney_or_an_opening_is_deducted_whole`
- Oracle: `crates/tectora-roof/tests/objects.rs::every_block_tells_what_it_took`
- Oracle: `crates/tectora-core/tests/own_cases.rs::objects_of_the_own_core`
- Oracle: `crates/tectora-core/tests/own_cases.rs::a_tower_shaft_is_cut_out_of_the_own_core_like_a_chimney`
- Oracle: `crates/tectora-core/tests/own_cases.rs::a_tower_with_a_problem_cuts_nothing_out_of_the_roof`
- Oracle: `crates/tectora-core/tests/dacad_cases.rs::own_core_differs_from_dacad_only_where_listed`
- Oracle: `crates/tectora-roof/tests/objects.rs::a_chimney_against_the_ridge_leaves_an_abutment_and_no_ridge_along_it`
- Oracle: `crates/tectora-core/tests/lines_on_walls.rs::a_chimney_flush_with_a_line_of_the_roof_takes_it_in_every_pose`
- Oracle: `crates/tectora-core/tests/lines_on_walls.rs::a_chimney_is_flush_with_a_line_up_to_drawn_eps_beside_it`
- Oracle: `crates/tectora-core/tests/lines_on_walls.rs::a_tower_flush_with_the_eave_or_the_ridge_takes_it_in_every_pose`
- Oracle: `crates/tectora-core/tests/lines_on_walls.rs::a_chimney_or_an_opening_flush_with_a_hip_takes_it_in_every_pose`
- Oracle: `crates/tectora-core/tests/lines_on_walls.rs::a_chimney_flush_with_a_valley_takes_it_in_every_pose`
- Oracle: `crates/tectora-core/tests/lines_on_walls.rs::an_opening_flush_with_the_eave_or_the_ridge_has_no_strip_in_every_pose`
- Oracle: `crates/tectora-core/tests/own_joined.rs::a_chimney_side_is_named_by_the_whole_side_in_every_pose`
- Oracle: `crates/tectora-core/tests/own_joined.rs::a_chimney_on_a_dormer_face_is_listed_with_what_it_takes`
- Oracle: `crates/tectora-core/tests/properties.rs::what_the_faces_lose_is_listed`
- Oracle: `crates/tectora-core/tests/roof_cases.rs::a_non_convex_chimney_is_cut_out_by_the_own_core`
- Oracle: `crates/tectora-core/tests/roof_cases.rs::a_chimney_whose_outline_crosses_itself_is_named_and_cut_out_of_nothing`

### MODEL-020 A dormer stands on one plane of the roof

A dormer is given as an open chain of walls: its front and its cheeks (a
wall without length in the chain only gives a cheek its direction). Its
first and last walls run back behind the roof and a gable closes them; the
roof of that outline alone (`MODEL-001` to `MODEL-017`) gives the dormer's
planes. A dormer's roof runs back from its front to the first of two
places: where it comes down to its host plane, and where it leaves the
eave outline of the building it stands on. The second is taken along the
lines of the dormer's run: from every point of its front path (the
straight line from the first cheek's foot to the last's, carried on past
each cheek square to it as far as that cheek's overhang) one line runs
back, its direction changing evenly from the first cheek's to the last's
across the front and the cheek's own beyond it, so that cheeks that are
not parallel need no rule of their own. Along each line the dormer's roof
lies from its front to where the line leaves the eave outline; a line
that enters the outline only behind the front starts there, less the
dormer's own front overhang. What of the dormer's planes lies along those
lines stays (its drawn front overhang with it), and upright gables close
it where it ends on the outline. A line that never passes over the
outline has no roof: a dormer hanging past its building's side has no
roof beside the building, and the roof says so with the finding
`DormerBesideBuilding` on that dormer, its value how wide that part is
along the front (m): a width, a kind of its own, never the height of
`DormerAboveRoof`. A dormer has at most one finding of each kind, with
the largest value. So a dormer that never comes down to its host plane (a
shed dormer at the host's pitch, or valleys that run parallel to the
ridge and never close), or comes down to it only beyond the outline, ends
at the outline. This place is given by the dormer and its building alone:
it does not depend on where the job lies (`MODEL-012`), and what the
dormer adds changes continuously with its pitch, its position and its
turn, also where a corner of its front crosses the eave it runs back to
and where its cheeks are a hair off parallel, while the dormer's front
stays over one host plane. Where every line between
the cheeks runs from the front over the building, the dormer's solid
(below) is closed along the outline; otherwise, or where that outline
gives no roof, by the gable behind everything it keeps, which leaves its
roof as it is. DACAD runs a dormer that comes down beyond the outline on
to where it meets its plane, over the eave into the air (its capture
R2_0243: a shed dormer over the ridge meeting the house's plane 0.24 m
past its rear eave, in a break). A dormer that stands beside its building with no roof under it is
left out, as the port leaves out a dormer on no roof face (orchestrator
decision 2026-12-22): one none of whose lines passes over the outline (it
stands wholly beside or beyond its building's eave outline), and one with
no roof plane under it (no building's face lies just behind the middle of
its first wall, below, whether it names no wall or one that is no
building's).
The roof is the one the job has without it, and the building nearest to
the start of its first wall says so with the finding `DormerOffRoof` on
that dormer, its value 0; the other dormers keep their numbers in the
findings. A dormer no part of which, taken alone,
lies above its host plane (no more than `ROOF_EPS` of its sloped area), so
that the roof above hides it, is calculated, and the roof says so with
the finding `DormerWithoutRoof` on that dormer, its value the dormer's
width along its front (m). So is a dormer whose roof above its host
plane, taken alone, is nowhere wider than drawn: every face of it is a
strip narrower than `DRAWN_EPS` (`MODEL-018`), so it has no roof as
drawn; it takes nothing of the roof and books no line and no abutment
(review own-core-48 MATH-002 and GAP-MATH-004, decided: the harness job
44982, a gable dormer at 55 degrees from 5.375 m between y = 4.912 and
5.912 on a plane `11.5 - y`, above it only from y = 5.411557 to 5.414508
and at most 1.1 mm, built nothing, took a slot 3 mm wide out of the
house and booked two `WS` of 4.37 m 3 mm apart, with no finding;
`own_joined.rs::a_dormer_whose_roof_is_nowhere_wider_than_drawn_takes_nothing_and_says_so`).
A dormer without roof, of either kind, takes nothing: no line of the
roof ends on its walls or meets its faces (the harness job 29536: a
dormer's eave lying where the face of a dormer under the roof would be
was a gutter of 0.53 m with that face, and the harness job 960 booked an
eave of 2.32 m as a rear abutment on such a dormer's wall;
`own_joined.rs::a_dormer_without_roof_takes_nothing_of_another_dormers_lines`).
A dormer that has roof alone but lies wholly
under later dormers has no such finding: its opening says what it took.
The dormer stands on one plane of the roof, its host: the plane of
the wall it was placed on, else the plane of the roof just behind the
middle of its first wall (`HOST_PROBE`). The wall it was placed on is
recorded by its two ends; it is the building's wall whose ends both lie
within `DRAWN_EPS` of them, either way round, the nearest where there are
several. A record without length (its two ends within `MARKER_EPS`) names no
wall, whatever wall is near (review own-core-65 CODE-001). Where no wall
lies so near, the record says nothing and the dormer
is looked for as one that names no wall (DACAD matches within 1 mm): a dormer in the middle of the roof is
not left out for a stale record (Fable decision 2026-12-22, own-core-64
decision 5: the own core matched within 1e-6 m and left such a dormer
out, on which the port gives the roof with the dormer). That plane is taken on a face's border too: of the
faces there the highest, and of two as high (on a ridge, hip or valley)
the one the front faces down: whose fall has the larger part along the
front's outward square, so that where the job lies decides nothing. A
front that faces down none of them, or two alike, stands on no one plane,
and the dormer is refused by name (review own-core-46 GAP-MATH-003,
decided: the harness job 87665, a dormer whose front runs square to a
ridge with its middle on it, took the north plane as drawn and the south
one turned;
`own_joined.rs::a_dormer_on_a_ridge_whose_front_faces_down_neither_plane_is_refused_in_every_pose`).
On the ridge means on the faces' border, as for the faces there
(decided, joins round eleven): within `DRAWN_EPS` of it 255 harness jobs
were refused, and a dormer drawn 3 mm off a hip on the plane its front
does not face down changed host (own-core-39 MATH-002's job,
`own_joined.rs::a_dormer_end_above_the_roof_is_named_as_a_whole_in_every_pose`). That plane counts beyond its face, also past the ridge: there it
still ends the dormer's roof. Where the line in which a dormer face ends
on its host plane lies on the roof of its building (the buildings' faces
without dormers, and the other dormers' faces), it is a valley (or a
break); where it comes off that roof and rises more than `DRAWN_EPS`
above it, past the edge of the host face, that stretch is no valley: an
upright face closes the dormer from it down to that roof, the line is
named by its geometry as the dormer's end at the eave outline is: where it
slopes a verge (OS; OL or OR where it runs along the fall line); where it
is level an eave (T) where it is the lowest edge of the dormer's face (the
face rises from it) and a shed top (P) where it is the highest edge of
its face (the face falls away from it), and the roof carries
`DormerEndAboveRoof` on that dormer: the greatest height of such an end
above the roof under it (m), told and measured on the same roof, the
roof as built with the other dormers, over the stretches that stand more
than `DRAWN_EPS` above it: the height of the upright face the user sees.
Finding and foot agree: every foot belongs to a raised end that the
finding names. Where two dormers in one surface share an end (the join
books it once, with one of them), the finding goes to each dormer whose
own face ends there, the end's height measured above the foot of its own
upright face: to a dormer for the part its own end (the dormer taken
alone above its own host) shares with the raised stretches, within
`DRAWN_EPS` in plan and height over more than `DRAWN_EPS`, the greatest
height of the end over that part; the raised stretches of one end are
asked as the whole line they lie on, however the join parts it (the
harness job 5654: turned, the last centimetre of an end meeting another
at a corner was shared with it, 0.732121 against 0.720222 drawn;
`own_joined.rs::a_raised_end_meeting_another_at_a_corner_shares_nothing_in_every_pose`);
a dormer without roof
(`DormerWithoutRoof`) gets none (decided, review own-core-51 MATH-003:
the harness job 8115, two dormers whose faces ended 3.5 m short of a
raised stretch got its 2.069890 because their planes carried on reached
it; the job 67751, a dormer without roof got 4.010184;
`own_joined.rs::a_dormer_whose_own_end_is_not_the_raised_stretch_gets_no_finding_in_every_pose`,
`own_joined.rs::a_dormer_without_roof_gets_no_end_finding_in_every_pose`)
(decided; review own-core-48 MATH-004: 583 harness dormers
had a foot and no finding;
`own_joined.rs::two_dormers_sharing_a_raised_end_both_get_the_finding_in_every_pose`:
a gable dormer above the ridge and the same dormer drawn 0.5 m further
along its run each get 3 m).
Under a dormer's overhang a raised end has no upright face and no foot
(an overhang is surface only), and the finding is still given (decided,
review own-core-48 GAP-MATH-002;
`own_joined.rs::a_raised_end_over_a_dormers_overhang_has_no_foot_and_keeps_the_finding`:
a gable dormer above the ridge with 0.2 m cheek overhangs ends in verges
of 1.2 sqrt 3 from the overhangs' edges, with feet of sqrt 3 from its
walls only, and 3.4 m).
The foot of that upright face, where it stands on the roof below it
(whatever roof that is: of its building, of another building or of
another dormer), is a wall abutment along its whole length, from where
the end comes off that roof, on a stretch of the end that stands more
than `DRAWN_EPS` above it, booked once: `WS` where it
slopes; level, `WV` where the roof below falls away from the face and `WH`
where it falls toward it, as round a chimney (decided, review own-core-45
GAP-MATH-004 and own-core-47 section 6a; the review's job `abut60078`:
0.4080 m on the second building's face, 1.1129 m on the house's north
plane and 4.2762 m on its east plane, all `WS`;
`own_joined.rs::the_foot_of_a_dormer_end_above_the_roof_is_a_wall_abutment_in_every_pose`).
Whether the end stands more than `DRAWN_EPS` above a face of the roof
below is asked of the end's line over that face as a whole (at its
outermost points: the end and the face are planes, so its height is
greatest at one of them), never of the pieces the join parts it into, and
the foot then runs over the whole stretch from where the end comes off
that face (review own-core-48 MATH-001: asked piece by piece, a foot that
starts on a hip, the end rising 5.4 cm per metre above the plane beyond,
lost its first 9 cm in one pose where the pieces happened to part the
end 4.7 mm above that plane; a hip house of 12 x 9 m at 30 degrees from
3 m and a gable dormer with its front on y = 1 from x = 1.5 to 4.5, cheeks
at 28.5 degrees from 3.91 m, running north: its west face's end on the
south plane comes off it at the hip, x = (0.91 - 1.5 tan 28.5) / (tan 30 -
tan 28.5) = 2.778533, and stands 4.4 cm above the west plane at the
cheek, (1.5, 0.91 / tan 30); the foot between, on the west plane, is
`WS` 1.904000 m in every pose;
`own_joined.rs::the_foot_of_a_dormer_end_is_asked_of_the_end_as_a_whole_in_every_pose`).
A stretch shorter than `DRAWN_EPS` is no end above the roof as drawn and
gives no finding (a stub of 0.44 mm was told as 0.46 m in one pose; and
measured on the building's roof without other dormers the finding gave a
height where another dormer's face lies under the end, 2.638 m where the
face built is 1.968 m: review own-core-43 MATH-006, decided). The roof
as built is read only where something is built: inside another dormer's
solid (within its walls, where its roof taken alone stands above its
host) whose roof stands over the end by more than `DRAWN_EPS`, the roof
under the end is the plane that dormer stands on; where that dormer's
roof is one surface with the end (the two share it), what lies under
that roof (the other dormers' roofs taken alone and the buildings' faces
without dormers); across a slot narrower than `DRAWN_EPS` taken out
beside the end, the roof beyond it; and where nothing lies there, no roof
(decided, review own-core-51 MATH-002: the harness job 2819, 1.57 mm of
an end over a 2 mm slot read the house's plane 0.52 m inside another
dormer's solid, 1.272570 for 1.246463; the harness job 34089, an end
read through a 0.435 mm strip of a dormer in one surface with it,
2.152572 for 1.827457;
`own_joined.rs::a_raised_end_under_another_dormers_face_millimetres_above_is_no_valley_in_every_pose`). It is a
warning, not a notice (`is_notice`): the roof is built as drawn, but an
end that stands open above the roof is worth a look; area and lines are
as built. The line is
taken whole, however the join parts it where other lines meet it, and
named once per stretch; the roof under it is the roof beside it on the
side away from the dormer's own face (`SIDE_PROBE`), so a face that ends
on the line counts where it lies on that side and never on the dormer's,
and neither the height nor the name depends on the pose (`MODEL-012`).
The roof under the end is the roof below it: the end is parted also
where it passes through the plane of a face beside it, so that every face
lies wholly above or wholly below each stretch, and that is asked at the
stretch's outermost points, never its middle; a face that rises more
than `DRAWN_EPS` above the end over the stretch it lies above it in a
row (within its extent along the end: another dormer's overhang or face
over it) is no roof under it, and one no more than `DRAWN_EPS` above it
over all of that is the roof the end lies on (decided, review
own-core-51 MATH-005, which replaces "by however little" of own-core-48:
the harness job 34089, another dormer's cheek face 0 to 11.7 mm above a
raised end made 5.5 to 7.8 mm of it valleys, by the pose; it is a verge;
`own_joined.rs::a_raised_end_under_another_dormers_face_millimetres_above_is_no_valley_in_every_pose`;
the harness job 43305, an end under another dormer's front overhang
0 to 3.456 mm above it over its last 20.873 mm was a verge as drawn and a
valley mirrored: it lies on that overhang, `K` 0.020873 and `OS`
1.905753 in every pose;
`own_joined.rs::a_raised_end_under_a_face_millimetres_above_lies_on_it_in_every_pose`;
the harness job 43425: a shed dormer's end
under the cheek overhangs of a second shed dormer standing on its roof,
0.218 m above it, was named a valley over a foot 3.02 m high; it is a
verge, and the finding is the end's 3.022023 m above the west plane;
`own_joined.rs::a_raised_dormer_end_under_another_dormers_overhang_is_a_verge_in_every_pose`).
A face of a dormer whose part above its host lies within `DRAWN_EPS` of
its end in plan is not built (`MODEL-018`), and no line runs where it
ends; its end is still the dormer's end as drawn: the finding is its
height above the roof under it (the building's face as drawn where
nothing is built beside it), and a ridge of the dormer along that face
is the highest edge of the one face it has, a shed top `P` (decided,
review own-core-51 MATH-006 and GAP-MATH-004: the harness job 5329, a
north cheek 2.9 mm wide past the hip had an upright face 1.447259 m high
over its foot `WS` 2.523220 and no finding, and its ridge was `F`; now
`DormerEndAboveRoof` 1.447259 and `P` 2.064 in every pose;
`own_joined.rs::a_dormer_end_past_a_face_that_is_not_built_is_its_end_in_every_pose`;
the harness job 583, dormer 1: 1.390).
That roof is read stretch by stretch, parted wherever a side of a face
under it crosses the line (but not where one plane, of one gradient and to `SURFACE_EPS` one height,
lies on both sides of it: the line of a valley lies in the plane of the face beside it and crosses
it wherever rounding says, by which a valley was 0.6 µm longer in a job
moved by a nanometre, decided 2026-12-25) and wherever a corner of such a face lies on
the line within the band beside it that is read (twice `SIDE_PROBE`): a
face the join cut along the end has its corners there, a fraction of a
millimetre off the line, and is read where it lies (review own-core-48
MATH-003; the harness job 217: a hip dormer's end rising to 5.752023 m
over another dormer's cheek face at 4.419380 m was told 1.332643 m as
drawn and 1.493799 m mirrored, read on the house's plane under that
face;
`own_joined.rs::a_dormer_end_above_another_dormers_face_is_measured_on_it_in_every_pose`).
A hip, a valley or a ridge that crosses the end crosses the line `SIDE_PROBE`
beside it elsewhere, up to millimetres further on where the angle is small. So a short
stretch, wherever a cut of the join put its end, is read nearer to the line, no
farther beside it than `SHORT_SHARE` of its length (decided 2026-12-25: 7 µm of a
dormer's end past the house's hip were read on the side before the hip as the job
was drawn a metre further east, a valley of 0.204707820 m for the 0.204698813 by
hand).
`DormerAboveRoof` means what it means for any roof (`check`): the
dormer's top, the highest point of its roof taken alone above its host
(whatever other dormers leave of it, so that it does not depend on the
pose), above the highest point of its building's roof without dormers,
reported over
`DORMER_ABOVE_TOL` (0.05 m; exactly that is within it, `MODEL-018`); the own core tells it on that dormer (its
text names the dormer and says the area and lines are as built), and
the check after the calculation does not tell it again for the building
(a dormer top 8.5 m on a roof whose top is 7 m: 1.5 m, whatever its end
stands on). Before (review own-core-41 MATH-005) the own core gave
`DormerAboveRoof` the end's height above the roof under it, other
dormers included, which depended on the pose.
Areas and extents stay as they are.
Open: where the middle of a dormer's front crosses a ridge, its host
changes from one plane to the other and what it adds jumps. A shed dormer
2.36 m wide at 20°, its front from x = 4 at y = 5.3 deep into a house
12 × 8.41 m at 15° (eave 4.2 m, overhang 0.3 m, ridge at y = 4.205)
grows 0.235068 m² with the front's middle at y = 4.19 and 0.232483 m² at
y = 4.20 on the south plane, and 0.295518 m² at 4.21 on the north plane.
A rule tried for it (the host plane ends only the dormer's upper end, and
its lower part stands on the real roof face by face) gives
2.36 · (8.71 − Y) · (1/cos 20° − 1/cos 15°) with Y where the dormer's
plane meets the north plane: 0.29631, 0.29591 and 0.29552 m², continuous.
It is not in force: it would stand a level lower edge that lies in the
air on the roof below it, against the eave the rule above gives it, and
it needs a different join of the dormer with its building.
The jump has a closed form (review own-core-40 GAP-MATH-002): with the
house's planes `S = 4.2 + a (y + 0.3)` and `N = 4.2 + a (8.71 − y)`
(a = tan 15°) and the dormer's `D = 5.3 + b (y − Y0)` (b = tan 20°, front
on y = Y0), on host S its roof begins where D comes out of S carried on,
y1 = (b Y0 + 0.3 a − 1.1) / (b − a), and on the real roof past the ridge
where it comes out of N, y2 = (8.71 a + b Y0 − 1.1) / (a + b); they are
the ridge at Y0 = 3.9107. For Y0 between that and the ridge the roof on
host S begins on a level edge in the air h = a (2 y1 − 8.41) above the
north plane (the raised end, an eave above), and y1 − y2 = h / (a + b),
so the jump where the host changes is w h k / (a + b), w the dormer's
width and k = 1/cos 20° − 1/cos 15°: 2.36 · 0.5876 · 0.0289016 /
0.63192 = 0.0634 m² at Y0 = 4.20 (the core: 0.295518 − 0.232483). It is
zero exactly where no raised end exists when the host changes: a raised
end is a line whose roof depends on which plane is the host, so every
rule with one host plane and raised ends jumps where the host changes
while one exists. Taking as host the face under the first point, along
the middle line back from the front, where the dormer's roof is above the
roof would remove this jump but not every jump: on a gable house 10 × 8 m
at 45° from 3 m (S = 3 + y, N = 11 − y, ridge at 7) a gable dormer with
its front on y = Y0, x from 4 to 6, cheeks at 45° from 5, ridge level
at 6, running north, has a ridge above S for y < 3 and above N for
y > 5: two separate pieces of roof, at most 1 m² of plan over the south
face and 5 m² over the north one. Host S keeps only the first and host N
only the second, so wherever the host changes between Y0 = 2 and 4 the
footprint jumps from at most 1 m² to 5 m². No rule with one host plane is
continuous for every position and turn; continuity would need the
dormer's roof on the real roof face by face, at its lower and its upper
end, which gives up the raised ends of this rule. To be decided.

- Of the dormer there is what lies above its host plane, and nothing of it
  inside a building.
- Within its walls, where its roof lies above its host plane, the dormer is
  a solid like a building (`MODEL-018`): the roof under it is gone, on
  every face; the roof under its overhang stays. So does a roof that lies
  under an overhang of its building there (`MODEL-017`), the roof of
  another building too: the dormer stands on that overhang, and what is
  under the overhang is not under the dormer (also a line where a third
  roof ends on the wall under that overhang: review own-core-43
  MATH-002, a wall abutment there was hidden between the dormer's
  cheeks in some poses). A line on the side of the dormer's solid lies
  on it, not in it, also where that side is the end of the dormer's roof
  on its building's eave outline: the solid hides a line only where it
  lies on both sides of it, asked where the line runs along such a side
  (a line crossing a wall at a small angle is hidden from where it
  crosses it). Decided (review own-core-43 GAP-MATH-004, reading A): a
  dormer's solid does not reach down through the overhang it stands on;
  of a dormer there is only what lies above its host plane, and what lies
  under an overhang stays (review own-core-44: an overhang is surface
  only, so under the dormer's roof outside the wall is air and the other
  roof meets the wall along all of its width, as a captured roof of
  DACAD's books a gutter where a neighbour's overhang meets the roof and
  the rear abutment on the wall under that overhang). Seed 60078 (`own_joined.rs::a_wall_abutment_under_the_overhang_a_dormer_stands_on_stays_in_every_pose`):
  building B's west plane ends on the house's wall x = 10 under the
  house's 0.5 m overhang, at 3.112, from y = 0.574 to 5.254; a gable
  dormer 2.4 m wide, turned by 16.4 degrees, stands on that overhang, its
  cheek walls crossing x = 10 at y = 2.366 and 4.868 (2.4 / cos 16.4 =
  2.502 m apart). Read as built (A, the sentence above: what is under the
  overhang is not under the dormer): WH 4.680 m whole. Read as a solid
  down to the ground within its walls (B): WH 4.680 - 2.502 = 2.178 m in
  two pieces, y 0.574 to 2.366 and 4.868 to 5.254. Reading A is what the
  own core gives, in every pose since MATH-002; B is not built. Above
  the host plane B's face is in the dormer's solid: east of x = 10.17,
  where B's plane `3 + tan 35 (x - 9.84)` rises above the overhang
  `3 + tan 35 (10.5 - x)`, it ends on the dormer's cheek (WS 0.4144 m)
  and on the dormer's upright end on the eave outline x = 10.5 at
  3.4621, a wall standing from there up to the dormer's eaves at 5.405:
  a rear abutment, WH 1.936 m, 0.33 m from the gutter on x = 10.17, two
  edges of B's face, each booked once (review own-core-44 GAP-MATH-001).
  What stays keeps its faces
  and its lines, and the dormer's footprint is the plan it takes, for one
  building or several: where the roof seen from above changed, point by
  point (a face left under the roof the dormer took is in it, the part of
  the same face in the open beyond is not).
- Where a dormer plane meets the host plane the line is a valley; level,
  with the roof going on above it at its own pitch, a break (a shed
  dormer). Where the roof ends on the dormer's walls the lines are wall
  abutments: `WS` along the cheeks, `WV` under a front set back from the
  eave. A front on the eave takes that stretch of eave. So does any wall
  of a dormer, or of a higher building (`MODEL-018`), that stands within
  `DRAWN_EPS` inside an eave or a verge of the roof below: it takes that
  stretch of it, and the strip between carries no roof, no eave or verge
  and no abutment (decided, review own-core-48 GAP-MATH-001; the
  harness job 288: a hipped dormer with its front on x = 13.418 from
  y = 7.298 to 9.298, running west on the north plane of a gable house
  14 x 9 m at 40 degrees from 3 m with its eave line on y = 9.3: its
  cheek wall on y = 9.298, 2 mm inside the eave line, leaves of the
  house's eave `T` 0.582 m, from x = 13.418 to 14, and books no `WV` on
  y = 9.298; with the cheek 6 mm inside, on y = 9.294, the eave is whole,
  14 m, and the front abutment on the cheek wall is whole, `WV` 13.418 m;
  `own_joined.rs::a_dormer_wall_within_drawn_inside_the_eave_takes_that_stretch_of_eave_in_every_pose`).
- A line of the roof inside the dormer is gone, as inside any solid. DACAD
  keeps it (the house's ridge between the cheeks of C42).

On a host wall with pitch breaks or a half-hip the dormer stands on the
plane of one stretch of that wall's profile: the stretch all of its walls
stand over. A dormer whose walls stand over more than one stretch, or
whose roof runs on beyond the stretch it stands on, would stand on two
planes: it is refused by name; a dormer that stands on no roof plane is
left out (above), except that a dormer whose host wall has no sloped
stretch at all (a plain gable) is refused by name.

This is what DACAD gives on its dormer cases (C29 to C31, C39 to C41, C76,
C77), with two figures listed: the ridge inside the dormer of C42, and the
lower edge of a half-hip on a dormer's front, an eave in C76 and C77 and a
break in C78 (an eave here). C71 (a front leaning outward) is refused by
name (`MODEL-023`).

- Status: enforced
- Kind: closed-form
- Source: plane geometry; DACAD's results on its own cases as the second opinion; Fable decision 2026-12-14 (roof lines inside a dormer are gone); orchestrator decision 2026-12-18 (a dormer's roof never runs on behind); orchestrator decision 2026-12-19 (it ends at the first of where it meets its host plane and its building's eave outline; GAP-MATH-002: no roof beside its building, with a finding; GAP-MATH-001: its end above the roof past the host face is a verge with an upright face; a dormer with no roof built gets a finding of its own kind); orchestrator decision 2026-12-22 (a dormer beside its building with no roof under it is left out with `DormerOffRoof`, as the port does, and the rest of the job is the own core's)
- Oracle: `crates/tectora-core/tests/own_left_out.rs::a_dormer_whose_named_host_wall_is_no_wall_stands_on_the_face_under_its_front`
- Oracle: `crates/tectora-core/tests/own_left_out.rs::a_host_wall_is_the_named_one_within_five_millimetres_at_both_ends`
- Oracle: `crates/tectora-core/tests/own_left_out.rs::a_host_wall_record_without_length_names_no_wall`
- Oracle: `crates/tectora-core/tests/own_left_out.rs::a_dormer_beside_its_house_whose_named_host_wall_is_no_wall_is_left_out`
- Oracle: `crates/tectora-core/tests/scaled_and_moved.rs::a_dormer_valley_ends_on_the_hip_wherever_the_job_lies`
- Oracle: `crates/tectora-core/tests/scaled_and_moved.rs::a_dormer_valley_is_cut_where_the_roof_under_it_changes_and_nowhere_else`
- Oracle: `crates/tectora-roof/tests/dormers.rs::a_gable_dormer_meets_the_roof_in_two_valleys`
- Oracle: `crates/tectora-roof/tests/dormers.rs::a_shed_dormer_meets_the_roof_in_a_break`
- Oracle: `crates/tectora-roof/tests/dormers.rs::a_dormer_on_the_eave_takes_the_eave_under_its_front`
- Oracle: `crates/tectora-roof/tests/dormers.rs::a_dormer_above_the_ridge_ends_on_the_plane_it_stands_on`
- Oracle: `crates/tectora-roof/tests/dormers.rs::a_dormer_on_an_overhang_leaves_the_roof_under_the_overhang`
- Oracle: `crates/tectora-roof/tests/dormers.rs::a_dormer_on_an_overhang_does_not_depend_on_where_the_house_stands`
- Oracle: `crates/tectora-core/tests/own_cases.rs::a_dormer_stands_on_the_plane_of_a_host_wall_with_an_overhang`
- Oracle: `crates/tectora-core/tests/own_cases.rs::a_dormer_stands_on_one_stretch_of_a_host_wall_with_a_pitch_break`
- Oracle: `crates/tectora-core/tests/own_joined.rs::a_dormer_parallel_to_its_roof_ends_at_the_host_outline`
- Oracle: `crates/tectora-core/tests/own_joined.rs::a_dormer_whose_valleys_never_close_ends_at_the_host_outline`
- Oracle: `crates/tectora-core/tests/own_joined.rs::a_dormer_ends_at_the_host_outline_wherever_the_job_lies`
- Oracle: `crates/tectora-core/tests/own_joined.rs::what_a_dormer_adds_is_continuous_in_its_pitch`
- Oracle: `crates/tectora-core/tests/own_joined.rs::a_dormer_ends_at_the_host_outline_in_every_pose`
- Oracle: `crates/tectora-core/tests/own_joined.rs::footprints_of_dormers_side_by_side_are_their_plan_in_either_order`
- Oracle: `crates/tectora-core/tests/own_joined.rs::footprints_of_a_dormer_over_an_earlier_one_are_the_plan_it_takes`
- Oracle: `crates/tectora-core/tests/own_joined.rs::a_dormer_hanging_past_the_side_ends_where_its_other_cheek_leaves_the_outline`
- Oracle: `crates/tectora-core/tests/own_joined.rs::a_dormer_turned_against_the_eave_ends_on_it_all_along`
- Oracle: `crates/tectora-core/tests/own_joined.rs::a_dormer_whose_front_corner_crosses_the_eave_it_runs_back_to_changes_continuously`
- Oracle: `crates/tectora-core/tests/own_joined.rs::cheeks_a_hair_off_parallel_end_where_each_line_leaves_the_outline`
- Oracle: `crates/tectora-core/tests/own_joined.rs::a_dormer_beside_its_building_has_no_roof_there_and_says_so`
- Oracle: `crates/tectora-core/tests/own_joined.rs::a_dormer_beside_its_building_and_above_the_roof_has_one_finding_of_each_kind`
- Oracle: `crates/tectora-core/tests/own_joined.rs::a_dormer_end_above_the_roof_past_the_ridge_is_a_verge`
- Oracle: `crates/tectora-core/tests/own_joined.rs::a_dormer_end_above_the_roof_is_as_high_in_every_pose`
- Oracle: `crates/tectora-core/tests/own_joined.rs::a_dormer_end_above_the_roof_is_named_as_a_whole_in_every_pose`
- Oracle: `crates/tectora-core/tests/own_joined.rs::a_dormer_on_a_ridge_whose_front_faces_down_neither_plane_is_refused_in_every_pose`
- Oracle: `crates/tectora-core/tests/own_joined.rs::a_level_dormer_end_above_the_roof_that_its_face_rises_from_is_an_eave`
- Oracle: `crates/tectora-core/tests/own_joined.rs::a_level_dormer_end_above_the_roof_that_its_face_falls_away_from_is_a_shed_top`
- Oracle: `crates/tectora-core/tests/own_joined.rs::a_dormer_end_above_the_roof_over_less_than_drawn_is_no_finding`
- Oracle: `crates/tectora-core/tests/own_joined.rs::a_dormer_end_leaving_another_dormer_at_its_corner_is_as_high_in_every_pose`
- Oracle: `crates/tectora-core/tests/own_joined.rs::a_dormer_top_is_told_against_the_building_top_it_covers`
- Oracle: `crates/tectora-core/tests/own_joined.rs::a_dormer_top_exactly_the_tolerance_above_the_roof_is_no_finding_in_every_pose`
- Oracle: `crates/tectora-core/tests/own_joined.rs::a_dormer_with_a_sliver_of_roof_has_a_roof`
- Oracle: `crates/tectora-core/tests/own_joined.rs::a_wall_abutment_on_the_wall_a_dormer_ends_on_stays_in_every_pose`
- Oracle: `crates/tectora-core/tests/own_joined.rs::a_wall_abutment_under_the_overhang_a_dormer_stands_on_stays_in_every_pose`
- Oracle: `crates/tectora-core/tests/own_joined.rs::a_line_running_into_walls_at_a_small_angle_ends_where_it_crosses_them_in_every_pose`
- Oracle: `crates/tectora-mcp/src/tests/present.rs::a_dormer_above_the_roof_is_told_by_its_dormer_under_the_own_core`
- Oracle: `crates/tectora-core/tests/own_joined.rs::a_dormer_with_no_roof_above_its_host_plane_says_so`
- Oracle: `crates/tectora-core/tests/own_joined.rs::a_dormer_with_its_front_beside_a_ridge_stands_on_the_face_under_its_front`
- Oracle: `crates/tectora-core/tests/own_joined.rs::a_dormer_with_its_front_beside_a_hip_stands_on_the_face_under_its_front`
- Oracle: `crates/tectora-core/tests/own_joined.rs::a_dormer_over_two_buildings_stands_on_the_higher_in_either_order`
- Oracle: `crates/tectora-core/tests/own_joined.rs::a_lower_eave_under_the_overhang_a_dormer_stands_on_stays_whole`
- Oracle: `crates/tectora-core/tests/own_joined.rs::a_dormer_above_the_roof_is_told_once_through_the_calculation`
- Oracle: `crates/tectora-mcp/src/tests/present.rs::a_dormer_end_above_the_roof_is_told_by_its_dormer`
- Oracle: `crates/tectora-core/tests/own_joined.rs::a_dormer_top_is_taken_alone_in_every_pose`
- Oracle: `crates/tectora-core/tests/own_joined.rs::a_dormer_leaves_a_lower_buildings_roof_under_the_overhang_it_stands_on`
- Oracle: `crates/tectora-core/tests/own_joined.rs::a_dormer_footprint_keeps_what_a_lower_face_hides_under_the_roof_in_every_pose`
- Oracle: `crates/tectora-core/tests/own_joined.rs::what_the_dormers_take_adds_up_to_what_the_faces_lose`
- Oracle: `crates/tectora-core/tests/dacad_cases.rs::own_core_differs_from_dacad_only_where_listed`
- Oracle: `crates/tectora-core/tests/own_joined.rs::a_dormer_covered_by_another_has_roof_of_its_own_and_no_finding`
- Oracle: `crates/tectora-core/tests/own_joined.rs::a_wall_abutment_on_the_side_of_a_dormer_solid_stays_in_every_pose`
- Oracle: `crates/tectora-core/tests/own_joined.rs::a_dormer_end_exactly_drawn_eps_above_the_roof_is_no_end_in_every_pose`
- Oracle: `crates/tectora-core/tests/own_joined.rs::the_foot_of_a_dormer_end_above_the_roof_is_a_wall_abutment_in_every_pose`
- Oracle: `crates/tectora-core/tests/own_joined.rs::the_foot_of_a_dormer_end_is_asked_of_the_end_as_a_whole_in_every_pose`
- Oracle: `crates/tectora-core/tests/own_joined.rs::a_raised_dormer_end_under_another_dormers_overhang_is_a_verge_in_every_pose`
- Oracle: `crates/tectora-core/tests/own_joined.rs::two_dormers_sharing_a_raised_end_both_get_the_finding_in_every_pose`
- Oracle: `crates/tectora-core/tests/own_joined.rs::a_dormer_whose_own_end_is_not_the_raised_stretch_gets_no_finding_in_every_pose`
- Oracle: `crates/tectora-core/tests/own_joined.rs::a_raised_end_meeting_another_at_a_corner_shares_nothing_in_every_pose`
- Oracle: `crates/tectora-core/tests/own_joined.rs::a_dormer_without_roof_gets_no_end_finding_in_every_pose`
- Oracle: `crates/tectora-core/tests/own_joined.rs::a_raised_end_over_a_dormers_overhang_has_no_foot_and_keeps_the_finding`
- Oracle: `crates/tectora-core/tests/own_joined.rs::a_raised_end_under_another_dormers_face_millimetres_above_is_no_valley_in_every_pose`
- Oracle: `crates/tectora-core/tests/own_joined.rs::a_raised_end_under_a_face_millimetres_above_lies_on_it_in_every_pose`
- Oracle: `crates/tectora-core/tests/own_joined.rs::a_dormer_end_past_a_face_that_is_not_built_is_its_end_in_every_pose`
- Oracle: `crates/tectora-core/tests/own_left_out.rs::a_dormer_beside_its_house_is_left_out_and_the_house_is_the_own_cores`
- Oracle: `crates/tectora-core/tests/own_left_out.rs::a_dormer_beside_its_house_alone_leaves_the_house_as_without_it`
- Oracle: `crates/tectora-core/tests/own_joined.rs::a_dormer_end_above_another_dormers_face_is_measured_on_it_in_every_pose`
- Oracle: `crates/tectora-core/tests/own_joined.rs::a_dormer_whose_roof_is_nowhere_wider_than_drawn_takes_nothing_and_says_so`
- Oracle: `crates/tectora-core/tests/own_joined.rs::a_dormer_without_roof_takes_nothing_of_another_dormers_lines`
- Oracle: `crates/tectora-core/tests/own_joined.rs::a_dormer_above_the_ridge_ends_in_verges_over_upright_faces`
- Oracle: `crates/tectora-core/tests/own_joined.rs::a_dormer_wall_within_drawn_inside_the_eave_takes_that_stretch_of_eave_in_every_pose`

### MODEL-021 A wall without length is a plane from a point

A wall may have no length and still say which way it runs. It is the wall
it would be with any length however small: its plane starts from the point,
moved out by its overhang, at its eave height, and rises to the left of
its direction. In the outline its side is a point, and the side stays as
long as it is about to grow between the two sides beside it; a side that
would only shrink is gone at once and its wall carries no plane. Where
nothing moves yet, what happens at the next knot of the three profiles
decides. A wall without length that runs on in the line of the wall before
it with that wall's roof is that wall; one without a direction is no wall.

Since 2026-12-29 no tool makes such a wall in a building and no write
brings one in (`INP-007`, `direction_change`; without a direction,
`zero_length_wall`; owner decision). This rule
is what a building stored with one, and DACAD's own cases (C43, C59, C72,
C73), are calculated by, and what a wall with a length is whose side comes
down to a point (below). The cheeks of a dormer say their directions in the
same field and are not meant here (`MODEL-020`).

A wall without length that stands back (`MODEL-017`) beside a lower eave
whose overhang passes its point has no side while the walls move out
alike, and has an eave all the same: its eave line lies outside the corner
of the eave lines beside it, and its plane comes into the roof where that
corner, going up the lower plane, reaches its line. From there its eave
runs to where the lower plane has risen to it (DACAD's sample E009: the
south plane of a wing, given from a point, 1.34 m of eave). Only a wall
whose side the front can have between the two beside it waits: the front
turns from the one to the other by way of it. A plane that rises out of
the building turns the long way round, and its wall carries no plane.

A wall with a length whose side has come down to a point in the eave
outline (`MODEL-002`), because the overhangs beside it are larger by its
length, is such a point too: its plane starts there. Eave walls of 10 cm
at the notched corners of four gables make a cross gable roof this way.

A point that stays is a side of the front however short: the two planes
beside it are not in line across it, even where they are the planes of
walls in one line. A wall that waits to come in between those two planes
(`MODEL-017`) comes in only where they meet, not across such a point
(the sides of a notch whose back's overhang just reaches the mouth, with
the same two planes meeting again elsewhere).

Such walls carry a cross gable (two of them at the ends of a gable wall,
running out of the building and back) and carry a roof plane on down
beside a wing.

Where the faces on the two sides of an upright line are one plane, to
`SEAM_EPS`, the upright face between them has no height: there is no line,
as far as the two lines that would say so lie on each other. Two faces of
one plane that different walls carry stay two faces.

The same holds for a plane without width. Where a plane is given by two
walls, typed to four decimals, the two are apart by less than `SEAM_EPS`,
and a third plane that ended between them would go on as a strip without
width: a valley on one side of it and a hip on the other, on each other.
Where the faces beyond the two lines are one plane, there is no line.

Whether two lines lie on each other, and whether both lie in the faces
beyond, is asked to `DRAWN_EPS`: an eave height typed to the centimetre
puts a plane up to 5 mm beside the one it is meant to be, and a step that
low between two parallel faces is not built. The step is measured between
the two faces, square to them. The two lines of a plane without width lie
farther apart than that, by how flat the plane crosses the faces: they
count as lying on each other up to four times `DRAWN_EPS`. The faces
themselves stay as they are given; only the line goes.

DACAD gives the same on C59 and C72. On C73 the plane from the point lies
0.37 m above the roof beside it, and the lower one ends on that upright
cheek: a wall abutment here, a valley in DACAD (as C18, `MODEL-010`).

A wall without length whose overhang differs from its neighbours' has the
side its eave line cuts off the corner of the two eave lines beside it.
Where its eave line passes that corner closer than `DRAWN_EPS`, on either
side, the three eaves meet in one point as drawn: the plane starts from
that corner, and its overhang is what reaches it. An overhang typed to the
centimetre for a wall that runs askew to its neighbours is such a case;
taken as typed, the plane would be gone where its line lies beyond the
corner, and would have an eave of millimetres where it lies short of it.

In the eave outline such a side stays a point as long as it has not come
to a length of `POINT_EPS` by the time the walls have taken their places;
where two of the three eave lines are all but parallel their crossing is
known far worse than the lines, and the roof must not depend on it
(`MODEL-012`). In the roof such a side does not grow either while its rate is
no more than `PARALLEL_EPS`: between the planes of two walls in one line it
stands still, and its rate comes out as what the digits of the corners leave
in the two directions (1e-12 at 10 km from the origin). Before 2026-12-29
that was a growing side from 1e-12 on, and C59 turned and stored was refused in
82 of 136 poses 3 km out and farther.

Open: a roof with such a wall and, elsewhere, a gable without length in
line with a gable whose overhang differs by millimetres is refused
(`Open`), as it was with the overhang typed exactly.

A wall that says which way it runs and is drawn no longer than a
centimetre is a wall without length at its start (only a wall without
length says a direction, and points are typed to the centimetre, so the
mark and the corner it belongs to can lie 7 mm apart), and the wall after it
starts there (after several such walls in a row, where the first of them
starts): a mark set a few millimetres beside the corner it belongs to
is not a wall of that length running back along its neighbour (samples
HPS01, 2.4 mm, and 3314_A, 5.9 mm; DACAD merges such points up to 2 cm). Open: the
model's check of walls lying on each other and the sweep fallback take
such a mark as a point only under 5 mm (`model::MARKER_SNAP`), so one
that runs 5 to 10 mm straight back along the wall before it is refused
as overlapping walls before it reaches this rule; the shipping path has
no rule for these marks yet.

A wall without length that says no direction is refused by name.

- Status: enforced
- Kind: closed-form
- Source: the limit of a wall whose length goes to nothing (`MODEL-003`); plane geometry; DACAD's results on its own cases as the second opinion; owner decision 2026-12-29 (no wall without length in a building)
- Oracle: `crates/tectora-core/tests/stored_direction_change.rs`
- Oracle: `crates/tectora-roof/tests/points.rs::walls_without_length_carry_a_cross_gable`
- Oracle: `crates/tectora-roof/tests/points.rs::the_start_wall_does_not_change_a_roof_with_walls_without_length`
- Oracle: `crates/tectora-roof/tests/points.rs::a_wall_without_length_starts_its_plane_from_the_corner_of_the_eaves_beside_it`
- Oracle: `crates/tectora-roof/tests/points.rs::an_overhang_typed_to_the_centimetre_still_starts_the_plane_from_the_corner`
- Oracle: `crates/tectora-roof/tests/points.rs::a_plane_from_the_corner_of_two_walls_does_not_depend_on_how_the_house_stands`
- Oracle: `crates/tectora-roof/tests/points.rs::a_plane_from_a_corner_of_lines_all_but_parallel_does_not_depend_on_the_pose`
- Oracle: `crates/tectora-roof/tests/points.rs::a_wall_without_length_in_its_neighbours_line_changes_nothing`
- Oracle: `crates/tectora-roof/tests/points.rs::a_wall_without_length_that_cannot_grow_is_no_plane`
- Oracle: `crates/tectora-core/tests/own_cases.rs::a_wall_drawn_millimetres_long_that_says_its_direction_is_a_point`
- Oracle: `crates/tectora-roof/tests/points.rs::a_plane_from_a_point_carries_the_roof_beside_it_on`
- Oracle: `crates/tectora-roof/tests/points.rs::eave_walls_that_end_as_points_carry_a_cross_gable_roof`
- Oracle: `crates/tectora-roof/tests/points.rs::a_plane_without_width_between_two_faces_of_one_plane_is_no_line`
- Oracle: `crates/tectora-roof/tests/points.rs::one_plane_given_by_two_walls_has_no_line_where_it_goes_on`
- Oracle: `crates/tectora-roof/tests/points.rs::one_plane_given_twice_to_the_centimetre_has_no_line_where_it_goes_on`
- Oracle: `crates/tectora-roof/tests/points.rs::a_step_between_two_parallel_faces_is_measured_square_to_them`
- Oracle: `crates/tectora-roof/tests/points.rs::a_plane_from_a_point_above_a_lower_eave_has_its_eave_where_the_lower_plane_has_risen`
- Oracle: `crates/tectora-roof/tests/points.rs::a_higher_plane_from_a_point_that_rises_out_of_the_house_is_no_plane`
- Oracle: `crates/tectora-roof/tests/overhangs.rs::a_waiting_wall_does_not_come_in_across_a_wall_without_length`
- Oracle: `crates/tectora-roof/tests/invariance.rs::waiting_walls_give_the_same_lines_from_every_start`
- Oracle: `crates/tectora-core/tests/dacad_cases.rs::own_core_differs_from_dacad_only_where_listed`
- Oracle: `crates/tectora-core/tests/turned_fixtures.rs::a_cross_gable_from_points_keeps_its_roof_however_far_out`
- Oracle: `crates/tectora-core/tests/turned_fixtures.rs::directions_that_are_said_keep_their_roof_however_far_out`

### MODEL-022 A clad gable counts its upright face

A gable that carries the roof material (clad) counts as roof what of it
stands over its eave line, from its own eave height up to the edge of the
roof over that line: also below the eaves beside it where its own eave
height is lower, and out to the eave lines of the walls round its corners.
Where the wall goes on beyond its end as a cheek between two planes (one
plane ends on its line below the other), the face goes on with it, from
the lower plane up.
The area is reported beside the roof area with the gable's material, not
in it; the roof, its faces and its lines are the roof without the
cladding, and chimneys, openings and windows take nothing off a gable.
Of a gable drawn as several walls each wall counts its own stretch from
its own eave height, and only the walls that are clad count.

The port gives the same on a gable that is one triangle (probe of the
tenth review). On a gable of another shape it does not cut the face at the gable's eave
height, and of a gable drawn as two walls it counts both from the lower
eave height; neither follows from what is clad.

Not in the model yet: what of a clad gable stays where another building
or a dormer stands against it. Such a gable is one whose face reaches
into the box round the other building's eave outline or round the dormer;
it is refused by name (`MODEL-015`).

- Status: partial (a clad gable another building or a dormer stands against is refused by name)
- Kind: closed-form
- Source: plane geometry; DACAD books the same face (a vertical face with the material flag)
- Oracle: `crates/tectora-core/tests/own_cases.rs::a_clad_gable_counts_its_upright_face`
- Oracle: `crates/tectora-core/tests/own_cases.rs::each_wall_of_a_clad_gable_counts_its_own_stretch`
- Oracle: `crates/tectora-core/tests/own_cases.rs::a_clad_gable_reaches_to_the_eave_lines_of_higher_eaves_beside_it`
- Oracle: `crates/tectora-core/tests/own_cases.rs::a_clad_gable_goes_on_as_the_cheek_between_two_planes`

### MODEL-023 A wall may lean outward

A pitch over 90° in a wall's profile (a pitch break, a half-hip) moves its
surface back out, by `1 / tan(180° - pitch)` per metre of height. The
surface there is a face that leans outward: like an upright face it is no
roof, has no area in the roof's figures, and its meeting with another
upright or leaning face is no roof line. The plane below ends on it as on
an upright face that rises above it (a break line where it is the same
wall's). A plane that starts above it starts in an eave: it is the bottom
of a plane, and the water drips off there.

The planes above a leaning face lie over the planes below it in plan, so
the faces together cover more than the eave outline; the self-check
(`MODEL-014`) counts the plan area of a leaning face as negative, and the
sum is the eave outline again.

A wall whose first pitch is over 90° is a gable that leans outward from
its eave line (the front of a pointed dormer, a hood over a gable). It has
no plane; the planes beside it go on out with it, past the wall's line, and
end on it in verges that are not square to their eaves (`OS`). Nothing of
its own building lies under it, so it may stand on a roof with dormers
and objects, and a dormer's front may lean (beside a second building it
is refused by name for now: the join takes a building's solid from its
wall outline). A gable in line with it keeps its own profile (`MODEL-007`
shares a half-hip, not a lean): the roof the
dormer stands on ends under such a front as under an upright one (`WV`;
DACAD books none there, cases C71 and ZACH1). A half-hip or a pitch break
above such a lean is refused by name.

Above a plane a surface never comes out past its eave line: a wall whose
profile leans further out than it has come in is refused by name. So is,
for now:

- a wall that leans outward above a plane where another building, a
  dormer, a chimney or an opening lies in plan under the leaning face:
  there the lower and the upper plane of the building lie over each
  other, and the join takes one roof over every point. Clear of the
  leaning faces they stand as on any roof. A roof window on such a roof
  and a dormer whose own wall leans above its plane are refused;
- a wall that leans outward at a height where the roof has parted in two
  or a wall is no longer in it (its plane has closed, another wall in its
  line has taken it over by `MODEL-008`, or it still waits by
  `MODEL-017`): the sweep follows a front that grows only while it is one
  loop with every wall in it, for it sees no meeting of two parts and
  brings no wall back;
- a wall that leans outward and itself stands back behind the overhang of
  its higher eave (`MODEL-017`), or whose lean changes which walls stand
  back, asked of the walls without their lean. Where the walls that lean
  are others than those that stand back, the lower roof runs under the
  overhang as without the lean; of the two planes at a leaning face both
  lie under the overhang, and `Roof::under_overhangs` counts that plan
  once. That holds for the roof below the overhangs; a leaning face that
  lies in the overhang of a higher eave itself is refused by name;

The port gives the same faces, area, hips and break lines on a house whose
walls lean outward above a first plane; it books no eave where the upper
planes start.

- Status: partial (refused by name: a wall that leans out past its eave line above a plane; one that leans outward above a plane with a building, dormer, chimney or opening under the leaning face, on a roof with roof windows, where the roof has parted or a wall has closed, or that itself stands back behind its overhang)
- Kind: closed-form
- Source: Fable decision 2026-12-15 (Jakub 2026-12-14: every function the app had before the own core); plane geometry, derived in the tests named below; the port on the house of the first oracle of `own_cases.rs` (area 117·√2, `G` 22·√3, `c` 32, and `T` 40 where the rule gives 76)
- Oracle: `crates/tectora-roof/tests/closed_forms.rs::a_wall_that_leans_outward_carries_the_roof_above_it_back_out`
- Oracle: `crates/tectora-roof/tests/closed_forms.rs::a_gable_that_leans_outward_from_its_eave_line_carries_its_planes_out`
- Oracle: `crates/tectora-core/tests/own_cases.rs::a_dormer_front_that_leans_outward_carries_the_dormer_roof_out`
- Oracle: `crates/tectora-roof/tests/closed_forms.rs::a_lean_from_the_eave_line_is_not_taken_by_the_gable_in_line_with_it`
- Oracle: `crates/tectora-core/tests/own_cases.rs::a_gable_leaning_from_its_eave_line_beside_another_building_is_refused`
- Oracle: `crates/tectora-roof/tests/closed_forms.rs::a_wall_that_leans_outward_is_refused_where_the_sweep_cannot_follow_it`
- Oracle: `crates/tectora-roof/tests/closed_forms.rs::a_lower_roof_with_walls_that_lean_runs_under_the_overhang_of_a_higher_eave`
- Oracle: `crates/tectora-roof/tests/closed_forms.rs::a_leaning_wing_with_a_hip_end_ends_on_the_higher_wall`
- Oracle: `crates/tectora-roof/tests/closed_forms.rs::a_leaning_face_in_the_overhang_of_a_higher_eave_is_refused`
- Oracle: `crates/tectora-roof/tests/invariance.rs::outlines_with_walls_that_lean_outward`
- Oracle: `crates/tectora-roof/src/profile.rs::a_line_that_leans_outward_past_its_start_is_known`
- Oracle: `crates/tectora-core/tests/own_cases.rs::a_wall_leaning_outward_above_a_plane`

### MODEL-024 A wall taken without its overhang is named

Where part or all of the overhang given to a wall has no roof, because the
wall stands above the roof or because the planes beside its own do not reach
over it (`MODEL-017`, `Roof::without_overhang`), the building's result names
the wall, as a notice (`overhang_left_out`): the part without roof is not in
the area, the figures are kept. The text says so and no more: part of the
overhang may be roofed and counted (math review own-core-82, MATH-003). A
dormer's wall is named with its dormer. A wall given no overhang is not
named, and neither is a wall whose own plane the roof does not reach but
whose Front a neighbour's plane roofs round an outside corner (`MODEL-017`):
its overhang is there, at the neighbour's eave and not at its own (the bay
`[3, 5] x [-1, 0]` of the oracle: the wall `x = 5`, eave 4.5, lies under the
front's plane from 3 to 3.5; Fable decision 2026-12-22, OPEN-008). Nor is a
half-hip whose plane the roof does not reach (its height above the walls'
roof): its Front is roofed as a gable's is, by the
faces the walls' roof has on its wall line (`MODEL-017`), so its overhang is
there (decided 2026-12-21, math review own-core-57, MATH-002: the direct
construction named such a half-hip, the sweep did not).

Out of the scope of the definition of `MODEL-017` a wall is named as well
where a piece of its declared overhang straight in front of it has no roof
(decided 2026-12-23, OPEN-008): wider than `DRAWN_EPS` in every direction (a
narrower strip is no roof as drawn), and not at the back of a recess that the
overhangs of its sides close, which has no eave (`MODEL-002`), nor beyond the
eave line of a neighbour round an outside corner wider than a right angle: the
eave outline ends there, and the overhang is whole (`MODEL-017`, Front). So it is
beside a gable: its eave is that of the planes that pass over it, and the plane
round such a corner is the wall's own, which ends in its
verge on the gable's eave line, with a
half-hip in the gable too and whatever the eave at the gable's other end; and
in front of a gable beyond the eave line of the wall round such a corner. (Decided
2026-12-31, ROOF-R1-04: the house `(0,0) (12,0) (10,8) (0,8)` at 40 degrees, eaves
with 0.5 m of overhang between flush gables, has all of its
`99 / cos 40° = 129.235` m² and was told that a part of it was missing.) The commonest
such piece lies beside a bay shallower than the overhangs beside it: the
walls move out together, and the bay's side ends where the overhang beside
it passes the bay's front. Walls in one line with one overhang and one
profile are one wall and are named together.

Named is plan without any roof, wider than `DRAWN_EPS`, and nothing else. In a
house of 10 x 1 m between gables, 30 degrees, 2.5 m of overhang south from an eave
at 3.5 and 1.5 m north from 3.0, the north plane passes the south wall 0.5 m under
the start of that wall's own plane: the roof is the north plane over the house and
its own overhang, 28.867513 m², the `10 x 2.5` m² south of the house are bare and
the south wall is named. Where the plane of the wall across from it roofs a piece
of the overhang, nothing is missing and nothing is said: in the bay of generated roof
2/21/4858, 1 m deep before a house, from the same eaves, the south wall's plane goes
on into the house, the north wall's roofs the 0.27 m² of plan between the ridge
`y = 1.567` and the wall `y = 2`, and all 2.5 m² of the overhang have a roof
(94.477335 m²; decided 2026-12-24, math review own-core-95, MATH-001: for a day
2,905 generated mixed roofs named such a wall, and the text said that area was
missing where none was).

A wall is named there too where its plane is missing over or under another roof
in a declared overhang (decided 2026-12-23, OPEN-008), and for that reason, not as
a wall whose overhang has no roof: nothing is bare there, the area lacks one of
two roofs (`Roof::layer_left_out`). This finding is a warning of its own,
`layer_left_out`, not a notice: the area is known to be too small, so the Results tab
is marked and the roof check does not pass (decided 2026-12-24, math review
own-core-91; until then it was a notice with a code). It is
asked only where the eaves level with planes apart at inside corners or joints in
line are what puts the roof out of the scope (two pitches are in it since
2026-12-24). The
definition is laid outside the walls round the faces the given roof itself has
inside them, and a piece of it counts where the given roof has fewer roofs over
each other, outside the walls or straight in front of one, and where its plane is
a face of the given roof just inside the wall line it hangs from, on some stretch of
that line longer than `DRAWN_EPS` (of a wall's whole run, `MODEL-012`; not point by
point: h/2026/10767 has the wing's plane on the wing's line beside the bay only, and
lacks its overhang in front of the bay): its own wall's,
or that of the wall whose band is carried past its end (math review own-core-88,
MATH-002: until then the definition's own roof was compared, which on these
houses differs inside the walls too, so walls were named for planes the given roof
does not have). Where no roof lies over the place at all, the wall is named as one
whose overhang is not fully roofed (h/2026/4903: `0.05 · 0.585` m² at each end of
a wall set back). The text of the warning says that the area is too small and does not call the
other figures right; how much is missing is not told, and its value stays
the overhang. The figures by hand are the plan of the named wall's strip outside the
walls that lies under or over the other roof's eave outline and has one roof. On
h/2026/18077 the strip of a low house's wall is 1 m wide; `0.55 · 2.6 = 1.43` m² of it
lie in the slot beside the bay and `1 · 1` round the bay's corner, 2.43, and the sweep
has only the bay's roof there. On h/2026/10148 it is `0.1 · 0.85 = 0.085` m². What the
core itself finds missing only decides whether a wall is named and can be less (1.9625
on 18077), for it lays the definition round the inside as given. The roof
itself stays the sweep's.

The value stays the overhang
the wall was given, not the bare plan. The notice is in
`calc`'s answer and in the app in cs, sk, en and de.
Open: that a dormer's wall is named has no oracle (no dormer whose wall is taken without its overhang has been
found; the wording is tested on a warning made by hand); and the walls are named from each building's roof
alone, before the buildings are joined.

- Status: enforced
- Kind: decision
- Source: owner decision 2026-12-17 (notice for a left-out overhang); `MODEL-017`
- Oracle: `crates/tectora-core/tests/own_cases.rs::a_wall_taken_without_its_overhang_is_named`
- Oracle: `crates/tectora-core/src/own/tests.rs::left_out_names_every_wall_of_the_group_of_a_lead`
- Oracle: `crates/tectora-roof/tests/outside.rs::a_half_hip_above_the_roof_from_the_definition_keeps_its_overhang`
- Oracle: `crates/tectora-roof/tests/outside.rs::a_wall_with_a_bare_piece_of_overhang_out_of_the_scope_is_named_in_every_pose`
- Oracle: `crates/tectora-roof/tests/outside.rs::a_wall_whose_overhang_is_missing_under_a_higher_one_is_named_in_every_pose`
- Oracle: `crates/tectora-roof/tests/outside.rs::a_wall_is_named_for_what_hangs_from_the_given_roof_in_every_pose`
- Oracle: `crates/tectora-roof/tests/outside.rs::a_wall_with_a_bare_strip_is_not_named_for_a_second_roof_in_every_pose`
- Oracle: `crates/tectora-core/tests/own_cases.rs::a_wall_missing_under_another_roof_is_named_by_that_reason`
- Oracle: `crates/tectora-mcp/src/tests/present.rs::a_wall_missing_under_another_roof_is_told_as_area_that_is_missing`
- Oracle: `crates/tectora-roof/tests/outside.rs::an_overhang_that_ends_on_a_neighbours_level_eave_line_is_whole`
- Oracle: `crates/tectora-core/tests/roof_layers.rs::a_gable_that_cuts_an_overhang_at_an_oblique_corner_leaves_nothing_out`
- Oracle: `crates/tectora-roof/tests/overhangs.rs::an_overhang_is_named_where_it_is_bare_and_not_where_the_wall_across_roofs_it`
- Oracle: `crates/tectora-roof/tests/outside.rs::every_built_roof_covers_each_declared_overhang_or_names_the_wall`

### MODEL-025 A face is reported once, with the outline it has without objects

In the result every consumer reads (`RoofGeometry`: 3D view, plan labels,
breakdown rows, list export, MCP face indices, the checks of `GEO-010`) a
face of the own core is what the port reports as one: one `RoofFace` per
connected piece of a plane (`MODEL-011`), whatever pieces the join
(`MODEL-018`) cut it into; a piece of a plane with a hole in it (another
building standing through it) stays in its pieces. A face is reported under the
wall it rises from: where walls in line share one plane, under the first
of them that lies under its lowest edge (two faces of a front parted by a
notch are each its own wall's). Its outline is the one
it has in the joined roof without chimneys, openings, roof windows and
dormers; what those take of it is deducted on it (`MODEL-019`,
`MODEL-020`), so its area and its deduction together are its outline's
area, as with the port (`GEO-004`). A dormer's plan on the roof, what it
takes away of the buildings' roof, is its footprint on the building it
stands on. A gable, a dormer's too, stands up to the edges its building's
faces have over it in the joined roof (none where its building's roof is
hidden there). Two buildings are joined where the join takes away of one's
roof what lies over the other's eave outline.

So is a line: in the result a roof line is whole. Pieces of one code in
one part that lie on one straight line in space (within `PIECE_EPS` of
the longer one's line) and share an end (within `PIECE_EPS`), the one
going on from the other's end, or overlap, the one going on past the
other's end, are one line (a piece lying wholly over another is not a
piece of it; review own-core-45 MATH-002: in the harness job 12886, mirrored,
`seen` hid a dormer's cheek eave from 0.53 mm later than as drawn, where the
face beside it is a sliver narrower than `BESIDE_EPS` and its middle is
asked at another point by pose, so the eave piece of the dormer beside it,
3.5 mm on the same line, overlapped it; the two stayed two lines and the
short one went as a stub, 2.97 mm of eave by pose);
a piece shorter than that lies on every line through its end, so it
joins one line and never two that meet at an angle (pieces are one only
where the longest of each lie on one line). `PIECE_EPS` (10 µm) is the one
nearness of the pieces of one line wherever they are put together: here,
in taking a line whole to compare it with the lines beside it
(`MODEL-018`) and in naming a line level or not as a whole (there two
pieces are one where they touch within `PIECE_EPS` and lie on one line to
rounding, `4·POINT_EPS`, since a piece a few micrometres off another's line
in height is not level with it). The join cuts the faces
in an order that depends on the pose, and the ends it leaves differ by up
to a few micrometres (0.104 µm left a valley piece a gutter in one pose,
1.26 µm left an eave two lines; review own-core-43 MATH-003 and
MATH-007); ten micrometres is a five-hundredth of `DRAWN_EPS`, so no two
lines drawn apart become one. The line runs from the one's far end to the
other's, measured along its longest piece (a piece under a micrometre long
and square to the line points nowhere in particular; MATH-005), wherever
the join parted them (where other lines meet it, where the
faces beside it change), so a count of lines (`valley_count`,
`hip_count`) counts straight lines and no length changes. Where the
faces beside its pieces differ the line is still one; the faces it names
(line details) are those at its middle (`lineinfo`, `quantities::bounds`),
while the lengths per covering follow it stretch by stretch (`PROD-007`).
Before (an end-to-end check of the own core's figures, 2026-12-19) a valley
of two joined buildings came in three pieces and counted three.

A whole line no longer than `DRAWN_EPS` (with `SURFACE_EPS`, 5.001 mm) is
no line of the roof, in every result of the own core, joined or not:
shorter than is drawn, it is what a cut leaves at the end of a line that
went, and it is there in one pose and not in another (review own-core-44
GAP-MATH-004, decided). So too of a single building without objects
(review own-core-45, decided): a hip roof 10.004 x 10 m at 45 degrees has
four hips and no ridge of 4 mm, as with a chimney on it; at 10.005 m
(exactly the tolerance) none either, at 10.0050011 m a ridge of
5.0011 mm and at 10.0099 m one of 9.9 mm. Of the jobs of the
own-core harness: a front abutment 1.3 mm long where a verge and a valley
meet (seed 58739), which some poses booked and others not. The gutter
5.33 mm long where the cheek eaves of two shed dormers pass each other
by a millimetre under their common front plane (seed 64182) is longer
than that and is no stub: each cheek's overhang lies there under the
other dormer's front plane, and by the rule of two dormers' overhangs
(`MODEL-018`) it is not built in any pose (review own-core-45 CODE-001:
mirrored and turned it was still booked).

- Status: enforced
- Kind: decision
- Source: plan `own-core-switch` gaps 1 to 4 (2026-12-17); the port's result as the consumers read it (`result.rs`)
- Oracle: `crates/tectora-core/tests/own_cases.rs::a_plane_with_objects_on_it_is_one_face_with_its_whole_outline`
- Oracle: `crates/tectora-core/tests/own_cases.rs::a_plane_of_a_joined_roof_is_one_face`
- Oracle: `crates/tectora-core/tests/own_joined.rs::a_plane_two_walls_in_line_share_names_each_face_by_its_own_wall`
- Oracle: `crates/tectora-core/tests/own_cases.rs::the_gables_of_a_joined_roof_stand_and_its_joins_are_named`
- Oracle: `crates/tectora-core/tests/own_cases.rs::a_dormer_leaves_its_footprint_on_its_host`
- Oracle: `crates/tectora-core/tests/own_pipeline.rs::an_own_roof_with_objects_carries_no_warning`
- Oracle: `crates/tectora-core/tests/own_joined.rs::a_roof_line_is_whole_in_the_result_in_every_pose`
- Oracle: `crates/tectora-core/tests/properties.rs::no_line_of_a_roof_is_given_in_pieces`
- Oracle: `crates/tectora-core/src/own/tests.rs::pieces_of_a_line_a_micrometre_apart_are_one_line`
- Oracle: `crates/tectora-core/src/own/tests.rs::a_piece_shorter_than_a_micrometre_joins_no_two_lines_at_an_angle`
- Oracle: `crates/tectora-core/src/own/tests.rs::a_line_is_measured_along_its_longest_piece`
- Oracle: `crates/tectora-core/src/own/tests.rs::pieces_of_a_line_micrometres_apart_are_one_line`
- Oracle: `crates/tectora-core/tests/own_joined.rs::valleys_meeting_at_a_dormer_top_are_valleys_in_every_pose`
- Oracle: `crates/tectora-core/src/own/tests.rs::a_piece_lying_over_another_is_not_joined_to_it`
- Oracle: `crates/tectora-roof/src/join/tests.rs::pieces_of_a_valley_a_fraction_of_a_micrometre_apart_are_one_valley`
- Oracle: `crates/tectora-core/tests/own_joined.rs::a_line_no_longer_than_drawn_is_no_line_in_every_pose`
- Oracle: `crates/tectora-core/src/own/tests.rs::a_piece_overlapping_another_past_its_end_is_one_line_with_it`
- Oracle: `crates/tectora-core/tests/own_cases.rs::a_line_no_longer_than_drawn_is_no_line_of_a_plain_roof`
- Oracle: `crates/tectora-core/tests/own_joined.rs::pieces_of_a_line_that_overlap_are_one_line_in_every_pose`

### MODEL-026 A rounded drawing stands for walls on common lines

A user draws walls along lines and square to each other, and the corners
come to the kernel rounded. Along the axes of the drawing rounding keeps a
wall line straight; turned by a general angle it does not: the two walls of
a house front beside a wing, meant on one line, lie up to 1.4 mm (drawn to
millimetres) or 1.4 cm (to centimetres) apart and are not parallel. The
kernel tells lines apart at a micrometre and would build a step, a wall
that stands back or a band of overhang (`MODEL-008`, `MODEL-017`) out of
every such difference. So before a roof is calculated the corners go back
onto common lines. This is a rule about the drawing, not about the roof:
everything after it is exact.

- **Frame.** The walls are sorted into frames: two directions square to
  each other, begun by the longest wall not yet in one. A wall that is in
  no frame stays as it is drawn, but for its joints (below), and so does one no longer than rounding
  makes askew (`MM_ALIGNED`, `CM_SPREAD`): it says no direction.
- **How coarse the frame is.** This is read from its walls and never from
  where the drawing lies, so a drawing that is moved, turned, mirrored or
  begun at another corner is straightened alike (`MODEL-012`).
  - *Its grid* is the coarsest of 1 cm, 5, 2.5, 2, 1, 0.5 and 0.1 mm that walls with
    at least half the length of all lie on; one that all but a few corners lie
    on goes before a coarser one with half the walls. A few corners (one for
    every eight walls, at least one) given finer or moved by hand say nothing
    about how the others are drawn; one spoils the two walls it is between,
    also where it leaves one of them farther askew than rounding does (up to
    `CM_SPREAD`). A wall lies on a grid of `g` when it runs whole
    steps of `g` along the drawing's own axes, to `EXACT_EPS`. Only where no
    grid lies along them (the drawing was turned back) is one looked for
    however it is turned, and then only one that all but those few corners
    lie on: half the walls of a drawing lie on some coarser
    grid turned against it by chance. There the dot and the cross product of a wall with
    one of the longest and its square are whole numbers of `g²`, to
    `GRID_EPS` times their length and to no more than `GRID_PART` of `g²`, so
    that a large drawing on no grid is not read as one on 0.1 mm by chance. The
    price: a drawing stored finer than a millimetre and then turned on without
    storing it again may have lost the digits that say its grid, and is one on
    none. Of drawings typed to the millimetre (1,500 of each kind,
    rectangles, L houses and houses of eight walls):

    | grid lost, by the distance from the origin | 0 | 10 km | 100 km |
    | --- | --- | --- | --- |
    | stored to 0.1 mm, sides of 3 to 12 m | 0 | 0 | 29 % |
    | stored to 0.1 mm, 30 to 60 m | 0 | 11 % | 69 % |
    | stored to 0.1 mm, 200 to 600 m | 1.3 % | 69 % | 69 % |
    | stored to 0.5 mm, 200 to 600 m | 0 | 0 | 57 % |
    | stored to 1 mm, 200 to 600 m | 0 | 0 | 0.4 % |

    What that costs is little: the drawing is read as one to a millimetre, and
    where most grids are lost 1 to 5 % of the houses, the more the more of them
    are rectangles, are taken for whole centimetres and have a wall more than
    0.5 mm other than typed, never more than 1.0 mm. None is read as a drawing
    to centimetres, and no step of 7 mm is lost. The editor does not reach it: it
    stores every corner to a millimetre after each turn, and that grid lies
    along the axes. How that grid is turned follows from
    them: as whole complex numbers of its steps the walls are multiples of
    their greatest common divisor. That is not asked of a wall of more than
    `MOST_STEPS` steps (3.3 km on 0.1 mm), whose squares no longer say it: only
    the grid along the axes is looked for there. How far a moved corner is off the grid is
    measured along the grid's own directions, in the drawing's pose or any
    other. The order matters: a millimetre grid holds
    centimetre grids turned against it (by the angles of 3-4-5), and a
    drawing to millimetres may lie on one of those by chance. In a few turns
    the drawing itself lies on both, and turned back by the exact angle
    nothing says which it was drawn on. Of the 899 tenths of a degree of the
    T house of the oracles, drawn to millimetres, all walls lie on a turned
    centimetre grid at 37.1 and 52.9 degrees and on a turned 5 mm grid at 26,
    64 and 72.4, and at 17.6 all corners but one do (the far corner of the
    back wall): turned back it is read as drawn to that grid (a corner
    goes up to 1 cm further, and a step of 1 cm is one line then, and told).
    To centimetres and to 5 mm the walls are whole steps long along the house
    as well at 20.6 and 69.4 degrees (cosine 117/125), which turned back is an
    exact drawing.
  - *Exact*, when at least half of its walls, by their length, lie along one
    direction to `EXACT_EPS` (the others are the walls of an arc, a wall drawn
    askew, a building turned a little) and, on a grid, every wall on it runs
    whole steps along that direction and across it, and no wall off it lies
    beside the direction by as little as rounding puts it there
    (`MM_ALIGNED`), unless the direction is one of the grid's own.
    Rounding brings several walls of a turned building onto one skew
    direction by chance, but not all of them onto whole steps along it. In an
    outline of fewer than `FRAME_WALLS` walls near the frame, which is not
    fitted, `SURFACE_EPS` takes the place of `EXACT_EPS`.
  - Otherwise *rounded*, when at least `FRAME_WALLS` walls with more than
    half the length of all walls lie near it. Its direction is fitted to
    them (least squares). On a grid of 5 mm or 1 cm it is a centimetre
    drawing with that step. Else it is a millimetre drawing, where the walls
    are within `MM_ALIGNED` (`FINE_ALIGNED` on a grid of 2 or 2.5 mm) of the
    direction of the others but for one in
    eight, and one, or on a grid but for half their length: those are drawn
    askew, stay as they are drawn, and say nothing about the others. Where one
    direction holds every wall within `√2·g` across it, it is fitted to all.
    Where none does a corner was moved, and it is fitted to the walls that lie
    along it, begun at the direction (that of one of the longest walls, or of
    all) that explains them best: of the way rounding leaves each wall, `√2·g`,
    what it is askew to that direction takes a part, and the product
    of what is left over the walls is the greatest, `MOVED_LEFT` for one
    farther askew. So a long wall with a corner moved by hand does not turn the
    frame with it. On no
    grid and with more of them it is a centimetre drawing of a step of 1 cm.
    A step of 5 mm comes from a grid of 5 mm alone.
  - Where neither holds nothing says that the walls are meant along each
    other: a general outline is as drawn, but for its joints (below).

  The millimetre class is the floor: a drawing on 0.25 mm, on a micrometre,
  or with the digits single precision leaves lies on no grid of the list, and
  its lines within `DRAWN_EPS` are one line as well. Half a micrometre
  between two walls is nothing a user drew, and everything the kernel tells
  apart: left as they were, such walls were refused with a failure of the
  kernel in 51 of 899 turns, and one roof cut its strips along their own line
  until the memory was full (`INP-004`).
- **One line.** Walls that follow each other in one direction, and then the
  nearest lines of one direction first, are one line while they run nearer
  to each other than `DRAWN_EPS` (`ONE_LINE_STEPS` steps of the grid in a
  centimetre drawing) and all their corners lie within that and the rounding
  (`CM_SPREAD`) of each other. A larger difference is a drawn step and stays. Two walls of
  one building that face each other over a common stretch (a slot, a thin
  piece), or that a wall between them joins (a notch), are never one line,
  and in an exact drawing neither are walls of two buildings that are not
  on one line already.
- **Where the line runs.** At the mean of its corners, as far as that is
  within the rounding's reach of each. In an exact drawing at the middle
  one of its corners, which leaves what is exact where it is, and a single
  wall drawn askew there stays askew.
- **Whole centimetres.** A drawing that was turned and then rounded was
  drawn before it was turned, and what is drawn lies on whole centimetres:
  the editor's grid, a length typed to the centimetre. Rounding takes that
  from it: two lines 8 m apart are drawn a part of a millimetre nearer or
  farther. Turning a drawing and storing it once to a grid of `g` moves each
  corner by at most `g/2` in each of the two directions of the grid and does
  nothing else: the corner stays in the square of half a step round its place. So
  a drawing stored to 1 mm or finer is taken as drawn on whole centimetres
  exactly when there is an outline whose corners lie on whole numbers of
  `MEANT_STEP` (1 cm) from each other along the two directions of its frame and
  that, laid on the stored drawing by a turn and a move, has every stored corner
  in the square of its own: 0.5 mm in x and in y at 1 mm, less on a finer
  grid, and `EXACT_EPS` for the arithmetic. The squares lie along the grid the
  drawing was stored to and turn with it, not with the outline laid on it: the
  two are up to 1e-4 apart, some 40 nm at the edge, and the edge counts. Then
  every corner goes to its whole centimetre, a joint in line (with any wall
  without length stored at it, `MODEL-021`) and the end of an oblique wall too. How many walls the outline has does not matter:
  one of fewer than `FRAME_WALLS` walls, two of them square to each other, has
  a frame when it is such an outline.
  - The directions of the grid are those its corners lie on, read from the
    walls: x and y as stored, and its own where the stored drawing was turned
    after that by an exact angle (`MODEL-012`). The step `g` that way is that of
    the coarsest grid along it that the walls lie on, a millimetre at the most:
    a drawing stored to 1 mm and turned on by the angle of 3-4-5 lies on 0.1 mm
    along the axes and still on 1 mm along its own direction, and one stored to
    0.2 mm lies on that, though its grid of the list is 0.1 mm. Where the walls lie on
    grids of several directions one of them is enough. Where they lie on none (a corner
    given finer) the directions are not known, and half a diagonal, `g·√2/2`,
    along each direction of the frame holds for all of them. That square is up to
    twice as large, so more is taken for whole centimetres by chance: 5 % of
    random rectangles typed to the millimetre, turned, stored and then given
    some hundredths of a millimetre at every corner, of any size between 2 and
    60 m, where on a grid it is 1.6 %.
  - Where a frame of `FRAME_WALLS` walls or more has corners that lie on no
    whole centimetre along their line (a joint typed 4.375 m, the end of a
    wall drawn at an angle, an arc), the others say it: under one turn and
    move every corner where two of its lines meet, two of them at the least,
    lies in the square of its whole centimetre, and the same square round
    every other corner that is on a line reaches that line. The lines go to
    whole centimetres then, and a corner along its line where it lies in the
    square of one; else it stays where it is drawn along its line. (A step of
    8 mm beside a wall drawn askew comes out as 1 cm in none of 2,697 turns.)
  - A corner that goes to no whole centimetre and stands on another wall of its
    outline, within `MM_ALIGNED` of that wall's line and between its ends,
    is on that line, as far along it as drawn (the tip of a notch between two
    walls at an angle, on the wall behind it). Storing leaves it on the wall or
    up to a millimetre before or behind it, by the turn, and the building
    touches itself there or does not (`MODEL-002`). A tip drawn 0.4 mm
    before the wall is on it in all 360 turns looked at; without this it had a
    roof with a slit under a millimetre wide in 68 of them. Storing hides a
    limit as it hides every step: a tip 0.8 mm before the wall is on it in 352
    turns, one 1.5 mm in 188, one 2.5 mm in none.
  - Two lines that are kept apart never go to one whole number: a drawing
    with such a pair (a slot 2 mm wide) is drawn finer, and its lines stay.
  - A drawing rounded to more than a millimetre is not asked: it is put on
    common lines and no more. One whose corners lie in the squares of a
    centimetre outline is one stored to the millimetre, whatever coarser grid
    they happen to lie on too. An exact frame all of whose walls run exactly
    along it (to `SURFACE_EPS`) stays as it is stored.
  - An exact frame on a grid with a wall a step aside is asked too: turned
    by a hair (a few hundredths of a degree) and stored, most walls of a house
    run along the axes and some a step aside. So is one of several outlines
    that lies exactly along a direction which is none of the grid's own: each
    was rounded exactly square, and they lie a part of a step off each other
    (C49 at 0.027 degrees, 0.5 mm). What is on no whole centimetres stays as
    drawn, a single wall askew with it. Its cost: a house on whole
    centimetres, drawn along the axes with one corner aside, may be taken for a
    turned one, and what it is aside goes. Of 20,000 random houses each,
    those taken for one:

    | one corner aside | rectangle | four sides in five walls | L | T | U |
    | --- | --- | --- | --- | --- | --- |
    | whole centimetres, 1 mm in x | 100 % | 80 % | 100 % | 100 % | 100 % |
    | whole centimetres, 1 mm in x and in y | 100 % | 100 % | 100 % | 100 % | 100 % |
    | whole centimetres, 2 mm in x | 0 | 0 | 0 | 0 | 0 |
    | typed to the millimetre, 1 mm in x | 5.8 % | 5.0 % | 0.3 % | 0.05 % | 0.08 % |
    | typed to the millimetre, 1 mm in x and in y | 3.7 % | 4.6 % | 0.2 % | 0.06 % | 0.03 % |

    A millimetre in x, in y or in both is on the edge of the squares, which
    count with their edge: such a drawing is stored where corners lie half a
    step off the grid. (The 80 %: a joint in line moved along its own wall
    leaves every wall exactly along the frame, and the drawing stays.) No wall
    changes by more than 1.0 mm and no corner moves by more than 1.4 mm. A house without a corner aside stays.
    Before 2026-12-29 201 of 6,528 fixtures turned by thousandths of a degree
    had another roof (C46 at 0.018 degrees: 9.47 m of valley, code `K`, as `S`,
    without a notice).
  - All this is read from the corners relative to each other and never from
    where the drawing lies (`MODEL-012`).

  What it gives back is every distance of the drawing to the last digit,
  and with it what the kernel tells at a micrometre: a joint of a gable
  under the ridge, a wall under a ridge, a wall on another roof's verge
  line, two points at one depth. Before 2026-12-29 the fixtures C43, C63,
  C66 and C72, turned by every tenth of a degree and stored to the
  millimetre, had other codes in 1,503 of 3,596 turns (C43 at 65 degrees:
  10.5 m of ridge as shed top and abutment; C72 at 80 degrees: 337.75 for
  335.44 m2; review 2026-12-27, HUNT-001, HUNT-002).

  It does not give back a distance that was not whole centimetres (a wall
  typed 8.123 m). A millimetre lattice is not looked for: a line fitted to
  corners rounded to a millimetre is up to 0.98 mm off (61,132 turns of the
  fixtures), and half a step would be 0.5 mm; tried, it left 191 of the 1,503.
  Nor is one told that lies in the squares of a centimetre outline by chance: of
  40,000 random houses of each shape with every length typed to the
  millimetre and not all on whole centimetres, turned by any angle about any
  point and stored to the millimetre, 1.6 % of the rectangles, 1.3 % of the
  four sides in five walls, 10 of the L houses, none of the T houses and 1 of
  the U houses. Such a wall comes out 2.0 mm longer or shorter than typed at
  the most: each of its ends as typed and on its whole centimetre lie in one
  square, so up to a step from each other in x and in y, the two together
  `2√2` steps along the wall, 2.8 mm, and both lengths are whole millimetres.
- **Joints in a straight wall.** Three corners drawn on one line and stored to
  the millimetre are each moved by up to `r = g·√2/2`, so the middle one comes to
  lie up to `2r = √2` mm beside the line through the two others, and no farther.
  So a corner that is no farther than that (`JOINT_REACH`) from the line through
  its two neighbours, between them, is a joint in a straight wall, in every pose:
  its two walls are one line, whatever the number of walls in a frame and however
  the two are defined (overhang, pitch, gable, `roof_continues`). It goes square
  onto the line between the ends of the straight wall, where the frames have put
  these; the ends and every other corner stay. This is what holds a joint in line
  in an outline without right angles and in a wall drawn at an angle to a frame,
  which no frame says.
  - Of corners that follow each other, each a joint by itself, all are joints
    that are that near the line between the corners at the two ends of them. Else
    the one farthest off it is a corner, and the same is asked on either side of
    it. A ring with no two corners that are none, and an outline that would be
    left with fewer than three, stays as drawn.
  - What is drawn at the joint goes with it: a wall without length, the corner of
    the building beside it. Where straight walls of two buildings cross at one
    joint it is that of the longer; where another building has a corner of a wall
    there that shares its line with others in a rounded frame, the joint stays
    with that.
  - Its cost: a kink that small cannot be drawn on purpose in a job stored to the
    millimetre, also in one on whole centimetres along the axes, where nothing
    was rounded (49 of 40,000 random free outlines of 3 to 9 corners on
    centimetres have one). Storing hides this limit as it hides every step: a
    corner drawn 2 mm beside the line is one as drawn, and a joint in 3.5 % of
    the turns once it is stored turned; 5 mm and 1 cm are a corner in every turn.
    (An arc of the editor turns by 2 degrees at each corner at the least, with
    walls of 0.15 m or more: 2.6 mm.)
  - Before 2026-12-31 18 of 24 random outlines without right angles with a joint
    in one wall gained 3.9 to 6.5 m of hip and ridge when they were turned
    (WALLS-03).
  - Open: a drawing turned and stored again moves its corners again, and a joint
    may come to lie farther off than `JOINT_REACH`: in 0.2 % of the drawings
    after two turns, 1.3 % after three, 11 % after seven (40,000 each). Two
    straight walls that cross at one joint and do not end at the same corners
    cannot both be straight while their ends stay.
- **Buildings turned one after the other.** Two buildings turned each about
  its own centre, and one of them moved back to the other, are stored each on
  its own: each lies in the squares of its whole centimetres, and one lattice
  for both lies up to a step `g` off in each direction of the grid. So where
  buildings of one frame have no common place in the squares, each must have
  its own as above; then the whole centimetres of two are one lattice when
  one turn and move has every corner of both within one step in each direction,
  the square of two storings (which has to reach the line of a joint), and a third joins when
  it does so with one of them. All of them go onto that lattice; where one has
  no place of its own or joins none, all stay as they were. Without it C63 (a
  box that ends under the ridge) had 2.00 m of shed top in 137 of 899 turns
  and C66 (a box to the verge line) 1.96 m of verge more in 17.

  In a chain each link allows as much again: two buildings of a pair come to
  lie up to `2g` in each direction (2.8 mm at 1 mm) other beside each other
  than they were stored, and two that are `k` links apart up to `k` times
  that. No corner is moved by more than `CM_SHIFT`: a line that would
  take one farther is given up (below, corners).

  So a step drawn between two buildings on whole centimetres goes away
  once both are turned and stored: one of up to 1 mm in every turn, one of up
  to 2.8 mm in some (a wing 1.4 mm off along the house in 779 of 899 turns,
  2.0 mm in 185, 2.8 mm in one, 3 mm in none). Along the axes, as drawn, it
  stays.

  Two buildings typed to the millimetre are taken for ones on whole
  centimetres in about 0.03 % of the turns (40,000 random pairs of a house and
  a wing at its wall, turned one by one: 8; turned together: 13; two apart,
  turned together: 13), less than one house alone, since each has to lie there
  by chance. No corner moved by more than 1.7 mm from where it was stored, and no
  distance between the two came out more than 2.3 mm other than typed.
- **A direction that is said.** A wall without length stored in a building
  says its direction (`MODEL-021`), and the editor turns it exactly, while
  the frame is fitted to rounded walls and is turned from it by up to
  `e = 2r · Σl / Σl²` (`MODEL-012`; `l` the lengths of the walls of the
  frame, `r` what rounding to its step moves a corner by). A said direction
  within `e` of one of the four directions of the frame of the wall with a
  length before it (after it, where that one is in no frame) is that
  direction. One farther off is as it is said.
- **Corners.** Each corner goes to where the lines of its two walls meet.
  Where a corner would move by more than `CM_SHIFT` or a wall lose half its
  length, the line there that the fewest walls share is not what is drawn:
  its wall there stays as drawn and the rest goes onto its lines. Nothing
  moves where no corner would move by more than `EXACT_EPS` and no joint (above)
  has its two walls turned from each other to the kernel (`PARALLEL_EPS`): over a
  wall of 0.4 m a nanometre across is such a turn, and a step between two
  overhangs there would be lost. A dormer that names its wall by the wall's corners
  follows them. The calculation does this once, before anything else looks
  at the walls, in one place (`tectora_core::own::straighten`). What has been
  straightened is an exact drawing and is not straightened again. The step a
  building was found to be drawn to goes with it, for what still depends on
  it (`MODEL-027`).
- **Its cost.** Every step is metered in the work bound of the calculation
  (`INP-004`): about 3,500 steps for a house of 8 walls turned and rounded
  (less than 7,000, or than 12,000 where a wall drawn at an angle ends on its
  lines), 2.5 million for a comb of 2,000 walls, and no more than eight for each pair
  of walls where no two run alike (32 million for a ring of 2,000).
  - `m` buildings of `n` walls in all, turned by a general angle one after the
    other and stored, take no more than `7,000 m + 8 · n(n - 1)/2`: 17.4 million
    for the most a job may have, 200 buildings and 2,000 walls. (The most in
    6,993 arrangements was 30 % of it; 200 houses of four walls on two lattices
    take 0.7 million.)
  - The pairs of walls are those of the lines, which are put together before the
    whole centimetres are asked for. Those are asked for one direction of the grid
    after the other until one fits, and each direction takes: all corners
    together, each building alone, and each two buildings once at the most, no
    pair of walls. That is up to 0.7 million a direction for 200 T houses. The
    most directions met are 27 (every wall a multiple of 2.21 m, turned
    exactly onto the grid), and all of them together took 18.3 million.
  - Many equal walls on one line, or a few nanometres beside it, are asked again
    each time two of them are put together. What was asked of the lines before
    those is kept, and the lines may be put together twice, the first time for
    the question whether the drawing was turned by a hair. No formula is given
    for it. Rows of equal combs beside each other are the dearest found: of
    1,008 rows with a corner a millimetre aside (4 to 100 combs, 2,000 walls at
    the most, none with more than the 500 a building may have) the dearest took
    128 million steps to straighten, half of the work bound. Before 2026-12-29
    92 of them were past it.
  - The whole calculation of such rows, in million steps of the 250 there are,
    and in brackets before 2026-12-29 (over 250 there was no roof). The teeth are
    1 m wide and 0.57 m deep, the combs 3 m; with corners aside it
    is the dearest of four drawings:

    | combs | along the axes | corners 1 mm aside | turned by exactly 3-4-5 | turned, corners aside |
    | --- | --- | --- | --- | --- |
    | 3 of 500 | 27 (130) | 35 (130) | 34 (135) | 36 (226) |
    | 4 of 500 | 37 (281) | 55 (282) | 47 (288) | 52 (514) |
    | 5 of 400 | 31 (275) | 46 (275) | 39 (280) | 43 (506) |
    | 8 of 248 | 21 (257) | 33 (258) | 28 (261) | 30 (477) |
    | 10 of 200 | 19 (258) | 28 (260) | 25 (261) | 26 (485) |
    | 20 of 100 | 12 (244) | 19 (248) | 17 (246) | 16 (457) |
    | 18 of 100 | 11 (180) | 16 (182) | 15 (181) | 14 (332) |
    | 9 of 200 | 17 (191) | 23 (192) | 22 (194) | 22 (355) |

    The roof itself is not cheaper: with teeth of 2 or 3 m, or combs 8 m deep,
    many rows of 2,000 walls are too complex still: 106 of 280 random ones,
    138 before, and none that had a roof then. Straightening took no more than
    94 million of it in any.

    A corner aside by micrometres is dearer than one by a millimetre. Of
    the rows the review of 2026-12-30 tried, the dearest for the whole
    calculation is 8 combs of 248 walls with the first corner of every one 2
    micrometres aside in y: 95,048,402 steps, 38 % of the bound (33 million with
    corners 1 mm aside). The test holds it to 130 million.

**What a rounded drawing does not say is said.** Rounding to a grid `g`
moves a corner up to `r = g·√2/2` across a line, so the corners of one line
are spread up to `√2·g` across it, and two runs of it are drawn up to that far
apart. Of a step of `2g` as little as `(2 - √2)·g` may be left. Between the two
(5.9 and 14.1 mm for centimetres) no threshold tells them apart. Theirs is the
middle, one step, moved a tenth (`FITTED_STEPS`) to the side of one line,
which nearly every drawing means. A step under `2g` is no more than rounding
makes and is not told from one line: at centimetres a step of 1 cm is taken
for one line in 62 of 100 turns and for a step in 38, one of 1.5 cm for one
line in 14, and half of those turns say nothing. Along the drawing's axes (an
exact frame) a 1 cm step is a step. In a millimetre drawing the threshold is
`DRAWN_EPS`, and what is within `√2·g` of it is not told apart. (Two eaves
near one height have the same notice with a `code`: `MODEL-017`.)

So a roof whose walls may be meant otherwise has the notice `WallsNearLine`,
one for each such pair, naming the two walls, its value how far apart they
are drawn. A pair is asked where its two runs do not face each other and no
wall runs from one to the other, in a rounded frame, and in an exact one on a
grid with a wall askew by no more than rounding makes it (`√2·g`): turned by a
few hundredths of a degree most walls of a house stay along the axes and one
or two go a step aside. Its other reading is, in a centimetre drawing, a step
of `2g` for what is taken for one line and one line for what is kept apart; in
a millimetre drawing `DRAWN_EPS` apart, on the other side of the threshold. The
two readings are weighed:

- The direction of the frame is known only from its rounded walls: over all
  directions in which every line's corners lie within `√2·g` across it (and,
  where a corner does not lie on the grid, the distance it is off it; the
  farthest, where the others lie on it turned one way as well as another). A
  turn of a milliradian moves two walls 10 m apart by a whole centimetre, so
  the two readings are weighed in all of them (64 over their range).
- In one direction a line whose corners are spread by `s` across it may run
  anywhere over `√2·g - s`, and `LEAST_LEFT` of it at the least. The product
  of that over all runs is how well the direction explains the drawing, and
  with the runs at the distance of a reading in one, how well that reading
  does. Of a centimetre line all its runs are weighed so, those on the two
  sides of the widest gap between them as the two sides of the step (of gaps
  as wide as each other any may be it); else the outermost two.
- The pair may be meant otherwise when the sum over the directions is for the
  other reading more than `UNCLEAR` times that for the one taken.

That is a balance, not a proof: the odds from which it is said are a decision
(`MODEL-013`, `UNCLEAR`). A lower limit says it of more houses drawn on one
line, a higher one leaves steps lost without a word.

How often it is said and what it reaches, measured in 200,000 turns of each
of two houses with one front beside a wing (15 by 5 m, all lengths whole half
metres; 13.5 by 6.4 m, no round length), on centimetres and on 5 mm:

| drawn | taken otherwise | of those without the notice | said in all |
| --- | --- | --- | --- |
| one line, 1 cm | 93 and 233 | 46 and 51 | 8.2 and 5.6 % |
| one line, 5 mm | 56 and 127 | 0 and 13 | 8.8 and 5.4 % |
| step of 2 cm, 1 cm | 1,674 and 783 | 0 and 0 | 4.8 and 2.7 % |
| step of 1 cm, 5 mm | 2,517 and 1,251 | 11 and 0 | 5.1 and 2.8 % |

The 11 are turns of 89.98 degrees, where rounding leaves the front with a step
of 5 mm drawn exactly along the axes, and it is built so. In 60,000 random
houses of 8 to 20 walls with several fronts, at centimetres: 70 of 93,920
pairs of one line were kept apart, none of them without a notice; 66 of
145,720 steps of 2 cm were not built as such, one of them without (it is
drawn 9 mm deep and built so), and 6.0 % of the houses have the notice (5.9 %
at 5 mm, 0.9 % at 1 mm). So no step of two steps of the grid is made one line
without a word. The fronts of one line that are kept apart without one are
those of a house turned by less than 0.04 degrees: its corners lie along the
axes, the front with a step of a centimetre in it, and that is an exact
drawing of such a step.

The share depends on the grid and on the house (90,000 turns of each, drawn on
one line; the third house is 20 by 5 m with two wings, three fronts). A front
with a short piece has the notice more often: a run of 2.5 m says little of
its direction. The two-wing house with a step of two or three steps of the
grid in one of its fronts has it in 21 to 23 % of its turns, all of them built
right:

| grid | 15 by 5 m | 13.5 by 6.4 m | two wings |
| --- | --- | --- | --- |
| 1 cm | 8.2 % | 5.6 % | 9.1 % |
| 5 mm | 8.8 % | 5.5 % | 9.0 % |
| 2.5 mm | 6.4 % | 2.8 % | 15.6 % |
| 2 mm | 0.1 % | 0.0 % | 1.0 % |
| 1 mm | 0.0 % | 0.0 % | 0.0 % |

At 2.5 mm the spread of a line, 3.5 mm, comes within reach of the threshold
`DRAWN_EPS`, so a drawing on that grid is said to be unclear more often; a step
of 5 mm there lies on the threshold itself and is one line in half of the
turns, told in all but 2, 4 and 0 of 90,000. On both grids a step of three steps of
the grid (7.5 and 6 mm) is never one line without a word. Read on a grid it is
not drawn on (0.5 and 1 mm), 24,412 of the 5 mm steps were lost in silence.

A corner moved by hand in a millimetre plan spoils its own two walls and no
others: with a step of 6 mm in the front of the T house and one end of its
15 m back wall 5 mm across it, the step is one line in 87 and 85 of 899 turns
(one end, the other), 4 and 5 of them without a word. There the askew wall
lies as near the direction of the others as rounding might have put it, and a
turn of 0.2 mrad is 2 mm over the front. With one corner 5 mm
off its grid of centimetres 22 and 28 % of the turns have the notice (one
wing, two).

The port had the same rule for its input (`straighten.rs`, corners
moved by at most 1 cm).

Buildings are put on common lines together where their roofs can meet: where
they stand no farther apart than their overhangs reach at a corner, `√2` times the
two together, and `TOGETHER`. The fronts of a house and of the garage beside it are
one plane where the overhangs lie over each other, and rounded apart they
would be counted twice there (nonsense-102b, MATH-001). What stands farther
apart is drawn apart.

Corners drawn at one point stay at one, of two buildings and of one (an
outline that touches itself does so in every pose, and is refused in every
pose, MATH-002 there): all go where the one
with the most straightened walls to it goes, of several such to the middle
between them. Until 2026-12-27 a turned pair of buildings that share a corner
could come apart there by a part of a millimetre, and had another roof than as
drawn (R3-WALL-04).

Two walls in one line are not two walls that cross: a corner within
`POINT_EPS` of another wall's line lies on neither side of it.

- Status: enforced
- Kind: decision
- Source: owner decision 2026-11-15 (a drawing rounded to centimetres is straightened, corners moved by at most 1 cm); closed form of the rounding (`r = g·√2/2`); orchestrator order 2026-12-22 (turned houses, general rule instead of tolerances per roof); review 2026-12-27 (HUNT-001, HUNT-002); measured 2026-12-29, 61,132 turns of the fixtures; orchestrator decision 2026-12-29 (whole centimetres, a direction that is said); orchestrator decision 2026-12-31 (joints in a straight wall, WALLS-03)
- Oracle: `crates/tectora-roof/tests/drawn.rs::a_turned_drawing_on_whole_centimetres_gets_its_distances_back`
- Oracle: `crates/tectora-roof/tests/joints.rs::a_joint_goes_back_onto_its_wall_where_no_frame_says_so`
- Oracle: `crates/tectora-roof/tests/joints.rs::a_corner_farther_off_than_rounding_puts_a_joint_stays`
- Oracle: `crates/tectora-roof/tests/joints.rs::a_bow_keeps_its_shape_and_a_ring_and_a_sliver_stay`
- Oracle: `crates/tectora-roof/tests/joints.rs::a_joint_in_a_wall_at_an_angle_to_the_frame_is_one`
- Oracle: `crates/tectora-roof/tests/joints.rs::what_is_drawn_at_a_joint_goes_with_it`
- Oracle: `crates/tectora-roof/tests/joints.rs::a_free_outline_with_a_joint_has_the_roof_it_has_without`
- Oracle: `crates/tectora-roof/tests/joints.rs::the_walls_beside_a_joint_are_parallel_however_finely_it_is_stored`
- Oracle: `crates/tectora-core/tests/joints_in_line.rs::a_joint_a_nanometre_off_a_short_wall_keeps_the_step_between_two_overhangs`
- Oracle: `crates/tectora-core/tests/joints_in_line.rs::a_garage_at_the_joint_leaves_it_in_line_in_every_pose`
- Oracle: `crates/tectora-core/tests/joints_in_line.rs::a_corner_drawn_beside_the_line_stays_a_corner`
- Oracle: `crates/tectora-roof/tests/drawn.rs::a_joint_in_line_goes_to_its_whole_centimetre`
- Oracle: `crates/tectora-roof/tests/drawn.rs::a_joint_off_the_whole_centimetres_stays_where_it_is_drawn_along_its_line`
- Oracle: `crates/tectora-roof/tests/drawn.rs::two_outlines_turned_together_keep_the_distance_between_their_lines`
- Oracle: `crates/tectora-roof/tests/drawn.rs::a_drawing_typed_to_millimetres_keeps_its_lines`
- Oracle: `crates/tectora-roof/tests/drawn.rs::a_drawing_rounded_to_centimetres_is_straightened_as_before`
- Oracle: `crates/tectora-core/tests/turned_fixtures.rs::a_gable_joint_under_the_ridge_turned_keeps_ridge_and_shed_top`
- Oracle: `crates/tectora-core/tests/turned_fixtures.rs::two_points_at_one_depth_turned_keep_one_plane`
- Oracle: `crates/tectora-core/tests/turned_fixtures.rs::a_box_to_the_ridge_turned_has_no_shed_top`
- Oracle: `crates/tectora-core/tests/turned_fixtures.rs::a_box_to_the_gable_edge_turned_has_one_verge`
- Oracle: `crates/tectora-core/tests/turned_fixtures.rs::a_direction_said_along_the_frame_is_the_frames`
- Oracle: `crates/tectora-core/tests/turned_fixtures.rs::a_direction_said_a_degree_off_stays_as_said`
- Oracle: `crates/tectora-core/tests/turned_cases.rs::a_gable_split_under_the_ridge_turned_and_rounded_keeps_its_lines`
- Oracle: `crates/tectora-core/tests/turned_alike.rs::a_courtyard_that_touches_its_slit_has_no_roof_in_any_pose`
- Oracle: `crates/tectora-roof/tests/drawn.rs::a_turned_and_rounded_outline_goes_back_onto_its_lines`
- Oracle: `crates/tectora-core/tests/turned_alike.rs::two_buildings_that_share_a_corner_share_it_in_every_pose`
- Oracle: `crates/tectora-roof/tests/drawn.rs::an_outline_drawn_exactly_is_left_alone`
- Oracle: `crates/tectora-roof/tests/drawn.rs::a_general_outline_is_left_alone`
- Oracle: `crates/tectora-roof/tests/drawn.rs::a_corner_two_millimetres_out_goes_in_line_and_a_centimetre_step_stays`
- Oracle: `crates/tectora-roof/tests/drawn.rs::two_exact_buildings_a_millimetre_apart_stay_apart`
- Oracle: `crates/tectora-roof/tests/drawn.rs::the_two_sides_of_a_thin_piece_stay_two_lines`
- Oracle: `crates/tectora-roof/tests/drawn.rs::walls_in_one_line_do_not_cross_by_their_last_digit`
- Oracle: `crates/tectora-roof/tests/drawn.rs::a_rounded_outline_is_straightened_alike_wherever_it_lies`
- Oracle: `crates/tectora-roof/tests/drawn.rs::one_wall_askew_does_not_flatten_the_steps_of_the_others`
- Oracle: `crates/tectora-roof/tests/drawn.rs::the_walls_of_an_arc_stay_as_they_are_drawn`
- Oracle: `crates/tectora-roof/tests/drawn.rs::a_straightened_outline_is_not_straightened_again`
- Oracle: `crates/tectora-roof/tests/drawn.rs::a_shallow_notch_does_not_stop_the_other_walls`
- Oracle: `crates/tectora-roof/tests/drawn.rs::an_outline_of_nonsense_is_left_alone`
- Oracle: `crates/tectora-roof/tests/drawn.rs::a_front_that_may_be_one_line_or_a_step_is_told`
- Oracle: `crates/tectora-roof/tests/drawn.rs::a_corner_of_the_back_wall_off_does_not_take_the_step_of_the_front`
- Oracle: `crates/tectora-roof/tests/drawn.rs::a_very_long_wall_on_a_fine_grid_with_a_corner_off_ends`
- Oracle: `crates/tectora-roof/tests/drawn.rs::a_corner_off_the_grid_is_read_alike_however_the_drawing_is_turned`
- Oracle: `crates/tectora-core/src/own/straight.rs::two_buildings_that_may_be_in_line_both_say_so`
- Oracle: `crates/tectora-mcp/src/tests/present.rs::walls_near_one_line_are_told_with_their_gap`
- Oracle: `crates/tectora-core/tests/turned_cases.rs::a_low_wing_turned_and_rounded_keeps_its_roof`
- Oracle: `crates/tectora-core/tests/turned_cases.rs::two_low_wings_turned_and_rounded_keep_their_roof`
- Oracle: `crates/tectora-core/tests/turned_cases.rs::a_step_of_two_of_the_grid_is_built_or_its_walls_are_named`
- Oracle: `crates/tectora-core/tests/turned_cases.rs::a_low_wing_on_an_odd_grid_keeps_its_roof`
- Oracle: `crates/tectora-core/tests/turned_cases.rs::two_low_wings_on_an_odd_grid_keep_their_roof`
- Oracle: `crates/tectora-core/tests/turned_cases.rs::a_wing_in_the_house_plane_on_an_odd_grid_keeps_its_roof`
- Oracle: `crates/tectora-core/tests/turned_cases.rs::a_low_wing_with_a_corner_off_the_grid_keeps_its_roof`
- Oracle: `crates/tectora-core/tests/turned_cases.rs::two_low_wings_with_a_corner_off_the_grid_keep_their_roof`
- Oracle: `crates/tectora-core/tests/turned_cases.rs::a_house_with_any_corner_off_the_grid_has_its_roof_or_says_so`
- Oracle: `crates/tectora-core/tests/turned_cases.rs::the_notice_names_the_walls_near_one_line_and_how_far_apart_they_are`
- Oracle: `crates/tectora-roof/tests/drawn.rs::two_lines_kept_apart_never_go_to_one_whole_centimetre`
- Oracle: `crates/tectora-roof/tests/drawn.rs::a_said_direction_is_the_frames_within_its_error_and_not_beyond`
- Oracle: `crates/tectora-roof/tests/drawn.rs::a_said_direction_after_a_wall_at_an_angle_is_that_of_the_wall_after`
- Oracle: `crates/tectora-roof/tests/drawn.rs::a_said_direction_is_asked_of_its_own_outline`
- Oracle: `crates/tectora-roof/tests/drawn.rs::few_walls_and_a_wall_at_an_angle_come_back_whole`
- Oracle: `crates/tectora-roof/tests/drawn.rs::a_free_triangle_on_whole_centimetres_stays_as_drawn`
- Oracle: `crates/tectora-roof/tests/drawn.rs::an_arc_stays_as_drawn_in_a_house_that_goes_to_its_centimetres`
- Oracle: `crates/tectora-roof/tests/drawn.rs::a_rectangle_typed_to_the_millimetre_goes_to_centimetres_in_one_or_two_of_a_hundred`
- Oracle: `crates/tectora-roof/tests/drawn.rs::an_exact_house_on_tenths_of_a_millimetre_does_not_move`
- Oracle: `crates/tectora-roof/tests/drawn.rs::a_drawing_turned_and_stored_twice_goes_onto_its_lines_and_no_further`
- Oracle: `crates/tectora-core/tests/turned_fixtures.rs::a_house_and_its_wing_turned_one_after_the_other_keep_their_roof`
- Oracle: `crates/tectora-core/tests/work_bound.rs::two_thousand_walls_go_to_their_whole_centimetres_far_below_the_bound`
- Oracle: `crates/tectora-roof/tests/drawn.rs::three_buildings_in_a_chain_go_onto_one_lattice`
- Oracle: `crates/tectora-roof/tests/drawn.rs::a_building_on_no_whole_centimetres_leaves_the_others_as_they_were`
- Oracle: `crates/tectora-roof/tests/drawn.rs::two_centimetre_buildings_too_far_off_each_other_stay_apart`
- Oracle: `crates/tectora-roof/tests/drawn.rs::a_pair_typed_to_the_millimetre_goes_to_centimetres_in_one_of_a_thousand`
- Oracle: `crates/tectora-roof/tests/drawn.rs::a_wall_of_nine_metres_turned_by_a_hair_is_nine_metres_long`
- Oracle: `crates/tectora-roof/tests/drawn.rs::a_drawing_turned_by_a_hair_comes_back_whole`
- Oracle: `crates/tectora-roof/tests/drawn.rs::a_square_stored_exactly_square_stays_within_a_micrometre`
- Oracle: `crates/tectora-roof/tests/drawn.rs::a_typed_wall_comes_out_two_millimetres_longer_at_the_most`
- Oracle: `crates/tectora-roof/tests/drawn.rs::a_stored_drawing_turned_on_by_a_3_4_5_angle_has_the_same_walls`
- Oracle: `crates/tectora-roof/tests/drawn.rs::a_rectangle_on_no_grid_goes_to_its_centimetres_whatever_its_size`
- Oracle: `crates/tectora-roof/tests/drawn.rs::corners_spread_by_just_what_a_line_reaches_do_not_stop_the_kernel`
- Oracle: `crates/tectora-core/tests/work_bound.rs::two_hundred_houses_on_two_lattices_are_straightened_in_eight_steps_a_pair_of_walls`
- Oracle: `crates/tectora-core/tests/work_bound.rs::two_hundred_houses_on_two_lattices_have_a_roof`
- Oracle: `crates/tectora-core/tests/work_bound.rs::combs_turned_by_an_exact_angle_take_no_more_work_than_along_the_axes`
- Oracle: `crates/tectora-core/tests/work_bound.rs::a_row_of_combs_with_a_corner_a_millimetre_aside_has_a_roof`
- Oracle: `crates/tectora-core/tests/work_bound.rs::a_row_of_combs_with_every_first_corner_two_micrometres_aside_has_a_roof`
- Oracle: `crates/tectora-core/tests/turned_fixtures.rs::every_fixture_of_several_buildings_turned_one_by_one_keeps_its_roof`
- Oracle: `crates/tectora-core/tests/turned_fixtures.rs::a_box_turned_by_a_few_thousandths_of_a_degree_keeps_its_roof`

### MODEL-027 A wing a few centimetres off the house's plane is in it

A wing without a ridge of its own (its front wall stands between two gables
and in front of a house wall of one direction and one pitch that is longer
than rounding makes it, its pieces in one line taken together) whose
plane is less than `check::planes::MERGE_TOL` (10 cm, measured upright) above or
below the house's is meant in the house's plane: a roof step of 3 cm is
nobody's intention. The front wall's eave is moved by that difference
before the roof is calculated, so the wing's plane is the house's: the two
are one surface, counted once, one face (`MODEL-011`), with no line inside;
the house's eave line ends at the wing. The building says so with the notice
`MergedPlanes`, naming the front wall and the house wall (of several pieces
in one line the first after the front wall, counter-clockwise round the
building), its value the difference, whatever its size. From 10 cm on the wing is built as drawn.

A building drawn with its eaves at 0 or above has its roof also where the merge
puts the front wall's eave under 0: that height is the merged plane's own, no
problem of the job, and the roof is the one the same building has higher up, every
height lower by as much. An eave drawn under 0 is refused all the same (`INP-007`).

No plane is one with another that is turned against it: a front drawn askew
to the house by a few millimetres would run a hair under the house's plane at
one end and through it at the other, two faces over each other. So before the
planes are compared a front between two gables is turned along the wall of the
house behind it, about its own middle, which
leaves the plan before the house as large as drawn; and the pieces of the
house's wall that are askew to the one named go onto its line. The wall of the
house is one of the front's pitch and direction beside which the outline goes
on outwards (it has an inside corner): another wing's front is none, however
near its direction is. Of several it is the one in whose plane the front lies
as meant, and of those the one it is askew to the least. Each corner
stays on the line of its gable and goes no farther than `CM_SHIFT`, which is
what straightening may move one by (`MODEL-026`; `CM_SHIFT_SLACK` for the last
digits of a turned drawing); where one would, the wall
is as drawn. With one end of the front `o` off, the part of the common face
over a wing of width `w` with its overhangs is `w · (d - o/2)` in plan.

This is asked of the walls as they are straightened. A front askew by no more
than storing a turned drawing once makes it, in a house that is on whole
centimetres otherwise, is the front of that outline (`MODEL-026`, whole
centimetres): with one end 1 mm off, `o` is 0 and the wing is as deep as
the other end says. Beyond that the front goes about its own middle (owner
decision 2026-11-14). What it costs is in the table there: such a house with
one corner typed a millimetre aside on purpose loses the millimetre.

So a front more than 2 cm askew from end to end is built as drawn. Where its
plane is less than `MERGE_TOL` from the house's all over the strip the two
share, that is not the roof that is meant: its corners may not be moved so far
(the owner's limit), and the wing runs on under the house's overhang like a
low roof, that strip roofed twice. The building says so with
`OverlappingFaces`, the value the plan roofed twice. In the T house of the
oracles (front eave 2.9) with one end of the front 3 cm back, one surface would be
`(96 + 6 · (2.5 - 0.015)) / cos 40° = 144.78` m², and as drawn it is
148.67.

Two pieces of a stepped front that are equally long as meant are no wing and
house wall. Rounding to a grid `g` moves each of their four ends by up to
`g·√2/2`, so one comes out up to `2·√2·g` longer than the other: 2.8 mm drawn
to millimetres, 2.8 cm to centimetres. So the house wall is longer than the
wing when it is so by more than that, `g` being the step the straightening
found the building drawn to (`MODEL-026`; none for walls drawn exactly), and
never by less than `DRAWN_EPS`.

The back of a recess, a wall with an inside corner at both its ends, is no
front of a wing either, though it stands between two gables: they are the gables of
what stands out on both sides of it. Put into the plane of a house wall beyond
them its eave would come under theirs, and its plane would run on under both
verges, roof the plan is given twice for a step that the drawing need not even
have (its plane and the house wall's meet nowhere where a third lies between
them). It is built as drawn (decided 2026-12-25 by the orchestrator: a
house 18.6 m long with recesses 1.6 and 1.8 m deep at 30 degrees, their planes 11.5 cm
apart, has 201.688438 m² by hand; drawn 0.65 times as large, the planes
7.5 cm apart, it had 2.5 % more by the figure). Nor is it told of as one
(`plane_over_wall`): its face lies over no wall beyond (math review
own-core-104, MATH-002).

It was the port's departure for the same walls (`coplanar.rs`),
with one test of which walls it is about (`check::planes::pairs`), one threshold
and one notice.

It is not a rule for any two parallel planes. Two walls of a stepped house,
or a bay beside an eave that ends its plane in a hip or a valley, are built
as drawn also where their planes are centimetres apart; whether they too
should be one plane is open (`OPEN-008`, planes a few cm apart).

- Status: enforced
- Kind: decision
- Source: owner decision 2026-11-14 (a wing a few centimetres off the house's plane is one plane with it); orchestrator ruling 2026-12-22 (it holds for the own core, same threshold, same notice)
- Oracle: `crates/tectora-core/tests/roof_cases.rs::wing_plane_in_the_house_plane_is_one_face`
- Oracle: `crates/tectora-core/tests/roof_cases.rs::a_wing_a_few_centimetres_under_the_house_plane_is_never_a_lean_to`
- Oracle: `crates/tectora-core/tests/departure_cases.rs::a_stepped_roof_is_merged_wherever_the_building_stands`
- Oracle: `crates/tectora-core/tests/turned_cases.rs::a_front_as_long_as_the_one_behind_it_is_no_wing_in_any_turn`
- Oracle: `crates/tectora-core/tests/turned_cases.rs::a_wing_in_the_house_plane_drawn_a_little_askew_is_in_it`
- Oracle: `crates/tectora-core/tests/turned_cases.rs::two_wings_whose_fronts_lean_alike_are_each_along_the_house`
- Oracle: `crates/tectora-core/tests/turned_cases.rs::a_front_two_centimetres_askew_is_in_the_plane_wherever_the_house_stands`
- Oracle: `crates/tectora-core/tests/turned_cases.rs::a_front_too_askew_for_the_house_plane_is_told`
- Oracle: `crates/tectora-core/tests/turned_cases.rs::a_wing_in_the_house_plane_barely_turned_is_in_it`
- Oracle: `crates/tectora-core/src/own/one_plane.rs::a_dormer_follows_the_front_of_a_wing_along_the_house`
- Oracle: `crates/tectora-core/tests/scaled_and_moved.rs::the_back_of_a_recess_between_gables_is_no_wing_at_any_scale`
- Oracle: `crates/tectora-core/tests/turned_cases.rs::only_a_wall_longer_than_rounding_makes_it_is_a_house_wall`
- Oracle: `crates/tectora-core/tests/turned_cases.rs::a_wing_in_the_house_plane_names_the_same_house_wall_in_every_pose`
- Oracle: `crates/tectora-core/tests/departure_cases.rs::a_low_wing_and_a_wing_in_the_house_plane_keep_the_error_or_are_sound`
- Oracle: `crates/tectora-core/tests/low_step.rs::a_gable_house_with_a_step_has_its_roof_at_every_eave_height`
- Oracle: `crates/tectora-core/tests/low_step.rs::a_hipped_house_with_a_step_has_its_roof_at_every_eave_height`
- Oracle: `crates/tectora-core/tests/low_step.rs::a_low_house_with_a_step_is_joined_as_one_higher_up`
- Oracle: `crates/tectora-core/tests/low_step.rs::an_eave_drawn_under_zero_is_refused_also_where_planes_are_merged`

### MODEL-028 A band beside another band is carried by the walls' roof

`MODEL-017` carries a band past its wall's end over the lower roof, and ends it
where one plane is the roof on both sides of the wall line. The roof on both
sides is the walls' roof: the roof each wall gives over the plan the walls
enclose, before any band is carried. A band carried over it in front of the
line, this one or another wall's, lies on that roof and is not part of it, so it
does not end the run: the run goes on over the lower roof, under or beside the
other band, until the walls' roof itself has one plane on both sides. Nor does such
a band make a wall one whose own plane is no roof (`MODEL-017`): that too is asked
of the walls' roof. Read of the finished roof the question has no answer: with the
band in place the plane in front of the line is the band's own, and the band should
not be there; without it the plane in front is another, and it should.

Where the line leaves the walls no walls' roof stands behind it, and the run ends
there at the latest. Where only the side in front of the line is outside the walls
there is no walls' roof in front, so nothing to be one with: the run goes on over the
overhang there, as over any lower roof.

Worked case 1, a band with its own plane in front, the raised plate P/4/1/36: a bay
`[1, 2] x [-0.5, 0]`, every plane 45 degrees. The house wall `y = 0` from `(2, 0)` to
`(3, 0)` has its eave at 5.5 and overhang 2, so its band is `7.5 + y`, from `y = -2`.
The bay's west wall gives `5 + x`, its front `6.5 + y` (overhang 1.5) and its east
wall `8 - x`, without overhang. West of `(2, 0)` along `y = 0`:

- behind the line the walls' roof is `5 + x`: the bay's front and east planes meet
  it at `(1.5, 0)`, height 6.5, and end there;
- in front it is the bay's east plane `8 - x` from 1.5 to 2, lower than `5 + x`
  by `2x - 3`, so the roof steps and the run goes on;
- at `x = 1.5` both are 6.5, and west of it `5 + x` is the roof on both sides: the
  run ends there.

So the band is roof over `[1.5, 2] x [-2, 0]`, 1.0 m² of plan, the lower of
`7.5 + y` and `5 + x`, with the hip `y = x - 2.5` from `(1.5, -1)` to
`(2, -0.5)`: 0.625 and 0.375. Under it lies the bay's front plane, on `1.0 - 0.5²/2 =
0.875`; on the triangle `(1.5, 0) (2, -0.5) (2, 0)`, 0.125, the bay's east plane is cut
away, for its eave 6.0 is not lower than the band's (`MODEL-017`, rule 1). The eave
outline in strips along x is `0.5 · 2 + 0.25 · 4 + 2.75 · 9 + 9 + 5 · 7 + 0.4 · 3 =
71.95`; twice lie those 0.875 and, west of the bay, its west plane under the south
wall's, `1.75 · 1.5 - 1.5²/2 = 1.5`: `(71.95 + 2.375)·√2 = 105.111423` m². Ended at
`x = 2` the band would leave 1.237437 m² less.

Worked case 2, another wall's band in front, the raised plate P/4/1/324: a bay
`[-0.5, 0] x [6, 7]`. The house's west wall `(0, 6)-(0, 5)`, eave 4.5 and overhang 3,
has the plane `7.5 + x`; the bay has `6.5 + x` (its west wall, eave 3.75, overhang
2.25), `y` (its south wall, eave 5.5, overhang 0.5) and `13 - y` (its north wall).
North of `(0, 6)` along `x = 0` the walls' roof behind the line is `7.5 + x` up to
`y = 6.5` and in front the bay's south plane `y`; there that plane meets `13 - y`,
which is the roof on both sides beyond, so the run ends at 6.5. The band lies over
`[-2.75, 0] x [6, 6.5]`, 1.375 m². Under it is the bay's west plane, on `∫(y - 3.75)dy
= 1.25`; the bay's south plane is cut away on the triangle `(-0.5, 6) (0, 6) (0, 6.5)`,
0.125, for its eave is higher than the band's. South of `y = 6` the bay's corner lies
in the same way under the house wall's own strip: the west plane on `∫(y - 3.75)dy`
from 5.5 to 6, 1.0, without the south plane's triangle of 0.125. In the finished roof
the bay's south wall has no face left, but it is no wall whose plane is no roof: in the
walls' roof it has one. The eave outline in strips along x is `0.25 + 1.25 · 2.25 +
0.75 · 3.5 + 0.35 · 10.75 + 2.4 · 11 + 8 · 10.25 + 1.5 · 4.5 = 124.6`; twice lie 1.25
and 1.0 and, at the north joint, `0.4 · 0.25 - 0.25²/2 = 0.06875`: `(124.6 +
2.31875)·√2 = 179.490218` m².

- Status: enforced
- Kind: decision
- Source: math review own-core-88, GAP-MATH-002, and own-core-91, GAP-MATH-004; decided 2026-12-24
- Oracle: `crates/tectora-roof/tests/outside.rs::a_band_beside_another_band_is_carried_by_the_walls_roof_in_every_pose`
