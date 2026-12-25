# Accepted behaviour and open items

Reviewers and auditors read this file before filing anything. A behaviour
listed here is **not a finding**. It replaces the hand-written
`known-open.md` of each audit.

- `DEV`: what DACAD's core does, and Tectora did as long as it calculated
  with the port of that core (removed, ADR-0015). Evidence is in
  `docs/core-verification.md` unless a line says otherwise. A retired entry
  names the rule Tectora follows instead: a roof that differs from DACAD's
  for one of these reasons is right.
- `OPEN`: a known defect or a question that waits for a decision (status
  `open`; these are not rules). Report it again only when its state changed
  (fixed, or worse).

When a round fixes or decides an item, edit its line in the same PR.

## DEV: how DACAD's core departs from the model

### DEV-001 Mixed overhangs are not the lower envelope of the planes

An overhanging wall stays vertical up to its wall top before its plane moves
in, so hips bend at those heights; the area can be a few percent above the
envelope. 477 mixed-overhang captures show it.

- Status: retired (by `MODEL-002`, `MODEL-017`)
- Source: DACAD captures; `docs/core-verification.md` finding 1

### DEV-002 Hips outside the building on rare mixed roofs

About 1 in 3 000 random roofs with mixed overhangs and pitches.

- Status: retired (by `GEO-004`, `MODEL-014`)
- Source: DACAD core emulator; owner decision 2026-11-02

### DEV-003 A face's reported area comes from its own edge list

Not from the merged corners; mostly under 0.3 % apart.

- Status: retired (by `MODEL-011`)
- Source: `docs/core-verification.md` finding 3

### DEV-004 float32 precision far from the origin

An L roof loses 0.05 % of area at (−120, 260) and 1.3 % at (0, −2500).
Tectora's core works in double precision and loses nothing there. From
2 500 m along x or y a building still carries the notice `FarFromOrigin`
(`check::FAR_ORIGIN`); whether it is still needed is not decided.

- Status: retired (by `MODEL-012`)
- Source: `docs/core-verification.md` finding 4

### DEV-005 Points within 2 cm merge; heights within 1 cm are one level

A corner may sit up to 2.5 cm from its exact place and a face's corner up to
`slope × 2 cm` off its plane (merged apex).

- Status: retired (by `MODEL-013`)
- Source: DACAD core emulator

### DEV-006 Single-line faces

Where a short wall meets its neighbours at a sharp angle the core writes a
face bounded by one line, with a 0.004 to 0.016 m² sliver area and a polygon
that reads as vertical.

- Status: retired (by `MODEL-011`)
- Source: DACAD core emulator

### DEV-007 Walls in line are joined before their pitches are compared

Same eave height, overhang and flag: the joined wall takes the first wall's
pitch and breaks. In Tectora each wall keeps its own plane.

- Status: retired (by `MODEL-008`)
- Source: reverse engineering of DACAD's core; owner decision 2026-11-21

### DEV-008 Faces come in either orientation

As in DACAD's results. Geometry is built from the full extent of a polygon, never
from its first edge or an assumed winding.

- Status: process
- Kind: dacad-fixture
- Source: `docs/core-verification.md`; lesson 2026-11-08

### DEV-009 Small figures of DACAD's join and cuts

Copied from the audit list of 2026-12-13, not measured again here: skewed
hips about 0.7 % off, a chimney across a hip 0.05 m², Modellverschnitt piece
areas, hipped bay slivers, a dormer abutment 6 cm.

- Status: retired (by `MODEL-019`, `MODEL-020`)
- Source: audit 2026-11-21 `final/known-open.md`; audit 2026-12-13 `known-open.md`

### DEV-010 The core's result depends on position, turn, mirror, scale and start corner

DACAD's tolerances are absolute and near-simultaneous events follow the
input order, so the same building moved, turned, mirrored, scaled or entered
from another corner can differ: a 7-wall hip roof moved by (39.68, −15.09)
gives 123.0159 against 123.0571 m², mirrored roofs differ by up to 10 cm of
hip or valley and up to 2 m of wall abutment. Tectora's core keeps the
properties that forbid it (`rotation_does_not_matter`,
`start_vertex_does_not_matter`, `mirror_swaps_verge_sides`,
`translation_does_not_matter`, `scaling` in `tests/properties.rs`).

