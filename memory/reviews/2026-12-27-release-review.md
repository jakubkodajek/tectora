# Whole-app review before 0.15.1 (run 2026-12-27-89beed0c)

Reviewed: commit 89beed0c (main 98b47657 plus PR 102; PR 102 merged as
0603825d during the run). Ten reviewers with clean context (UX, UI controls,
roof math, architecture and security, tests, silent failures, performance,
readability of Rust, readability of the frontend and docs, bug hunter on the
upgrade path), then two verifiers (REPRODUCE, RULES) on the serious findings,
then fixers per batch in their own worktrees. Boards, scripts and screenshots
were in `target/review/2026-12-27-89beed0c/` (git-ignored, on the container
only); this file is the lasting record. Fixes: PR 103.

Tier: whole app, time-boxed to two hours by the owner. Round 2 (cross-check)
was replaced by second passes of the math and architecture reviewers on what
they had left out.

## What held

- Roof math: closed forms of gable, hip, pyramid, shed, half-hip, gambrel, L,
  chimneys, windows, openings, four dormer kinds, towers, clad gable, wall
  area and leaning walls agree to 1 mm / 0.01 m2; 450 random joined sets
  without overhang equal union / cos; 450 random L / T / U / Z outlines tile
  their eave outline; CLI and MCP give the same figures on 15 jobs; the
  price-sheet list, the plan sheet and stored offers agree with `calc`.
- Security: all four write routes end in `edit::check_written_from`; 24
  hostile MCP calls, 9 malformed protocol lines, 51 hostile job files, 26
  crafted bundles, 25 odd settings files: refused with a reason, no panic, no
  hang, nothing written outside the library. CSP, capabilities and updater
  checked by reading.
- Concurrency: two AI clients and the app on one job, 75 writes, none lost;
  2,099 random edits with 341 reverts: every refused revert was a real
  conflict.
- Performance: `calc` 3 ms (house with 3 dormers) to 86 ms (200 buildings);
  library of 500 jobs lists in 10 to 30 ms after the first time.
- `npm run check`, vitest, `cargo fmt`, `cargo clippy -D warnings`, the i18n
  sweep and `check_spec` were clean on the reviewed commit.

## Verified findings

Votes: R = REPRODUCE verifier, U = RULES verifier.

| ID | Sev | What | Votes | State |
| --- | --- | --- | --- | --- |
| HUNT-001 | S1 | A building with a direction change (wall without length), turned by a general angle and stored to 1 mm, gets other line codes and once another area (C43 at 65 degrees: 10.5 m of ridge become shed top and abutment; C72 at 80 degrees: 335.44 -> 337.75 m2). MODEL-012. | R, U | fixed in PR 139 (MODEL-026), see "Held" |
| HUNT-003 | S1 (U: S2) | Revert refuses (`material_unknown`) to give back a building of an older job whose walls carry a covering number without a name. INP-007. | R, U | fixed in PR 103 |
| HUNT-004 | S2 (R: S3) | Undo of a deleted building is not saved when the job holds a stored window larger than its face. INP-007. | R, U | fixed in PR 103 |
| UI-001 | S2 | "Pitch to all eaves" pressed right after a refused pitch writes the old pitch onto the other eave walls. | reviewer's browser run only | fixed in PR 103 |
| ERR-002 | S2 | When the change log cannot be read it counts as empty: the AI review banner and history vanish and the job looks reviewed. Breaks ADR-0007; no spec rule (GAP-ERR-001). | R; U: gap | fixed in PR 139 (DATA-010), see "Held" |
| ERR-007 | S2 (R: S3) | Edits accepted one by one (corner deleted beside a window, then the building moved) are refused when one save carries them, e.g. after a save outage. INP-007. Same root as HUNT-004: the save is judged against the last file. | R, U | fixed in PR 139 (INP-007), see "Held" |
| RR-001 | S2 | The warning `break_below_half_hip`, the guide and the UI say such a stored break "is not used"; the core uses it (126.18 -> 124.52 m2). GEO-010. Texts only; the roof follows MODEL-006 (GAP-MATH-005 asks which is meant). | R, U | fixed in PR 103 |
| ARCH-001 | S2 (low) | The settings lock is waited for with no limit (MCP `update_settings`; by reading also four app commands on the main thread). Realistic holder: a slow or dead mapped drive named in a setting. | R | fixed in PR 139 (DATA-011), see "Held" |
| HUNT-002 | S3 | A gable split under the ridge with two overhangs: 0.6 m of eave / ridge differ in half of the turns. MODEL-012. | U | fixed in PR 139 (MODEL-026) |
| HUNT-005 | S3 | MCP `update_edges` refuses any change of a wall with a stored fault; the app saves the same edit. INP-002. | U | fixed in PR 103 |
| RR-002 | S3 | `guide.md` tells AI clients a chimney with an inward corner stops the job; it is cut out exactly. | R | fixed in PR 103 |

