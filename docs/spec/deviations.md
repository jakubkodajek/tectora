# Accepted behaviour and open items

Reviewers and auditors read this file before filing anything. A behaviour
listed here is **not a finding**. It replaces the hand-written
`known-open.md` of each audit.

- `DEV`: what DACAD's core does and the shipped engine therefore gives.
  Evidence is in `docs/core-verification.md` unless a line says otherwise.
  An `enforced` entry has a test that fails when the deviation **stops**
  occurring (`crates/tectora-core/tests/deviation_cases.rs` and the fixture
  tests), so a change of engine cannot alter these roofs unnoticed. For the
  own core (`README.md`) this list is the classes of roofs whose results
  are expected to change; each entry is then decided again.
- `OPEN`: a known defect or a question that waits for a decision (status
  `open`; these are not rules). Report it again only when its state changed
  (fixed, or worse).

When a round fixes or decides an item, edit its line in the same PR.

## DEV: DACAD behaviour that stays

### DEV-001 Mixed overhangs are not the lower envelope of the planes

An overhanging wall stays vertical up to its wall top before its plane moves
in, so hips bend at those heights; the area can be a few percent above the
envelope. 477 mixed-overhang captures are byte-identical.

- Status: enforced
- Kind: dacad-fixture
- Source: DACAD captures; `docs/core-verification.md` finding 1
- Oracle: `crates/tectora-core/tests/dcore_emulator.rs::fixtures`

### DEV-002 Hips outside the building on rare mixed roofs

About 1 in 3 000 random roofs with mixed overhangs and pitches. The result
stays and `OutsideOutline` or `OverlappingFaces` warns (`GEO-010`).

- Status: enforced
- Kind: dacad-fixture
- Source: DACAD core emulator; owner decision 2026-11-02
- Oracle: `crates/tectora-core/tests/check_cases.rs::hips_outside_the_building`

### DEV-003 A face's reported area comes from its own edge list

Not from the merged corners; mostly under 0.3 % apart, flagged by
`AreaMismatch` beyond its tolerance.

- Status: process
- Kind: dacad-fixture
- Source: `docs/core-verification.md` finding 3

### DEV-004 float32 precision far from the origin

An L roof loses 0.05 % of area at (−120, 260) and 1.3 % at (0, −2500). The
core is not shifted; from 2 500 m along x or y the building carries the
notice `FarFromOrigin` (`check::FAR_ORIGIN`).

- Status: enforced
- Kind: dacad-fixture
- Source: `docs/core-verification.md` finding 4
- Oracle: `crates/tectora-core/tests/deviation_cases.rs::dev_004_a_roof_moved_from_the_origin_changes_its_area`
- Oracle: `crates/tectora-core/tests/analytic.rs::far_from_origin_precision`

### DEV-005 Points within 2 cm merge; heights within 1 cm are one level

A corner may sit up to 2.5 cm from its exact place and a face's corner up to
`slope × 2 cm` off its plane (merged apex).

- Status: enforced
- Kind: dacad-fixture
- Source: DACAD core emulator
- Oracle: `crates/tectora-core/tests/properties.rs::merged_apex_corner_is_within_dacad_tolerance`

### DEV-006 Single-line faces

Where a short wall meets its neighbours at a sharp angle the core writes a
face bounded by one line, with a 0.004 to 0.016 m² sliver area and a polygon
that reads as vertical.

- Status: enforced
- Kind: dacad-fixture
- Source: DACAD core emulator
- Oracle: `crates/tectora-core/tests/properties.rs::single_line_faces_are_dacads`
- Oracle: `crates/tectora-core/tests/properties.rs::single_line_face_reads_as_vertical`

### DEV-007 Walls in line are joined before their pitches are compared

Same eave height, overhang and flag: the joined wall takes the first wall's
pitch and breaks. Tectora warns (`MergedWalls`) and keeps each wall's
material (`DEP-003`).

- Status: enforced
- Kind: dacad-fixture
- Source: reverse engineering (`dcore::s1::merge`); owner decision 2026-11-21
- Oracle: `crates/tectora-core/tests/material_split.rs::the_merged_materials_warning_checks_every_pair_and_every_condition`

### DEV-008 Faces come in either orientation

As in DACAD's SO2. Geometry is built from the full extent of a polygon, never
from its first edge or an assumed winding.

- Status: process
- Kind: dacad-fixture
- Source: `docs/core-verification.md` finding 6; lesson 2026-11-08

### DEV-009 Small figures of DACAD's join and cuts