- Status: retired (by `MODEL-012`)
- Source: DACAD core emulator

### DEV-011 Hips cross at low pitch and centimetre overhangs are shortened

A 4-gon at 15° with a 2.5 cm overhang gives faces of 14.5 m² instead of
10.29; 4 × 15.09 m at 15° with a 3 cm overhang gives 127.40 m² instead of
63.69; an overhang of 1.15 cm is shortened. Confirmed in DACAD.

- Status: retired (by `GEO-003`)
- Source: DACAD

## OPEN: known, waiting

Copied from the audit list of 2026-12-13 and `memory/progress.md`; check the
state before relying on a line.

### OPEN-001 Joined roofs depend on the job's position

Audit 2026-12-13 MATH-101 to MATH-103, found on the port of DACAD's core,
which is removed. Tectora's core holds `MODEL-012` and `MODEL-018`; the
owner closes this item with `GEO-008`.

- Status: open
- Source: audit 2026-12-13

### OPEN-002 A roof window across a hip, valley or ridge is not mirrored onto its image

Needs an owner rule.

- Status: open
- Source: `memory/progress.md`

### OPEN-003 The roof-definition "More" panel scrolls sideways below 1360 px

- Status: open
- Source: release 0.14.0 review

### OPEN-004 The export sheet foot keeps centimetre-rounded line totals

Decided, not a defect.

- Status: open
- Source: owner decision 2026-12-12

### OPEN-005 Stored jobs with a half-hip or break at or above the ridge keep their distorted roof

Named by a notice; refusing such a level on write is a follow-up.

- Status: open
- Source: audit 2026-12-13 round 2

### OPEN-006 A U house whose courtyard is too narrow for its roofs is refused

Decided: the dimensions have to change; no departure for it.

- Status: open
- Source: owner decision 2026-11-30

### OPEN-007 Deductions can exceed their face

A window or chimney can take more than its face holds ("known bug #8",
`properties.rs::face_areas_are_not_negative`), and a joined job
could show a negative building total as complete (audit 2026-12-13 MATH-102,
on the port). The face carries `CutExceedsFace` (`GEO-005`). Decided for a
window: it takes no more than its face has (orchestrator decision 2026-12-25). What
the result should be elsewhere is not decided.

- Status: open
- Source: `crates/tectora-core/tests/properties.rs`; audit 2026-12-13

### OPEN-008 Where the own core's overhang definition is not used or not settled

Inside its scope `roof()` gives the roof of the definition of `MODEL-017`
wherever that decides it (Fable decision 2026-12-22). These things remain.

**Undecided roofs keep the sweep's.** The definition leaves a roof
undecided where rule 2 drops a part of a declared overhang (a), where a
plane is roof outside the walls that its walls do not carry, or ends square
with a step (b), and where two lines cross in front of a gable (G4). There
the sweep's roof stays if it is whole; is refused by name if it leaves part
of a declared overhang without roof; and where it lacks one of two roofs over
each other gives way to the definition's roof, in class (a) always and in (b) and
G4 if that has every face of the sweep's, or is refused by name (`MODEL-017`,
2026-12-24). Otherwise the
definition's tentative figure (its construction carried through all the same)
is evidence only. Of the generated roofs so undecided:

| roofs | undecided | refused, bare | a roof missing: definition's | a roof missing: refused | the sweep's | of these the definition has other figures |
| --- | --- | --- | --- | --- | --- | --- |
| 20,000 houses | 88 | 1 | 6 | 5 | 76 | 0 |
| 54,000 plates | 2,139 | 1,107 | 348 | 0 | 684 | 117, up to 6.05 m² (4/3/1027) |
| 30,000 mixed | 22 | 1 | 0 | 1 | 19 | 2, up to 0.25 m² (2/21/1977) |