Not confirmed: RR-003 as written (a nearly straight corner does get no roof
when the walls have different pitches and an overhang); MATH-001 and ARCH-004
are spec gaps (below).

Unverified S3 / S4, by board: UX-001, UX-003..009; UI-002..007; MATH-002,
MATH-003; ERR-001, ERR-003..006, ERR-008, ERR-009; HUNT-006, HUNT-007;
ARCH-002, ARCH-003; PERF-001..005; TEST-001..009; RA-001..015; RR-004..014.

## Fixed in PR 103 (each batch a merge commit)

- HUNT-003, HUNT-004, HUNT-005 (`fix/hunt-003-005-stored-states`): a revert
  gives back a wall or tier whose covering number the recorded version held
  without a name (one INP-007 sentence amended); windows of an Undo are
  judged against the restored buildings; MCP `update_edges` refuses only a
  problem code the wall did not have. Reviewed apart (LAND all three). Left:
  the revert's excuse is matched by number, not by wall (S4, can move one
  unnamed number between buildings; the count cannot rise); break and
  half-hip faults are judged by code only on every route (INP-002 question);
  `set_part_height` still refuses a stored building height of -1.
- UI-001: "pitch to all" after a refused pitch (`lib/toall.ts`). Left:
  UI-003 (five existing E2E tests assert the opposite: owner's decision); a
  number outside the field's own range followed by "to all" applies the
  stored value.
- Dormer drop (review of 89beed0c..37375fcf): a refused drop goes back to
  the right place after an undone drop; the autosave waits while a drop is
  not judged (`lib/landings.ts`). Left: a nudge whose answer overtakes the
  drop's can leave the dormer off the roof on screen (the file keeps the
  good place); Ctrl+S before the drop is judged; the E2E case "a dormer
  dropped past the verge and dragged on ..." has a fixed 2.5 s hold that is
  too short on a loaded machine.
- PERF-002: the breakdown is asked once per edit (`calculating` flag; 138 ->
  69 requests in one drag).
- ERR-008, ERR-009 (Copy only), ERR-001 (message only; rename still accepts
  names Duplicate refuses).
- UX-002 (export window says the list holds the tiles only; a roof of
  material 0 plus another covering does not show the line), UX-005.
- MATH-002, RR-005: `no_roof_area` no longer blames eaves at 100 m.
- RR-001, RR-002, RR-003 (narrowed), RR-004, RR-006..008, RR-010..013;
  RA-001..011 (first list), RA-015: false or stale texts, comments and docs,
  dead exports and 17 unused translations.

The code reviewer of the merged batches found the two new UI modules missing
from `docs/ui-mcp-parity.json` (fixed) and no behaviour defect.

## Held for the next version (in order)