Copied from the audit list of 2026-12-13, not measured again here: skewed
hips about 0.7 % off, a chimney across a hip 0.05 m², Modellverschnitt piece
areas, hipped bay slivers, a dormer abutment 6 cm, an opening side exactly on
a swept roof's ridge. Each is DACAD's figure unless a fixture differs. A
chimney deduction or any other figure that depends on where the job lies is
not covered by this line: that is `GEO-008`.

- Status: process
- Kind: dacad-fixture
- Source: audit 2026-11-21 `final/known-open.md`; audit 2026-12-13 `known-open.md`

### DEV-010 The core's result depends on position, turn, mirror, scale and start corner

DACAD's tolerances are absolute and near-simultaneous events follow the
input order, so the same building moved, turned, mirrored, scaled or entered
from another corner can differ: a 7-wall hip roof moved by (39.68, −15.09)
gives 123.0159 against 123.0571 m², mirrored roofs differ by up to 10 cm of
hip or valley and up to 2 m of wall abutment. Each failing case run in the
emulator is byte-identical to DACAD. The properties that would forbid it
(`rotation_does_not_matter`, `start_vertex_does_not_matter`,
`mirror_swaps_verge_sides`, `translation_does_not_matter`, `scaling` in
`tests/properties.rs`) are ignored for that reason. How much of this a
whole job may show is `GEO-008`. The move is a fixed case (`DEV-004`); a
turn, a mirror and a start corner have no fixed case yet.

- Status: process
- Kind: dacad-fixture
- Source: DACAD core emulator; ignore reasons in `crates/tectora-core/tests/properties.rs`

### DEV-011 Hips cross at low pitch and centimetre overhangs are shortened

A 4-gon at 15° with a 2.5 cm overhang gives faces of 14.5 m² instead of
10.29; 4 × 15.09 m at 15° with a 3 cm overhang gives 127.40 m² instead of
63.69; an overhang of 1.15 cm is shortened. Confirmed in DACAD; the wider
one-pitch properties in `tests/properties.rs` are ignored for it. Such roofs
must carry a `GEO-010` warning.

- Status: partial (the long narrow roof is a fixed case; the 4-gon and the
  shortened centimetre overhang are not)
- Kind: dacad-fixture
- Source: DACAD; ignore reasons in `crates/tectora-core/tests/properties.rs`
- Oracle: `crates/tectora-core/tests/deviation_cases.rs::dev_011_hips_cross_on_a_long_narrow_roof_at_low_pitch`

## OPEN: known, waiting

Copied from the audit list of 2026-12-13 and `memory/progress.md`; check the
state before relying on a line.

### OPEN-001 Joined roofs depend on the job's position

Audit 2026-12-13 MATH-101 to MATH-103. Whether it is a defect waits for
`GEO-008`; PR #86 carries a fix.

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
`properties.rs::face_areas_are_not_negative`, ignored), and a joined job
can show a negative building total as complete (audit 2026-12-13 MATH-102).
The face carries `CutExceedsFace` (`GEO-005`); what the result should be is
not decided.

- Status: open
- Source: `crates/tectora-core/tests/properties.rs`; audit 2026-12-13

### OPEN-008 Where the own core's overhang definition is not used or not settled

Inside its scope `roof()` gives the roof of the definition of `MODEL-017`
wherever that decides it (Fable decision 2026-12-22). These things remain.

**Undecided roofs keep the sweep's.** The definition leaves a roof
undecided where rule 2 drops a part of a declared overhang (a), where a
plane is roof outside the walls that its walls do not carry, or ends square
with a step (b), and where two lines cross in front of a gable (G4). There
the sweep's roof stays, no roof is refused for it, and the definition's
tentative figure (its construction carried through all the same) is
evidence only. Of the generated roofs the sweep builds:

| roofs | undecided | figures differ | why | largest difference | median |
| --- | --- | --- | --- | --- | --- |
| 20,000 houses | 88 | 12 | 8 G4, 4 (b) | 0.595 m² (h/2026/10011) | 0.36 |
| 54,000 plates | 2,139 | 1,495 | (a) | 7.849 m² (4/1/5469) | 0.68 |
| 30,000 mixed | 22 | 5 | (b) | 3.811 m² (2/21/3591) | 0.50 |