On those 119 the sweep's roof has nowhere fewer roofs over each other than the
definition's where a face of the definition's is not among its own. Until 2026-12-24
the plan roofed twice was compared as one total, so a roof that lacked one roof here
and had one too much there passed: 30 of the plates, 0.005 to 2.0 m² of
plan (4/9/1453: the triangle `(6, 6) (8, 8) (8, 6)`, `2²/2 = 2`; the definition has
`(138.5375 + 6.14375)·√2 = 204.610186` m²). The pair 0/9/1703 and 0/1/4835 lacks
the same strip, `0.05 · (0.2 + 0.25)/2 = 0.01125` m², and gets one answer. The
houses are h/2026/2640, 4465, 6414, 13495, 18083 and 18512, whose roof is now
the definition's (0.03 to 0.57 m² more than the sweep's), and 1914, 9751, 10011,
14809 and 19057, now refused. The 130 plates were refused too for a day, for the
sweep has faces the definition does not have there; all of them are of class (a),
the oracle agrees with the definition's roof on each, and it is given. So it is on 40
raised roofs of class (a); on one, H/2026/18778, the oracle has no answer. The eight
poses agree on 168 of the 170. Mirrored, the sweep refuses 4/1/1966 by itself (the
overhang of a higher eave has no plane), so that hand stays refused, and on P/1/1/2913
0.5 m of a level top beside a higher plane is a `ShedTop` in one hand and a
`WallValley` in the other, with one area. Of the raised
houses and plates 189 stay refused so, 152 of class (b), 32 of G4 and 5 with a
recess closed. The oracle judges 111 of class (b), generated or raised, and agrees with the definition on 106; on five raised houses
it wants one roof less (H/2026/18571 on 2.97 m² of plan, 13783 on 0.1425, 10368 and
15107 on 0.0375, 205 on 0.0075), and on G4 it has no answer. So neither class is
given. H/2026/7861 is one of them: the sweep's south plane lies over the east plane
beyond their hip on 0.4724 m², and the definition's roof, 227.003294 m², lacks a
triangle of the sweep's with legs of 2.8 cm. Worked example, the captured roof R2_0170:
over the strip `[2.05, 2.85] x [-0.8, -0.65]` the plane of the lower south
wall lies under a plane that wraps round the corner in front of it; rule 1
keeps the strip and rule 2 does not join it to its wall, so the tentative
roof leaves it bare, 156.3537 m². The sweep roofs it, 156.4822, and so does
DACAD: where the two agree on a captured roof that is evidence for the
sweep there.

**What is short is refused or named, as far as it is asked** (decided 2026-12-23,
math review own-core-88). In the scope the
sweep's roof of an undecided roof is given only whole (`MODEL-017`): of the
generated roofs 1 of 20,000 houses (h/2026/2081, 0.08 m² of plan), 1,107 of
54,000 plates (up to 3.875 m²) and 1 of 30,000 mixed roofs (2/21/3591, 0.2
m²) are refused for it, the two plates 1/9/1219 (1.171875 m² bare) and
4/3/1771 (0.05 m²) among them. So it is where the definition fails its own check
and so has no roof to compare with: the sweep's roof is asked by the faces it has
itself, and refused where one of two roofs is missing. Two roofs that failed it in one
hand only, on a hole of a fraction of a millimetre, do not any more (`MODEL-014`,
2026-12-24). Still failing are the plates 1/3/2826, 1/9/5235, 4/9/1747 and 4/9/5100
(cover against outline) and the raised house H/2026/425 (no one outline, in every
pose alike).

Out of the scope the roof is given and the
wall is named (`MODEL-024`), also where its plane is missing over or under
another roof: 183 of the 19,940 houses built carry a notice (0.92 %), 4,357 of
46,752 plates and 7,353 of 20,650 mixed roofs. The missing planes are asked for only
where eaves level with planes apart are what puts the roof out of the scope (until
2026-12-24 also pitches apart: 51 houses and 1,123 mixed roofs were named for the
two, no plate; the counts here and in the table above are from before that). By hand
(the wall's strip under or over the other roof's eave outline, `MODEL-024`) h/2026/18077
lacks `0.55 · 2.6 + 1 · 1 = 2.43` m² of plan, 14495 `0.45 · 2.15 - 0.17655²/2 = 0.952`,
3028 `0.4 · 2.25 + 0.8 · 0.7 = 1.46`, 10148 `0.1 · 0.85 = 0.085`. Open there:

- the roof itself is still short by what is named. That waits for the rule of
  inside corners of the second kind (`MODEL-017`, D2);