1. HUNT-001 / HUNT-002 / HUNT-006 with TEST-001. **Fixed 2026-12-30** on
   `claude/project-thread-9yad58` (bbe9b045..6d3c5857, PR 139, not merged): not by
   whole frame steps as proposed here, but by the whole centimetres the drawing
   was made on (MODEL-026 "Whole centimetres", "Buildings turned one after the
   other", "A direction that is said"). `turned_fixtures.rs` is the test.
   - HUNT-001: fixed in PR 139 (MODEL-026): a building with a wall without
     length keeps its lines and area when turned and stored to 1 mm.
   - HUNT-002: fixed in PR 139 (MODEL-026): a gable split under the ridge keeps
     its eave and ridge in the turns the test tries.
   - HUNT-006: fixed in PR 139 (MODEL-026): buildings turned one after the other
     (C63, C66). Its text was lost with the board; the plan took it for these.
   - TEST-001: fixed in PR 139 (MODEL-026): `turned_fixtures.rs` turns every
     fixture and stores it to 1 mm.
   The diagnosis as it was written (math reviewer):
   MODEL-026 leaves two things as rounding left them and the kernel judges
   them at micrometre tolerances: (a) the place of a joint of two in-line
   walls along their line (`crates/tectora-roof/src/drawn.rs:288`, up to
   0.7 mm), (b) the stated direction of a wall without length
   (`edit/transform.rs:105`, `own/walls.rs:129-132`; `PARALLEL_EPS` 1e-9).
   Fix: a joint on a common line goes to a whole number of frame steps from
   its neighbour; a stated direction within the frame's rounding angle
   becomes the frame's. Needs two sentences in MODEL-026 first, then the full
   oracles (5000 property cases, the five captured sets, `turned_cases`,
   `shapes_in_every_pose`). Ordinary houses have no wall without length; it
   comes from the direction-change corner tool, the wall bar's direction
   field, MCP and DACAD-style drawings (C43, C66, C72). Test to add first:
   the probe that turns every fixture and rounds to 1 mm (5 of 106 poses
   wrong).
2. ERR-007 / TEST-003: judge a save step by step (the editor sends the states
   since the last good save, as it does for Undo), or at least name the
   object in the refusal. **Fixed in PR 139** (INP-007): test
   `save_steps.rs::edits_taken_one_by_one_are_taken_in_one_save`.
3. ERR-002 / TEST-007: `Store::activity` returns `Result`; only "not there"
   is an empty log; the editor's `review.unread` state already exists.
   **Fixed in PR 139** (DATA-010): test
   `store/tests/unread_log.rs::a_log_that_cannot_be_read_is_an_error_not_an_empty_log`.
4. ARCH-001: bound the wait for the settings lock; do the folder checks
   before taking it; `update_settings` and `answer_folder_request` are sync
   by an owner decision of 2026-11-23, so making them async is the owner's.
   **Fixed in PR 139** (DATA-011; still sync): tests
   `settings_lock.rs::a_folder_is_checked_before_the_lock_is_taken` and
   `a_change_of_a_folder_ends_with_busy_too`.
5. ERR-003, ERR-004, ERR-005 (exports and attachments under failing disks).
6. PERF-001 (drag asks for a calculation per pointer step), PERF-003
   (shaders recompiled on every 3D rebuild; trial diff showed 20 -> 0 links),
   PERF-005, PERF-004.
7. UI-002 (reason beside the pointer cut by the plan's edge in de / en),
   UI-004..007, UX-001 (AI review banner hides wall changes), UX-003, UX-004,
   UX-006..009.
8. TEST-004..006, TEST-008 (three oracles never run in CI, the CGAL one
   reports a pass without running), TEST-009.
9. RA-011 second list, RA-012 / RR-009 (unreachable calc-error kinds),
   RA-013 / RR-014 (about 2,200 comment lines citing review IDs nobody can
   look up), RA-014, MATH-003, HUNT-007, ARCH-002 (actions pinned by tag),
   ARCH-003.

## Spec gaps (for a decision; not fixed)

- GAP-MATH-001: MODEL-022 says a clad gable's area is beside the roof area;
  every surface adds it into `roof_area`.
- GAP-MATH-002: GEO-009 "rounded once" against the grouped rows O and W
  (sums of rounded totals).
- GAP-MATH-003: roof under a level neighbour's overhang is counted with its
  eave and nothing tells it (39 of 120 random sets with 0.5 m overhang, 0.16
  to 2.45 m2).
- GAP-MATH-004 with MATH-001: what a leaning gable counts as wall and
  cladding, and whether `outside_outline` should fire on a correct leaning
  gable (GEO-010 asks for it by its words).
- GAP-MATH-005: what a stored pitch break at or below a gable's half-hip
  builds (MODEL-006 against MODEL-007's words).
- GAP-ARCH-001 with ARCH-004: the job-text rule is applied on the MCP route
  only; a job from an example is made in two writes.
- GAP-ARCH-002: no rule bounds the wait for a lock outside the library.
- GAP-ERR-001: what a failed read of a job's own files says.
- GAP-UX-001: offer -> ordered with no notice when the roof no longer matches
  the stored offer.
- GAP-HUNT-001..003: jobs folder may be a whole drive; a bundle lacking files
  its manifest lists imports silently; the plan sheet's head has no width
  limit.
- The verifier's side note: a nearly straight wall with two pitches and an
  overhang gets no roof, and the message speaks of "a higher eave".
- MODEL-018's open line about two hip roofs wall to wall reporting `WH` no
  longer holds (it reports `S` 6.0).

## Not covered

Native dialogs, installers, WebKit / WebView2, real macOS and Windows; the AI
panel, check panel, AI connect, bug report and updater in the browser; 371 of
418 controls were not operated by hand; `tectora-cli`, `tectora-drawing`,
`tectora-relay` in the test review; the whole Rust suite, 5000 property cases
and the private captured sets were not run by the reviewers.