The houses are h/2026/1914, 2081, 2640, 4465, 6414, 9751, 10011, 13495,
14809, 18083, 18512 and 19057. Worked example, the captured roof R2_0170:
over the strip `[2.05, 2.85] x [-0.8, -0.65]` the plane of the lower south
wall lies under a plane that wraps round the corner in front of it; rule 1
keeps the strip and rule 2 does not join it to its wall, so the tentative
roof leaves it bare, 156.3537 m². The sweep roofs it, 156.4822, and so does
DACAD: where the two agree on a captured roof that is evidence for the
sweep there.

**Planes a few cm apart: whether a band this low over a roof is built.** On
the captured roof R2_0836 the plane of the higher south wall is 1 cm above
the bay's plane behind which its band is carried. By the definition the
band is roof over the bay's roof, 1 cm above it, and both count: 126.9514
m² as drawn, 0.7752 m² more than the sweep's (126.1762), where DACAD has
126.2069. No roofer builds two roofs 1 cm apart, but `DRAWN_EPS` (5 mm)
does not make them one plane. It gets its own decision with the rule that
merges nearly coplanar planes; no tolerance was changed for it. Of the same
kind, below `DRAWN_EPS`: on h/2026/3894 a band lies 3.7 mm over the plane it
is one with as drawn, and its side, 1.3613 m of oblique verge, is booked on
top of the hip it lies on: one surface has no line inside it (`MODEL-017`,
rule 1), so that verge is a defect.

**A wall whose eave rises out of the roof** (`MODEL-024`). On 2/21/5432 the
walls' roof carries the plane of the wall `(10,0)-(10,1)` behind its line
only up to an eave of 4.225251; above that the roof is undecided (b) and
the sweep's. The sweep still lets the plane bound the corner of its
overhang up to 5.091276, the level line of the two planes beside it, and
above that takes the wall without its overhang, the strip `[10, 10.5]` of
two planes at once: `2·0.5·0.918724 + √2·0.5·0.640314 = 1.371494` m² of
roof, from 116.631665 to 115.260171. That is the notice of a left-out
overhang (MODEL-024), not the band's rule, and it is a real jump: the
1.371494 m² that vanish belong to the two planes beside, which do not
depend on the wall's eave. Decided, not built (Fable decision 2026-12-22,
math review own-core-75, GAP-MATH-001): a plane that passes along such a
wall goes on over its strip also where the wall's own plane is no roof,
with the notice that the eave is not reached; a plane that rises to the
wall stays left out, because it would end in a free top edge beyond the
wall. Building it moves the pinned L of
`an_overhang_whose_eave_is_above_the_roof_is_left_out` by 2.25 m² of plan,
a decided change of an expected value to be named in the pull request.

**A gable's verge under a higher overhang** (math review own-core-71,
GAP-MATH-002). A sloping side under a higher plane that goes on over it is
a wall valley at the end of a strip and a verge on the wall line or eave
line of a gable. The geometry is one, the rule is by the kind of wall. The
verge is kept at the gable because the hand-derived gabled bays have it. A
captured roof with a gable-fronted bay under a higher eave decides it.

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
houses still refused, 37 of 20,000 (0.19 %; 115 before), are 21 with an inside
corner or a joint in line whose eaves are level and planes apart, 15 with
overhangs that close or touch and 1 with one eave height; the 17 with an inside
corner between two pitches are the definition's since 2026-12-23
(`MODEL-017`). With them the scope has 322 more houses, 77 with another area,
and 365 more mixed roofs of 30,000, 117 with another area, 13 newly built and 7
newly refused (2/21/577, 2/21/1469, 2/22/1393, 2/23/1857, 3/21/2440, 3/21/3195,
3/23/3486): of those seven the roof before lacked a layer of up to 20.39 m².
Of the 15 seven have a level recess whose filled walls are out of the scope: on
two the definition has other figures than the sweeps
(h/2026/379 and 15653, whose filled walls have level eaves with planes apart),
on five it gives no roof (in front of a gable: 7931, 11422, 13516, 14668,
17583). On two the recess is not filled because the eave outline would move
(8547, 9908), and six have no level recess (`MODEL-017`). A bare step beside a
level recess the sweeps build is 0.03 to 0.05 m² (h/2026/13805, 14128).

Two mixed roofs among them (2/22/3738 and 2/23/381) differ by 0.04 and 0.01 m²
between the two hands of the plan as long as the sides of the pieces a face is
cut into decide what stands behind a band.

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

- Status: open
- Source: `crates/tectora-roof/src/roof/mod.rs` (`roof`), `crates/tectora-roof/src/roof/outside/carry.rs` (`undecided_here`); Fable decision 2026-12-22; Fable review 67, 2026-12-22