- the question is asked of the faces the given roof has just inside its wall
  lines, so where the given roof is wrong inside the walls (h/2026/18077 has
  265.782312 m² by the sweep, 275.374965 by the definition) the notice tells only
  what hangs from the roof as given;
- a piece inside the walls past a wall's end, which no declared overhang covers, is
  not counted;
- a roof that is out of the scope for another reason too, mostly a gable at an inside
  corner or in line, is not asked for a missing roof, since the definition does not
  say what lies there: such a roof can be short in silence. The test oracle finds
  more than 0.02 m² of plan missing without a notice on 24 of 247 sampled mixed roofs
  (up to 0.63 m² by its samples, 2/21/2158), all of that kind, and on none of 292
  sampled houses. By hand 2/21/2158 lacks `1.5 · 0.5 = 0.75` m² of plan, 0.866 m² of
  roof: the strip `[3, 4.5] x [8, 8.5]` of wall 9 lies over the plane of the bump, which
  goes on under its gable's verge overhang of 2.5 m. A check that asks every wall's
  own strip of the finished roof alone would find it; as tried (math review
  own-core-91, GAP-MATH-002) it also flags nine roofs of 26 that the oracle does not
  confirm, so it is not built;
- where two planes a few mm apart in height meet at an outside corner a wall can be
  named though nothing is missing (3/22/3774, 4 mm).

**Planes a few cm apart: whether a band this low over a roof is built.** On
the captured roof R2_0836 the plane of the higher south wall is 1 cm above
the bay's plane behind which its band is carried. By the definition the
band is roof over the bay's roof, 1 cm above it, and both count: 126.5669
m², `1.5 x 0.8` of plan roofed twice, 0.3600 m² more than DACAD's 126.2069
(the sweep has 126.1762). Until 2026-12-23 it had 126.9514 as drawn and
126.5669 mirrored: past the hip the bay's plane is the roof on both sides of the
wall line, and no band is carried there (`MODEL-017`, h/2026/1533). No roofer builds two roofs 1 cm apart, but `DRAWN_EPS` (5 mm)
does not make them one plane. It gets its own decision with the rule that
merges nearly coplanar planes; no tolerance was changed for it. Of the same
kind, below `DRAWN_EPS`: on h/2026/3894 a band lies 3.7 mm over the plane it
is one with as drawn, and its side, 1.3613 m of oblique verge, is booked on
top of the hip it lies on: one surface has no line inside it (`MODEL-017`,
rule 1), so that verge is a defect.

**A wall whose eave rises out of the roof** (`MODEL-024`). Built for the
roofs in the scope of the definition (`MODEL-017`, an overhang whose own plane
is no roof): a plane that passes along such a wall goes on over its strip, a
plane that rises to it ends on it, so 2/21/5432 no longer loses 1.371494 m²
where the wall's eave passes 5.091276, and the pinned L of
`only_the_plane_that_passes_a_high_wall_roofs_its_overhang` has 2.25 m² more plan.
Out of the scope the sweep still leaves the whole strip out and names the
wall (28 of 20,000 generated houses). Where other planes roof the whole strip
of such a wall it gets no notice that its eave is not reached: not built, by
decision (2026-12-23), since the roof is whole there and `MODEL-024` names
walls whose strip is bare. A pent roof drawn with a high eave wall on its top
side loses its top overhang by that rule and the wall is named; a gable there
keeps it, which the notice does not say (math review own-core-82,
GAP-MATH-005, the owner's to decide).

**A gable's verge under a higher overhang** (math review own-core-71,
GAP-MATH-002). A sloping side under a higher plane that goes on over it is
a wall valley at the end of a strip and a verge on the wall line or eave
line of a gable. The geometry is one, the rule is by the kind of wall. The
verge is kept at the gable because the hand-derived gabled bays have it. A
captured roof with a gable-fronted bay under a higher eave decides it.

**Raised plates the oracle does not confirm** (counted 2026-12-24).
Of the raised plates in the scope whose roof the definition changed, seven
differ from the test oracle. On P/4/1/720 (0.1150 m² of plan), 1350 (0.2275) and 1806
(0.1025) the plane that goes on over the strip of a wall whose own plane is no roof
goes on round the outside corner over the whole Corner zone too, and by the oracle
only over the part where it is the lower of the two; `MODEL-017` does not say which.
On P/4/1/326 (0.1375) and 2003 (1.3275) the oracle has the north plane over the strip
of the west wall beside it as a second roof. On 476 (1.0625) and 2837 (3.5775)
the raised wall stands above the roof and is named. Which side is wrong is not known. The raised plates of the kinds 0 and 1 are compared in part only.

**Generated plates still wrong.** On 849 of the 54,000 plates the ridges,
hips and valleys differ from the roof without overhangs (1,279 before the
switch; none went from right to wrong).

**Not open: h/2026/208.** Its band was noted as counted twice over 0.0933
m². It is not. The band of the east wall `x = 9.9` (eave 4.8, 73 degrees,
overhang 0.9) goes on past `y = 2.5` in front of the bay `x = 10.2` over
the triangle `(10.2, 2.5) (10.63185, 2.5) (10.2, 2.93185)`, `0.43185² / 2 =
0.0932`, in the place of the plane of the bay's side (eave 5.35), which
rule 1 ends there: one surface, counted once. What is roofed twice is the
east plane under the bay's north side alone, `0.9·0.733754 - 0.565602²/2 =
0.500426` below the pitch break and 0.121385 above it, together 0.62181, as
built.

**Outside the scope** every roof is the sweep's, with the bare steps past an
eave's end that the definition roofs; but a recess that overhangs close is the
definition's (`MODEL-017`, 2026-12-23), so the overhangs left out beside one
(up to 8.07 m² on 95 of 20,000 houses) are not among them any more, nor the
overhangs of a half-hip at an inside corner on 22 of the 32 houses that have
one once their recess is filled (one more is the same either way). On the
other nine the sweeps' roof still cuts the lower roof off at the half-hip, 0.21
to 3.16 m² less than the definition's: five in the scope, where the roof in
front of a gable is not decided (h/2026/354, 1541, 5197, 6335, 10016), four
out of it by level eaves with planes apart (10148, 10767, 12489, 15717). The
houses still refused, 43 of 20,000 (0.22 %; 115 before), are 21 with an inside
corner or a joint in line whose eaves are level and planes apart, 15 with
overhangs that close or touch, 1 with one eave height and 6 in the scope whose
roof is not whole (above, "what is short"); the 17 with an inside
corner between two pitches are the definition's since 2026-12-23
(`MODEL-017`). With them the scope has 322 more houses, 77 with another area,
and 365 more mixed roofs of 30,000, 139 with another area, 19 newly built and 80
newly refused (below).
Of the 15 seven have a level recess whose filled walls are out of the scope: on
two the definition has other figures than the sweeps
(h/2026/379 and 15653, whose filled walls have level eaves with planes apart),
on five it gives no roof (in front of a gable: 7931, 11422, 13516, 14668,
17583). On two the recess is not filled because the eave outline would move
(8547, 9908), and six have no level recess (`MODEL-017`). A bare step beside a
level recess the sweeps build is 0.03 to 0.05 m² (h/2026/13805, 14128).

**Two pitches at an inside corner, beside a wall that stands above the roof**
(counted 2026-12-24). Since such corners are in the scope, a sweep's roof there is
given only whole too: 80 more mixed roofs are refused, 45 for one of two roofs
missing, 32 for a bare piece, 3 for a plane its walls do not carry. 78 of the 80
differed from the test oracles outside or inside the walls or carried a notice; the
sweep's roof of the other two (2/21/3702, 2/22/4278) agreed with both, so they may
be refused for nothing (not looked into). A wall
whose own plane is no roof takes its overhang with it, by the rule above, and is
named: 2/23/1423 loses 13.81 m² because its south wall is at 6.5 over its line
where the roof is at 6.470. On eight such roofs, all with a wall named, the test
oracle has another roof on 1 to 618 points of its 10 cm lattice: 2/21/4165 (6.1 m²
of strip left out), 2/23/1423, 2/23/190, 2/23/1089, 2/22/996, 3/21/3680, 3/23/156
and 3/23/2222; none lacks more than 0.3 m² but the first. Two of them (2/23/1089,
3/23/2222) agreed better before. Not looked into further.

**How much a wall a few centimetres above the roof takes with it** (open, math
review own-core-92, GAP-MATH-002; for the owner). By that rule the overhang goes
whole as soon as the wall's top is over every plane behind it, by however little.
On generated mixed roofs that is up to 14 % of the roof for 3 cm:

| mixed roof | m² that go | why | wall named |
| --- | --- | --- | --- |
| 2/23/1423 | 13.81 (97.062750 to 83.251171) | the wall's top is at 6.5, the roof on its line at 6.470 | 0 |
| 2/23/1089 | 2.10 (97.957016 to 95.857080) | the east plane reaches the line at 4.732, the wall's top is at 4.8 | 4 |
| 2/21/4165 | 5.68 of strip | the wall stands above the roof | 6 |

Each of them names its wall, so nothing goes in silence. Nothing is built for it.

**Raised roofs that the scope with two pitches refuses** (open, asked of 3 houses and
15 mixed roofs of 152, 2026-12-24). None of the 18 refused roofs is confirmed right.
Sixteen lack a piece of roof, from 13 cm² to 0.56 m² of plan, have a strip of
overhang bare or a plane that its walls do not carry; one of them, P/2/23/987, is built since with its wall named. The
other two are not refused for next to nothing (math review own-core-94): P/2/23/4739 lacks
the band of a wall with 1 cm of overhang over the lower roof, three pieces 10.0 mm wide,
0.025 m² in all; P/2/21/4089 lacks 1.1 m² of a second layer in 12 pieces, the smallest a
triangle 38 mm at its narrowest. Both are wider than the 5 mm below which a piece does
not count.

**Right roofs that are refused** (open, math review own-core-94). The mixed roof
2/22/4278 lacks a triangle of 0.5 cm² of second layer, 7.1 mm at its narrowest:
more than the 5 mm of the rule. So with the raised plates P/1/3/3549 and
P/1/1/3306, given until 2026-12-24 with 94.986290 and 93.691578 m²: of a strip 1 cm
wide the sweeps and the definition's roof each lack a half square of 1 cm at a corner,
0.5 cm², in which a circle of 5.9 mm fits; until the pieces were asked together it fell
into narrower ones. On the raised plates P/1/9/4441 and P/1/3/1608
the definition's roofs (117.803919 and 123.241641 m²) agree with the outside
reference at every point asked; they drop a declared strip and are refused.

**The band of a plane that has passed its own ridge** (open, H/2026/5188).
Beside a raised wall the west plane of the wing, gone on past the wing's ridge
inside the body, passes along that wall and is carried as its band over the
wing's east plane: `3.253 · 0.65 = 2.1146` m² of plan roofed twice, 197.395618
m² in all for 195.206375 without it. It follows the letter of `MODEL-017` ("a
plane that passes along the wall goes on"); nobody would draw it.

**References read a tie as a step** (open list, 2026-12-24). On five mixed
roofs a plane comes in over its overhang at the height where the next wall in
line starts, and the steeper one ends on the wall line (`MODEL-008`). The test
oracle and the grid over the walls part the two planes at a step instead. Which
of the two a roofer would build there is not known; two are derived by hand
under the tie.

| mixed roof | area with the tie, m² | by hand |
| --- | --- | --- |
| 3/21/323 | 150.930823 | yes |
| 2/22/4859 | 137.926841 | yes |
| 2/21/4481 | 68.226142 | no |
| 2/23/4930 | 122.586845 | no |
| 3/22/2048 | 75.442739 | no |

**The side of a notch under the overhang behind it has no line** (open,
2026-12-24; roofs of one pitch as well). The plane beside a
notch ends under the overhang of the wall behind the notch, and that side has
no line: 0.8094 m in the plan, from `(7, 0.173205)` to `(7.36188, 0.8)`, on the
house of 45 degrees looked at. Its area and area roofed twice are right.

**A recess closed by the overhangs, with two pitches** (h/2026/10657, built
since 2026-12-24). The recess is filled as for one pitch (`MODEL-017`) and the
filled walls are in the scope now: 228.774382 m², 6.001188 roofed twice. On the
filled walls neither reference differs anywhere; on the walls as drawn they
do, because they do not fill the recess. The sweeps give the filled walls
228.271770.

**Sides without a line on the sweeps' roofs** (counted 2026-12-23, math review
own-core-85). On 154 of 20,000 houses, all built by the sweeps, a face has a side
that no line names, 0.5 m in the median and 13.4 at most. On 93 more every such
side is rightly hidden: the level line of a face under one that goes on over it
inside the walls, or a strip narrower than `DRAWN_EPS` between two planes that
are one as drawn (`MODEL-017`). Most of the 154 are the level end of a lower piece at the foot of a
bare step past an eave's end (h/2026/13857: 13.15 m on `y = 8.4`, 6.8 cm under the
eave above it; h/2026/10674), some the edges of a piece the sweeps leave standing
over a lower roof (h/2026/7935). The definition's roofs have none
longer than 2 mm.

**Two pitches in one line outside the definition's scope** (open, waits for a
decision; math review own-core-96, GAP-MATH-001). Two walls in line of 40 and 25
degrees with one overhang of 0.5 m keep a step where their eaves are more than 5 mm
apart (`MODEL-008`), because they are asked on the wall line. Where another part of
the house is outside the scope of `MODEL-017` the sweeps build the roof, and they
still ask on the eave line, where the 25 degrees go on over both. The house
`12 x 8` with eaves at 3, the 25 degrees `d` higher, in m²:

| `d` | nothing else (definition) | splayed bay on the north side (sweeps) | west half of the north side a gable (sweeps) |
| --- | --- | --- | --- |
| 5 mm | 147.014454 | 151.428043 | 147.014454 |
| 5.1 mm | 147.024146 | 145.704138 | 139.781455 |
| 9.9 mm | 147.033262 | 145.739502 | 139.817804 |
| 10.1 mm | 147.033641 | 145.740974 | 139.819318 |
| 18 cm | 147.351776 | 146.952135 | 141.070194 |

So the sweeps' roof jumps by 5.72 and 7.23 m² at 5 mm. The notice `eave_height` tells of it
only up to 1 cm; from there on nothing does. To decide: a notice wherever the
sweeps build such walls, or the wall line for the sweeps too.

**A strip round an inside corner, 2.7 to 4.3 mm wide** (to check, math review
own-core-96). A piece a roof lacks counts where a circle of 5 mm fits into it.
For several pieces `wide` (`crates/tectora-roof/src/roof/outside/bare.rs`) asks
what is left of them without a band of 2.5 mm along their outer sides, and at a corner
turned inward the bands end at the corner. By reading the code an L-shaped strip of
2.7 to 4.3 mm would then count, though no such circle fits into it, and its roof
be refused. Not run; no generated roof has such a strip.

**A line of 3 mm with another name mirrored** (open, math review own-core-96,
MATH-003). On mixed roof 3/21/4806 the end of a valley at `(2.804, 7.298)`, where three
faces are within a millimetre of each other, is 3.17 mm of wall valley
and 0.23 mm of hip as drawn and 2.94 mm of valley mirrored (Valley 0.460514 and
0.463458, WallValley 6.339229 and 6.336058, Hip 27.182435 and 27.182207). The area is
81.103724 m² and the plan roofed twice 1.915212 in both. Several tolerances meet there
(which face lies across, level along the stretch or crossing it), not one.

- Status: open
- Source: `crates/tectora-roof/src/roof/mod.rs` (`roof`), `crates/tectora-roof/src/roof/outside/carry.rs` (`undecided_here`); Fable decision 2026-12-22; Fable review 67, 2026-12-22

### OPEN-009 Two dormers in one place still calculate

`INP-005` refuses two objects in one place, but not two dormers. Dormers that
touch, share a cheek or run into each other's roof are real combinations
which the core joins (`MODEL-025`), and where a join ends and one dormer
standing in another begins is not decided. Today an edit that puts a dormer
on another one is accepted, both are calculated and deducted, and only front
walls on top of each other (a strip 0.25 m deep) carry the warning
`objects_overlap`.

- Status: open
- Source: owner decision 2026-12-24 (`INP-005`), which leaves the pair of dormers aside

### OPEN-010 The bound by a wall's own plane is looked at 65 points along the wall

A roof with a face more than `DRAWN_EPS` above a wall's own plane at the wall,
where its eave line is a side of the eave outline, is refused (`MODEL-017`, the
check `above_its_wall_line` in `crates/tectora-roof/src/roof/check.rs`). It looks at 65 points
of each wall. Beside an outside corner sharper than a right angle the eave line starts some
way along the wall, and the breach is often between two of the points. The
points lie at shares of the wall, so whether one meets it changes with the scale
(`MODEL-012`), and a roof that is built is refused drawn larger:

| walls (`x`, `y`, pitch, eave, overhang) | built as drawn, m² | the breach at its largest | by the rule refused from the scale | is refused from |
| --- | --- | --- | --- | --- |
| (1.0751, 2.8007, 59.219, 2.6365, 0), (-2.9631, -0.4693, 35.624, 3.7661, 0.7323), (-2.5981, -1.5, 10.843, 4.0532, 0.8684), (-1.0751, -2.8007, 50.172, 2.7850, 0.3790), (-0.5209, -2.9544, 64.640, 2, 0) | 25.6941 | 14.8 mm above the third wall's plane, 39.5 mm along it | 0.34 | 2.3313 |
| (-2.2641, 1.9682, 67.144, 3.2648, 0.5354), (-2.9231, 0.6748, 15.512, 4.3358, 1.0224), (-2.2641, -1.9682, 38.712, 2.7079, 0.0767), (2.5981, -1.5, 10, 4.8525, 0) | 20.9791 | 23.7 mm above the second wall's plane, 0.3600 m along it | 0.21 | 1.4530 |

Both are inputs of `mixed_eaves::scaling` (seeds 3 and 5, 20,000 cases). To decide:
whether to look along the whole stretch, which refuses both as drawn (and
others that are built today, not counted), or to give the wall its plane there,
which no construction does yet; the breach is 20 and 24 mm long.

- Status: open
- Source: `crates/tectora-roof/src/roof/check.rs` (`above_its_wall_line`); property run of 2026-12-25, `target/work/prop20000`

### OPEN-011 Three roofs that differ in another pose

Found by the property tests with 20,000 cases and the seeds 2 and 3
(2026-12-25); all three are the same at f1afc3ec. They are against `MODEL-012`, by
which a pose changes nothing. None is traced to its cause.

- An eave line counted twice (seed 3). A house with the walls from `(0, 0)`,
  `(1.8797, 0)`, `(1.8797, 0.4)`, `(3.7594, 0.4)`, `(3.7594, 0)`, `(18.7968, 0)`,
  `(18.7968, 4)`, `(0, 4)` at 39.896, 30, 66.836, 45.712, 49.571, 10, 90 and 45
  degrees, eaves at 2, 5.7169, 4.7154, 2, 5.9232, 5.5653, 2 and 2, overhangs 0, 0,
  0.6926, 0, 0, 0, 0 and 0.6482, has 28.833151 m of eaves as drawn and 28.433151
  mirrored. The free edge at the second wall runs from `y = -0.2926` to 3.0236,
  4.5278 high, and its part from 0 to 0.4 is given once more as drawn. Mirrored is
  right. The area is 98.794505 m² in both.
- Refused only mirrored (seed 2): walls from `(0, 0)`, `(1.4146, 0)`, `(1.4146, 1)`,
  `(3.5015, 1)`, `(3.5015, 0)`, `(6.7240, 0)`, `(6.7240, 4)`, `(0, 4)` at 10, 19.790, 45,
  30, 19.872, 22.471, 90 and 45 degrees, eaves at 4.7451, 4.4248, 4.0204, 5.9259, 2,
  3.2163, 2 and 3.9420, overhangs 0, 0, 0.3513, 1.0459, 0.9699, 0, 1.1602 and 0,
  give 46.613991 m² as drawn and "one of two roofs over each other is missing"
  mirrored.
- A dormer whose valley and verge part 0.6 µm elsewhere once the job is moved by
  1 nm (seed 2): 1.653186972 and 1.653187576 m of valley, the sum of the two lines the same.
  It is over the bound of the property and nothing in a price.

- Status: open
- Source: `crates/tectora-core/tests/properties.rs` (`mirror_swaps_verge_sides`, `moving_a_dormer_job_changes_no_total`)
