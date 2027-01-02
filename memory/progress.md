# Progress log

Append-only. Newest entry at the bottom. Read the last 2-3 entries at
session start.

Template:

```
## YYYY-MM-DD - <slug>
- Done: what changed (commits, PR)
- State: make check green/red; branch; PR
- Next: the single next concrete step
- Blockers / open questions:
```

## 2026-11-07 - state-at-agent-setup

Snapshot of the repository when the agent setup was added, so the first
sessions that use it know where things stand.

- Done before: Tectora 2 on `main` (#15), Settings screen (#10), localized
  errors (#9). The roof core is DACAD's own core (`dcore`) with the
  Modellverschnitt for joined roofs; see `ROADMAP.md` "Done".
- Open PRs against `main` (2026-11-07): #16 signed releases and in-app
  updates, #17 property counterexample triage, #18 AI change review in the
  library, #19 library of past roofs, #20 edit roof objects in plan and 3D
  (#25 stacked on it: roof windows in 3D), #21 read technical drawings over
  MCP and score drawing-to-roof builds, #22 E2E tests for every button,
  #23 warning for merged in-line walls, #24 calculation breakdown, #26
  reviewer agents and `tectora-review`.
- State: on `main` + #26, `cargo test --workspace --exclude tectora-app`
  green (Linux container without WebKitGTK), `npm run check` 0 errors,
  `npm test` 56 passed. `contrast.py` reports 2 failing pairs (accent on
  surface 4.21:1, accent on accent-soft 3.70:1), which is why `make sweeps`
  is not part of `make check` yet. CI (`desktop.yml`) does not run
  `cargo fmt --check` or clippy; `make lint` does. `cargo fmt --check` is
  clean; clippy gives 33 warnings (25 in `edit/calc.rs`), not denied.
- Next: fix the two contrast pairs, then add `sweeps` to `make check`.
- Blockers / open questions: GitHub Actions on Jakub's account failed
  before any step in `dev_template` on 2026-11-07 (likely billing or
  minutes); check that the new `agent-config` workflow runs here.

## 2026-11-07 - agent-setup
- Done: AGENTS.md (canonical) + CLAUDE.md imports, build-pipeline agents
  (planner, test-engineer, implementer, bug-hunter, docs-keeper), skills
  `tectora-feature`, `tectora-bug-hunt`, `tectora-handoff`, `tectora-adr`,
  path rules, hooks, `memory/`, `docs/architecture.md`,
  `docs/agent-workflow.md`, ADRs 0001-0003, REVIEW.md, Makefile,
  `scripts/sync_agents.py` with Codex/Copilot copies, `agent-config` CI.
  Branch `claude/agent-memory-setup`, stacked on #26.
- State: see the PR for the `make check` output.
- Next: merge #26, then this PR; run `tectora-feature` on the next ROADMAP item.
- Blockers / open questions: none.

## 2026-11-08 - ai-connect-and-mcp-audit
- Done: one-click Connect for Claude Desktop (incl. Windows MSIX copies),
  Codex and Antigravity (`tectora_core::assistants`, ported from Buzzdome);
  MCP parity fixes: update_edges `clad`/`direction_deg`/`all` keeps gables,
  edit_walls move_point carries direction changes, transform_items `align`.
  PR #29.
- State: `make check` exit 0; `npx playwright test mcp` 27 passed.
  `app/src-tauri/src/lib.rs` not compiled here (no WebKitGTK).
- Next: test Connect on Windows with the MSIX Claude Desktop; tectora-review.
- Blockers / open questions: none.

## 2026-11-08 - clear-canvas-and-face-pitch
- Done: editor "Clear all" (toolbar, confirm, undo; deleting the last part
  now clears too) + MCP `clear_roof` (`tectora_core::edit::clear_roof`);
  plan writes each face's pitch and area at its centre along its eave
  (`app/src/lib/facelabels.ts`), hidden with the dimensions toggle and while
  the breakdown shows face numbers.
- State: `make check` exit 0; `npx playwright test objects mcp editor` 63 passed.
  `make sweeps`: the 2 dark-theme accent contrast failures predate this change.
- Next: export of the plan picture and the German line list (other thread).
## 2026-11-08 · Export for the offer (plan sheet + price-sheet text)

- Done: `tectora_core::export`: the text list in the format of DACAD's
  "Liste" as TERRAN's Slovak-patched build writes it (verified against
  DACAD under Wine; `m˛` glyph and Slovak group names on purpose, the Excel
  price sheet parses them), and an A4 plan sheet (lengths, areas, pitches,
  totals) as SVG and a hand-written PDF. Export dialog in the editor (PDF,
  PNG, copy image, copy text), Tauri commands + ui_bridge, MCP
  `export_list` / `export_plan`.
- Known gaps: wall-area ("Stena") groups, dormers as their own roof number,
  one hole entry per face, DIN Norm group only for one material.
- Next: Jakub checks the pasted text in the real Excel sheet.
- Blockers / open questions: none.
## 2026-11-08 · Price-sheet text = TERRAN's DACAD list

- Done: the text list is the list TERRAN's DACAD writes for the price
  sheet, byte-identical for a real job (L-shaped hip roof): only
  `STREŠNÉ PLOCHY`, `PLOCHY` (wall area `Stena : 1` from the wall stage,
  then material totals) and `LÍNIE` (totals only); lengths and areas
  requantized through `%10.5f` like DACAD's SOL (32,313 m, not 32,314 m).
  The old long list (all sections, members) is gone on Jakub's request: it
  pushed faces past row 115, beyond what the Excel sheet sums. Dormer faces
  no longer overflow the face name (were `wall_offset + usize::MAX`).
  Test `every_kind_of_roof_exports_a_list_the_price_sheet_reads` runs 34
  roofs (all examples × dormer, chimney + window, clad gables + metal +
  manual face; two buildings; flat) through the sheet's formulas.
- Open, not verified against DACAD: dormer face numbering (`Z<parts+1>.nn`),
  `Stena` for joined roofs and with dormers, the `Škridla - -Norm` line when
  windows make the DIN area differ, the head line (DACAD writes the .dad
  path; the sheet reads Partner/Realizátor/Koncový from it).
## 2026-11-08 - building-height
- Done: "Výška budovy (okap)" field in the roof definition bar (selected
  building; empty with "různá" when its walls differ) and MCP
  `set_part_height`, both `tectora_core::edit::height::set_part_height`:
  every wall at the eave height, its breaks and half-hip moved by the same
  amount, dormers / chimneys / hand-drawn lines on the building by the
  building's shift. Pure input, no roof math changed.
- State: `make check` exit 0, `make sweeps` clean; e2e joined, fields, mcp,
  i18n, editor passed.
- Next: Jakub tries it on the two-hip-roof job from his screenshot.
## 2026-11-08 - input-and-deep-audit (branch claude/project-thread-6k6mz9)
- Done: number fields via `use:numeric` (typed values kept on a click
  elsewhere, decimal comma, bounds); Building vs Manual face told apart and
  "make it a building"; joined roofs readable (dashed lines under a higher
  roof, "joined to" from the core, `covered` warning); 3D gable from the
  polygon's full extent. Deep audit with the six reviewers (73 findings,
  board target/review/2026-11-08-ebf4a0c-deep/summary.md), verified, all
  fixed in seven branches merged here; re-check 67 fixed + 6 partly, the
  partly ones and an autosave/AI save race fixed afterwards. Edge-case
  classes 1-9 in `.claude/skills/tectora-review/edge-cases.md`.
- State: `make check` exit 0, full E2E green (see PR).
- Next: DACAD runs for window_bigger_than_face, rows/grid_4x2 and a dormer
  off the roof (review tests/); Jakub decides count limits, trash restore
  button, `after` in the activity log, P16 test expectation.
- Blockers: app/src-tauri is compiled only by CI (no WebKitGTK here).
## 2026-11-08 · DACAD input limits

- Done: core input problems for pitch outside 2-178°, negative eave,
  pitch break below the eave or twice at one height (`EdgeDef::problems`,
  `MIN_PITCH_DEG`/`MAX_PITCH_DEG`); MCP `create_project` defaults and
  `update_edges` refuse them; roof bar bounds; cs/sk/en/de messages.
- State: `make check` exit 0; e2e `editor fields mcp errors` 77/78, the
  failing `MCP parity › building height` also fails without this change
  (PR #39 base).
- Next: gap analysis doc lists the other DACAD gaps; Jakub chose only
  limits + building height for now.

## 2026-11-09 · Resize any chimney or roof opening

- Done: the object bar edits every chimney / roof opening through its box
  along the first side (`openingBox` / `reshapeOpening`, port in
  `tectora_core::edit::openings`); before, a chimney placed on a slanted
  wall, aligned, rotated or mirrored lost its size fields ("edit in job
  file"). MCP `update_opening` (chimney, roof opening, window) for parity.
- State: `make check` exit 0, `make sweeps` pass, preview screenshot in
  project files `chimney-resize-2026-11-09/`.

## 2026-11-10 · Roof windows in the export

- Done: list gets DACAD's `STREŠNÉ OKNÁ` section and one deduction row
  per window (`Z1.01/k`) and per chimney/opening (`Z1.01:k`, slope
  length); gross `-Norm` row dropped (DACAD default norm is none); plan
  sheet draws windows, chimneys, openings with their deductions, dormer
  footprints and hand-drawn faces/lines. Evidence: DACAD runs P3a/P3c
  under Wine (PR #43).
- State: `make check` exit 0.
- Next: window with a corner on a hip/ridge is not deducted (review
  ERR-010); `KOMÍN / OTVORY` list section; Jakub to try a paste with a
  window in the real price sheet.
- 2026-11-10 (later): plan-sheet labels (line lengths, cut-out areas, face
  labels) keep clear of every line and label; a window whose corner lies
  exactly on a ridge/hip/valley is deducted again (review ERR-010). DACAD
  evidence: window records sit under a wall and DACAD takes w×h off that
  wall's face wherever the window lies (moved-record runs under Wine).

## 2026-11-10 · dormer window (branch claude/project-thread-j9381s)

- Done: DACAD-style dormer window (type tiles, plan, side section) opens when
  a dormer is placed and from the dormer bar ("Upravit vikýř"); front wall
  height above the roof, depth and ridge length set the eave height; roof
  pitch, slope lengths and rise follow. Core `edit::dormers::{section,
  eave_for, host_slope}` (closed form, checked against DACAD's dialog numbers
  for a shed dormer and against the calculated roof for all 7 kinds), TS
  mirror parity-tested, Tauri/bridge `dormer_host`, MCP `section` and
  `wall_height`/`depth`/`ridge_length`.
- State: `make check` exit 0, `make sweeps` clean.
- Next: Jakub's dad tries it; DACAD's dialog also has separate front and
  side overhangs and a back width for the trapezoid dormer (not ported, one
  overhang as before).

## 2026-11-10 · dormer overhangs and trapezoid back width (same branch)

- Done: separate front overhang (front wall) and side overhang (cheeks) in
  `DormerParams` (`overhang`, `side_overhang`, read back from the edges, so
  old jobs keep their one overhang), the dormer window (front overhang in the
  section, side overhang in the plan), the dormer bar and MCP
  (`overhang` sets both, `front_overhang` / `side_overhang` apart). Trapezoid:
  `section.back_width` (shed roof width where it meets the roof) and
  `pitch_for_back_width` / `solve` set the cheek pitch from it. The section
  of a trapezoid whose shed roof meets the roof before the cheeks close now
  takes its depth from the shed plane (it wrongly assumed a ridge before).
  All checked against the calculated roof (depth, ridge, back width) for 4
  overhang pairs.
- Evidence: DACAD dialog resources (Schleppgaube 1259 side / 1265 front
  overhang; Trapezgaube 1245 top, 1247 base, 1248 cheek pitch) and the
  decompiled dialog init (type 2 = Trapezgaube, needs top < base width).
  Not verified with a DACAD run: whether DACAD's trapezoid puts the cheek
  eave lower than the front (its picture shows a trapezoid front wall).
- State: `make check` exit 0, sweeps clean.

## 2026-11-10 · whole-app architecture, UI and UX review (branch claude/project-thread-tnm6jz)
- Done: review with ux and arch reviewers on Fable 5.2, ui and error
  hunter on Opus 5.5, five verifiers (one lens each); board
  `target/review/2026-11-10-8cd1db0-ux/` (70 findings, 17 of 18 S1/S2
  verified). Fixed: ARCH-053 (pitch-break / dormer-wall limits), ERR-005
  (torn change-log line), ARCH-043 (dialog:allow-save), ERR-007/008 (MCP
  part index and unknown keys refused), ERR-004, UI-002, UX-011, UX-013,
  ERR-003, UI-001, UI-019, UX-017.
- State: `make check` exit 0; full E2E 211 passed; new `guards.e2e.ts`.
- Next: Jakub decides the clarity redesign (wall bar "More", one term
  "Budova", Back vs undo, copy for Excel in Results), ARCH-052 (ask before
  an AI moves the jobs folder) and the core edit-operation refactor
  (ARCH-042/045/046). Roof windows (ERR-001/002/010) are in their own thread.

## 2026-11-10 — clarity redesign and AI permission prompts (PR #45, round 2)

- Done (Jakub's decisions 1-5): wall bar shows only everyday fields, the
  rest behind "Více"; one term "Budova" ("Budova 1", "Budova 2", older
  default names shown the same); "Zpět" only for undo, labelled delete
  buttons, dormer delete asks; Results has "Kopírovat pro Excel" (bytes
  identical to the export list) and an "On the roof" list with deductions;
  an AI client's folder change is a request the user allows in the app
  (`settings.folder_request`, Tauri `answer_folder_request`); MCP tools carry
  readOnly/destructive annotations and Connect AI explains how to stop
  Claude and Antigravity asking at every step.
- State: `make check` exit 0 (UI 197 tests), `make sweeps` exit 0, full E2E.
- Open for Jakub: paste the copy into the real TERRAN price sheet once (the
  sheet is not in the connected folders); should core/MCP default part names
  become "Budova N"; a core field for deduction totals; `openings.ts` still
  picks the window face with its own probe instead of the core's.

## 2026-11-14 - building height, roof placements, dormer flicker, join fixes (branch claude/project-thread-syyw67)
- Done: building height separate from eave height (`RoofPart.height`,
  eaves may sit lower); distances from eave and side for every roof object
  (`edit/position.rs`, MCP `place_item`, plan dimension lines); bigger
  dialogs and Properties by double-click / right-click with Cancel/OK;
  dormer 3D flicker fixed; joined buildings: walls under 1 cm are a
  `zero_length_wall` problem, a building the core fails on alone no longer
  takes the other roofs (`without_failing`), Modellverschnitt edge budget
  stops the OOM on slightly turned wings. Six reviewers + two verifiers on
  board `target/review/2026-11-14-cd283f7/`; all confirmed findings fixed.
  MCP `calc` reports `problems`, exports refuse a job with a left-out or
  failing building.
- State: `make check` exit 0 (Rust 370 passed, UI 217), E2E placement 6/6.
- Next: Jakub reviews the PR; decide on the departure from DACAD's
  all-or-nothing run (decisions.md 2026-11-14). Open review items in the PR.
- 2026-11-14 (fix plan `lowered-eave`, review board `2026-11-14-9d5d68c`):
  departures from the core's result now run as one chain in
  `openings::generate_valid` (merged planes, lean-to wing, sweep), each only
  where the core stops and only after `check::sound`; objects and a far
  second building no longer change the roof, turned buildings give the same
  figures, hipped jog / L / wing keep the standard roof, a departed roof
  has a wall area, cut and sweep budgets stop the hang on combs.
- State: `make check` exit 0 (Rust 410 passed, UI 219), `make sweeps` pass.
  Reproducers: err001 141 jobs all calculate (42 with
  `not_calculated_by_core`); fuzz 209 jobs, 137 calculate, 72 keep the
  core's error (no departure passes the self-check).
- Open: two or more low wings and L-shaped low arms keep the error (one
  cut per building); departures only for buildings standing clear of the
  others; a dormer left off a departed roof gets no warning;
  `tests/invariants.rs` now skips departed roofs (needs Jakub's sign-off).

## 2026-11-14 - closed 3D buildings and a whole-app sweep (branch claude/project-thread-14l1th)
- Done: 3D walls go from the ground to the roof's underside over the wall
  line (`scene3d.wallUnderRoof`), which closes the gap under the roof and
  the stacked walls of a raised building height; stacked dormers keep their
  own walls. Review run `target/review/2026-11-14-f5d9531/` (UX, UI, arch
  and security, tests, silent failures; roof math left to the core thread).
  Fixed: zero-area chimney / opening (MCP refusal + `bad_size` problem),
  plan sheet foot wraps instead of dropping line totals, new job ids under
  a library lock, all-or-nothing delete and restore, synced saves, library
  listing within 500 ms per job (`figures_pending`), `refused` error code
  for core refusals, dash for a roof that is not calculated, wall bar
  limits, double click opens the pressed row, undo keeps the selection.
- Open for Jakub: MCP `path` arguments reach any file (ARCH-002); a field
  added without a format-version bump is dropped by the previous release
  (ARCH-003, building height in 0.7.0); Export dialog shows the raw
  price-sheet text (UX-003); pitch over 90° only marked, not refused.
- Open, not started: ARCH-004 (edit operations copied in TypeScript),
  ARCH-005, UX-004/006/007/008/011-015/017-020, TEST-002..008, UI-006/007/009.
  The calculation still has to leave out a zero-area chimney from an old
  file (`cleaned()` in openings.rs, core thread). ERR-001 (ordinary edits
  ending in a roof error) is with the core thread.

## 2026-11-15 - ARCH-004: the editor calls the core (branch claude/project-thread-14l1th)
- Moved to core commands (`commands.rs`, Tauri, `ui_bridge.rs`, `api.ts`): calculation helpers (`roof_helper_context/preview/apply`, `edit::helper`, also behind MCP `roof_helper`), round-roof arc (`round_arc`), opening reshape / chimney from rectangle / face area / regular polygon / part centre / merge of a dropped corner / drawn footprint without repeats (`item_geometry`), part transform and wall shift (`transform_part`, `offset_wall`). New `edit/helper.rs`, `edit/corners.rs`; `lib/latest.ts` (debounced, newest answer wins) for live figures.
- Deleted TypeScript: `roofcalc.ts` (+ test), `oppositeWall`, `spanBetween`, `reshapeOpening`, `chimneyFromRect`, `faceArea`, `offsetWall`, `regularPolygon`, `partCentre`, `mergeDroppedCorner`, `withoutRepeats`; 21 `editparity` ops left with their copies (fixture and `edit_parity.rs` unchanged).
- Still in TypeScript, on purpose (drag-time presentation) or not yet moved: see ADR-0005 (Proposed). Not yet moved: `dormers.ts` dialog logic with `roundroof.ts`'s arc (DormerBar/DormerDialog read it synchronously in `$derived`; needs both components restructured around async answers, see ADR-0005) and `buildingHeight` / `freezeHeight` in the wall bar's edits (needs a serial edit queue).

## 2026-11-15 - the rest of the 2026-11-14 review findings (branch claude/project-thread-14l1th, PR #48)
- Done: an AI client reads a file outside the jobs folder and the drawings
  inbox only after the user allowed that file in the app (`file_request`,
  `allowed_files`; ARCH-002, Jakub's choice). Format version 3 with kept
  unknown top-level keys and a schema-hash guard test (ARCH-003, ADR-0004
  Proposed). One calculation per request (ARCH-006). svg / xls / doc shown
  in their folder (ARCH-005). Editor: eave line, typed angle, lengths while
  drawing, labels of several buildings, keyboard stepping, placing bar.
  Results and export: translated table of the copied list, line names,
  pitch over 90° refused at input, AI review shows the change beside each
  wall. Tests: E2E run slots, MCP parity requires a change, codes tied to
  UI texts, round roof closed forms.
- State: `make check` exit 0, `make sweeps` pass, Playwright 296 passed.
- Open for Jakub: accept ADR-0004 and ADR-0005; remove or rewrite the old
  ignored property `face_areas_are_not_negative` (replaced by
  `a_negative_face_area_always_carries_cut_exceeds_face`); whether the
  round-roof reference runs become a committed fixture (now read through
  `DACAD_ROUND`). Not done: `dormers.ts` still copies `edit::dormers`
  (ADR-0005 inventory); unknown keys below the top level are not kept;
  Tauri-only behaviour (watcher, quit guard, updater) has no automated test.

## 2026-11-15 - several low wings, cm-turned buildings and the audit's core findings (branch claude/project-thread-lnaes1, PR #50)
- Done: bounded multi-wing peel (`wing_split.rs`, up to 4 wings) with an
  explained-overlap branch in `check::sound` (Jakub's decision); `straighten.rs`
  snaps cm-rounded turned outlines by at most 1 cm (Jakub's decision); the
  departure chain runs in the building's local frame within one budget of
  64 core runs (`budget.rs`); `DormerOffRoof` on departed roofs; stale ridge
  index panic in `drop_short_junction_hips`. Audit 2026-11-15 core findings:
  six new warnings (`doubled_line`, `far_from_origin`, `no_roof_area`,
  `objects_overlap`, `dormer_above_roof`, `inside_another`), checked fallback,
  chimney without height, material 0 in totals, dormer deduction, ridge under
  a chimney with a joined wing, sweep level cap, neutral no-end text.
- State: `make check` exit 0, `make sweeps` pass; 209-job fuzz corpus and all
  105 DACAD fixture projects unchanged. Reviews: target/review/core-leftovers-r1,
  -r2, audit-core-r1 (copies in /mnt/project-files/core-leftovers-2026-11-15/).
- Open for Jakub: run the standard core in the building's local frame
  (origin independence); MATH-002 cross-building overlap warning (patch in the
  project files, changes the expectation of `joined_buildings_are_sound`);
  DACAD runs for the ridge-height pitch break, `two_touch_high`, a row of two
  equal houses (verge at the shared wall), material 0 in the list, and the
  flush L-shaped low arm.

## 2026-11-15 - pre-release audit findings in the editor, MCP tools and export (branch claude/project-thread-14l1th)
- Done (audit board /mnt/project-files/audit-2026-11-15/, IDs are the
  audit's own): ERR-001, HUNTC-003 (MCP writes only), MATH-005/006,
  MATH2-004, HUNTC-001 (MCP only), HUNTC-005, ERR-007, ARCH-001, ARCH-005,
  HUNTIO-003, ERRU-001/002/003/005/006/008/009/010, UI-001, UI-010,
  UX-001..012. A typed wall length goes through the core
  (`edit::corners::set_wall_length`) and keeps right angles; the library
  has a trash with restore; an offer job lists its stored area.
- State: `make check` exit 0, `make sweeps` pass, Playwright 319 passed.
- Open: ARCH-009 (PNG over MCP is refused with a reason; a real PNG needs a
  rasteriser dependency such as resvg, owner's decision); the editor's own
  save does not refuse a window larger than its face (it would break
  autosave); core `transform_part` still stacks a mirror with copies > 1
  (parity fixture case 3102 encodes it, changing it is a human decision);
  change-log stamps are not unique per job (store.rs, audit thread).

## 2026-11-15 - pre-release audit 0.9.0 and its core/io fixes (branch claude/project-thread-82j058)
- Done: whole-app audit with the six reviewers, two bug hunters and
  verifiers (run 2026-11-15-9d6c06c; summary and boards in the project files,
  `audit-2026-11-15/`). Fixed here: half-hip pitch under 2° or below the
  eave is a problem, not a core panic (ERR-010, HUNTC-009); crossing walls
  of one building are a problem (HUNTC-002); roof defaults stay in the
  range a new wall accepts (HUNTIO-007); MCP answers a non-UTF-8 line and
  batches (ERR-002/003); a second AI revert goes one more step back, a
  failed save logs nothing, log times increase (HUNTIO-002/005, ERR-008,
  ERRU-009); bundles export only what import accepts, atomically, and bring
  no unchecked history or program files (ARCH-003, HUNTIO-004/006/014); a
  removed file returns to its own job and a vanished jobs folder is not
  re-created (HUNTIO-010/011); folder link plus `..` and UNC paths no longer
  slip past the AI file check (ARCH-002/006).
- State: `make check` exit 0 (500 Rust tests, 226 vitest, UI build).
- Open: the other S2/S3 findings in the audit summary's fix order (MATH-001,
  MATH-002, MATHC-001, HUNTC-003/007, MATH2-005, ERR-001, ERRU-005/010,
  TEST-003/009 and the UI/UX S3 list); DormerBar still lets a half-hip
  pitch go down to 0.1°, which is now reported as a problem.

## 2026-11-21 - sheet metal colour, tiles area check, roof line details (branch claude/project-thread-46ju0l)
- Done: faces of a material other than tiles have their own colour token
  (`--mat-sheet`, `--mat-stone`, `--mat-slate`, `--mat-solar`) in 3D, as a
  tint in the plan and as a swatch in the Results material table. Checked
  that sheet metal is not in the tiles' area (results `area_by_material`
  and the price-sheet list rows): test `sheet_metal_is_not_counted_as_tiles`;
  DACAD also keeps one area group per material. New core `lineinfo`
  (each line's length, plan length, slope, end heights, bounded faces) in
  the UI calc result and as MCP tool `line_details`; hover or click a roof
  line in plan or 3D shows the `LineInfo` card and draws the line amber
  (`--line-hl`, `--line-hl-edge`).
- State: `make check` exit 0, i18n sweep clean, contrast pass.
- Material check (Jakub: "really important"): `tests/material_split.rs`
  puts every wall of every example variant (dormer, chimney + window,
  clad gables + breaks, two and joined buildings) in sheet metal in turn:
  only its own faces change material, the roof is unchanged and the split
  adds up; list rows equal the results. Found: two walls in line with the
  same eave height and overhang but different materials are joined into
  one plane (DACAD's collinear merge ignores material), so the second
  material vanished silently. Jakub chose to split such a plane per wall:
  `material_split.rs` cuts its faces square to the wall line where the
  material changes (strip per wall, deductions placed per strip, lines
  crossing a cut split); `merged_materials` is only the fallback where the
  split cannot be exact. Closed-form tests (hip strip 6.125/cos 35°, gable
  middle strip 4 × 4.5/cos 40°, windows + chimney across the cut). Lean-to
  overhang at the house wall checked: not counted when the roofs join; a
  house without overhang and a steep lean-to do not join and count it
  (told Jakub, PR #54 thread owns overhang rules). Hand-drawn faces always
  count as material 1.
- Open: line details have no keyboard path in the plan (the Calculation tab
  and MCP cover the figures); a pinned card closes with Esc, × or a second
  click on the line, not with a click on empty plan.

## 2026-11-21 - verification of every roof calculation (branch claude/project-thread-5ugj01)
- Done: DACAD parity rerun (dcore byte-exact on 1 967 DACAD SO2/INT
  captures from the project files; samples 29/34 as before), and an
  independent check of 3 619 roofs with the new `verify_calcs` example
  (face area vs polygon, pitch vs plane, chimney deduction vs plan cut,
  plan coverage, results = breakdown = price-sheet list = stored result).
  Fixed: joined faces on swept roofs dropped their window/chimney
  deductions (list took a window off twice); wing windows' face index.
  Guard: `tests/calc_consistency.rs`.
- State: `make check` exit 0 (618 Rust tests, 263 vitest, UI build).
- Open (DACAD behaviour, reported to Jakub, not changed): face areas of
  skewed hip faces up to ~0.7 % under their polygon; chimney deduction
  across a hip up to ~0.05 m2 off the plan cut; joined-roof pieces
  (Modellverschnitt) book areas by DACAD's rules, up to several % per
  piece; a hipped bay whose front plane lies ~2 cm under the house plane
  (Jakub's test job) counts ~0.3 m2 twice in slivers; a cut larger than
  its face on joined buildings still gives a negative face (warned).
- Rounds 2-4 (Fable review + bug hunt each round, fixes with failing-first
  tests): stored-result refresh (`Store::refresh_stored_result`, sidecar
  `.activity/<id>.result.json` with up to 16 origins by `taken_ms`; origin
  only when this engine gives the figures for the design, at most 200
  walls+breaks+objects; no refresh while an AI review is pending; an
  engine entry ends a pending review); new warnings
  `hidden_under_neighbour`, `uncovered_plan`; join keeps chimney/dormer
  lines and books line deductions by place (`RoofGeometry::minus_at`);
  `cut_chimney` shares a hole edge only along the other edge; departed
  roofs keep windows larger than a face. Guards in `calc_consistency.rs`,
  `leftovers_cases.rs`, `store.rs` tests.
- State: `make check` exit 0 at 481fe34 (648 Rust tests, 264 vitest).
- Open: the refresh only acts after a version bump (results stored by
  0.9.0 carry 0.9.0); results stored before the sidecar existed are never
  refreshed; a roof opening side exactly on a ridge/seam of a swept roof
  loses that side (same on main); chimney deduction on some core roofs
  changes with the building's position (Fable R3-2, needs a DACAD run);
  opening inside a dormer on swept roofs deducted from the host too (R3-5,
  same on main); chimney front side within 1 cm above a joined break and
  across the ridge not deducted (R3-4, same on main).

## 2026-11-24 - repeated whole-app audit, rounds 1-21 (branch claude/project-thread-6i618l, PR #55)
- Done: 21 audit rounds (six tectora-review reviewers + bug hunter, two
  independent verifiers per round), every verified finding fixed with a guard
  test. Boards and screenshots in the project files `audit-2026-11-21/`.
  Round 7: plan drag as one transaction (`dragsession.ts`). Rounds 15-21: the
  AI review moved from a log walk to the job's version (ADR 0006) and then to
  an explicit baseline file `.activity/<id>.baseline.json` (ADR 0007, with
  round-21 amendments R10 outside saves, older Tectora's Accept, R7 swap).
  Round 21 also: library mark and filter "waits for review" (MCP
  `list_projects` `review_pending`), banner = net change against the approved
  state, overlapping hand-drawn faces warn, place_item inside the work bound,
  no-corner Ctrl+Z / Backspace / Delete do nothing. Version 0.10.0.
- State: make check exit 0, make sweeps exit 0, tectora-app clippy (fake
  pkg-config) exit 0, make e2e 714 passed at the round-21 merge.
- Next: Jakub accepts ADR 0006/0007 and merges PR #55, then tags v0.10.0
  (notes in the project files `releases/release-0.10.0-notes.txt`).
- Blockers / open questions: round 21 was declared the last review round by
  Jakub; its known-open list (TEST-2012 has no deterministic E2E,
  `folded_loop` not under the work bound, `merge::value_at` and keys with
  `.` or `[`) is in the round-21 run folder `known-open.md`.

## 2026-11-28 - towers, cones and curved walls (branch claude/project-thread-8qdx6o)

- Done: tower object (ADR 0009, Proposed): convex shaft (rectangle, polygon,
  circle, rounded corners), stacked tiers with rise / top width / bulge,
  presets (pyramid, octagon, cone, helm, onion, baroque), eave overhang,
  editable tier pitch, shaft cut out of the roofs as a chimney, results,
  breakdown, price-list rows per tier, plan sheet labels, 3D, MCP `set_tower`.
  Curved walls on DACAD's Runddach polygon: rounded corners (undo / new
  radius), walls bent into an arc (change / straighten later), apse (a bent
  gable becomes eaves). Turret case from Jakub's drawings in
  `tests/tower_cases.rs`; closed forms and property tests for every tier kind.
- Audit: three tectora-review rounds with Fable reviewers (boards
  `target/review/2026-11-28-towers-{8cf6d7e,r2-c5514aa,r3-2f87935}`,
  ephemeral); round 2 test and UI reviewers ran out of quota and were
  covered in round 3. No S1 in any round; every S2 fixed with a guard test.
- Open for Jakub: accept ADR 0009; shaft cladding and lantern walls in the
  list's `Stena` row; tower material range 1-255 (as walls) or 1-5; a gable
  bent and straightened comes back as an eave (needs the gable kept in the
  model); `store` test t1902 is wall-clock bound and flakes under heavy load.

## 2026-11-28 - UI/MCP parity (branch claude/project-thread-5bl66j)
- Done: inventory of every panel, dialog, derived value and action against
  the MCP tools (three clean-context explorers); the gaps closed: object
  facts with each placement (core `edit::facts`: face, measured from eave
  or break, plan/slope area, chimney above the roof, box, window outline),
  `input_notices` (core `notices`, the TS `plausible.ts` copy checked by
  `edit_parity`), wall `clad` / `direction_deg`, dormer
  `section.above_roof`, calc `manual_faces` / `objects` /
  `non_convex_openings`, history `changes` / `refreshed` / `reason`, review
  `pending.changes` / `steps_stand`, library offer area / differs / AI tag /
  notes / `foreign` (area sort by offer area as the app), `export_list`
  `summary`, `roof_helper` tool `context` + rafters / unchanged / round-roof
  eave and overhang / default arc; new tools `add_object` and `roof_at`;
  `create_project` with no parts, job data on every create, `move_point`
  merges a dropped corner. Guard: `docs/ui-mcp-parity.json` +
  `crates/tectora-mcp/src/parity_tests.rs` (every Tauri command and UI
  module listed, tools exist, answer paths present on a busy job).
- State: make check exit 0 (1044 Rust tests, 655 vitest).
- Open: lines / face labels under a higher roof are TS only (planjoin.ts,
  `open_gap`); PR #57's `objectfacts.ts` / `PlaceSketch.svelte` must be
  listed in the parity file when it merges (core `edit::facts` gives the
  same facts); standard-roof dry run and copy offsets have no MCP default.
- Coordination: if PR #58 (bug report) merges before #59, #59 lists its
  commands (create_bug_report, bug_report_outbox, send_bug_reports,
  save_queued_bug_report, discard_bug_report, bug_report_name,
  show_bug_report) and UI files (ReportButton/ReportDialog/ReportOutbox
  .svelte, reportlog.ts, bugreport.ts, reportqueue.ts, report.svelte.ts);
  if #57 merges first, #59 lists objectfacts.ts and PlaceSketch.svelte.

## 2026-11-28 - object editor redesign (branch claude/project-thread-1c8ssz)
- Done: the chimney / roof window / roof opening editor (docked bar and its
  Properties dialog) shows three named groups: size, position on the roof
  (from eave / left / right), position in plan (corner X / Y, rotation; in
  the bar under More, `prefs.objectMore`). Facts: face and pitch, height of a
  chimney top above the roof, area on the slope (= what the results deduct),
  window height in plan. The dialog has a sketch of the host face turned eave
  down (`PlaceSketch.svelte`, above a pitch break it marks the break), and
  delete moved to its footer. Presentation helpers in `objectfacts.ts` with
  unit tests; E2E `object-editor.e2e.ts`. Designed and reviewed by Fable
  (spec and review in the project files `object-editor-2026-11-28/`).
- Open: "height above the roof" and the below-roof warning are UI-only; an
  MCP client cannot read them yet (core `Placement` follow-up). The dormer
  bar's More row got the same group captions; the dormer dialog is unchanged.
- 2026-11-28: Roof windows, chimneys and roof openings can no longer be put
  (partly) off the roof (Jakub: "okno a podobné věci by nešly dát mimo
  rozsah střechy"). Core `edit::onroof` judges only what a write introduces
  against the plan of the bare roof (1 cm² slack); it runs in every save
  (`commands::check_write`) and MCP write (`check_object_write`), and the
  editor asks first (`object_off_roof` command) on click placement, drag,
  arrows, copy, turn, typed fields and distances, with a localized refusal.
  Dormers are not covered (they have their own host-roof checks).

## 2026-11-28 - bug-report (branch claude/project-thread-sbfbp5, HEAD aad380c)
- Done: "Report a bug" button next to the AI pill; ZIP with job bundle, report.json, plan SVG and 3D PNG, redacted logs, privacy checkboxes, optional "Your name"; outbox in the config folder, sent by `crates/tectora-relay` to the owner's Apps Script relay (`integrations/report-relay/Code.gs`: Drive file plus GitHub issue); five MCP tools; `reports_dir` setting removed. Two review rounds (fix-r1, fix-r2) with guard tests. Docs: ROADMAP (Done), architecture (outbox and relay flow), README, AGENTS command row, `docs/bug-reports.md`, edge-cases section 23, decisions and one lesson.
- Decided by Jakub 2026-11-28: first a shared folder, then the zero-setup relay (ADR-0008, still Proposed); job name in the issue only with customer data ticked; optional "Your name".
- No `features.json` item matches, so none set to passing.
- State: `make check` exit 2 once: `tectora-cli --test drawing_limits` failed with "cannot start the worker: No such file or directory"; the same test passed 9/9 when run alone. Final gate result in the commit report. Docs-only commit.
- Open: owner runs the relay setup (`docs/bug-reports.md`), probes the upload size (the 20 MB cap is unconfirmed), and accepts ADR-0008; the two repository secrets are needed before releases send.
- Next: owner accepts ADR-0008 and runs the probe; the drawing_limits worker race (test or harness) is looked at separately.

## 2026-11-29 - release 0.12 integration (branch claude/project-thread-7dzoi1)

- Done: PRs #57, #58, #59 and #60 merged into one branch; merge fixes (towers
  have no object facts, parity file lists the tower / arc / off-roof /
  bug-report commands and modules, edit parity cases at format 4, relay
  tests only under test, towers ADR renumbered 0009 next to the relay's
  0008). Version 0.12.0.
- Audit: tectora-review with six Fable reviewers on the joined diff
  (board `target/review/2026-11-28-6f359f7`, ephemeral; summary copied to
  `/mnt/project-files/audit-2026-11-29-release-0.12/`). No S1. Fixed with
  tests: MATH-001 (objects on curved roofs refused for hairline gaps),
  MATH-003 (objects inside a tower shaft), ERR-003 (save / MCP object
  checks outside the work bound), ERR-001 (Undo of an object that stood
  off the roof blocked every save), ERR-002 (typed box value lost while
  the off-roof answer was out), ARCH-001 (MCP bug report sent the customer
  by default; now only with include_customer: true), MATH-002 (false
  hidden_under_neighbour where a chimney / shaft took the hidden piece),
  UI-001, UI-004, UX-003, TEST-002/006/009/013.
- Build on macOS / Windows found two #58 defects, fixed: sent.lock waited
  by try count (macOS 10 s), Windows lost a sent line (PermissionDenied on
  a lock being deleted); and two examples named `probe` (now relay_probe).
- Open: MATH-002's "deducted" figure still books the hidden piece under the
  chimney / shaft (pre-existing for chimneys, needs a DACAD run); MATH-004
  slope_area fact across a hip; ARCH-002/003 (arc runs and object facts
  read in TS); UX-001/004/006, TEST-004/005/007/008/010/011/014; the
  restored-object save flag is Tauri-only.

## 2026-11-29: roofs from real drawings that failed (PR #62)

- Done: dormer host height from a Newell plane (dormers beside a lower
  offset wing), `openings::gables_lowered` (lean-to drawn with gables above
  the eave), `openings::dormers_left_out` (a dormer that stops the roof is
  left out with `dormer_not_calculated`; works with gables_lowered).
- Evidence: `make check` exit 0 (1040 cargo, 653 vitest); tests in
  `tests/drawing_cases.rs`; MCP catalogue of 66 hand-made and 600
  generated houses: 595/600 calculate, 110/110 single-pitch roofs match
  plan area with overhang / cos(pitch). Generator kept out of the repo
  (scratch); worth turning into a nightly property test.
- Open: U house with a ~3 m courtyard plus an attached building gets no
  roof (the house alone needs Tectora's own fallback, which is not used
  for joined buildings). Jakub to confirm decisions 2026-11-29 (gables
  lowered, dormers left out).

## 2026-11-30 - editor-panels

- Jakub rejected a top-toolbar regrouping (reverted in PR #64: he likes the
  original toolbar). What he wants: logically grouped editors; dialogs may
  be bigger.
- Done (PR #64): the wall bar's "Více" is a captioned panel in three rows
  (Okap této stěny, Střecha na této stěně | Stěna v půdorysu, Krytina,
  Použít na všechny stěny | Pomůcky, Oblouk stěny, Smazat roh), live apply
  with undo as before, a captioned sideways strip in windows ≤ 640 px high.
  Bulk buttons renamed (caption carries "na všechny stěny"). Tower dialog:
  Předloha, Název, groups Dřík věže / Střecha věže / Poloha v půdorysu,
  Pásy střechy; dormer dialog: Poloha na střeše / Okap a krytina / Poloha v
  půdorysu; both get "Smazat …" in the footer for an existing item.
  Design by a Fable agent (plan in target/work/editor-panels/plan.md,
  scratch). Screens: /mnt/project-files/editor-panels-2026-11-30/.
- Review (4 Opus reviewers, board target/review/2026-11-30-4a881e7-pr64):
  fixed dialog Delete (threw, nothing deleted), marker lost apply-to-all,
  apply-to-all labels back to verbs + "this building", More panel now fixed
  row heights; while More is open its room is kept with no wall chosen, so
  choosing a wall never resizes the plan (double click on a wall works); a
  height-only resize that is undone restores the exact view before it
  (PlanView lastResize). Giving every bar that room broke 7 E2E (compact
  dormer bar, off-roof placing), so it was dropped. towers.e2e TEST-013 now
  compares `shape` not raw pixels. Jakub 2026-11-30: keep More as is
  (three rows, plan ~250 px shorter while open) and OK'd both test changes., PageDown refocuses by label, Delete corner
  in row 1, captions in --text-2. Guards: e2e/dialog-delete, more-panel.
  Left: the open panel takes ~250 px of plan height (UX-003, Jakub's call);
  tower dialog Delete asks nothing (as the tower bar; Undo restores).
- Next: Jakub's review; optional: wall context-menu "Vlastnosti…" opens
  the panel, tower bar facts as .obj-fact.

## 2026-12-01 audit rounds 24-25 and the final pre-release pass
- Rounds 24 and 25 (Opus reviewers, Fable verifiers) fixed on
  claude/project-thread-6i618l on top of round 23 (#68): one wall rule
  (edit/wallrules.rs) held on every write, faster import under one lock,
  dialog stack, focus and layout fixes. Boards:
  /mnt/project-files/audit-2026-11-21/round24, round25.
- Jakub 2026-12-01: no more audit rounds. Round 26 stopped part-way; a
  final Fable pass (final/ folder: final-fresh.md, final-verdicts.md) found
  no new S1/S2; its FIX-NOW items were fixed: typed values kept on fast
  presses (ERR-2501, HUNT-2501, HUNT-2502), top dialog painted on top
  (UI-2502), MCP pitch on a half-hip gable drops the half-hip (MATH-2502).
- Gate: make check, sweeps, app clippy and E2E 883/883 green.
- Left for 0.12.1 (Jakub's deferral): UI-2501 More panel cut at 1360x860,
  ERR-2502 failed save + AI conflict drops unsaved edits, MATH-2504 (DACAD
  run), the S4 wording items on the round-26 boards.
- Next: green CI, Jakub confirms changed test expectations, relay setup
  (private repo, token, Apps Script secrets), tag v0.12.x.

## 2026-12-05 bug report from dad's app never arrived
- Apps Script Executions held one doPost only (Jakub's test, 2026-12-01),
  so dad's report never reached the relay. Likely cause: drawings are in a
  report by default, and the app cut every send at the 120 s run budget, so
  a multi-MB report on a home upload timed out as `offline` on every try.
- Fix (branch claude/project-thread-j8g9es): `Timeouts.sized` raises the
  deadline to the body size at 32 KiB/s plus 60 s (app only, MCP stays
  fixed); the budget no longer cuts a started send; every failed try logs
  `relay: <code> (<why>) after <s> s, <KB> KB` with why = timeout, tls,
  dns, connect or http status.
- Next: confirm with dad's app.log and outbox ZIP size; probe 10/20 MB.
- 2026-12-05 roof-check (implementer): core `roofcheck` (calculation,
  evidence, drawing, process items), evidence in the job (format 5), MCP
  `set_evidence` / `check_roof` (PDF read in the drawing worker, two passes),
  Tauri `roof_check` and the Results tab's "Roof check" section, docs.
  Next: review (`tectora-review`), Jakub adds a features.json item if wanted.
- 2026-12-05 roof-check, review and fixes: six reviewers plus the bug hunter
  (boards target/review/roof-check-r1, -r2), two fix rounds: stale check
  answer, one drawing worker call per check, reading id counter
  (`evidence.next_reading_id`, repaired on load), evidence values no longer
  refuse the roof, pitch readings on break / half-hip walls. Skill audit:
  `integrations/skills/tectora-roof` points at the guide instead of copying
  it; developer skills fixed; three tests tie skill, guide and docs to the
  tools. Gate: make check, make sweeps, roofcheck E2E green.
  ADR 0010 is Proposed (Jakub accepts). Next: variant B (check session with
  `check_id`, `report_finding`, findings as marks, guide by role and step),
  then measure on eval/drawings.
- 2026-12-05 check-session PR A (implementer): the independent check over
  MCP. Core `checksession/` (file, rules, targets, status), store
  `.activity/<id>.check.json` under the job's lock with the write gate
  (`check_open`, `fix_rounds_used`), MCP `start_check`, `report_finding`,
  `finish_check`, `cancel_check`, `get_check`, the dispatch gate,
  `tectora_guide` by role / step / topic, skill `tectora-roof-check`.
  ADR 0011 is Proposed. Owner questions Q2-Q8 run on the defaults Jakub
  was told (target/work/check-session/decisions.md). Next: review, then
  PR B (check panel, plan marks, decide / confirm unsure / allow a round).
- 2026-12-05 check-session PR A, review rounds 1-2: the independent check
  over MCP (start_check / report_finding / finish_check / cancel_check /
  get_check, the write gate, rounds and hand-over, `.activity/<id>.check.json`)
  went through two review rounds (boards target/review/check-session-r1,
  -r2; bug hunter rounds 1-2). Fix round 1: the writer keeps the reader's
  limits, every AI write path gated, open findings never trimmed, the
  user's save ends a hand-over. Fix round 2 (c8a4bdd, 2074ffe, 0f1f89e):
  the check file never fails or blocks the user's save / Accept / Revert
  all (live notice `check_not_reset`), an unreadable check file refuses AI
  writes `io`, note-only and untargeted findings and replaced drawings no
  longer let a check pass or resolve wrongly, a full findings list cannot
  pass, schema refusals keep the check open with `check_arguments`.
  ADR 0011 stays Proposed. Next: a fresh review of fix round 2, then PR B.
- 2026-12-05 check-session PR B (implementer): findings in the app, built on the same
  branch on top of PR A: the user's acts in the core (`decide_finding`,
  `confirm_unsure`, `end_check`, `allow_fix_round`, plan `mark`s, `about`
  on `count_mismatch`, the lasting notice marker
  `.activity/<id>.check.notice.json`), five Tauri commands with bridge
  mirrors and the `check-changed` event, the AI tab's findings panel
  (`CheckPanel.svelte`, `checkpanel.ts`), plan marks, the banner's findings
  line, the check's events in the history; parity JSON and docs. Not yet
  reviewed (`tectora-review` next); the Tauri side is not compiled in the
  cloud container (no WebKitGTK). Report: target/work/check-session/implementation-b.md.
- 2026-12-06 check-session PR B done on `claude/project-thread-dufg3o` (not pushed):
  the findings panel in the AI tab with plan marks (at most 3 rings a spot,
  then `+n`), the user's acts (confirm / dismiss / Undo, confirm an unsure
  value, End check, Allow another fix round; app only, no MCP tool) and the
  lasting notice of a lost check reset. One review round (b1: K1-K9) plus
  a verification round (b2): the notice marker now lists every lost act
  with its own time and the next user write applies them oldest first
  (ARCH-001, a225a0e); a refusal right after that repair no longer says
  nothing was saved (ARCH-002, ed63be7). ADR 0011 stays Proposed. Reports:
  target/work/check-session/fix-b1-report.md, fix-b2-report.md. Next: the
  human's review and merge.
- 2026-12-08 auto-check (implementer) on `claude/project-thread-dufg3o` (not pushed):
  the builder starts the checker itself. `start_check` takes an optional
  `mode` (subagent, same_chat, other_chat), kept with the check (check file
  format 1, read leniently) and shown as `mode` / `independent` in
  `get_check`, `get_review` and a write's check note; `finish_check`'s
  `next.text` by mode, codes unchanged. Guide step 6 (e), topics
  check-session and checker, both end-user skills rewritten. Connect AI
  installs the agent `tectora-roof-checker` for Claude (Code tab), Codex
  and Antigravity from one source with a hash marker, never over a file
  Tectora did not write. Panel: not-independent line, neutral mark for
  such a pass, mode labels in the history; Connect AI's checker line.
  ADR 0012 Proposed. Reviewed in clean contexts (no S1/S2; five S3 and
  eight S4 fixed with regression tests, re-review clean): a failed agent
  file is reported beside the written entry (`ai_agent_io`), state
  `unreadable` split from `foreign`, mode labels read as the AI's report.
  Open: owner's manual run per client (AC 17), no tool deny list in the
  agent files, no version in the marker, measurement on the ten real jobs.
  Merge review fix round 2 (PR 75): Claude's checker denies shell, file
  writes, web and other agents, Codex's has no shell (Antigravity has no
  deny list: ADR 0012 risk); checker.md words checked against the tools'
  schemas and answers; step 6 and the skill cover `check not run` and an
  incomplete check's `last_check.result`; neutral texts for an unstated
  mode and a failed agent file (`target/work/auto-check/fix-r2.md`).

## 2026-12-08 - adr-0010-0012-accepted
- Done: ADR 0010, 0011 and 0012 set to Accepted; Jakub accepted them in the project thread on 2026-12-08 ("prijmam").
- State: docs only; branch claude/project-thread-dufg3o from main 2db6a7e.
- Next: the measurement on the ten real jobs (builder alone, after the rules, after the checker), then the 0.13.0 tag if it works well.
- Blockers / open questions: none.

## 2026-12-08 - guide-fixes
- Done: the measurement of 2026-12-08 on the ten real jobs scored 11/30 in all three states (builder alone, after the rules, after the checker); all 11 checks ran end to end (checker subagent, `get_check`, fix). These fixes to what an AI reads came from it (`target/work/guide-fixes/brief.md`, log in `impl.md`): G1 the rules for every role and `tectora_guide`'s `role` name the checker subagent (f8cd5b9); G2 `get_check`'s `last_check.result.not_checked` lists the items an incomplete check did not count as checked with their `reason`, derived from the stored answers (check file unchanged), and `finish_check` accepts `ok` beside notes of an item, as the brief now says (09b3d22); G3 a finding the drawing cannot decide stays open with the question in the job notes, a fix's summary names the finding (4d40241); G4 extents and wall lengths on the wall lines (076643b); G5 why `fix_rounds_used` is 1 before any fix (11768c9); G6 a ridge label up to about 0.25 m above the calculated ridge is a note, not a warning (0d4ab43).
- State: make check green; branch claude/project-thread-dufg3o, not pushed; no version bump, no format change.
- Next: review of guide-fixes (`tectora-review`), then a short re-measure on two or three of the ten jobs before the 0.13.0 tag.
- Blockers / open questions: none.

## 2026-12-12 - toolbar-check
- Done: Export sits at the right end of the editor toolbar; roof line and manual face are one "By hand" menu button (Jakub's decision 2026-12-12); fields, checkboxes and buttons share one control height and one line in the wall bar, object bars, dialogs and library (`--control-h`, `.field-row`, `.field-note` in `app.css`); a check of every toolbar function found ten defects, fixed with tests: a replacing standard roof takes the old building's place (UI and MCP), keys in a dialog no longer act on the drawing or fields behind it, a tool switch starts a fresh hand-drawn draft, mirrored windows and dormers keep their place, deleting a building removes the objects on its roof and the question names them, OK is off while a transform field is refused, a hand-drawn line over 200 m gets `unusual_line_length`, MCP refuses a zero-length hand-drawn line, no "-0" in fields or answers.
- State: make check green; branch claude/project-thread-o8wk4q; no version bump, no format change.
- Next: review (`tectora-review`) before merge. Not changed on Jakub's decision: the export sheet's foot keeps its cm-rounded line totals. Open: inline `Intl.NumberFormat` call sites do not use `unsignedZero` yet; a window anchored in the overhang does not move with its building; the hint "on the calculated roof" of the hand-drawn tools.

## 2026-12-12 - report-send-indicator
- Done: the bug report shows that it is being sent and how it ended: a sticky toast with a running line and the report's size, replaced by "sent" (size, seconds), a warning with the reason, or the refusal; the same line inside the top-bar button; a "being sent" row in the list of waiting reports. A function-by-function check of the feature (35 core/relay/MCP functions, 43 UI checks; `target/work/bug-report-verify/core.md`, `ui.md`) found and fixed: a fresh report waited a minute or more behind Send now (`reports::locked_pass`), a report the run's time never reached was marked `offline` (`SendFailure::NotStarted`, `not_started`), the list had no in-flight state (`Listed.sending`, `report-outbox` at upload start), and four UI defects (Send now offered for an uploading report, focus not returned to the button, count label, clipped line).
- State: make check, make sweeps and `bugreport.e2e.ts` (24) green; branch claude/project-thread-2ra36j. The `app/src-tauri/src/lib.rs` edits are not compiled on Linux: the macOS/Windows CI build is their first real check.
- Next: owner review. Open, not fixed: the preview stand-in sends without the drain lock and budget (BUG-4), an MCP `send_bug_reports` with its fixed 60 s deadline can push back the backoff of a large report (BUG-5), `notify` can evict a sticky toast after four newer ones.

## 2026-12-12 - bug-report-triage
- Done: read the three in-app bug reports (tectora-reports #1-#3). #3 (a roof not shown): a gable wall in line with an eave wall stops the core with a cut error; the building now warns `gable_in_line` naming both walls (core `check::gable_in_line`, beside the error only), MCP `calc` names them instead of the general advice, UI text in four languages. #2: the MCP log wrote `tool ... failed: error` for every error that begins with a path; `protocol::error_code` now logs a code for the known texts (`asked_user`, `not_pdf`, `os_error_N`, ...), never the path.
- State: make check and make sweeps green; branch claude/project-thread-vsmpht; no format change.
- Next: Jakub reviews the PR; #1 was a test, #2 showed no roof defect.
- Blockers / open questions: none.

## 2026-12-12 - release-0.14.0-audit
- Done: PRs #78, #79 and #80 audited with the `tectora-review` agents before merging (boards in `target/review/2026-12-12-*`), every S1-S3 finding fixed and the fix deltas reviewed again. #78: the in-line check uses the core's own tolerance, ignores direction markers and blames walls only beside a cut or open-faces error; the MCP log keeps core codes and leaks no job id. #79: "sent" is told only for a report with proof of sending, a report that merely left the queue is "gone", an unreadable queue is said. #80: move, rotate, mirror, copy and delete of a building take the same objects (by roof face, the plan only where no face decides, no object with two buildings), all inside the work bound; the More panel fits at 1360x860 in four languages. Version raised to 0.14.0.
- State: make check and make sweeps green on the joined tree; #78 and #79 are on main (PRs #81, #82).
- Next: Jakub tags v0.14.0 after Build is green on main.
- Blockers / open questions: a roof window lying across a hip, valley or ridge is not mirrored onto its image (needs the owner's rule); the More panel still scrolls sideways below 1360 px; the report's running line and the dialog key guard are unverified in WebKit and WebView2; `app/src-tauri/src/lib.rs` compiles on Windows in CI, on macOS only in the Build workflow.

## 2026-12-13 - readme-and-cleanup
- Done: README rewritten in English (`README.md`) and Czech (`README.cs.md`), cross-linked, with the logo in `docs/assets/`; developer workflow, rules and the agent setup moved to a new `CONTRIBUTING.md`. Removed `ROADMAP.md` (open items moved to `memory/features.json`, F-016 `next`), `docs/archive/` and `docs/design-brief.md`; agent and skill references now point to `features.json` and the `tectora-design` skill. Added a proprietary `LICENSE` (all rights reserved), `license = "LicenseRef-Proprietary"` in `Cargo.toml`.
- State: make check green; PR #84.
- Next: when the repository goes private, the in-app updater (public `releases/latest/download/latest.json`) needs another host.
- Blockers / open questions: none.

## 2026-12-13 - agent-tooling
- Done: the agents and skills were tightened against the current Claude Code docs. Models follow the owner's rule (Fable: planner, architecture and math reviewers, the two orchestrating skills; Opus: the rest). New `tectora-code-reviewer` reviews one diff and is the whole review of a small change; `tectora-feature` has three sizes (small, medium, large) and a briefing checklist; `tectora-review` batches verifiers by lens and takes a `known-open.md` so repeated audits do not file old findings again. Reviewers, the bug hunter and the planner cannot `Edit` / `Write` outside `target/` (`.claude/hooks/scratch-only.sh`, tested in `scripts/test_hooks.sh`). `scripts/sync_agents.py` refuses unknown frontmatter fields, model and effort values, over-long skill descriptions and names of agents or hook scripts that do not exist, and leaves Claude-only skill fields out of the Codex copies.
- State: make check green; branch claude/project-thread-9143js on top of PR #84; no change to the app, the core or tests.
- Next: use the small / medium sizes on the next features and see whether the code reviewer alone catches what the area reviewers did.
- Blockers / open questions: the frontmatter hooks of a project agent run only once the folder is trusted in Claude Code; the allow list in `.claude/settings.json` was left as it is (an agent does not widen its own permissions).

## 2026-12-14 - spec-ground-truth
- Done: `docs/spec/` is the one normative source of what correct behaviour is: a precedence table (owner decision, DACAD bytes inside the port for a given input, spec rules above it, spec gap otherwise), numbered rules (`CORE`, `GEO`, `DEP`, `INP`, `DATA`, `PAR`, `PROD`) each with status, source and the test that enforces it, and `deviations.md` with the accepted DACAD behaviour (`DEV`) and the known open items (`OPEN`) that replaces the per-audit `known-open.md`. `scripts/check_spec.py` (new `make spec`, part of `make check`) fails on a duplicate id, a missing or repeated field, and an oracle that is not a file, not a `#[test]`, or `#[ignore]`d. `AGENTS.md`, `REVIEW.md`, `.claude/rules/core.md`, the review board, the test and parity skills and the planner, implementer, math reviewer, code reviewer, verifier and bug hunter now point at the spec: a finding names its rule, a behaviour no rule covers is a spec gap. Jakub's 2026-12-13 statement on DACAD is now in `memory/decisions.md`.
- State: `make agents spec` green (55 entries: 26 enforced, 11 partial, 10 process, 1 proposed, 7 open); no change to the app, the core or tests. `make check` not run here (CI runs it). One `tectora-code-reviewer` pass; its eight findings are fixed in the second commit.
- Next: (1) decide `GEO-008` (job figures independent of position): tolerance, scope, reference pose, its line in `DEP-003`; PR #86 implements one answer. The review showed DACAD's core itself is not invariant (`DEV-010`: five invariance properties in `properties.rs` are ignored for it), so this is a departure, not a bug fix. (2) After PR #86: metamorphic oracle for whole jobs above the port, with tolerance and domain; a one-command rule report per job. (3) From the research thread (doc https://claude.ai/artifact/G9iGTkXH5MP3L5S5sR9qML): a `Kind` per oracle (dacad-fixture, closed-form, metamorphic, invariant, decision); a hook and CI guard on every `TECTORA_WRITE_*` regeneration; `DEV` entries as a machine-readable file with a test each that fails when the deviation stops occurring; a contradiction check across `AGENTS.md` / `REVIEW.md` / agents; `check::sound`-style assertions in test builds and nightly `cargo-mutants` above the port; named tolerances in one predicates module; the three counts per audit round in `tectora-review`.
- Blockers / open questions: `DEV-009` and the `OPEN` list were copied from the audit boards, not measured again; the reviewer's "to check" items (the order of departures in `DEP-003`, `PROD` sweeps outside `make check`) are reflected as `partial` or removed claims, not traced further.

## 2026-12-14 - spec-tooling
- Done: the research thread's changes, on Jakub's go ("implement all of it"). Every rule has a `Kind` (dacad-fixture, closed-form, metamorphic, invariant, decision). `check_spec.py` also checks the files agents read: a rule id that does not exist, and three sentences the spec replaced. Product rules are `PROD-…` (the `UI-…` prefix is the audit boards'). Expected values: the bash hook refuses `TECTORA_WRITE_*` without `TECTORA_WRITE_REASON`, `scripts/check_expected.py` (in `make spec` and the new `.github/workflows/spec.yml`) wants an `Expected-values: <RULE-ID> <why>` trailer on a branch that touches `tests/fixtures/` or the schema. `tests/deviation_cases.rs` holds two deviations as fixed cases that fail when they stop occurring (DEV-004, DEV-011, with its warning). `tectora-review` writes a contract before the round and appends three counts per round to `memory/audit-rounds.md`. `.github/workflows/mutants.yml` runs cargo-mutants weekly over `check/`, `calc/` and `quantities.rs`. The own-core decision (2026-12-14) is in `docs/spec/README.md`, `AGENTS.md` and `memory/decisions.md`.
- State: `make agents spec` green; `cargo test -p tectora-core --test deviation_cases` 2 passed; clippy clean on it. `make check` as a whole not run here. The mutants workflow has never run.
- Next: left to the own-core work, because it changes core code: assertions of the `GEO` invariants in test builds, one predicates module with named tolerances, the `MODEL` rules, the ADR that supersedes ADR-0003. Fixed cases for the rest of `DEV-010` (turn, mirror, start corner) and `DEV-011` (4-gon, centimetre overhang).
- Blockers / open questions: none.

## 2026-12-14 - own-roof-core
- Done: ADR-0013 (supersedes ADR-0003): Tectora's own roof core from a mathematical model. `docs/spec/model.md` (MODEL-001..016), new crate `crates/tectora-roof` (wavefront sweep, one predicates module, self-check, no dependencies), adapter `tectora_core::own` with DACAD's line codes. It refuses by name what the model does not cover.
- State: kernel: 15 closed-form tests, 4 invariance tests (6000 random outlines under move, turn, mirror, start corner). Against DACAD's 76 cases: 19 the same, 10 listed with a reason (2 DACAD defects, 7 decisions, 1 unclassified: C69), 47 refused by name. Against the port on 600 random plain roofs: 598 the same, 2 are the port's merge (DEV-005). The port still ships; nothing in `calc/` calls the own core.
- Next: the overhang of a higher eave above a lower roof (MODEL-015; needs two surfaces over one point), classify C69, then courtyards, joined buildings, dormers and objects; a differential run on real jobs; switch a class of roof on in `calc/` only when none of its cases is unclassified (MODEL-016). Mutation run of `tectora-roof`.
- Blockers / open questions: Jakub to confirm two decisions of MODEL-010/008: a plane along an upright cheek is `WS` where DACAD books `K` (C18..C23); a half-hip stays on the part of the wall it was given to (C44).

## 2026-12-14 - own-roof-core, overhang of a higher eave
- Done: MODEL-017. A lower roof runs under the overhang of a higher eave to the wall (`WS`), up to the height at which the higher plane is over its wall line; the strip under the overhang is roofed twice (`Roof::under_overhangs`). The roof is two sweeps of one outline (`roof.rs::layer`): one with those walls coming forward to their eave lines at their eaves (their planes up to their wall lines), one with them on their wall lines until their planes are over them (everything else). `Wall::eave_wall` switches it on; the adapter sets it for every eave wall and no longer refuses these buildings. Review fixes of the round before: walls meeting in one line settled as a whole run, verge sides of clockwise parts, a plane passing over the cheek of a lower one.
- State: DACAD's 76 cases: 24 the same (C45, C57, C58, C74, C75 now match in every line total and in area), 10 listed, 42 refused by name. Kernel: 19 closed-form tests, 9 invariance runs (18,000 outlines, 0 failures), 3 overhang tests. After the code review the two layers are checked as put together (`overlap.rs`, `together`): every face inside the eave outline, two faces over one point only as a roof under its overhang, cover minus the double strip equal to the eave outline; a roof that fails is refused by name. An audit on 7 seeds x 6000 outlines found no hole, no face outside and no doubled line. On random outlines with a random eave height and overhang on every wall the new rule refuses by name 10 to 28 %: overhangs whose wall stands above the roof behind it, or that reach over the roof in front.
- Next: bring those refusals down (the end of an overhang above a lower roof needs a rule of its own), classify C69, then courtyards, joined buildings, dormers and objects.
- Blockers / open questions: as before (Jakub: `WS` against DACAD's `K` on C18..C23; the half-hip of C44).

## 2026-12-14: own-roof-core, a plane over a gable (C69)

- Rule: MODEL-008 gained a case. A plane that catches up with the line of an upright face that never becomes a plane (a gable, a wall) goes on over its top; the top is the plane's lower edge there, an eave. A face that becomes a plane higher up still keeps a step. `kernel.rs::take_over`, `roof.rs` (the eave on the face, and the plane's own break cut where it lies on that eave).
- Why: C69 was the one case not classified. DACAD gives this roof; the step the own core put there left an upright triangle no roofer would build.
- State: DACAD's 76 cases: 25 the same, 9 listed (2 DACAD defects, 7 decisions, none unclassified), 42 refused by name. Kernel: 21 closed-form tests. `make check` exit 0, 2152 passed. CGAL count unchanged (3880 / 120), port 598 of 600.
- Next: bring down what MODEL-017 refuses on random outlines (10 to 28 %), then courtyards and joined buildings.

## 2026-12-14: own-roof-core, several buildings as one roof

- Done: MODEL-018 and `crates/tectora-roof/src/join.rs`. Every building is a solid (walls filled up to the roof, overhangs surface only); a roof point stays unless it is inside another solid; a roof under another overhang stays, but two overhangs that cross end on each other unless one has the lower eave; one shared surface is counted once. Lines: valley, gutter (`S`), break, wall abutments `WS` / `WV` / `WH`. Faces are cut as convex pieces (triangle against triangle), lines in one dimension. `own.rs` joins a project's parts and no longer refuses several buildings.
- State: DACAD's 76 cases: 37 the same (12 of the 15 with several buildings), 12 listed (5 DACAD defects: C79, C80, and C63..C65 where DACAD drops an eave; 7 decisions), 27 refused by name (dormers 11, objects 12, markers 4). `tests/join.rs`: 4 closed forms, a T given as two buildings against the roof of its outline, and the definition checked point by point (400 random joins, 395,000 points, 0 mismatches). `make check` exit 0, 2158 passed.
- Open: the adapter hands a joined roof's faces over as convex pieces (one `RoofFace` each); before a joined roof is switched on in `calc/` the pieces of a face must be merged back into polygons for the 3D view. Uprights of a joined roof are not cut yet.
- Next: courtyards, then dormers and objects.


## 2026-12-14: own-roof-core, review of the join

- Done: the four defects and the tolerance gap the code review found in MODEL-018, each with a test that failed first. A house cut in two has no line on the cut; a line on the wall of an equal solid is counted once (the solid's top over a point is its lowest roof there); the solid of a building with a roof under its own higher overhang ends at the lower roof, so a shared surface no longer depends on the order; whether a line lies "in one surface" is judged from the joined pieces on both of its sides, and lines of two buildings on each other are settled in one place (`lying_on_each_other`). `SURFACE_EPS` and the new `BESIDE_EPS` are in MODEL-013's table.
- State: `tests/join.rs` 10 tests (600 random sets of rectangles give the same totals in both orders). DACAD census unchanged: 37 the same, 12 listed, 27 refused.
- Open (in MODEL-018): the reviewer's random probe (`target/review/join/probe`, not committed) went from about 25 to 7 order-dependent sets in 9600, all three buildings on each other or one inside another with MODEL-017 roofs; wall-to-wall hip roofs with overhangs give `WH` where a gutter is expected.
- Next: chimneys, roof windows and openings (stage 4).

## 2026-12-14: own-roof-core, chimneys, openings and roof windows

- Done: MODEL-019. `tectora_roof::join_with` takes chimneys and openings as blocks cut out of the joined roof (a chimney's sides are wall abutments, an opening's sides roof edges), `Joined::window` gives what a roof window takes off its face; `own.rs` hands a project's objects over and books `openings`, `deducted` and `window_cuts`.
- State: DACAD's 76 cases: 49 the same (all 12 with objects), 12 listed, 15 refused by name (dormers 11, markers 4). `tests/objects.rs` 7 closed forms.
- Open: a window reaching over a ridge is deducted only as far as it lies on its face (DACAD: whole), a decision in MODEL-019 for the owner to confirm. An opening has no DACAD fixture among the 76 cases; its rule follows the port's measured one.
- Next: dormers, towers, then the open items of MODEL-018.

## 2026-12-14: own-roof-core, dormers

- Done: MODEL-020. `tectora_roof::join_all` takes dormers (closed walls, their roof alone, the host plane): of a dormer there is what lies above its host plane, within its walls it is a solid there. `own.rs` closes a dormer's chain behind the roof, finds its host plane (the host wall's, else the roof behind its first wall) and reports its faces and lines with the building it stands on. Two general line rules came with it (MODEL-018): no line without a roof beside it, and a line in the middle of one plane stays where another plane ends on it.
- State: DACAD's 76 cases: 57 the same, 14 listed (7 DACAD defects, 7 decisions), 5 refused by name (a front leaning outward 1, markers 4). `tests/dormers.rs` 4 closed forms. `TECTORA_OWN_FIGURES=1` prints the differing figures of the census.
- Open: a dormer on a host wall with pitch breaks or a half-hip is refused by name (the port handles the levels); `footprints` of a `RoofGeometry` are not filled by the own core.
- Next: towers, courtyards, the open items of MODEL-018, then switching on per class.

## 2026-12-14: own-roof-core, first run on DACAD's own sample roofs

- Done: `dacad_cases.rs::own_core_on_roofs_outside_the_repository` (ignored; `TECTORA_OWN_ROOFS=<dirs>`, `TECTORA_OWN_FIGURES=1` for the figures) surveys the own core on any directory of DACAD cases in the fixture format.
- State on the 34 sample roofs (`/mnt/project-files/dacad-golden-current/`, never committed): 1 the same, 8 differ (6 by 1 to 2 cm per code, which is DACAD's own point merge; KRUPA006 and 91021421 by metres), 24 refused by name (16 a wall without length, 6 MODEL-017 overhangs, a clad gable, a wall leaning outward), 1 stopped (HINT04, NoPlanes).
- Owner 2026-12-14 18:23 Prague: the core is to be tested on every roof we have and be right to 99 %. Order of work from this run: walls without length (they give a plane from a point), the two roofs off by metres, HINT04, the MODEL-017 refusals, a second tolerance class for DACAD's merge, then the captures in /mnt/project-files (core-stress, dacad-mass s1/s2, mr3) against the port.

## 2026-12-14: own core, review of the objects (MODEL-019)

- Done: the four findings of the code review of the objects commit are
  fixed with tests. A roof window whose corner lies on a roof line lies on
  the face that holds most of it, whatever corner the building is drawn
  from; a window without a finite positive size is no window; the adapter
  joins the roof once for all chimneys and openings (`Joined::taken` tells
  what each took) instead of once per object; what objects take is booked
  in the faces' `deducted`.
- Verified: `make check` exit 0, 2177 Rust tests passed, UI 1149 passed,
  `check_spec` 0 problems.
- Open (written in MODEL-019): a chimney side on a roof line, a window
  across the seam of two joined buildings, the time of one join with
  hundreds of objects (about quadratic).
- Next: walls without length (16 of DACAD's 34 sample roofs end on them).

## 2026-12-14: own core, walls without length (MODEL-021)

- Done: a wall without length that says which way it runs is a plane from
  a point (`Wall::direction`, kernel `point_holds`): its side stays in the
  front while it is about to grow. Lines along an upright face without
  height go (`without_seams`, `SEAM_EPS` 1e-4). Five closed forms in
  `crates/tectora-roof/tests/points.rs`.
- Verified: `make check` exit 0, 2182 Rust tests passed, UI 1149 passed,
  `check_spec` 76 entries, 0 problems. DACAD's 76 cases: 59 the same, 15
  listed (C73 added as a decision, WS against DACAD's K as C18), 2 refused.
  DACAD's 34 sample roofs: 2 the same, 13 differ, 18 refused by name, 1
  stopped (HINT04, NoPlanes).
- Next: the sample roofs that differ by more than DACAD's merge (3D_TIE,
  91021421, E010, KRUPA006, STEFFNER, TRAING07, ZWEIPULT), HINT04, then the
  MODEL-017 refusals (15 samples).

## 2026-12-14: own core, eave walls that end as points; survey tools

- Done: an eave wall whose side comes down to a point in the eave outline
  carries a plane from that point (MODEL-021; DACAD's sample HINT04, a
  cross gable roof made of 10 cm eave walls at notched corners). The survey
  (`own_core_on_roofs_outside_the_repository`) counts roofs within 2.5 cm
  of DACAD apart (its point merge), keeps a list of classified differences
  and prints one roof line by line with `TECTORA_OWN_LINES=<name>`.
- Verified: `make check` exit 0, 2183 Rust tests passed, UI 1149 passed.
  34 sample roofs: 2 the same, 6 the same to DACAD's point merge, 1 listed
  (HINT04: DACAD books no verges on one of four gables), 7 differ, 18
  refused by name, none stopped.
- Next: 3D_TIE, 91021421, E010, KRUPA006, STEFFNER, TRAING07, ZWEIPULT
  line by line; then the MODEL-017 refusals (15 samples).

## 2026-12-14: own core, sample roofs line by line

- Done: overhangs from eaves at two heights run under each other, only
  those from one height end on each other (MODEL-018; DACAD's sample
  3D_TIE now within its point merge). `make check` exit 0, 2183 passed.
- State on the 34 sample roofs: 2 the same, 7 within DACAD's point merge,
  1 listed, 6 differ, 18 refused by name, none stopped.
- Found, not fixed:
  - TRAING07, 91021421, E010: planes of two roofs lie millimetres apart
    (inputs have four decimals); DACAD merges them (2 cm in plan, 1 cm in
    height), the own core keeps two lines or an eave where DACAD has a
    gutter. Needs one named practical tolerance for "lies on" in the join.
  - STEFFNER, 91021421: a valley and a hip on one segment, from the two
    sweeps of MODEL-017; KRUPA006 and ZWEIPULT not analysed yet.
  - Experiment: with every overhang set to 0 and every eave raised to the
    height its plane has at the wall line, the kernel calculates all 15
    roofs MODEL-017 refuses (one internal error, E009). So the next step
    for unequal eaves with overhangs is a rule that sweeps the wall outline
    with the planes through their eave lines and then carries every face
    out over its overhang, lower roofs running under higher overhangs,
    instead of the two sweeps of MODEL-017. Write the rule first.

## 2026-12-14: own core, MODEL-017 put together from sweeps

- Done: MODEL-017 rewritten (rule first, `docs/spec/model.md`). A wall
  stands on its wall line below its eave; the roof is the sweep below the
  overhangs plus, eave height by eave height, what each overhang's sweep
  has between wall line and eave line. What lies under an overhang stays
  when it comes in under the overhang's edge (a line of the overhang's
  sweep on the eave line), with everything of that plane side by side.
  A gable without length at a step in an eave stands back too. The old
  jump-forward path is no longer used by `roof.rs`.
- Done: the kernel judged a corner between nearly parallel lines by its
  distance from their meeting point and stopped on a ring drawn to four
  decimals (E009); it is judged by its distance from both lines now
  (MODEL-013, `closed_forms.rs::a_ring_drawn_to_four_decimals`).
- Tests: `tests/overhangs.rs` rewritten, 8 tests with values derived by
  hand; two that expected a refusal now expect the roof the rule gives
  (decision, in the PR body). `make check` green, 2190 tests.
- State: 76 cases: 60 the same, 15 listed, 1 refused. DACAD's 34 sample
  roofs: 4 the same, 8 the same to its point merge, 2 listed (HINT04,
  DACHBRUC), 15 differ, 5 refused by name (3314_A and 92091101: an eave
  with an overhang above the whole roof), none stopped.
- Next: the 15 that differ. Seen so far: HOFSTTN has a line that rises
  3 mm over 1.8 m, a hip here and a ridge in DACAD, and a plane that
  reaches a wall 0.1 mm out of parallel ends in an oblique verge instead
  of a shed top: both need the one practical tolerance (about 1 cm) that
  is still to be written into MODEL-013 before the code. TRAING03 and
  TRAING08 differ in many lines (walls in line with overhangs of 0 and
  0.2); not looked at yet. Then the unused jump-forward code in
  `profile.rs` and `kernel.rs` can go.

## 2026-12-14: own core, fourth review and one gable from several walls

- Done: a line that rises by millimetres is named as a horizontal one
  (`FLAT_RISE`, `FLAT_GRADE`, MODEL-010). The fourth review (of the
  MODEL-017 rewrite) found one defect, fixed with a failing-first test: a
  recess that two facing overhangs just close gave a different roof by
  start corner (MODEL-002, `eave_outline`). The jump-forward sweep is
  removed, `ALIGNED_EPS` and `AREA_EPS` are named. A gable drawn as several
  walls in one line is one gable and a half-hip on one wall clips all of it
  (MODEL-007, `one_gable` in `roof.rs`); this reverses the earlier reading
  of C44.
- State: `make check` green, 2195 tests. 76 cases: 61 the same, 14 listed,
  1 refused. Sample roofs: 5 the same, 9 to the point merge, 2 listed,
  13 differ, 5 refused, none stopped.
- Seen in the 13: ZWEIPULT, E010, TRAING07 and HPS01 are drawn with DACAD
  tricks (helper roofs to the centimetre whose plane is the main plane a few
  millimetres off, walls without length that carry a plane below its eave).
  Decided under the owner's standing rule: follow only what describes a real
  roof and list the rest with a reason. Raising `SURFACE_EPS` to 5 mm keeps
  every test green but makes none of them the same; not adopted.
- Reviewer notes still open: the refusal "the overhang of a higher eave
  ends above a lower roof" covers five different failed checks; one sweep
  per eave level is slow on roofs with dozens of eave heights.
- Next: KRUPA006, STEFFNER, TRAING03/04/05/08/09, E009, 91021421 line by
  line (copy the sample, change one input, rerun the survey on the copy).

## 2026-12-14 (night): own core, the sample roof STEFFNER

- Done, each rule first with a hand-derived failing-first test: a plane
  without width also between an eave wall and a wall without length
  (MODEL-021); an eave wall without length stands back at a step
  (MODEL-017); `DRAWN_EPS` 5 mm for two parallel faces meant as one where a
  line is at stake (MODEL-021); the cheek beyond a gable with an overhang
  stays on the wall line when the wall round the corner has no overhang
  (`stand_back`, MODEL-017); no ridge where a lower roof ends on the
  underside of a plane that goes on over it (`along`, MODEL-017); a dormer
  on an overhang leaves the roof under the overhang (`join.rs`, MODEL-020).
- State: `make check` green, 2201 tests. 76 cases: 61 the same, 14 listed,
  1 refused. Sample roofs: 4 the same, 10 to the point merge (STEFFNER
  new), 3 listed (TRAING06 new: DACAD books the ridge under the verge there
  and not on STEFFNER), 12 differ, 5 refused.
- Owner requirement (2026-12-14 21:26): before the switch the own core does
  everything the port does (towers, courtyards, leaning walls, clad gables,
  half-hip on an eave wall, dormers on walls with breaks, the MODEL-017
  refusals) and is measured faster. Not started.
- Open in the model: a gable with an overhang at an inside corner with an
  eave wall that has an overhang too still counts by eaves alone
  (MODEL-015); a per-corner level for gables would settle it.
- Next: TRAING04 (a 0.2 gable overhang over the wing, probably that open
  item), TRAING07, TRAING08, TRAING03, TRAING05, KRUPA006, E009, 91021421,
  E010, ZWEIPULT, HPS01; then the refused features, one rule at a time.
- Later that night: the fifth review found one defect (a dormer on an
  overhang depended on where the house stands, `join.rs`), fixed with a
  moved-house test. TRAING04: two gables in one line with eaves at two
  heights share one strip; what lies in a higher wall's strip is left to
  that height but for this height's own eave planes, and the higher walls'
  strips end where their sweep's lines stop (`roof.rs`, `strips`). 2203
  tests; samples 5 the same, 10 merge, 3 listed, 10 differ, 6 refused
  (E009 moved from differs to refused). That last commit has had no
  clean-context review yet.
- Later that night: the sixth and seventh reviews (strip commit, corner
  rule) found four defects; three are fixed with tests that failed
  before (a wall without length lost its strip; two pose dependences of
  the corner rule), one is written as open in `MODEL-021`. New rules,
  each with a hand-derived test: a wall without length whose eave line
  passes the corner of the eave lines beside it within `DRAWN_EPS`
  starts from that corner (`roof.rs::from_corners`; TRAING08's bay); a
  wall in line with one that stands back stands back with it
  (`stand_back`; TRAING03's cross wing). 2209 tests; samples 5 the same,
  12 merge, 3 listed, 9 differ, 5 refused (E009 differs again). The
  eighth review, on `66f296f7..57dce27b`, was started and not handled
  yet.
- After that: the eighth to tenth reviews are handled (a wall that only
  stands back with its neighbour was refused for having no plane; four
  findings on clad gables and towers; the join speed-ups change no
  result on 17,000 random joins). Speed against the port on the 104
  roofs both calculate: own 165 ms, port 103 ms (was 645 ms;
  `dacad_cases.rs::own_core_speed_against_the_port`). Owner requirement
  of 2026-12-14: the own core has to do all the port does. Done since:
  towers (shaft cut out like a chimney, `MODEL-019`), a half-hip on an
  eave wall (nothing, `MODEL-007`), clad gables (`MODEL-022`, new;
  measured over the eave line in `own.rs::clad_gables`), a dormer on
  one stretch of a host wall with pitch breaks (`MODEL-020`). Still
  refused by name: walls leaning outward (E008, ZACH1), a clad gable
  another building stands against, a dormer over a pitch break, a
  courtyard closed by overhangs, and the overhang of a lower eave that
  covers the whole length of a higher wall beside it (92091101, 3314_A:
  the wall's side is gone from the eave outline and would have to come
  back into the sweep once the lower plane has passed it; a kernel
  event that does not exist yet). 2219 tests; samples 5 the same, 12
  merge, 3 listed, 10 differ (PRIORITY now calculated), 4 refused.
- After that: a wall that stands back and is shorter than the overhang of the lower eave beside it comes into the sweep as a waiting edge (`kernel::sweep_with`, MODEL-017, hand-derived test in `overhangs.rs`); sample 92091101 is calculated with DACAD's area and listed for DACAD's eave and abutment on notch walls with no roof beside them; 3314_A is still refused. Join lines are cut only against parts near them; that changes about 0.15 % of random joins by up to 0.6 mm, towards the exact value (a far plane no longer cuts a line: `join.rs::a_building_far_from_an_eave_leaves_its_length`). Gate: 2220 tests; samples 5 same, 12 merge, 4 listed, 10 differ, 3 refused; speed 177 ms against the port's 115 ms on 106 roofs. Not reviewed yet: cbff1970 and later.
- After that: the eleventh review (ad80e9ba..b1ada02b) found the waiting edge made for walls outside its rule (start-corner dependent refusal, an abutment in the middle of a slot) and two waiting walls in a row; a wall now waits only when it is shorter than the lower overhang beside it and both its neighbours have their sides (120,000 random outlines: no roof calculated before changes, 1.6 % newly calculated). Open from it: a wall under a lower overhang that never comes in is still left out silently (60 of 40,000 random roofs; refusing them was tried and loses roofs that look right); a bay on 0.1 m walls with eaves at 2, 3 and 5 keeps a 0.35 mm verge fragment in one mirrored pose.
- After that: MODEL-023, a wall may lean outward above a plane (a pitch over 90° in a break or half-hip): the kernel takes negative slopes, the leaning face is no roof, the plane above it starts in an eave, the self-check counts its plan area as negative; `Profile::new` refuses a line that comes out past its start (its unit test changed with the rule). Closed forms on 76 houses and 4500 random outlines in every pose. Still refused by name: leaning from the eave (C71, ZACH1) and leaning with objects or several buildings (E008). 3314_A analysed: an overhang of 4.67 m drawn through a slot between two higher walls to carry another roof's plane on, walls inside the swept region; stays refused. Gate: 2226 tests.
- After that: the twelfth review (b1ada02b..c7bfed6a) found leaning walls giving wrong roofs that pass the self-check (two loops growing into each other counted planes twice; a wall that had closed did not come back, so the roof came out past the eave outline), a leaning dormer wall reaching the join, an Internal error and a silent change with a wall that stands back. Fixed by refusing by name: the sweep lets a wall lean only while the front is one loop with every edge it started with; no leaning with a lower roof under an overhang; dormer walls are scanned. A waiting wall that never wakes is now refused too (about 0.15 % of random outlines with eaves at several heights). The reviewer's audit harness (target/review/own-core-leaning/h: face vertices inside the eave outline, order of surfaces per sample point, poses) gives 0 bad roofs on 13,000 outlines after the fix.
- After that: the thirteenth review (c7bfed6a..09a1f32d) found the kernel condition for leaning walls sound (about 8700 leaning roofs returned, all passing its geometric audit in every pose; plain houses with every wall leaning alike are never refused, L, T and U shapes with only some walls leaning in about 17 % of cases) and one hole: a wall that leans back out past its wall line was not seen to stand back. Fixed: whether a wall stands back is asked of the walls without their lean. Gate: 2228 tests.
- After that: speed of the own core's join (`join.rs`), results unchanged: boxes before every pairwise cut (`prepare` asks a face's solid only against triangles whose box reaches a piece of it; a face is cut only by faces of other buildings whose box reaches its own), the sides of a cutter found once (`Sides`), `clip_into`/`tidy` without a new list per cut, lengths compared as squares in `tidy`, `locate`, `one_plane` and `seen` instead of `hypot` (about a quarter of the time before), and in `seen` each piece beside a point asked once. On the 106 roofs (release): own 242 ms before, 117 ms after, the port 148 ms; 92091101 is still 2.6x the port (16 ms against 6). Checked with `target/review/own-core-waiting/diff join 6000 <seed>` (v3 = the tip before, v2 = working tree, `STRICT=1` compares the printed figures exactly): 0 of 16 662 joins changed, and the sample survey prints the same text. Replacing `hypot` in `V2::len` itself would save another 10 ms but moves figures in the last digits (119 of 6000 joins print differently), so the kernel keeps it. Lesson: callgrind's option is `--callgrind-out-file`; with a wrong option and its output thrown away an old profile was read as new. The fourteenth review (clean context, on c81efe27) found nothing: its harness `target/review/c81efe27/fuzz` compares old and new bit for bit on joins with dormers, chimneys and openings, jittered at the tolerance (72 000 cases, 0 changed).
- After that: an eave that lies on the roof of another building, no more than `DRAWN_EPS` above it and level along it, where that roof rises away from it is a gutter (`MODEL-018`, `join.rs::on_a_roof`, hand-derived test that failed first, with a 6 mm gap, a roof going on down and a roof crossed at a grade as the cases that stay eaves). TRAING07 (an overhang drawn 3 mm above the wing's roof: DACAD `S` 1.4 m, own `T` 0.7 + `S` 0.7 before) is now the same to the point merge; TRAING09 is listed as the point merge summed (every line pairs within 3 cm, 4.8 cm over 116 m of hips). Samples: 5 same, 13 merge, 5 listed, 8 differ, 3 refused. On random joins about 0.5 % change (eaves at grid heights lying exactly on another roof). A courtyard closed by overhangs was looked at and put after the samples: the port counts both overhangs through each other across the mouth (C shape 12 x 10, mouth 1 m, overhang 0.8: area 162.3), no available roof has one, and the own core needs the meeting of two loops of the front in the kernel for it (`next_event` asks a corner only against the sides of its own loop).
- After that: a ridge, hip or valley that lies on the side of a chimney (within `BESIDE_EPS`) is the wall abutment of the plane left on its other side, and along an opening a ridge is that plane's shed top (`MODEL-019`, `join.rs::against_a_block`, hand-derived test that failed first). TRAING05 has a chimney whose side is the ridge: DACAD `WV` 0.8 m and no ridge there, as the rule says. What is left of TRAING05 is listed: DACAD books an eave (2.0 m) on top of the wall abutment under one of four gable dormers. Samples: 5 same, 13 merge, 6 listed, 7 differ (91021421, E009, E010, HPS01, KRUPA006, PRIORITY, ZWEIPULT), 3 refused. `TECTORA_OWN_ALL=1` with `TECTORA_OWN_LINES=<name>` lists every line of both. Lesson: run clippy on the workspace before `make check` and before pushing (two pushes went out with a lint error).
- 2026-12-15 (own core, PR #88): fifteenth clean-context review (68263fa5..d39049f6) found two defects, fixed in e115690b with failing-first tests: an eave over another building's ridge was a gutter or an eave by that building's wall order (the plane under it is now taken just outside the eave); of two overlapping chimneys on a ridge the second one's side past the first stayed a ridge. Sample 91021421: two parallel planes 4.3 mm apart (eave typed 4.92 for 4.925) gave a valley and a hip 3.8 m long 5.7 mm from each other; MODEL-021 now measures the step square to the faces and lets the two lines lie up to 4 x DRAWN_EPS apart (`without_seams`). Its rest (T/c on a helper roof's half-hip front, as C78) is listed. Samples: 5 same, 13 merge, 7 listed, 6 differ (E009, E010, HPS01, KRUPA006, PRIORITY, ZWEIPULT), 3 refused. Open notes from the review: hip or valley along an opening's side is counted again as a verge (spec gap, same before); `on_a_roof` takes the lowest plane also under a MODEL-017 upper overhang; an eave exactly on another ridge disappears into it (pre-existing).
- 2026-12-15 (own core, PR #88): sample E009. A wing's plane given from a point (wall without length, eave 6) beside a lower eave (4.5) had no side in the eave outline and lost its eave and overhang; the next wall round a shallow outside corner (a bay's first side) was cut off the roof below the overhangs by the standing wall line. Both now wait and come into the front where the corner of the planes beside them reaches their line (`roof.rs::layer`: `passed` for a point wall that stands back, `sided` for a wall with a side in the eave outline but none in a sweep with standing walls; neither is refused when it never wakes). Hand-derived oracle `points.rs::a_plane_from_a_point_above_a_lower_eave_has_its_eave_where_the_lower_plane_has_risen` fails without either part. Tried and dropped: waking every wall without a side (changed 902 of 20000 random roofs and contradicts MODEL-002/021: a side that only shrinks carries no plane). Random roofs old vs new (`target/review/own-core-waiting/diff kernel 40000 11`, v1 = HEAD before): 8 changed, 1 newly ok, 0 lost; the one looked at had an eave and a verge in mid-air before. E009's rest is listed (DACAD books 4 of 26 hips of the many-sided roofs; abutment vs verge on the tower wall; tower 4 cm through the main eave). Samples: 5 same, 13 merge, 8 listed, 5 differ (E010, HPS01, KRUPA006, PRIORITY, ZWEIPULT), 3 refused. E010 analysed, not done: two buildings' verges on one line 0 to 2.8 cm apart (plane from a point given 0.4 degrees off) should be one valley; own books two verges each side, DACAD a valley east and two verges west.
- 2026-12-15 (own core, PR #88): sixteenth clean-context review (d39049f6..012429f8) handled. Its finding: a higher plane from a point that rises out of the building (10 x 6 house, point wall at a corner running south-west) woke and ended the sweep in `Open`; such a wall now waits only when the front can turn from the wall before it to the one after it by way of it (`between` in `roof.rs::layer`), test `points.rs::a_higher_plane_from_a_point_that_rises_out_of_the_house_is_no_plane`. A guard test holds that a cut-off wall that never comes in does not refuse the roof (what that roof must be is not hand-derived: open in MODEL-017). E009's listed hips corrected to 87 m. Open from the review: with random walls without length (its harness `target/review/012429f8/h points|family 20000 11`, `new` linked to the working tree) 9 of 20,000 roofs that were given without the point's plane are now refused ("ends above a lower roof"); one newly calculated roof (`family` case 706) has an eave on the point wall's own wall line at a height no wall has and no abutment where the short wall's overhang ends on the upright: not decided from MODEL-017.
- 2026-12-15 (own core, PR #88): the last five differing samples. PRIORITY, E010, ZWEIPULT and HPS01 are listed with reasons; KRUPA006 is the same as DACAD. Rules added, each with a hand-derived failing-first test: a wall that says its direction and is drawn up to 5 mm long is a wall without length (MODEL-021, `own.rs::kernel_walls`; HPS01's 2.4 mm mark); an eave is lower than another only by more than `DRAWN_EPS` (MODEL-017, `roof.rs::stand_back`; a 1 mm lower eave gave 0.5 m of eave and 0.6 m of abutment under an overhang); parallel faces of two buildings up to `DRAWN_EPS` apart are one surface and a line that close inside such a surface is no line (MODEL-018, `join.rs::one_plane`, `seen`); a plane whose wall has priority ends on the gable whose line it reaches, level against it (`WV`), and the gable's face goes on as a cheek (MODEL-008, `kernel.rs` take-over, `roof.rs::assemble`; KRUPA006's porch under the house's verge). Samples (34): 6 same, 13 merge, 12 listed, 0 differ unlisted, 3 refused (E008, ZACH1, 3314_A). Open: ZWEIPULT's area differs from DACAD by 0.11 m2, not traced; its helper roof 5 mm past the ridge stays a fin of 1 cm as drawn (no rule snaps a building's wall to another roof's ridge); two eaves of two buildings millimetres apart in height on one line are both counted (lines of two buildings are one only where they lie on each other).
- 2026-12-15 (own core, PR #88): seventeenth clean-context review (168e092e..02286421) handled. CODE-001: three buildings giving one plane 6 mm apart step by step lost area in one order of six (each cut away as one surface with the next); a face is now one surface with an earlier building's only where that building's face is counted (`join.rs`, `kept`), test `join.rs::planes_given_again_step_by_step_leave_no_plan_without_a_roof`; which lines are left in such a chain still depends on the order (Open in MODEL-018). CODE-002: two millimetre marks in a row were points or not depending on the start wall; each is now judged by its drawn length and the next wall starts where the first of them does (own_cases test extended over every start wall). Not reviewed yet: 1b5439f5 (priority at a gable) and this fix. To look at: join harness case 1440 (`STRICT=1 diff join 6000 5`) gained 0.17 m2 with `kept`; reasoned as a lower layer under an overhang that was missing before, not proven.
- 2026-12-15 (own core, PR #88): a courtyard the overhangs close is roofed round (`MODEL-002`): the sweep starts from the outline and the courtyard's eaves, and two fronts running opposite ways become one where a corner of one reaches the other (`kernel.rs::joined`, cross-loop event in `next_event`, `roof.rs::eave_loops`, `Roof::courtyards`). Hand-derived tests in `closed_forms.rs` and `own_cases.rs` (C house 12 by 12, yard 4 by 4: eaves 64, ridge 32, hips and valleys `10 sqrt(3)`, plan 160). Chimneys and a second building on such a roof were tried by hand and are right; still refused by name with a wall that stands back (`RoofError::Courtyard`). Eighteenth review (02286421..4954cc78): one finding, a plane with priority ending on an upright face left roofs open that calculated before (20 to 32 of 6000 random outlines with priority); it now ends there only if the roof closes, else the sweep runs again without the rule, for the whole roof at once (`kernel.rs::sweep_with`, test `a_plane_with_priority_goes_on_where_nothing_else_roofs_beyond_the_gable`). The reviewer proved join case 1440's new area right (triangle of plan 0.1171 under an overhang the old code dropped). Reviewer's notes left: the test evaluator `stays` in `tests/join.rs` still treats one surface with an earlier building as cut where that face is not counted; rotation dependence with priority on one outline (pre-existing, MODEL-012).
- 2026-12-15 (own core, PR #88): a gable may lean outward from its eave line (`MODEL-023`): a first pitch over 90 degrees is a gable that carries the planes beside it out past the wall line, verges on it are oblique (`OS`), and it may stand on a roof with objects, dormers or several buildings (nothing of its own building lies under it). `Profile::new` no longer refuses a line that comes out past its start (`stays_behind` says so; the adapter still refuses it above a plane). Hand-derived tests: `closed_forms.rs::a_gable_that_leans_outward_from_its_eave_line_carries_its_planes_out`, `own_cases.rs::a_dormer_front_that_leans_outward_carries_the_dormer_roof_out`. C71 and sample ZACH1 (pointed dormer with a front at 115 degrees) are calculated now and listed for one line: the host roof ends under the leaning front in a wall abutment, which DACAD books only under an upright front. Samples: 6 same, 13 merge, 13 listed, 2 refused (E008, 3314_A); cases: 61 same, 15 listed, 0 refused.
- 2026-12-15 (own core, PR #88): nineteenth clean-context review (4954cc78..011c9145) handled. CODE-001: some courtyards with three gables or several pitches came back `Open`, `Budget` or `Unsound`; a roof round a courtyard that does not come out is now refused as `Courtyard` (`roof.rs::swept`, test `a_courtyard_whose_roof_does_not_come_out_is_refused_by_name`); the cause in the sweep is not found yet (about 80 of 1400 random courtyards). CODE-002: the priority-at-a-gable fallback was per sweep; it is now per roof (`Group::ends`, `roof()` builds again with no ending when the roof with endings is refused for any reason). CODE-003: spec wording of MODEL-002 aligned (refused with a wall that stands back). Not reviewed yet: this fix and b42291c8 (leaning gable). E008 looked at: its main roof is a lower roof all round, an upright storey with a 135 degree soffit on the long sides and point walls with an overhang of 0.5 at 13.1 on the ends; with the point walls' overhang rewritten as the same soffit the kernel sweeps the main roof in one go, so the way in is to treat the overhang of a higher eave as a soffit in the one sweep, then the join with two layers of one building for its twelve dormers.
- 2026-12-15 (own core, E008 analysed, nothing changed): with the refusals lifted by hand and the end walls' overhang rewritten as the same 135 degree soffit the long sides have, the own core calculates E008 with its twelve dormers, and F, G, K match DACAD. What would be left is explained: DACAD books the start of the upper roof above the soffit as a break where the own core has an eave (48.4 m, as MODEL-023 says); it runs the break line at 13.8 through the four dormer fronts on each side that stand in it, where the own core has the roof ending under each front (WV 8 x 1.6 m); and it draws the skirt under the storey 0.5 m longer than its wall at both ends, over the side roofs (verges 4 x 0.81 m, 2 m of eave and break). Not solved: the real overhang of the end walls (0.5 at 13.1, a lower roof running under it up to 13.39) together with a leaning wall. Writing the overhang of a higher eave as a thin soffit in the one sweep is not the same as MODEL-017 (tried: the lower plane then stops at the eave height instead of running on under the overhang; four oracles of MODEL-017 fail), so E008 needs the layers of MODEL-017 with a leaning wall in them: the end wall is a point, its overhang strip has to take its width from the long walls as they stand at that height (leaned out by the soffit), and `stand_back` has to see walls with their lean.
- 2026-12-15 (own core, PR #88): courtyards whose fronts meet along stretches of two sides (gables round the yard) are parted into their real parts: two fronts made one at a point by `kernel.rs::joined` are no longer parted there again by `normalize` (they used to swap back and forth to the event budget); a courtyard with a part of the plan between gables and no plane over it stays refused, rightly. Twentieth review (011c9145..6de6eec8) handled: CODE-001 a gable leaning from its eave line beside a second building let that building's roof run into the leaning wall (the join takes a solid from the wall outline): refused by name with several buildings until the join has a leaning solid; CODE-002 `one_gable` copied a lean onto the upright gable in line with it: a lean is its own wall's; CODE-003 a refusal by name on a courtyard roof keeps its name; verge on a face leaning less than `SEAM_EPS` is square. Left as is and written here: the priority retry also follows a refusal by name (four random roofs now calculated with no priority ending where they were refused); the test evaluator note of review 18; reviewer 20's pre-existing notes (a dormer whose cheeks run past the host's ridge gives an absurd roof; a building against an upright gable of a higher one gets verges and no abutment; `stand_back` counts a leaning gable's knot as an eave). Not reviewed yet: 65071744 and this fix. Gate: 2250 passed, 0 failed, 38 ignored.
- 2026-12-15 (own core, PR #88): sample E008 is calculated (listed, reasons in `LISTED`). A wall that leans outward above a plane now goes together with a lower roof under an overhang where the walls that lean are others than those that stand back (`roof.rs::roof_of`, `together` takes the two planes at a leaning face in one sweep, `under_overhangs` counts the plan under both once), hand-derived test `closed_forms.rs::a_lower_roof_with_walls_that_lean_runs_under_the_overhang_of_a_higher_eave` that failed first; a wall that itself stands back and leans stays refused. With dormers, chimneys, openings and several buildings a lean above a plane is followed where none of them lies in plan under the leaning face (`join.rs::join_all`, refusal `UNDER_A_LEAN`); roof windows on such a roof and a lean on a dormer's own wall above its plane stay refused (`own.rs`). Changed assertions, both by rule change: the chimney case of `own_cases.rs::a_wall_leaning_outward_above_a_plane` now names the new refusal, and the house gained cases with a chimney and a dormer clear of the lean. Samples: 6 same, 13 merge, 14 listed, 1 refused (3314_A). Open: E008 costs 3.7 times the port (35 ms); 0.085 m2 of its area not traced; another building wholly under a leaning face is refused by its outline, a dormer only by what is left of it.
- 2026-12-15 (own core, PR #88): twenty-first clean-context review (6de6eec8..17ecc0fa) handled. CODE-001, older than the diff: the end plane of a hipped wing that reaches the higher wall's line before the wing's sides have met went on through the higher building. A plane that has come in over its own wall and reaches the line of walls standing back on both sides of it now ends on that line (`kernel.rs::take_over`, `EdgeIn::stands`, `EdgeIn::over`; tests `overhangs.rs::a_hipped_wing_that_reaches_the_higher_wall_before_it_closes_ends_on_it`, `closed_forms.rs::a_leaning_wing_with_a_hip_end_ends_on_the_higher_wall`). A first version without "both sides" and "over its own wall" changed 9 % of 40,000 random stepped roofs; an independent check (every plane 6 high over its wall line: the ridges must be those of the walls without overhangs) showed it wrong at a step in a wall line and at the mouth of a shallow notch (`an_overhang_out_of_a_shallow_notch_goes_on_to_its_own_wall`). As it stands 0.24 % change, 1.3 % are newly calculated, 1 of 40,000 newly refused. CODE-002: a leaning face inside the overhang of a higher eave is refused by name (`roof.rs::together`, test `a_leaning_face_in_the_overhang_of_a_higher_eave_is_refused`). For sample 3314_A: a wall passed by a lower overhang between two parallel walls comes in as the cheek the lower roof ends on (the test that held it refused is replaced by a hand-derived one), and an overhang deeper than its notch runs out between the two higher eaves (`roof.rs::steps_on_passed_walls`, `kernel.rs::wake` in line). 3314_A is still refused, now as "the overhang of a higher eave ends above a lower roof". The plate check stays in the scratch harness (`target/review/own-core-waiting/diff plate`): about a fifth of its random roofs fail it before and after, mostly 0.25 m walls with 2.5 m overhangs, not looked into.
- 2026-12-15 (own core, PR #88): sample 3314_A is calculated and listed, so none of DACAD's 34 samples is refused (6 the same, 13 to the point merge, 15 listed). Two things held it: the step a deep overhang leaves beside a passed wall was put on the wall line only for a wall exactly along it (the notch's side wall is drawn 3.4 mm askew; now within `DRAWN_EPS`, `roof.rs::steps_on_passed_walls`, test `overhangs.rs::a_notch_drawn_millimetres_askew_keeps_its_deep_overhang`, refused before), and a wall without length whose next wall starts 5.9 mm beside it was taken as a 6 mm wall (a wall that says its direction is a point up to a centimetre, `own.rs::MARKER_LEN`, case added to `own_cases.rs::a_wall_drawn_millimetres_long_that_says_its_direction_is_a_point`, failed before). Area, hips and valleys are DACAD's. Listed: the canopy and the second building's lean-to are one plane drawn millimetres apart, and the edge between them is booked by both buildings (open in MODEL-018; DACAD books one of the two lines); DACAD books only the two ends of the lean-to's top. Tried and dropped: calling a verge square within `DRAWN_EPS` over its length (breaks `planes_reach_an_upright_face_nearly_parallel_to_them` and changes E010).
- 2026-12-15 (own core, PR #88): twenty-second clean-context review (17ecc0fa..be9a6d2a) handled; it rederived the four new oracles (all right) and judged the changed random roofs (old ran a bay's end plane into the house as a trough, new is right by the rule). CODE-001: walls in one line were one sweep edge although only one stood back, so the new take-over fired by the start corner (3 of 6000 poses); they are one edge only where both stand back or neither (`roof.rs::swept`, test `walls_in_line_of_which_one_stands_back_give_one_roof_from_every_wall`). CODE-002: against a higher wall without an overhang the wing's end plane still went through (93.64 for 99.39); such a wall counts as it stands, upright to its eave (`roof.rs::layer`, `a_hipped_wing_ends_on_a_higher_wall_without_an_overhang`). CODE-003: the "both sides" condition had no test (`a_plane_goes_on_beside_a_single_wall_that_stands_back`, hand-derived, fails without it). Against 17ecc0fa on 40,000 random roofs: 0.83 % change, 1.4 % newly calculated, 11 newly refused by name. Open from the review: plate case 6303 (a piece of an oblique wall's plane above 6 with no line along it, older than this work); which flanking face crosses the gap when the two differ; `wake` in line accepts any positive gap.
- 2026-12-15 (own core, PR #88): twenty-third clean-context review (be9a6d2a..28b3d7ef) handled. It found that four existing tests in `overhangs.rs` had lost `VergeOblique` from their verge sums in 7f5ea0c6 (a search-and-replace of mine that hit more than its target; the sum was 0 in all four, restored). The marker length is now the model's one constant `model::MARKER_SNAP`, 1 cm, shared by the model's overlap check, the sweep fallback and the own adapter (before, a mark 7 mm straight back was a point to the adapter and overlapping walls to the check; case added to `a_wall_drawn_millimetres_long_that_says_its_direction_is_a_point`). Open, written into MODEL-017 with its roof: a higher wall with an overhang that does not stand back does not end a plane that reaches its wall line round another wall's end (the roof jumps between overhang 0 and 1 cm). The reviewer rederived the two new closed forms (right) and found the newly refused random roofs rightly refused (a wall standing back with its eave above the roof, hidden before by a wall elsewhere in its line).
- 2026-12-15 (own core, PR #88): twenty-fourth clean-context review (797e9d25) found that sharing the marker length at 1 cm changed the shipping path: a rectangle with a mark 7 mm along a wall, which the sweep fallback calculated, became a core error. The model's `MARKER_SNAP` and the sweep's snap are back at 5 mm, untouched by this branch; only the own adapter takes a mark up to 1 cm as a point (`own.rs::MARKER_LEN`). A mark running 5 to 10 mm straight back is therefore still refused by the model's check as overlapping walls before the own core sees it (open in MODEL-021; the test case for it added in 797e9d25 is taken out again).
- 2026-12-15 (own core, PR #88): Jakub handed the eight listed decisions to Fable ("decide yourself by Fable and by what is used"); all eight stay as the own core has them, with outside definitions for valley, step flashing and eave named in `memory/decisions.md`. Pictures of every decision and of the two open defects (bay roof that jumps with a 1 cm overhang, MODEL-017; edge between two buildings' faces in one plane, MODEL-018) are in the project files (`own-core-decisions/`), drawn from the fixture cases and kernel tests. No code changed. Open, not a decision: a notice for a roof window that reaches over a ridge, to add when the own core is switched on.
- 2026-12-15 (own core, PR #88): the edge between two buildings' faces in one plane (open in MODEL-018, sample 3314_A) is no line any more. `join::seen`: where a line is an edge of its roof (eave, verge, shed top), a face of another building in the same plane up to `DRAWN_EPS` from it in plan is one surface with it (`across`); pieces near a line are asked within that reach. Test `join.rs::faces_of_one_plane_side_by_side_millimetres_apart_have_no_line_between_them` (two sheds 0 to 4 mm apart are one shed, 1 cm apart two; failed before on the verges). A first version without the two conditions dropped a 2 cm wall front on a random join; with them 6000 random joins (seed 5) change in none but two rounding digits. 3314_A now differs from DACAD only in DACAD's own two defects and its point merge. make check 2261 passed, 0 failed, 38 ignored.
- 2026-12-15 (own core, PR #88): twenty-fifth clean-context review (85a7e137..1a3c43ee) handled. It rederived the new oracle (right) and found one defect: the gap between two faces of one plane was asked once per stretch, so where it widens along the edge the whole line was dropped or kept (two sheds, the second's side wall askew by 9.9 mm and by 12 mm). `join::seen` now cuts a line where the gap passes `DRAWN_EPS` and where an edge along it begins, and `across` measures the gap square to the line against an edge of the other face that runs along it (turning by no more than 1 in 2), so a face that meets the line's end round a corner takes nothing off it (a point probe took 5 mm off 16 of 6000 random joins). Test `join.rs::faces_of_one_plane_whose_gap_widens_have_a_line_only_where_they_are_apart`, derived by hand, failed before. 6000 random joins (seeds 5, 8): no change but rounding digits; the reviewer's 32,000 fuzzed joins without two faces in one plane were the same before and after 1a3c43ee. Open from it: `across` also applies to the sides of holes narrower than 5 mm (not reproduced). Bay roof beside a higher wall with an overhang: two fixes tried and dropped (written in MODEL-017); the under/over layering changes a right ridge when a wall that no lower roof reaches is made to stand back (plate case 4988, seed 3), to be found first.
- 2026-12-15 (own core, PR #88): the two untraced area differences are traced by comparing faces plane by plane with the port (a temporary print of both cores' faces, areas summed per pitch, plans subtracted with shapely; not committed). ZWEIPULT (0.11 m2): strips up to 5 mm wide along the ridge DACAD's merge lays askew. E008 (0.085 m2): strips 2 mm wide between the dormer fronts and the break lines as drawn. Both are in the listed reasons now; no code changed (only the two reason strings in `dacad_cases.rs`, `own_core` tests rerun, 3 passed).
- 2026-12-15 (own core, PR #88): a wall a lower overhang passes now comes into the roof also when it is one plane with another wall in its line that stands back (`roof::layer` `present` asked the sweep edge, which the other wall already had in the front; now it asks the wall). Found as the root cause of plate case 4988 (seed 3): the in-line "stand back together" experiment for the bay roof merged the passed wall with its neighbour and lost it. One random roof of 40000 changed (case 37976, seed 11: the old roof had an eave along a gable). Test `a_passed_wall_in_line_with_another_that_stands_back_comes_into_the_roof` (ridge 4.25 before, 4 by hand).
- 2026-12-15 (own core, PR #88): MODEL-017 bay open item closed. A wall with an overhang in the line of a wall that stands back, across a wing no higher than the two, stands back too whatever its overhang (`stand_back` `across`, `wing`); tried first with the roof kept as before when the roof would then be refused (`roof()` `attempt`). The bay house no longer jumps between overhang 0 and 1 cm (WV 2 m in all of 0, 1 cm, 30 cm, 50 cm). Scratch harness: kernel 40000 seeds 11/5: ~1000 changed, 23/26 newly calculated, 0 newly refused; plate 6000 seeds 3/9: 7/6 ridges turned right, 0 turned wrong; poseall 6000 clean; join seed 5: 141 changed (136 before); 34 samples unchanged; make check 2264 passed. Without the fallback 105 of 40000 random roofs were newly refused (ENDS; those looked at had a low plane swallowing a higher wall, and the old roof of one had an eave on a wall line). First run on dacad-mass s1 (826 captures): 667 same, 17 merge, 141 differ (83 in area only, e.g. R1_0001 own 110.01 vs 109.34), 1 panic: not analysed yet.
- 2026-12-15 (own core, PR #88): the bay rule of 2f9ba581 was too wide and is narrowed: a wall stands back across a wing only when one of the wing's eaves is below both walls' eaves by more than `DRAWN_EPS` (`stand_back` `wing`). Found by the survey on the 825 captured roofs outside the repository: one roof with a porch whose eaves are at the height of the wall piece beside it was the same as DACAD before and got eaves on its wall line. Test `overhangs.rs::a_wall_does_not_stand_back_across_a_wing_as_high_as_itself` (every eave on an eave line; failed on 2f9ba581 with an eave at 4.886). The survey on the 825 roofs is the same as before 2f9ba581 again (668 same, 88 by windows beyond their faces, 11 by the merge, 58 differ). Lesson: run that survey before and after every kernel change, the random harness did not see this.
- 2026-12-15 (own core, PR #88): twenty-sixth clean-context review (6abd738a..2f9ba581) handled. CODE-001 (walls side by side stood back for each other: `wing` was true for an empty path) was already closed by the narrowing of f74a8935; its input is now the test `walls_side_by_side_in_one_line_do_not_stand_back_for_each_other`. CODE-002 (a bay roof 0.25 m too high) led to two defects older than the bay rule, both in `roof::layer`: (1) a wall shorter than the overhang of the eave beside it waited to come into the roof only if it stood back; one without an overhang, or with its eave at the passing eave's height, never came in and its plane was missing (now every such eave wall waits; the refusal stays for walls that stand back); (2) a wall whose side in the eave outline is a point made the whole sweep edge a point, also for the wall in its line that is one plane with it (now the point is an edge of its own). Tests `a_wall_shorter_than_the_overhang_beside_it_comes_into_the_roof`, `a_wall_passed_by_an_eave_at_its_own_height_comes_into_the_roof` (both failed before). Scratch harness: plate oracle 6000, seed 3: 408 roofs turned right, 0 turned wrong (717 still wrong before and after); kernel 40000, seed 11: 2217 changed, 46 newly calculated, 73 newly refused (two looked at: the roof now has the short wall's plane and a higher eave has no plane above it; one of them is a right refusal, the other a low plane from a 0.1 m wall that runs on under a higher eave, not decided). The 34 samples, the 76 cases and the 825 captured roofs are unchanged. Seed 9: 392 turned right, 2 turned wrong (cases 2426 and 3902: overhangs of 2.5 m out of notches 0.25 to 2.25 m deep, whose eave lines lie beyond the far side of the building; open).
- 2026-12-15 (own core, PR #88): twenty-seventh clean-context review (2f9ba581..0725bc18) handled. CODE-001/002: the narrowing of f74a8935 took a wall in the line of one that stands back out of standing back where the roof needs it (a right roof came out wrong without a refusal; right roofs were refused). Two cases are now rules in MODEL-017 (`stand_back` `past`, `under`): the wall's own lower overhang passes the whole wall that stands back, or the lower roof that meets that wall has an overhang longer than it and runs on under this wall's overhang. `roof::layer` and `steps_on_passed_walls` ask whether the passing eave stands on its eave line in that sweep (`stands`), not whether it stands back at all. Test `an_overhang_past_the_whole_wall_that_stands_back_beside_it_stands_back_too` (both the reviewer's inputs, hand-derived, fails before). Reviewer's three-way plate harness (kept in `target/review/model017b`, base 2f9ba581 against the working tree, 6000 roofs each): bays seed 3 and 7: 0 right roofs turned wrong, 1 right roof refused (the review counted 5 turned wrong in its 12000); deep notches seeds 5 and 9: 1 right roof turned wrong (already at f74a8935), 1 refused, 43 refused roofs now right, 12 refused roofs now wrong (open: wrong without a refusal, all with overhangs of 1.5 to 2.5 m out of notches 0.25 m deep; about 670 of 6000 such roofs are wrong before and after). Random roofs seed 11: 61 newly calculated, 73 newly refused as before; pose 6000 clean; samples, fixture cases and the 825 captured roofs unchanged. Seven of the captured roofs' differences are read and listed with their reasons (`LISTED`); 12 remain to read.
- 2026-12-15 (own core, PR #88): `make check` 2269 passed, 0 failed, 38 ignored on the review-27 fix. The last 12 differing roofs of the 825 captured ones are read and listed with reasons: six are DACAD's point merge beyond the survey's allowance, two a dormer rising over the host's ridge (MODEL-020), one a valley inside a chimney DACAD books as an abutment, one a window beyond its face with a chimney on the ridge, and two (R1_0350, R1_0612) DACAD planes that overlap (its area is 4.9 and 8.1 m2 over one layer of roof on the eave outline) at parallel planes of two eave heights beside a wall with priority. Survey: 668 same, 88 windows, 36 dormer class, 14 point merge, 19 listed, 0 unlisted, 0 refused. Open on the last two: where the own core's cheek between the parallel planes must stand is not derived by hand, and its 0.14 and 1.14 m2 over one layer are not traced.
- 2026-12-15 (own core, PR #88): walls in one line that the overhangs beside them pass together now all come into the roof (MODEL-017; `roof::layer` registers each wall of the run as waiting between every pair of the walls with a side and the run's other walls, `kernel::Waiting::wall` makes such a wall come in once). Before only a single passed wall between two walls with sides waited. Test `walls_in_one_line_that_overhangs_pass_together_all_come_into_the_roof` (hand-derived, ridge at 6.75 before). Plate harness against dc1ae7c2, 6000 bay roofs seed 3: 95 wrong roofs now right, 43 refused now right, 0 right turned wrong, 1 refused now wrong, 113 still wrong, 377 still refused. The plate oracle only holds where no overhang reaches over the building or meets the overhang of a wall facing it (a notch closed by overhangs is roofed over, MODEL-002): the harness now leaves those out (`OPEN=1`), which is about a third of the deep-notch roofs and most of what was counted as wrong there before. Random roofs seed 11, pose, samples, fixture cases and the 825 captured roofs unchanged. Open: a run between two parallel eave lines.
- 2026-12-15 (own core, PR #88): twenty-eighth clean-context review (48a9fdcb..dc1ae7c2) handled. CODE-001 (`past` made a lower wall stand back where a higher eave meets the short wall: a right roof wrong) and CODE-002 (`under` then carried on across a wing; right roofs refused): `past` now asks that what meets the short wall at its other end is no higher than the wall that stands back for it; a wall that stands back for a short wall does not seed `wing`; and `roof()` tries the back-sets in three steps (`stand_back(groups, reach)`: 2 all rules, 1 without the short-wall rules, 0 without the wing rule), the next only when the roof is refused. CODE-003: the `stands` change has a test now. Test `a_wall_stands_back_for_a_short_wall_beside_it_only_where_the_roof_needs_it` (the review's three inputs, rederived by hand; fails before). Lesson from the review: measure a kernel change against its own base commit, not an older one. Plate harness, 48a9fdcb against the working tree with the run rule of d0aa7e11, 4 x 6000 roofs, those with a notch closed by overhangs left out (about 20,000 left): right turned wrong 1 (seed 3 mode 0 case 4081, open), right now refused 0, wrong now right 295, refused now right 429, refused now wrong 27, wrong now refused 8; still wrong 649, still refused 1347. Random roofs seed 11, pose, join, samples, fixture cases and both captured sets unchanged. Second captured set surveyed for the first time (`/mnt/project-files/dacad-mass/s2/results`, 809 roofs, outside the repository): 666 same, 84 windows, 25 dormer class, 15 point merge, 15 differ (to read), 4 refused ("the overhang of a higher eave has no plane", refused at 6764753c too).
- 2026-12-15 (own core, PR #88): `make check` 2271 passed, 0 failed, 38 ignored on the review-28 fix. The 15 differing roofs of the second captured set are read and listed with reasons: three where DACAD's roof runs away (up to 17,257 m2 for a house of 15 by 6 m, an upper gable plane that starts above where the roof closes), two overlaps beside a notch with eaves at several heights (the own core has exactly one layer less the chimney), two breaks DACAD books where the pitch does not change, one hip under a chimney taken off twice, four point merges, two pairs of planes 1 cm apart as drawn that DACAD merges, and one decision (R2_0653: side overhangs that meet over a notch close it, MODEL-002; DACAD drains two valleys into a slot without width). Second set: 666 same, 84 windows, 25 dormer class, 15 point merge, 15 listed, 0 unlisted, 4 refused (R2_0053, 0236, 0613, 0850: a short notch or bay wall with its eave above the others; "the overhang of a higher eave has no plane"; next to fix).
- 2026-12-15 (own core, PR #88): a wall with an overhang whose eave the roof closes below no longer refuses the roof (MODEL-017, decision by the owner's standing delegation; the old oracle `an_overhang_whose_eave_is_above_the_roof_is_refused` is replaced by `..._is_left_out`, which holds the roof instead of the refusal). Such a wall carries no plane, so its overhang is left out and the roof is that of the wall without it (`roof_without`, `Roof::without_overhang`); it holds only where the roof stays below the start of the wall's plane all along the wall (`highest_inside`) or the wall is the back of a recess its sides' overhangs close (`recess_closed`, MODEL-002), anything else stays refused by name. The four roofs of the second captured set that were refused are calculated and listed (two recesses closed by overhangs, two short walls with a high eave where DACAD starts a plane in mid-roof). 36,000 random plate roofs: none changed. The probe's filter for closed notches now also sees overhangs that just meet and a side without overhang.
- 2026-12-15 (own core, PR #88): twenty-ninth clean-context review (41f334bf..fb842dad) handled. CODE-001: the `past` guard of fb842dad made right roofs wrong or refused and no test needed it: dropped. CODE-002: a wall standing back as one eave with a wall that does so for a short wall carried that on across a wing (`beside_short` is now inherited). CODE-003: which of two walls of one run came in first at a corner followed the order of the walls (MODEL-012): `kernel::Waiting::rank`, the one furthest from the passing overhang first. CODE-004: the `stands` change of dc1ae7c2 has a hand-derived test now. Tests `a_wall_stands_back_for_the_short_wall_beside_it_whatever_meets_that_wall`, `a_wall_that_waits_is_passed_by_a_wall_that_stands_back_elsewhere`, `walls_of_one_line_come_in_alike_from_every_start`. Plate probe against fb842dad, 36,000 roofs: 9 more right, 1 right turned wrong (seed 3 mode 0 case 2380), 1 refused turned wrong. Open: about 30 of 36,000 random roofs still depend on the start wall (area of the overhangs or a refusal; they did before this branch's last commits too).
- 2026-12-15: Own core against DACAD's join (mr3, 350 sets of two and three buildings; core-stress, 26 roofs; both outside the repository, survey format). Survey classes added in `dacad_cases.rs`: `only_where_buildings_meet` (crossing overhangs; level line on another building's wall booked S / WH / not at all; own line DACAD draws without a code), `left_open` (DACAD's join leaves an `OS` inside the roof: no reference), `drawn_allowance` (DACAD's own line ends 2 mm to 3 cm apart move its area). mr3: 74 same, 118 merge, 89 + 22 buildings meet, 23 no reference, 24 differ, 0 refused. core-stress: 12 same, 14 differ. Next: the 24 (first the eave on a higher building's gable wall, M3_0074, which must be `WH`), then core-stress.
- 2026-12-15 (own core, PR #88): an eave on the wall of another building that stands above it is a rear abutment (`join.rs::on_a_roof`, MODEL-018), found on M3_0074. The relative eave figure in `an_eave_lying_on_another_roof_that_rises_away_from_it_is_a_gutter` became absolute (the lower roof's north eave under the overhang is `WH` now). mr3 after it: 51 same, 72 merge, 92 crossing, 85 booked differently (DACAD has `T`, `S` or nothing where own has `WH`), 23 no reference, 27 differ.
- 2026-12-15 (own core, PR #88): thirtieth clean-context review (681d22b5..f6f8e621), no wrong roof. CODE-001 fixed with a test that failed first: `recess_closed` asked the sides to be as long as the back's whole overhang, so a closed recess shallower than that was refused; it now asks for as far as the back's eave line moves before the sides' meet. CODE-004: the refusal named in MODEL-017 in full. CODE-005: a doc comment that claimed a fix the test does not show is corrected. Open (written into MODEL-017): CODE-003, no closed-form test for the roof that stays refused as BARE (searched three families, none refuses); CODE-002, 2 of 36,000 plate roofs calculated since f6f8e621 depend on the start wall (older dependence the refusal hid; reviewer's inputs in `.claude/worktrees/agent-a1cb923feaf35a00e/target/review/m017d/repro.rs`, may vanish).
- 2026-12-15 (own core, PR #88): survey class `only_where_buildings_meet` also takes what is left of a differently booked level line where the overhangs cross, and an eave up to 1 cm above another roof (DACAD: gutter). mr3: 51 same, 72 merge, 92 crossing, 92 booked, 23 no reference, 20 differ (M3_0022 0033 0047 0087 0099 0117 0131 0158 0178 0202 0205 0234 0238 0263 0271 0286 0309 0313 0326 0341), to be read one by one.
- 2026-12-15 (own core, PR #88): core-stress (26 single roofs) read: 14 `LISTED` with reasons (S02 near-pyramid x6: DACAD's area for one roof varies 44.6 to 68.5 m2 with position, own constant 60.0648; S03 notch gables x3: valley vs wall abutment on one line at a step; S05: triangle, DACAD's outline crosses itself; S06 x4: notch closed by overhangs, MODEL-002). core-stress now 7 same, 5 merge, 14 listed, 0 differ. `LISTED` has 67 entries.
- 2026-12-15 (own core, PR #88): survey: `same_lines` (every stretch within 3 cm of the other's, totals differ only by merged ends) counts as merge; DACAD's break `c` on an eave under another overhang counts with its gutters; 6 mr3 roofs `LISTED` (M3_0087, 0099, 0158, 0238, 0313, 0341). mr3: 51 same, 74 merge, 92 crossing, 93 booked, 23 no reference, 6 listed, 11 differ (M3_0033 0047 0117 0131 0178 0202 0234 0271 0286 0309 0326: chimney on a joint x3, DACAD eaves not level x2, stubs of 5-8 cm x4, crossing overhangs with breaks x2; not all traced). `LISTED` has 73 entries.
- 2026-12-15 (own core, PR #88): thirty-first clean-context review (f6f8e621..0d496c12). CODE-001 fixed with a test that failed first: the new rear-abutment rule measured the other roof 0.1 mm outside the eave, so two facing eaves above 88.85 degrees became abutments and no gutter; it now measures on the eave's line (`two_eaves_on_one_line_are_one_gutter` at 89 degrees). CODE-002..005, the survey classes were too loose: a gable's strip no longer divides the area allowance by cos 89; a differently booked level line must lie on a wall where another building stands; `left_open` needs DACAD's `OS` at two buildings or on a line the own core has; `same_lines` checks totals per code and counts only moved lines. mr3 after it: 51 same, 74 merge, 92 crossing, 91 booked, 18 no reference, 7 listed (M3_0178 added), 17 differ (M3_0033 0047 0081 0102 0117 0131 0172 0179 0202 0234 0248 0270 0271 0284 0286 0309 0326). Not done from the review: `inside` looks at a stretch's ends only; `recess_closed` ignores oblique backs (older).
- 2026-12-15 (own core, PR #88): the 17 open sets of several buildings read one by one; no kernel change came of them. The survey's classes now say what was found: a reference line hidden under another building's roof (the overhang of one over the walls of the other), an open verge of the reference that is a sliver beside a hip (both ends on own lines), a level line that runs on past the wall's end into its corner, a line drawn on through a chimney, an eave drawn out of level (compared within its tilt), and the area with a window taken off whole. M3_0202 and M3_0286 are listed with their hand calculation (a 5 cm gutter under a hip plane's tip; a hip's end on a wall, x = 9.89 - 4.82 tan 20 / tan 50 = 8.418 where DACAD has 8.444). All five sets: 0 differ, 0 refused (samples 34, s1 825, s2 809, core-stress 26, mr3 350: 51 same, 74 merge, 97 overlap, 97 booked, 22 no reference, 9 listed). Open in the kernel as before: the cheek between parallel planes, the start-wall dependence of ~30 of 36,000 random plates, the adapter's notice for a left-out overhang, stage 5.
- 2026-12-15 (own core, PR #88): thirty-second clean-context review (0d496c12..03b9de6f): kernel fix and both hand calculations confirmed; four survey classes accepted more than they said and are narrowed: a line in a chimney must have its middle inside and be no abutment; a level line may run past its wall's end only for DACAD's line and by the widest overhang; an eave out of level is DACAD's only and the own one beside it level; a DACAD-only line where an overhang reaches over another building must lie below the own roof there. M3_0309 fell out by that and is listed with its hand calculation (abutment ends where the other building's plane comes out over its wall, y = 7.34 - 0.3 tan 52 / tan 46 = 6.969). mr3: 51 same, 74 merge, 95 + 98, 22 no reference, 10 listed, 0 differ. Not done from the review: `left_open` excuses the other codes of a set once DACAD has an open verge; an own core that deducted no window at all would still pass the joined classes' area check.
- 2026-12-15 (own core, PR #88): the step between two parallel planes on R1_0612 read by hand (no kernel change). The 1.13 m2 over one layer is the notch's low side plane under the back wall's overhang, hand-derived. The cheek between the back wall's plane and the lower south plane stands on the eave line of the notch's side wall (x = 3.55) up to the back wall's line and jogs 7.1 cm east beyond it, with a level edge of 7.1 cm at 3.853 on that line: `kernel.rs::wake` lets the waiting side wall come in "on its own line" where the lower plane has reached the back wall's line, and that line has moved since 3.25. Varying the notch's depth d (probe `gen`): d <= 0.429 gives a straight cheek on x = 3.55, deeper ones the jog 3.55 + (d - 0.429), d = 1.5 a real plane with a hip. Open decision for MODEL-017: straight on the eave line (continuous with the shallow notch), or on the side wall's wall line x = 4.05 (the lower roof then never crosses that wall). Start-wall dependence measured again at dc759ac5: 38 of 36,000 random plates (pose.log in the scratchpad), all with an overhang wider than its wall is long, e.g. seed 1 mode 0 case 3581: a 1.5 m overhang from a 0.5 m notch wall across the front of two walls in one line.
- 2026-12-15 (own core, PR #88): tried on the R1_0612 jog and taken back: letting a waiting wall that no longer stands on its line come in at the step's place (`kernel.rs::wake`, the `in_line` case) changes nothing on that roof and no test, so the jog is not made there; it is on the back wall's line, where the overhang strip (bounded on x = 3.55) and the roof inside it are put together (`roof.rs`). With the notch 1.2 deep the level edge on that line is 0.77 m long (3.55 to 4.321 at 3.853, the lower plane 2 cm below its far end), so the open item is a defect to fix, not only a place to decide: next, read which layer gives the back wall's plane its east end inside the wall line.
- 2026-12-15 (own core, PR #88): the same notch 1.5 deep gives the reference shape for the open item: the side wall's plane is then a real band 0.27 m wide between its valley with the back wall's plane (from the corner of their eave lines) and its hip with the lower south plane (from where that plane's verge reaches 3.25), both running north-east to the ridge; the back wall's plane has everything north-west of it. Below a depth of 1.229 (0.429 + the back wall's overhang 0.8) the valley's line lies south-east of the hip's, the band is turned inside out and the side wall has no plane: the two parallel planes overlap in plan by that band and need an upright face. Three places for it: straight on the side wall's eave line x = 3.55 (what the kernel gives up to a depth of 0.429, and MODEL-008's upright face on the line of the step in the outline), along the hip's or the valley's line (continuous with the 1.5 deep notch at 1.229), or the jog the kernel gives now (continuous with neither). Recommended, not yet built: the first, for every depth below 1.229, with the oracle 'no eave above the highest eave height, one abutment of 4.05 / cos 37 on x = 3.55, a shed top of 0.55 / tan 37'.
- 2026-12-16 (own core, PR #88): cause of the R1_0612 jog found, not fixed. `roof.rs::roof_of` puts the roof together from two sweeps that disagree about the notch's side wall (eave 3.25, as the back wall). In `top` (every wall on its eave line) the lower south plane's verge reaches 3.25 past the corner of the two eave lines, the side wall never gets a side, and the step stays on x = 3.55 all the way up: one straight cheek. In `below` (the back wall on its wall line) the side wall's eave runs on to the back wall's line, so it has a side, a triangle of plane and a hip that ends on that line, and the cheek stands where the hip ends. `overhangs` then takes from `top` everything within the back wall's band, all along its line: the lower plane's piece over that triangle, which makes the triangle 'under an overhang without coming in under its edge' and drops it. So the band is `top`'s and the roof inside it `below`'s. By the three planes alone the side wall has no region below a depth of 0.429 + 0.8 (its valley with the back plane lies south-east of its hip with the south plane), so `top` is the consistent one; the fix has to make `below` agree with it (no side for a wall that has none in the sweep of its own height), without taking the side from an eave of the same height that does have one (its plane must still reach the valley beyond the wall line). Tried and taken back: `passes` for every length, `wake` on the step's place.
- 2026-12-16 (own core, PR #88): the R1_0612 jog fixed in the kernel (MODEL-017). A wall whose plane has no region in the roof of the eave lines keeps, in the roof below the overhangs, only the side it has in the eave outline; the rest of its eave line up to the line of the wall that stands back is a step (`roof.rs::swept_without`, `sideless` in `roof_of`). Test that failed first, hand-derived on an own geometry at 45 degrees: `overhangs.rs::a_side_wall_under_the_overhang_beside_it_has_no_plane_below_it_either`. The same notch by depth: straight face on x = 3.55 up to 1.22, the side wall's band from 1.24 on, no jump between. All five captured sets unchanged but R1_0612 (straight face now; 7 cm of the lower plane's edge are verge where they were abutment; reason rewritten); 36,000 random plates: the same cases differ from the fb842dad kernel as before the change. make check 2278 passed, 0 failed, 38 ignored. Open, seen on the way: the lower plane's edge under the higher overhang in front of the wall is booked as a verge at a notch and as an abutment at a plain step in a wall (the MODEL-017 open item on booking).
- 2026-12-16 (own core, PR #88): thirty-third clean-context review (0ca20aeb..16b5a75a): no regression in 33,600 grid and 6,000 random variants of the notch (no roof newly refused, rotation invariant, area unchanged where lines moved). CODE-002 fixed with a case that failed first: a side wall without overhang was not covered (level edge of 0.2 stayed); the overhang condition is gone. CODE-003: the test's derivation of why the side has no region corrected. CODE-001 written into MODEL-017 as open: a wall without a region that has no side in the eave outline at all keeps its whole eave line below the overhangs (level edge 1.37 m at notch depth 0.29 in the oracle's geometry, none at 0.31; the same on the parent); taking the side away breaks two oracles, undecided. All five captured sets 0 differ / 0 refused, 36,000 plates unchanged, make check 2278 passed, 0 failed, 38 ignored.
- 2026-12-16 (own core, PR #88): R1_0350's 0.14 m2 over one layer traced by hand, no kernel change: 145.536 (eave outline 135.87 m2 at 21 degrees) - 1.374 (two chimneys, 1.2825 m2 in plan) + 1.513 (the lowest plane under the 0.3 overhang of the bay's high side wall: trapezoid 0.3 x (4.559 + 4.859) / 2 in plan) = 145.676, the own figure. `LISTED` reason says so.
- 2026-12-17/18 (own core, PR #88): the four open items worked by workers and merged one by one (each with the five captured sets and `make check`). (1) Start wall: 37 of 36,000 random plates depended on it, now 0. Causes: `roof.rs::layer` `rank` counted an overhang round an outside corner as passing a run (tie broken by list order in `kernel.rs::wake`); `wake` walked across a wall without length that still holds. Tests `overhangs.rs::a_run_passed_round_an_inside_corner_comes_in_alike_from_every_start`, `a_waiting_wall_does_not_come_in_across_a_wall_without_length`, `invariance.rs::waiting_walls_give_the_same_lines_from_every_start`. Left: a run passed round inside corners at both ends still ties (no case found). (2) Shallow notch (MODEL-017): a lower wall at an inside corner of a wall that stands back keeps its whole plane under that wall's overhang when the overhang reaches the eave line of a parallel wall beside it; over the lower roof the overhang is the wall's own plane (`roof.rs::beside_planes`, `overhangs`, `edges_of`); area is continuous in the notch depth. Changes the area of about 650 of 36,000 random plates (all up, a lower roof kept under an overhang); captured sets unchanged. Open: a level eave of 0.18 m on the notch's other side where depth crosses back overhang - 0.5; a lower wall with a short side in the outline but no region (second reproduction, west side). (3) Speed: `own.rs::generate_joined` joins the bare buildings once, `join::Joiner` keeps prepared buildings, `join::seen` asks per plane; results byte-identical on 2,196 cases. `own_core_speed_against_the_port` on 110 roofs: port 128 ms, own 80 ms (was about equal); still slower on E008 (2.4x) and HPS01 (2.4x). (4) Switch: plan in `target/work/own-core-switch/plan.md` (not in git), ADR-0014 proposed (owner accepts), `MODEL-024` notice `overhang_left_out` in four languages, UI and MCP, `calc::Engine { Port, Own }` with the port as default (`generate_project_with`, `wall_area_with`, `RoofGeometry::calculated_by`), `tests/engine_choice.rs`. Not done: both-engine suites and the survey of checks firing on own roofs (worker stopped by a usage limit, work saved in its worktree on `worker/switch2`), one face per plane and gables for 3D from the adapter, a work bound in the join, the setting, the default flip. Gate: 2294 passed, 0 failed, 38 ignored; 0 differ / 0 refused in all five sets; 0 start-dependent plates.
- 2026-12-22 (own core, PR #88, tip 4288d93e): the own core is built from the definition where the sweep refuses for its geometry (first switch, MODEL-017 "The roof outside the walls"), now also for gables between two outside corners and half-hips (18 of 134 refused realistic houses built; closed recesses, eaves level with planes apart and pitches apart stay refused by name). Review 57 decisions: the carried band ends on a gable's wall line whatever the gable overhang (guard `band_across_a_gable` answers 12 sweep-built bay roofs of 20,000 from the definition); a level bottom edge outside the walls is always an Eave (two expected values changed, trailer). The core was restructured by the owner's request (structure review `target/review/own-core-56/structure.md`): `own/`, `join/`, `geom/` (poly, sets, boxes, grid, lines), `sweep/`, `roof/` + `roof/outside/`, dormer-end rules in `join/dormer_ends.rs`, refusals as `tectora_roof::Refusal`, test hooks in `testing`; every finished roof byte-identical (harness seeds 1..90,000, five captured sets), 500 dormers 245 M → 158 M work steps. Open: GAP-2 (sweep builds no roof over a low bay's walls under an overhang), MATH-003 (half-hip only in its overhang refused), the `faces::outlines` half of P5, functions still > 150 lines (`kept_in`, `stand_back`, `assemble`, `gable_cells`, `cells`, `wake`, ...), `dormer_ends` is public API used only by tectora-core. Gate: 2676 passed, 0 failed, 39 ignored.
- 2026-12-23 (own core, branch `worker/turned` from 999374c0, not pushed): houses turned by any angle and rounded to mm or cm are calculated by the own core like the house as meant: the corners go back onto common lines before the kernel (MODEL-026, `tectora_roof::straightened`, called by `own/straight.rs`); eight houses x 900 turns x mm and cm: 14,400 of 14,400 right within the bound of MODEL-012 (before, one low wing to mm: 28 right, 317 refused, 70 a wrong area without a word). A gable 6 mm to 30 cm out of an eave's line is built as drawn (MODEL-017). A wing whose plane lies less than 10 cm off the house's is one plane with it, with the port's notice (MODEL-027, only the port's scope: a front wall between two gables before a longer house wall), and faces side by side in one plane are one face (MODEL-011). A hip's top a hair off the wall line no longer leaves a false eave line in the plane above. Open: the general wording of the 10 cm decision (any two parallel planes of a building) moves captured roofs R2_0836 (126.95 to 126.19), R1_0888, R2_0463 and 91021421 and breaks three own-core tests, so it is not in: the owner's decision; a 2 cm step in a cm drawing turned by a general angle can be taken for rounding (13 of 3,596 turns) and nothing says so; a sloping ridge of a skewed hip roof is booked as a hip; a roof window larger than its face is not reported.
- 2026-12-23 (own core, branch `worker/turned`, not pushed): review own-core-77 of the turned houses worked in. Whether a plan is exact or rounded, and to which grid, is read from its walls relative to each other (dot and cross products are whole numbers of g², MODEL-026), so a rounded plan moved by 0.3 mm, turned back or drawn from another corner gives the same roof: eight houses x 900 turns x four poses are right on 0.5 mm, 1 mm, 5 mm and 1 cm grids (0.1 mm: 5 of 28,800 have a face in pieces, figures right). One askew wall, an arc or a 1 cm notch no longer decides for the other walls. New notice `walls_near_line` (core, MCP, four languages) where a rounded plan does not say whether two walls are one line or a small step: 8.7 % of the turned cm houses, 0 in mm and exact plans; a 2 cm step is built or told in every turn. Straightened once, at the calculation's entry. MODEL-027 names the same house wall in every pose and does not hang on a millimetre of wall length. Open: a stepped front of equal pieces in a cm plan still gets the MODEL-027 notice in 109 of 900 turns (3 cm step).
- 2026-12-23 (own core, branch `worker/c0c1` from 0c6c140c, not pushed): the two steps before the port's removal (plan2 C0, C1), no figure changes. The port path's area and line totals on the 600 random plain roofs of MODEL-016 are frozen in `tests/fixtures/port_frozen/plain_roofs.json`, its warnings and errors on the 105 fixture jobs in `fixture_notices.json`; `tests/port_frozen.rs` holds the own core to the first file (598 the same, 431 and 564 listed) and, while the port runs, both files to the port (`TECTORA_WRITE_PORT_FROZEN=1` writes them). The convexity test of an outline is `planar::turns_one_way`; the number tests of the price-sheet list and the direction comparison of the walls-in-line check no longer need the port. Five captured sets as before. Left for the removal: `coplanar::pairs` and `MERGE_TOL` (used by the own core and the checks) and `calc::departure::{only_part, without_objects}` must move first; the full list is `target/work/c0c1.md` in the worktree.
- 2026-12-23 (own core, branch `worker/turned3`, not pushed): review own-core-78 worked in. The straightening reads the grid of a plan by the weight of its walls and along its own axes first, so a corner moved by hand, a grid of 2 or 0.25 mm and noisy doubles no longer decide for the house; below a millimetre every line within 5 mm is one (MODEL-026). The job that filled the memory (two wings at 19.6 degrees, seven decimals) takes a roof's work: a strip thinner than a point no longer goes to both halves of a cut, and held polygons count in the work bound (INP-004). `walls_near_line` weighs both readings over every direction the plan allows: 7 % of the turned cm houses of the table, 0 of 1,674 flattened 2 cm steps of the T house unsaid, 31 of 783 in a house without round lengths. The step a building is drawn to goes with it (`RoofPart::drawn_to`, not saved), and equal pieces of a stepped cm front get no MODEL-027 notice in any turn. The wall area under the own core does not depend on the pose (229.61, was 254.87 at 0.3 to 1.1 degrees); the port keeps its order. Open: `plane_over_wall` is said beside `merged_planes` for a step of 3 cm; the port's own wall area of a slightly turned house where a departure measures it; `wall_area_under` is still one long function.
- 2026-12-23 (own core, branch `worker/r2` from 0c6c140c, not pushed): the own core refuses 45 of 20,000 generated houses (0.225 %, before 115, 0.575 %), none Internal or Unsound. New: a recess between eaves of different heights that overhangs close is built from the definition, the higher overhang going on over the lower roof to the valley with it (`roof/outside/over.rs`); a recess closed between level eaves is filled whatever the eave at its back (`roof/recess.rs`); both only where the sweeps refuse (MODEL-017, MODEL-002). No built roof changed in 20,000 houses, 54,000 plates and 30,000 mixed roofs (1,191 plates more are built); the five captured sets are as before. Hostile jobs of PR #91 end at once by the own core (`tests/own_hostile.rs`). Speed against the port on 2,120 roofs: 0.70x alone, 0.78x through the pipeline. Open, for a decision: `the_wall_drawn_first_does_not_decide_the_roof` pins the refusal of plate 4/3/1625, now built in every pose (122.8651 m² by hand, `tests/recess.rs`), and fails until its assertion is changed; the sloping ridge of a skewed hip roof (MODEL-010) needs the pinned case 0.1 of `a_ridge_between_eaves_a_centimetre_out_of_parallel` changed from hip to ridge. The rest of the refusals: pitches apart at an inside corner (16, MODEL-008 question undecided), eaves level with planes apart (21), overhangs that close with a side standing back (7), one eave height (1). Found, not changed: of the houses with a recess closed between level eaves that the sweeps build, 24 differ from the filled outline (h/2026/283, 522, 854; 13805 only in its lines).
- 2026-12-23 (own core, branch `worker/r2`, not pushed, math review own-core-81 handled): the definition now decides every recess that overhangs close, not which construction gives a roof first (`search.rs::answered`, MODEL-017): between eaves apart the direct construction is asked first, between level eaves the recess is filled where that keeps the eave outline (MODEL-002). The sweeps' roof stands in only where it has the definition's area and plan roofed twice. Against 0c6c140c: houses refused 56 of 20,000 (0.28 %, before 115), none newly; 95 change by -2.78 to +8.07 m² (h/2026/1575 390.127, by hand in `tests/recess.rs`); plates 1,272 newly built, 963 newly refused, 3,016 other area; mixed roofs one more built. All 4,556 newly built or changed roofs agree with the definition oracle outside the walls and are the same in 8 poses. The five captured sets are as before, line by line. One pinned roof moved: the house of `overhangs.rs::walls_waiting_between_the_same_planes_come_in_nearest_first` is refused by name now; its hand figures are asked of the sweeps. Plate 4/3/1625 is pinned as built. A convex line rising less than 5 % between walls that do not meet at a corner is a ridge (MODEL-010, `RIDGE_GRADE`), so the sloping-ridge case of `roof_cases.rs` runs by the own core. Combs of 4 x 242 and 498 walls 0.53 s to 0.05 s (`check/planes.rs::wing_planes`). History: f178d6b2 alone is red (two tests); e333a71c and c49eaa52 make it green, so land the branch as a whole. This entry replaces the figures and the open decisions of the entry above.
- 2026-12-23 (own core, branch `worker/turned4` from 878ccb1d, not pushed): review own-core-80 worked in. A corner off the grid no longer decides how a turned plan is read (a grid turned against the axes counts only where all but a few corners lie on it), the turned and the turned-back pose give the same roof and notices except at seven angles where the plan lies on two grids at once (MODEL-026), and the `WallsNearLine` odds are 0.10 by the orchestrator's ruling: no step of two grid steps is lost without a word in 200,000 turns, about one turned centimetre plan in twelve has the notice. A wing whose front is drawn up to 2 cm askew goes into the house's plane (MODEL-027) instead of two faces over each other. `wall_area_under` is split, same figures to the bit; the kernel is built with opt-level 1 in dev. Open, in `roof/outside/`: before a stepped house front a low wing 1 mm out of line across it changes the roof by 3 m² of plan, partly without a word (`target/work/turned4.md`).
- 2026-12-23 (own core, branch `worker/r2`, not pushed, reviews own-core-83 handled): a sweeps' roof stands in for the definition's of a closed recess only with the same line lengths by kind too (`search.rs::same_figures`, `FIGURE_EPS`): 29 plates and h/2026/257 refused instead (4/9/2118 by hand in `tests/recess.rs`). No roof stands in for a calculation that failed. The question whether overhangs close a recess over a lower roof is counted and linear in the pairs (INP-004, a stepped comb in `own_hostile.rs`). A sloping ridge runs along both its walls in plan, within asin 0.05 (`RIDGE_TURN`, MODEL-010), so flat L houses keep their hips. A half-hip at an inside corner is an eave wall outside the walls (MODEL-007, MODEL-017): h/2026/18685 373.345396 and 14435 225.381213 by hand, 20 houses with 0.33 to 4.43 m² more, 2 more built, no plate, mixed or captured roof changes. Houses refused 55 of 20,000 (0.275 %); 4,577 roofs changed against 0c6c140c, all the same in 8 poses. Open: h/2026/8574 and 12572 also change inside the walls (the gable's wall line against its eave line, the question MODEL-008 leaves open for two pitches); h/2026/379 stays refused, its filled walls have an inside corner with level eaves and planes apart (the second kind, D2, not built), though the definition's figure there is right.
- 2026-12-23 (own core, branch `worker/blockers` from 0983dc5d, not pushed): what kept the own core from being switched on. (1) MODEL-017: a hipped bay whose front ends under the house's plane no longer lays its plane along the whole eave; 18,018 bays against the roof by hand, 1,704 wrong before, none now, 57 steeper ones stay refused by name (open). Wall area of 474 bays: 76 wrong before, none now; 54 of them were the measuring of a higher wall's run without an overhang (`calc/wall_area.rs`, own core only). (2) MODEL-002: an outline that touches itself at one corner is two rooms, joined and given back as one building (`own/rooms.rs`); along a stretch, crossing, on a wall's middle or at two corners it stays refused. (3) GEO-009: line lengths on half a centimetre are rounded away from zero whatever the noise (`quantities::settled`). (4) Open for the owner: the price-sheet list and the plan sheet by the own core on a chimney with a window in it (0.69 for 0.78 m2) cannot be put right without the export code; notes in `target/work/blockers.md`.
- 2026-12-23 (own core, branch `worker/turned5` from 38738052, not pushed): review own-core-84 worked in. A wing's front turns along the house wall only, never along another wing (203.565 m² for two fronts 1 cm askew, no `OverlappingFaces`), a front 2 cm askew is in the plane in every pose (`CM_SHIFT_SLACK`), one askew by more than 2 cm but in the plane is told; plans on 2.5 and 2 mm are read on their own grid, a corner moved in a millimetre plan spoils its own two walls only, and a wall of 900 km on a 0.1 mm grid ends (`MOST_STEPS`). Stopped for a decision: two pieces of a house front on one eave line with a low wing between them (GAP-MATH-001) leaves the five captured sets as they are but moves six pinned tests in `turned_cases.rs`; the patch and the numbers are in `target/work/turned5.md`.
- 2026-12-23 (branch `worker/cifix` from 476791e6, not pushed): two tests that failed in CI only no longer depend on the speed of the machine. `bounds.rs::heavy` (51 copies, now turned 0.06 rad each) and `store/tests/summary.rs::slow_project` (four round buildings of 120 walls) are over the work bound by both roof cores, each with a test that says so; every assertion stays. The base did not compile (`wall_area.rs` named an engine that is now a field), fixed in its own commit. Open: `check::joins::uncovered_plan` counts no steps (INP-004): 51 hip roofs each turned 0.12 rad about their centre, calculated by the own core without objects, stay in its polygon unions for more than 8 minutes in a release build.
- 2026-12-23 (own core, branch `worker/review85` from b37cd3a2, not pushed): review own-core-85 worked in. Houses 8574 and 12572 pinned by hand; what half-hips still leave open is in `OPEN-008`; a calculation that broke off is named, not replaced; the foot of a wall that ends under a gable's verge has its line, so h/2026/257 is built again (54 refused of 20,000, no other figure moved). A plain gable at an inside corner needs no change: rule 1 decides it (MODEL-017). Not built: asking `MODEL-008` on the wall lines where pitches differ (17 houses more, but 80 built houses and 133 mixed roofs change, 7 mixed newly refused; the three largest houses are right by hand with it) and naming a roof of the definition that fails its own check (moves a pinned assertion); both need a decision, patches and figures in `target/work/review85.md` of that worktree.
- 2026-12-23 (own core, branch `worker/review86` from b37cd3a2, not pushed): the findings of math review own-core-86. (1) GEO-009: the line totals are rounded where they are summed (`quantities::part_quantities`, `totals_with`), so the panel, the breakdown, MCP and the CLI show one figure; no exported figure changed. (2) MODEL-017: a bay's plane goes on under a second overhang whose eave is higher (`overhangs::go_on`): generated roof 3/21/2408 73.926 -> 74.290 m2 by hand; no house of 20,000 changed, 20 of 54,000 plates and 258 of 30,000 mixed roofs did, 146 nearer the walls' roof and none farther. Roof 3/22/2685 stays wrong (0.87 m2 of the walls' roof missing): a 0.25 m wall wakes beyond its own end and takes its neighbour's stretch; the one condition tried changed 4 roofs, two for the better and one into a refusal, and was dropped. (3) `tests/bays.rs` has a closed form for each kind of bay with exact counts. (4) MODEL-002 names `CROSSING_EPS` (1 mm), INP-004 counts the search for level valleys. (5) MODEL-002: rooms whose eaves are within 5 mm at the shared corner are one roof. (6) MODEL-017: two eaves less than 1 cm apart in a building with an inside corner have the notice `walls_near_line` with the code `eave_height`; none of 20,000 houses has it.
- 2026-12-23 (branch `worker/cifix` from 476791e6, not pushed): two tests that failed in CI only no longer depend on the speed of the machine. `bounds.rs::heavy` (51 copies, now turned 0.06 rad each) and `store/tests/summary.rs::slow_project` (four round buildings of 120 walls) are over the work bound by both roof cores, each with a test that says so; every assertion stays. The base did not compile (`wall_area.rs` named an engine that is now a field), fixed in its own commit. The checks after the calculation (`check/`) now count their steps (INP-004, `check/clip.rs`) and join the faces two by two: 20 hip roofs turned on one another took 131 s of a release build by the own core and take 3 s, and 51, which stayed in the checks for more than 8 minutes, end as `too_complex`; 5,846 warnings of 2,015 jobs by both cores are the same to 1e-6 m2. The checks of hand-drawn faces keep their own budget.
- 2026-12-23 (branch `worker/cifix` from 476791e6, not pushed): two tests that failed in CI only no longer depend on the speed of the machine. `bounds.rs::heavy` (51 copies, now turned 0.06 rad each) and `store/tests/summary.rs::slow_project` (four round buildings of 120 walls) are over the work bound by both roof cores, each with a test that says so; every assertion stays. The base did not compile (`wall_area.rs` named an engine that is now a field), fixed in its own commit. The checks after the calculation (`check/`) now count their steps (INP-004, `check/clip.rs`) and join the faces two by two: 20 hip roofs turned on one another took 131 s of a release build by the own core and take 3 s, and 51, which stayed in the checks for more than 8 minutes, end as `too_complex`; 5,846 warnings of 2,015 jobs by both cores are the same to 1e-6 m2. The checks of hand-drawn faces keep their own budget. Code review own-core-89 worked in: the clipper's steps are counted by the crossings of the sides too (80 comb-shaped openings: 46 s of CPU before, `too_complex` after 9 s now), and the building an overlap is told on is looked for once per object and counted (1,500 objects on one spot beside 200 houses by the port: 109 s before, 15 s now); 40,630 warnings of 3,015 jobs by both cores are the same to the letter.
- 2026-12-23 (own core, branch `worker/open008-b` from 0c6c140c, not pushed): the roof goes on over the overhang of a wall that rises out of it (MODEL-017 "an overhang whose own plane is no roof", `outside/passed.rs`), in the scope of the definition: the pinned L has 84.25 instead of 82 m² of plan, 5432 has 116.631665 m² at every eave of its high wall. 104,000 generated roofs and the five captured sets do not move; of 13,935 generated houses with one wall raised 2,862 move, 1,506 of them newly decided. Open, for a decision (OPEN-008, "the sweep's roof can be short with no notice"): refusing such roofs by name also refuses two roofs pinned as built (plates 1/9/1219 and 4/3/1771), so it is not built.
- 2026-12-23 (own core, branch `worker/open008-b`, second round, not pushed): in the scope of the definition the sweep's roof is given only whole: 1 generated house, 1,107 of 54,000 plates and 1 mixed roof are refused by name (1/9/1219 and 4/3/1771 among them); out of it a wall with a bare piece of overhang is named (0.80 % of the houses). After the math review own-core-82: no decided roof is refused beside a high wall any more (H/2026/2659, P/0/1/857, P/4/1/476); where a plane rises to the wall the rule starts at the wall's top on its line (pinned L from 5.3094, a step of 2.309401 m²), where all pass along it once its own plane is nowhere lower; past the wall's end nothing is carried out from a plane that is the roof on both sides of the line. Of 104,000 generated roofs one built roof moves (2/23/4986, 82.223582 to 82.485513), the five captured sets do not. `overhang_left_out` now says that part of the overhang has no roof (four languages, MCP). Open (OPEN-008): what stands on an ordinary wall's line depends on how the face is cut (H/2026/17743 has two areas in its mirror images); a pent roof with a high eave wall loses its top overhang, the owner's to decide. A wall is not named where a level neighbour's eave line cuts the end off its strip round a wide outside corner (MODEL-002), which `tests/fixtures/check/C1_hips_outside.json` has.
- 2026-12-23 (own core, branch `worker/open008-b`, third round, main at b37cd3a2 merged, not pushed): no roof in the scope of the definition silently lacks one of two roofs over each other any more (not yet so: the total cancelled on 30 plates, see the fourth round). Next to "a piece bare" the plan roofed twice is compared with the definition's roof (as one total, `outside/bare.rs`): 6 generated houses and 218 plates now have the definition's roof, 5 houses, 100 plates (4/3/610 among them) and 1 mixed roof are refused by a name of their own (`Refusal::LayerMissing`; users read the general overhang text). Out of the scope the wall whose plane is missing is named where eaves level with planes apart, or pitches apart, are the only reason (54 houses, 286 mixed roofs). A band past its wall's end asks what stands behind the line of the planes, not of the pieces a face is cut into: H/2026/17743 has 232.496490 m² in every pose, and the captured R2_0836 moves from 126.9514 to 126.5669, the figure its mirror image had. Open (OPEN-008): the short roofs out of the scope are named, not mended (inside corners of the second kind, D2); h/2026/10148 lacks 0.08 m² without a notice; the test oracle does not decide some houses with gables, and where a lower wall's face goes away under a band it takes the band for the walls' roof.
- 2026-12-24 (own core, branch `worker/open008-b`, fourth round, math review own-core-88, main at 6520f131 merged, not pushed): a missing second roof is asked for piece by piece instead of by one total that could cancel (`TWICE_EPS` is gone): 30 more of 54,000 generated plates are refused by `Refusal::LayerMissing` (130 in all; 4/9/1453 lacked 2.0 m² of plan). Where the definition's roof fails its own check the sweep's is asked by the faces it has itself (`outside/laid.rs`) and refused where it lacks one. Out of the scope the same question names walls: `Roof::layer_left_out` is a list of its own next to `without_overhang`, and the notice `overhang_left_out` has the code `under_another_roof` with a text that says the area is too small (cs, sk, en, de, MCP). 51 of 19,940 houses and 1,123 of 20,650 mixed roofs carry it; h/2026/10148 is named, five houses with nothing missing are not any more. A failed comparison keeps its own name. The test oracle follows only sentences in force: P/4/1/36, 324, 1002, 1326 and 2907 are open, `MODEL-028` proposes the rule (all five settled in the fifth round); seven more raised plates differ from the oracle by either reading and nobody has looked at them (OPEN-008). Open (OPEN-008): roofs out of the scope that also have a gable at an inside corner are not asked and can be short in silence (24 of 247 sampled mixed roofs, no sampled house); the named roofs themselves are not mended (D2); whether a roof known to be too small should stay a notice and not a warning.
- 2026-12-24 (own core, branch `worker/review87` from 6520f131, not pushed): the findings of math review own-core-87. (1) MODEL-017: a bay's plane goes on under another overhang only where it is a candidate (not under the wrap of a level eave, not past another wall's line; `roof/goes_on.rs`): 58 mixed roofs moved, by up to 1.31 m2; the hand roofs 2408 and 3044 keep their figures. (2) 3/22/2685 and 47 mixed roofs like it are refused (`Refusal::Through`, MODEL-008: a lower roof runs in through an upright wall). (3) MODEL-002: the back of a recess between eaves level within 5 mm has no plane, wherever it is drawn: 3/21/2891 125.196 -> 117.812 m2 by hand, 515 refused generated roofs are built. (4) MODEL-008, MODEL-018: eaves in one line and overhangs of two buildings are level within 5 mm (the jump was at 2 nm and 1 um), and the notice `eave_height` tells the jump that stays at 5 mm for both. (5) Two rooms at a corner with eaves apart no longer warn `OverlappingFaces`; the breakdown rounds a line total once. The five captured sets are as before. Open: 2685 is not built; layers of overhangs elsewhere are still split at 1e-9 (merging them refused 78 roofs and built 42); an eave 1 nm off the others loses eave length (the area is right).
- 2026-12-24 (own core, branch `worker/review87`, second round, math review own-core-90, main line at c79dbb40 merged, not pushed): (1) MODEL-002/008: beside a closed recess a lower plane ends on the higher wall it meets (3/21/1159 175.300771 by hand; 504 mixed roofs whose lower roof ran through a wall are refused), the lower front keeps its strip under the higher overhang (3/21/2891 118.426908), and a closed recess leaves no point in the eave outline. (2) MODEL-008: eaves, and overhangs in one line, are level with the lowest of their group and no other (`predicates::on_the_lowest`, `level`, `lower`); use these, never `DRAWN_EPS` by itself, to compare eaves. (3) MODEL-008/017: in one line a plane goes on from side to side, not beyond a wall that keeps its own, and under an overhang no farther than the wall across (`sweep/normalize.rs::hand_over`, `goes_on.rs::across`): 80 mixed roofs, 57 nearer their walls' roof and 3 farther. (4) MODEL-013: an eave 1 nm off keeps every eave line (`height_above`). (5) MODEL-018: two rooms, or buildings corner to corner, with level eaves have one roof over the walls too. (6) The notice `eave_height` is also given where one roof reaches the eave of another within 5 mm (`near_level::arrivals`), not on an exact tie, which 92 to 98 of 100 generated plates have. Open, listed in MODEL-008: 2/21/4858 and 3/23/4321; also 3/23/4389, 2/22/4709 and 3/21/1445.
- 2026-12-24 (own core, branch `worker/open008-b`, fifth round, math review own-core-91, from c79dbb40, not pushed): one building gets one answer in both hands at a raised notch (a hole in the outline smaller than the area the cover check can tell is none, `faces.rs`). The pieces of one plane whose corners lie micrometres apart are joined to one face (a turned house on a millimetre grid had 24 faces for 8). In the scope the definition's roof is given wherever the sweep's lacks one of two roofs, the definition is undecided only because rule 2 drops a piece, and it leaves nothing bare: all 130 plates that round four refused and 40 raised roofs are built (4/9/1453 = 204.610186); where a plane is roof that its walls do not carry, or in front of a gable, it must still have every face of the sweep's, for on five raised houses the oracle wants one roof less. A place with no roof at all is no second roof missing: such a roof is given with its wall named. `MODEL-028` is in force with two worked cases and the test oracle follows it (the walls' roof is asked, not the finished one). A roof known to be too small is a warning of its own, `layer_left_out`, so the Results tab is marked; the notice code `under_another_roof` is gone. Open (OPEN-008): the raised roofs refused for a missing roof (189), seven raised plates the oracle does not confirm, two of the newly built that differ by the hand of the plan (4/1/1966 refused mirrored by the sweep, 0.5 m of line kind on P/1/1/2913), roofs out of the scope with a gable at an inside corner that can be short in silence (about one in ten of the mixed roofs).
- 2026-12-24 (own core, branch `worker/review87`, third round, math review own-core-93, main line at 0574477c merged, not pushed): (1) MODEL-002: what a closed recess asks of the walls holds for the recess and its own walls only (3/23/4389 is 172.562806 again), and the refusal of a plane that runs in through a higher wall needs more than 5 mm of run: 401 of the 504 stay refused. (2) MODEL-012: 2/23/1372 (126.217911) and 3/21/648 are the same in 8 poses. (3) MODEL-008: `SURFACE_EPS` (1 um) is the one constant of a tie, for the kernel (`roof/groups.rs::level_ties`) and for the notice, which tells heights and never 0 cm. (4) Eaves of rooms and of buildings that lie in a row are level in the groups of one house (`join/prepare.rs::on_one_level`). (5) MODEL-024: a wall whose overhang is roofed by the wall across from it (a 10 x 1 m house, 2/21/4858) is named; 2,905 generated mixed roofs, no house and no plate. (6) A bay's plane between two standing walls ends on the one beside it (2/21/2575 121.254594 instead of 120.215611). Open in the spec: 3/22/2850 (a strip over a gable's overhang beside a closed recess), two buildings back to back count the strip at their valley twice (1.1088 m2 on the reviewer's pair), overhangs within 5 mm are merged unsaid. Open besides: line lengths of 3/22/4922 (3.2 m) and 3/23/3444 (1.26 m of eave) depend on the pose, as on 0574477c; the areas do not.
- 2026-12-24 (own core, branch `worker/review87`, fourth round, math review own-core-95, from e30b9f83, not pushed): (1) MODEL-024: `overhang_left_out` is for plan of an overhang without any roof, wider than 5 mm; point (5) of the third round is taken back (2/21/4858 says nothing, the 10 x 1 m house with 25 m2 bare keeps its notice). (2) MODEL-008: eaves and wall tops of a building within `SURFACE_EPS` are ties too (`roof/groups.rs::level_ties`), so the plate with tops nanometres apart is built (110.308658); no generated roof changed. Open: that plate with steps of 0.5 um to 0.3 mm is refused by name.
- 2026-12-24 (own core, branch `worker/review85`, not pushed): review own-core-85, second round; no code change is left of it. Asking `MODEL-008` on the wall lines where pitches differ (scope of `MODEL-017`) was built and taken back: on the generated roofs it is better (houses refused 37 instead of 54, 137 roofs nearer the test oracle outside the walls, one further), but hand-derived roofs that are right today get wrong: `a_plane_that_starts_on_a_line_at_the_height_another_arrives_is_caught_up_with_in_every_pose` 112.498399 for 106.066017, `a_low_side_closed_by_the_overhang_of_the_back_keeps_its_plane_under_it` 0.906325 twice for 0.504752, 9 of 18,018 hipped bays within 5 mm of an event. The first thing to solve: the walls' roof starts both walls at one height on the wall line and no longer knows which plane arrived there. Naming a roof of the definition that fails its own check was built and taken back too: a house with two low hipped wings turned by 1.6 degrees and rounded to centimetres fails there and is right by the sweeps. Both are in the history (7621d1de, 220a43db).
- 2026-12-24 (own core, branch `worker/review85`, not pushed; the main branch at c79dbb40 is merged in): inside corners and joints in line between two pitches are built from the definition (MODEL-017); `MODEL-008` is asked on the wall lines. Two planes level on their wall line, one coming in over its overhang: the steeper ends (tie), and a pair within 5 mm has the notice `walls_near_line` / `eave_height`. Also: wall line stretches between 0.4 mm and 5 mm no longer drop out, a plane beside a wall's own goes on in front of it, a level top at a cheek's foot is a wall valley (MODEL-010), 57 steep bays and the 6 that were refused are built and checked by a closed form. Generated roofs against c79dbb40: houses 17 newly built (43 of 20,000 refused), 77 other areas (largest 370.787177 -> 376.236802 m²); plates none; mixed 19 newly built, 80 newly refused, 139 other areas (largest 134.147116 -> 167.727594 m²). Of the changed roofs 2 are farther from the outside reference, both beside a wall that stands above the roof. Changed by decision: 142.584524 -> 143.705429 m² with its lines, 167.822499 -> 167.727594 m², two scope tests, the 57 and the 6 bays. Open (`deviations.md`): five ties the references read as a step, a notch's side without a line, mixed roofs beside a wall above the roof, 2/21/3702 and 2/22/4278 refused though both references agreed with the roof they had, a few mixed roofs whose lines or refusal differ between poses.
- 2026-12-24 (own core, branch `worker/review85`, not pushed; the main branch at 0574477c is merged in): fixes of math review own-core-92. MATH-001: a band at a filled recess keeps the lower roof under it (H/2026/19222 = 245.566231 m² by hand; 21 roofs, none smaller). MATH-002: the seven roofs that differed by pose are alike in 8 poses (`tests/poses.rs`; `LEVEL_SLACK` 1 nm); P/2/23/3475 is refused in every pose, for 0.054 m² of its wall 5's band is missing. MATH-003: a plane caught up behind the wall line keeps no strip round the corner beyond (`outside/caught.rs`; MODEL-008, MODEL-017): 54 roofs, 35 of which now have exactly the sweeps' roof they differed from; largest 98.857401 -> 97.647880 m². The test oracle `tests/support/outside.rs` still reads that strip and a carried plane below its own eave line, so it differs there; not changed. MATH-004: the height notice of two walls in line also for walls that start on one line, on both sides, below 1 cm; walls in line are levelled from the lowest up. P/3/22/4810 = 120.663306 m² by hand: a band ends at the eave of the plane beside it. After the merge P/3/21/1835 differed by hand (one plane carried over a wing under two eaves): alike now, 81.960895 m². Against the main branch: houses 17 newly built, none refused; plates 1 newly built; mixed 19 newly built, 76 newly refused; raised houses 12 and 3, plates 4 and 2 (both had 0.25 to 0.38 m² of plan too much), mixed 38 and 149. Open (`deviations.md`): how much a wall a few centimetres above the roof takes with it (for the owner), a plane that goes on past a wall between, two raised roofs refused for next to nothing.
- 2026-12-24 (own core, branch `worker/review85`, not pushed): fixes of math review own-core-94 from 295b5fe6. MATH-001: a plane does not go on beyond a wall that stands between it and the rest of its line (`sweep/normalize.rs`, as on `worker/review87`): 9 x 5 house 67.128535 m², 68.499927 for the case that was listed open. MATH-002: `SEAM_EPS` is 0.1 mm and `LEVEL_SLACK`, so the seam of 3/21/323 is one line in every pose. MATH-003: what a sweep's roof lacks is asked per plane by the widest circle, not piece by piece (`outside/bare.rs`): plate 1/9/5622 is 101.331937 m² in both hands. MATH-004: planes within `SURFACE_EPS` on their wall line are a tie on every path (`groups.rs::level_on_the_line`); the height notice fires from just above it to 5 mm, and no longer at 0 (decided). The test oracle reads a plane caught up behind a corner, and a plane at its eave line, as MODEL-017 has them. Generated roofs against 295b5fe6: houses, raised houses and plates none; mixed 8 newly built, 8 newly refused, 64 other areas; raised plates 2 newly refused, 1 other area; raised mixed 11, 3 and 80. Open (`deviations.md`): right roofs that are refused (2/22/4278, P/1/9/4441, P/1/3/1608, P/1/3/3549, P/1/1/3306), H/2026/5188; 3/23/1684 has 1.7 mm more eave as drawn than mirrored, older than this. 3e1a15b0 has no message (script error); 2d545b23 says what it does.
- 2026-12-24 (own core, branch `worker/review85`, not pushed; the main line at 83d5bc0b is merged in): ties are levelled once (`groups.rs::level_ties`, `level_in_line`), a plane ends at a wall that stands between by the one landed rule, and the height notice also tells of two planes of one line that both come in over an overhang and nearly tie on the wall line (`near_level.rs::on_the_wall_line`). Decided: MODEL-008 is asked on the wall lines for eaves of one line more than 5 mm apart too, so each wall keeps its typed pitch and the roof no longer jumps by 5.7 m² at 5 mm (12 x 8 m house 141.296254 -> 147.024146 m²; six more figures in `tests/overhangs.rs`). Generated roofs against 83d5bc0b: houses 16 newly built, none refused, 83 other areas (36 of 20,000 refused); plates 1, 0 and 3; mixed 19, 79 and 133; raised houses 11, 3 and 171; raised plates 3, 4 and 5; raised mixed 38, 154 and 280. Open: outside the scope of the definition the sweeps still ask on the eave lines; nine mixed roofs that both lines built are refused by name once merged (3/22/1852, 3/22/3220, 3/23/643 and six raised ones), 3/21/4806 differs by 3 mm of valley mirrored.
- 2026-12-24 (own core, branch `worker/review85`, not pushed): the last round before it lands (math review own-core-96). Three roofs answered by pose: a plane 0.12 mm wide in the eave outline lost its face as drawn (`faces.rs::tidy` measured every side as a metre long), which was an internal error for a house of 63.993511 m² found by the 5000-case properties, now asked in every run (`properties.rs::jobs_the_pose_properties_failed_on_stay_right_by_the_own_core`); by the same cause the plate with wall tops up to 0.3 mm apart was refused as drawn, it has `√2 (78 + k)` m² in every pose. Heights on the wall line are grouped by one function (`on_one_height`), and with hips the tie begins at 1 um as with gables. Generated roofs against d0b46af3: 3/21/2140 and P/3/21/2140 newly built, no figure of the 208,000 moved. Built directly now, two hipped wings turned by 27 degrees got a face 0.00014 mm wide; a piece as narrow as two lines that are one has no area (`overhang_lines.rs::counts`). The release properties with 5000 cases: 67 passed. Open (`OPEN-008`): out of the definition's scope the sweeps jump by 5.72 and 7.23 m² at 5 mm, silent beyond 1 cm, waits for a decision; 3 mm of line on 3/21/4806; `wide` at an inside corner to check; the test oracle on ties.
- 2026-12-24 (no overlap, `INP-005`, owner decision): no edit puts two roof objects (chimney, window, opening, tower shaft) in one place, nor one into the place of a dormer of its host roof. `check/same_place.rs` is the one definition (a 5 mm circle fits both plans); `edit/overlap.rs` refuses a new or bigger overlap in every write of the editor and MCP (`objects_overlap: X would lie on Y`). A job stored with one still calculates: the warning `objects_overlap` (`check/overlaps.rs`, the same definition) names the first two in `objects`, in the UI and over MCP. A first version refused the calculation too; that broke tests with evidence and was taken back. An object on a dormer's own roof is no overlap, also when the dormer is put around it; two dormers are not judged (OPEN-009). A tower is judged as drawn (`Tower::drawn_plan`), not by the core's polygon, which reaches past the side of an octagon. The plan draws the object under the pointer red with a short reason while the core refuses the place (`following` in `latest.ts` asks one question at a time). Two tests from before created an overlap by an edit; they were changed by the owner's decision of 2026-12-24, all assertions kept. After code review 97: Undo and a revert are judged against each state they go back to (`new_overlap_from`), so a stored overlap comes back but nothing lands on an object placed since; every dormer is asked for the warning, not the first four; two objects that made one motion may gain 2 mm, the rounding of their corners. A dormer takes the chimneys, windows and openings on its own roof along when it is moved, copied, placed or given another start or direction (`edit/carry.rs`, one operation for the editor and MCP). After code review 98: the dormer bar and dialog ask one check about the whole edit with what it takes along (`check_dormer_edit`); any pair that did not make one motion (`edit/motion.rs`) may not go deeper at all, by the largest circle in both plans, so small edits do not add up; the warning joins only the dormer faces beside an object (300 dormers with a chimney each get their roof); `place_item` lists `carried`; the carried objects follow the dormer's stored corners, without rounding to millimetres. Known and not changed: the port leaves a dormer out (`DormerNotCalculated`) at some slightly askew angles, and then nothing lies on it or is taken along.
- 2026-12-24 (own core, branch `worker/flip2` from a95c9d03, not pushed): the switch, step A6: `DEFAULT_ENGINE = Own`, `DEP-006` enforced. The trial of 2026-12-23 (`worker/flip`) is picked over; of its six open failures four were fixed on the main line, and the two of the price list are closed in the adapter (`own/joined.rs::window_cut`, MODEL-019, GEO-009): a roof window that lies partly in a chimney, an opening or a tower's shaft is deducted as if the object were not there, so the list, the plan sheet and the roof area of such a stored job stay as they were (95.96 m², built 96.05), no export code touched. Tests that name no engine run by the own core and once more by the port; tests about the port name it. Captured sets: s1 673 the same (668 before, five roofs with such windows), the others unchanged, 0 differ, 0 refused, 0 of 2,044 roofs lost. Open (`GEO-009`): a window wholly in a chimney has no row in the list, and a window over a ridge or valley shortens the row of a chimney on the same face. `Engine::Own` hands nothing to the port any more, so the flip already ends the fallback. The switch needs a version bump to reach a user (`ENGINE_VERSION` is the package version). ADR-0014 waits for the owner.
- 2026-12-24 (own core, branch `worker/flip2`, not pushed): the fixes of code review own-core-99. A roof window is deducted from its face as that face is without dormers, chimneys and openings (`own/joined.rs::windows`, `own/outlines.rs::Outlines`; MODEL-019, GEO-009), so one that lies wholly in a chimney or an opening or runs under a dormer has the price-sheet list of the port byte for byte (93.616, 94.669 and 141.886 m²). Tried and not taken: deducting every window whole also beyond its face, which would give the port's list for a window over a ridge beside a chimney too; four older tests say no (GEO-005: a mistyped window would take a face below zero). That list stays open in GEO-009 (96.500 m² for the port's 95.960), and a window on a dormer's own roof is booked on the dormer's row (same total). The app and `calc` no longer say a roof with an inward-cornered chimney is not calculated, and the 3D view draws such an opening. `every_case_adds_up_by_the_port` runs the breakdown checks by the port again; `TECTORA_PREVIEW_ENGINE` and `test-own-core` are gone; guide, skill and `docs/architecture.md` describe the own core. Merged with the no-overlap work (INP-005): full E2E 961 passed, captured sets unchanged; by the own core a dormer moved so far up the slope that its own chimney stands half off its roof is refused, where the port left the dormer out. Next: version bump, ADR-0014 by the owner.
- 2026-12-25 (own core, branch `worker/flip2`, not pushed): the fixes of code review own-core-100. A stored job is warned of an object on a dormer exactly where an edit refuses it (`check/overlaps.rs::on_dormers` asks `Places::shared`; the strip behind the front wall tells only two dormers from each other): a dormer or a front below the roof takes no place, and dormer faces under 0.01 m² count. 800 generated jobs hold it by both engines (`same_place.rs::a_job_is_warned_exactly_when_it_would_be_refused`). An object belongs to a dormer only where it lies wholly on its roof, a window too (its middle no longer decides, INP-005), so nothing is deducted twice without the warning. The texts of `objects_overlap` say what is so: a window is deducted whole, chimneys and openings that overlap are cut out once; that is a third kind of price-sheet list that is not the port's (GEO-009). The 3D view measures the pieces of a round opening together. The port runs the 17 properties of `properties.rs` it ran before the switch, not the five that are declared ignored for it. A window on a dormer was still deducted along the dormer's eave, crosswise to its drawing: see the next entry.
- 2026-12-25 (own core, branch `worker/flip2`, not pushed): a roof window has one place in plan, laid along the eave of the building's face under it; the own core deducts that rectangle from every dormer face under it, `width x height` in all (MODEL-019; 0.3 x 0.4 m on a gable dormer took 0.02 m² instead of 0.12). Over 800 generated jobs the plan deducted is the plan drawn for every accepted window on a dormer or within one face of the house. As decided before (GEO-005) a window over a ridge, hip, valley or edge of the house's own roof is taken off its own face only. A dormer turned with its window is refused exactly where the window leaves its roof. Open (GEO-009): a window over a dormer's ridge is listed whole on one slope and its share of the other as a cut there, so the price-sheet list is that share short.
- 2026-12-25 (own core, branch `worker/flip2`, not pushed): the fixes of code review own-core-101. A window is a dormer's by the edit rule's own function (`check::same_place::on_plans`, overhang included); every point under it is one roof's, the one seen from above (`Joined::from_above`), so two overhangs no longer deduct it twice (1.060 of 0.780 m²). A window with its corner on a dormer's overhang that one house face holds whole stays the house's. No window takes more off a face than it has (GEO-005); the rest is told by `cut_exceeds_face` (`WindowCut::short`), and the roof is that much larger than the list and the port's. An object on a dormer that runs into another one is warned of as an edit refuses it; that was a real disagreement, not OPEN-009. All 2,120 captured and fixture roofs keep every figure and every list byte against a83eb40c. 500 giant chimneys over 500 dormers take gigabytes only outside `work::bounded`; inside it they stop in 2 s with 220 MB, as before.
- 2026-12-25 (branch `worker/remove-port` from c5cc6f8d, not pushed): the port of DACAD's core is removed, steps B1 and C2 to C5 of `own-core-switch`. Gone: `dcore/`, `modell/`, `coresol/`, `engine/`, `sweep/`, the departures, the choice of an engine, the port's tools, its stage fixtures and the second run of the suites by it; c5cc6f8d is the last commit with it. A building the core refuses has the error `not_covered` and no roof. The warning kinds only the port could raise (`merged_walls`, `wing_joined`, `gables_lowered`, `not_calculated_by_core`, `retries_skipped`) are gone from the core, MCP, the UI and four languages. Tests held against the live port are now held against DACAD's captured figures, `tests/fixtures/port_frozen` or figures by hand; the 25 property tests that waited for the own core run in every pass. The rules `CORE-001`, `CORE-002`, `CORE-004`, `DEP-001`, `DEP-002`, `DEP-005` and the `DEV` entries the core does not have are retired. ADR-0015 is drafted (Proposed). Owner: labels for the deleted tests and stage fixtures, the guardrail files that still describe the port (`AGENTS.md`, `.claude/`, workflows), ADR-0015. Left over: the calculation error kinds only the port raised (`open_faces`, `no_solution`, `non_convex_opening`, `cut`, `geometry`, `no_end`) with their texts, `cut_lines`/`minus_*` (read by the price-sheet list) and the words "own core" in names.
- 2026-12-25 (branch `worker/remove-port`, not pushed): the fixes of code review own-core-102. The checks of `GEO-010` are held by roofs written out by hand with one fault each (`tests/check_doctored.rs`): the core makes none of them, so after the port no test saw `line_length_negative`, `doubled_line`, `uncovered_plan`, `hidden_under_neighbour` or `area_mismatch` raised. The warning `gable_in_line` is gone too: it needed an error kind only the port gave. A point on any side of a flat roof has the roof's height (the far sides had none while the edge tolerance was asked of the own core's pitched roofs only; `edit/probe.rs`).
- 2026-12-25 (branch `worker/prop20000`, not pushed): the three properties that failed with `PROPTEST_CASES=20000` (seed 20261103). Two were defects of the core: the back of a recess between two gables was put into the plane of a wall beside it (`MODEL-027`), and a dormer's valley ended up to 9 µm past the hip in some poses (`MODEL-020`). The third, `mixed_eaves::scaling`, claimed more than `MODEL-012` says; behind its first input stood others, two of them defects too: two facing overhangs were each looked at 5 mm longer or shorter, a centimetre in all (`MODEL-017`), and an overhang of 0.1 µm to 0.1 mm left the roof undecided (`MODEL-002`, it is none now). The property rejects the drawn differences it did not know, each by hand in `tests/scaled_and_moved.rs`. All 46 pass with 20,000 cases for seeds 20261103 and 777; the five captured sets are as before. Open: `mixed_eaves::scaling` still fails with 20,000 cases for seeds 1 to 6, on roofs whose construction changes with the scale (`MODEL-017`, the definition or the sweep). To confirm by the orchestrator: the recess back and the 0.1 mm overhang.
- 2026-12-25 (branch `worker/prop20000`, round two, not pushed): math review own-core-104 (land with fixes) and the six failures of `mixed_eaves::scaling` with the seeds 1 to 6. Each of the six steps at one scale. Four are a drawn width that passes 5 mm, by hand (`scaled_and_moved.rs`); two are no tolerance: the bound by a wall's own plane is looked at 65 points of the wall and misses a breach between two (`OPEN-010`). The precondition of the scaling properties was wider than its rules (300 of 20,000 drawings more rejected, for 2 that step), so only the overhang and the wall it faces stays of what round one added; the rest is in the Open list of `MODEL-012` with its figures. So the property fails with 20,000 cases for the seeds 1 to 6, 777 and also the fixed one, about three steps in 20,000, and both nightly runs stay red until it is decided. The other 45 properties pass for the seeds 20261103, 777 and 1; the seeds 2 and 3 found three poses that differ, older than the branch (`OPEN-011`). The hint `plane_over_wall` no longer calls the back of a recess a wing (`MODEL-027`). The orchestrator confirmed the recess back, the 0.1 mm overhang and the short stretch. To decide: `OPEN-010`, and whether the nightly run should ask this property at all.
- 2026-12-25 (branch `worker/prop20000`, round three, not pushed): `OPEN-010` and `OPEN-011` are decided and gone from the list. An eave line that is the edge of a face and the top of a cheek counts once (`MODEL-010`; 8 of 60,000 generated roofs had up to 1.11 m of eaves too much), a plane that ends in front of a gable leaves its two neighbours a step or level by their heights in both hands (`MODEL-017`), a dormer's end is not cut where the roof under it goes on in one plane (`MODEL-020`), and an eave line along a sliver of its own plane is whole in both hands (`MODEL-010`, found behind the first mirrored roof of seed 2). The bound by a wall's own plane is asked along the whole wall line, no longer in 65 points: 3 of 60,000 generated roofs are newly refused, none of the captured. `mixed_eaves::scaling` is a regression check and a finder now, 256 cases with the fixed seed; `TECTORA_SCALING_CASES` hunts (`MODEL-012`, how to classify what it finds): no oracle on the test side covers its drawings. A hip in two pieces mirrored is new in `OPEN-008`. Math review own-core-105 (land with fixes) is worked in: the exception of the bound asks for the inside corner, the crossing past it and the height of the face, and what the bound refuses although the definition has an answer is in the Open list of `MODEL-017`. The exception: the bound is not asked where a wall's plane ends on the upright face of an eave wall beside it (`MODEL-017`).
## 2026-12-22 - export-tiles-only
- Done: bug report "changing one face's covering does not take it off the total area, the eave or the verge tiles" (0.14.0, Windows). The core split the areas right; the text list for the price sheet still listed every face and line. `export::list::tiles_only` now keeps only tiles in the face rows and line totals of a mixed roof (decision 2026-12-22); tower tests list towers in tiles via `support::tower::tiled`.
- State: make check green; branch claude/project-thread-3z18h1.
- Next: the Results panel still shows the line totals of all coverings (it already shows area by covering); lines per covering there would be a UI follow-up if the colleagues ask.
- 2026-12-26 (INP-006, branch claude/project-thread-s8hogm): `edit::onroof` judged no object while any building of the job failed to calculate; it now judges against the sound buildings and leaves only what lies within a failing building's walls or overhang (corners included). New or moved dormers beside their building's roof (`DormerOffRoof`, `DormerBesideBuilding` > 2 cm, further than the job had it) are refused with `object_off_roof: dormer N would stand W m beside …` (OffRoof `beside`). Editor `objectPlan` now always includes dormers, so every dormer edit asks the core. Left as before: objects on a job with no building (pinned by `a_job_without_a_calculated_roof_judges_nothing`), windows across a ridge/hip (export counts them whole). Open: copying a building with a stored beside-the-roof dormer is refused (had = 0 when the dormer count changes); same-count list rewrite compares by index.

## 2026-12-27 - nonsense-hunt
- Done: a hunt for roofs, values and edits that make no sense in the real world, in three rounds of finding, fixing and verifying (branch `claude/project-thread-cudeh8`, PR 102, 57f4f79..6407c9d). Every finding with its decision, verdict and commit: `memory/hunts/2026-12-26-nonsense.json`; the rules: `INP-007`, `GEO-012`, `DATA-006`, `DATA-007`, `PAR-003` to `PAR-005`, `MODEL-002/010/012/013/017/018/026`.
- What a user and an AI client now get. Refused on all four write routes (editor save, MCP, merged save, revert) through `edit::check_written`, only where the write brings it in; a stored fault opens and may be edited as long as it gets no worse:
  - walls: an outline that crosses or touches itself (`walls_touch`, not for a building that only lost corners), is thinner than 5 cm or is turned over; eaves and heights over 1000 m, overhangs over 20 m; an unknown material or priority; a shift with no corner to move (`shift_in_line`, `shift_arc`).
  - dormers and objects: a dormer below the roof, over 2 m above its building, more than 45 degrees off the slope, with an overhang over 3 m, narrower than 10 cm or with a half-hip outside its gable; an object side under 5 cm; a chimney top under the ground or over 20 m above the roof; a new dormer on a flat roof.
  - towers, heights, helpers: a tier over 20 m beyond its shaft (`tower_tier_size`); a building lowered so that what stands on it goes under the ground; a hip of 0 or less; a triangle whose three measures disagree.
  - jobs: the price list and the offer of a job without a whole roof; readings no drawing can have; a drawings inbox on a whole drive or in Tectora's own folders.
- Told, not refused: steep pitches (over 75 degrees; 60 to 75 without a break), odd building, object, face and tower sizes, two buildings on one place (from 70 %), dormers and chimneys a wall edit leaves under or beside the roof, a window past its face, flat roofs on each other, a line counted twice (`doubled_line`), hand-drawn items or towers left without a building, lines an edit leaves off the roof (`lines_off_roof`, once, by that edit). Every MCP write answers with what `calc` would tell.
- Behaves differently: a hand-drawn line lies on the roof line of its kind and goes with its building; `set_outline` keeps each wall's roof when the outline is moved, turned or scaled, and names new walls; a tower on any corner goes with its house; one chimney height for refusal, notice and object bar; defaults of a new dormer fit the roof under it; a refused edit in the editor goes back with its reason; a house far from the origin calculates like one beside it; a turned gable keeps left and right verges; two level buildings side by side have one roof in the turns tried, but for the open items.
- State: 89 + 26 + 14 findings in rounds 1 to 3. Round-3 fixes: 13 of 13 judged verified (`R3-WALL-01` was not fixed). Not judged by a verifier: the 16 fixes the ledger marks so, among them the last walls rounds (7ad438d), where the math re-review says LAND. Last gate on 6407c9d (from the orchestrator): `check.sh` exit 0, Rust 3262 passed, 0 failed, 2 ignored, vitest 1234; CI green on bdc6dd2, not known here for 6407c9d. No WebKit or WebView2 run.
- Next: the owner reviews PR 102 and answers the questions listed in `memory/decisions.md` (2026-12-27). Then the open items of `MODEL-018`, first `MATH2-001` (a gutter lost in half of the turns) and `MATH2-002`.
- Open without a decision: `R2-JOB-01` (an order whose house has no roof any more cannot be set to done), `R2-JOB-02` (readings move to another building when one is deleted), `R3-WALL-01` (a corner deleted and another dragged in one write is refused, in two taken). Small and noted by the fixers: `round_corner` can name a maximum equal to the refused radius; a line on the eave of a corner turret does not go along with it; if PR 101 is in `main`, its fuzzer must call `edit::check_written` (steps in `memory/decisions.md`).

## 2026-12-27: whole-app review before 0.15.1 (PR 103)
- Done: ten clean-context reviewers on 89beed0c (main + PR 102), two verifiers, ten fix batches merged one by one into `claude/project-thread-zf47kf`; the record with every finding, what was fixed, what is held and the spec gaps is `memory/reviews/2026-12-27-release-review.md`.
- State: fixed in PR 103: HUNT-003/004/005 (revert and Undo of older jobs, MCP on a wall with a stored fault), UI-001, the dormer drop, PERF-002, toasts and messages, the export note, false texts, comments and dead code. No roof figure changes.
- Next: HUNT-001 / HUNT-002 / HUNT-006 (a building with a wall without length or a joint in line, turned and stored to 1 mm, gets other lines and once another area; diagnosis and fix plan in the record; MODEL-026 first), then ERR-007, ERR-002, ARCH-001.
- Blockers / open questions: the spec gaps listed in the record (GAP-MATH-001..005, GAP-ARCH-001/002, GAP-ERR-001, GAP-UX-001, GAP-HUNT-001..003); UI-003 needs the owner (existing tests assert the opposite).
- 2026-12-29 (metal roof's edges counted as tiles, branch `claude/project-thread-lfesb5`; bug report from 0.15.1, job Batelov 134): the text list was right already, but the Results' line rows, the Calculation tab and the plan sheet's foot added the metal lean-to's eave, verges and top to the tiles' (eave 39,88 m instead of 32,73 m). Jakub chose "tiles apart, sheet metal apart". New PROD-007; `export::covering_lines_of` gives the split to Results, sheet, MCP `calc` (`covering_lines_m`), the CLI and the Calculation tab. The bug hunt then found the split itself wrong where a line is only partly along a covering (it was judged at its middle, in the price list too, since 2026-12-22): `linecover` cuts each line where its faces change and gives an edge to its own building. Left for the owner: a hand-drawn line or face carries no covering and counts with the tiles (a covering on them changes the file format); calculated lines cannot be edited or left out by hand; metal + slate without tiles keeps one total; a clad gable adds area, no lines.
- 2026-12-29 (covering of hand-drawn items, branch `claude/project-thread-lfesb5`, after PR #122 was merged): `material` on `ManualLine` / `ManualFace` (PROD-008), format 6, a select in the editor's bar, MCP `set_manual` `material` (kept one for one when left out: `keep_coverings`), `ListSummary.tiles_only` for the Export note. Two reviews, their findings fixed. Then, on Jakub's wish for a lasting format: ADR-0016 (accepted), DATA-008/009, `ResultSnapshot.figures`, `input_digest` no longer changes with the format (offers and roof checks of 0.15.1 stay valid), a job file really written by 0.15.1 as fixture. Left: metal + slate without tiles keeps one total; a clad gable adds area, no lines.

## 2026-12-29 - audit-2026-12-29 (external review of v0.15.1, issues #104-#121)
- Done, on `claude/project-thread-l4r13p` (448ef45..17a02c4, not pushed): eight fix packages, each reviewed in a fresh context, then a whole-branch review and one fix wave. Per finding, with tests and commits: `memory/hunts/2026-12-29-audit.json`.
  - Flat roofs: chimneys, openings, tower shafts and windows take off only what of them lies on the roof. Chimneys, openings and shafts on one place count once, a window not again where one of them is; two windows on each other still each take their own. A window of 20 x 20 m on the 99 m² roof: 27.75 m² (was -301).
  - Planes of two coverings: a window comes off the covering it is booked on; the faces stand in wall order.
  - Jobs: one with an impossible value in its stored result opens without that result; a job file that cannot be read now is never written over; a write whose check fails inside is refused (`internal`); Undo brings back a window too large only on the joined roof.
  - Drawings: lines with extreme coordinates neither hang nor crash the reader.
  - MCP: dormer material 0 and dormer pitches from 89.999 degrees are refused; guide and tool texts match the core.
  - Editor: a late Workings answer no longer replaces newer figures; a chimney's top and width typed quickly both land; a round roof's segment count out of range is refused; warnings use a tower's own name; the bug report says which drawings keep their names.
  - Tests: property tolerances 1 mm and 0.01 m²; the E2E waits raced against slowed answers are gates; the fuzzer draws `revert_to` and Revert all.
- Text list export, changed for valid roofs:
  - flat: chimneys that touch have no WV between them (8 -> 6 m in the test layout);
  - flat: a chimney or opening flush with an eave is deducted on every side (99 -> 95 m²; some sides were skipped);
  - flat: a tower shaft over or flush on the edge is cut, with its WV; one that overlaps or touches a chimney or shaft is cut once;
  - split plane: rows in wall order (`split_order_dormer`: Z1.01, Z1.02, Z1.04; one variant of C80, order only).
  - Changed for faulty input too: flat objects that overlap or reach past the outline; a split plane with a window past it (`split_oversize`: tiles 40,007 -> 5,005, new row sheet metal 35,002). The pitched jobs without a split plane that were compared kept their bytes.
- State: full `scripts/check.sh` on d3ab857 exit 0: Rust 3387 passed, 0 failed, 2 ignored, vitest 1281. After the final fix wave (17a02c4) `check.sh --changed` OK: 3390 / 0 / 2. No existing test weakened.
- Not verified: the `tectora-app` build, WebKit and WebView2, Windows, macOS, the full E2E suite (only the touched and related spec files ran), the nightly 20 000 property cases. No finding is `verified` in the ledger yet.
- Next: independent verifiers judge every `fixed` entry, then the PR. An issue is closed only when its finding is verified; #120 stays open for its rules.
- For the owner:
  1. ~~GAP-MATH-007: should the norm totals (DIN, ÖNORM, SIA) count towers and hand-drawn faces and lines?~~ Answered 2026-12-29: yes (GEO-013); open is the DACAD run for the hand-drawn part, see the next entry.
  2. A window larger than its strip of a split plane leaves the price list short of the roof by the spill (127.099 against 131.007 m² in the example of GEO-005; a warning tells it). Keep, or book the spill on the neighbour in the list?
  3. DATA-004 wants a failed baseline write reported beside the success; `Store::write_baseline` drops it silently (caught up from the log later). Change the code or the rule?
  4. ~~The fuzzer can raise a false alarm on `revert_last_change` (it may bring back a stored opening off the roof, INP-007) and turn the nightly run red. The fix loosens a test: `human-approved:tests`.~~ Approved and fixed 2026-12-29 (fcbe550).
  5. A stored pitch 0 -> 1 degree is refused by MCP and the wall bar (both start at 2), though INP-007 allows a value no worse than before. Which holds?
  6. A save refused because its check fails inside shows the general `err.internal` text. Is that enough?
  7. 1.0.0 must raise the engine version (the crate version), or stored results are not refreshed with the new figures.
  8. GAP-ARCH-010 (second start with a relative path) and GAP-UI-001/002 (3D heights on a dormer, lost WebGL context) are undecided; they need the running app.
- Left, small:
  - Roof: a flat roof's eave stays whole under a chimney that covers it, a chimney side in an opening keeps its WV (both open in MODEL-019); a chimney over a whole flat roof gives area 0 without `no_roof_area`; the plan sheet labels a flat face with area plus whole windows (102 m² on a 99 m² roof); a split far from the origin loses precision (`material_split.rs`); `own/rooms.rs::whole` offsets `window_cuts.face` per room but not `short`. (superseded 2026-12-29: fixed, R2-MATH-001B, c908dc4)
  - Jobs: a revert, a bundle import and the CLI leave out an impossible stored result without saying so; Undo over several versions before one save measures window sizes again.
  - Drawings: rendering an extreme dashed line (`view_drawing`) is held only by the worker's limit; the walk is bounded per line, so many long lines and marks can still be slow; `drawing_lines` promises exact ends though lines are cut 30 mm off the sheet.
  - Texts: `dormer.err.bad_pitch` and `edge.pitchRange` still say "below 90°".

## 2026-12-29 - norm-007 and the fuzzer's revert check
- Done, on `claude/project-thread-l4r13p` (not pushed):
  - Norm totals (DIN, ÖNORM, SIA) count a tower's roof and hand-drawn faces and lines like the plain totals (GEO-013, GAP-MATH-007; e2ac5b1, 3c73dac). Nothing visible changes: no part of the product shows a norm total. The line lengths under a norm are the plain ones, because the core lists no line piece that a small object takes.
  - The edit fuzzer judges `revert_last_change` by the stored job: it must leave exactly the job before the latest standing change (fcbe550). The owner approved it on 2026-12-29; the PR needs his label `human-approved:tests`.
- State: `scripts/check.sh --changed` OK. GAP-MATH-007 is `fixed`, not `verified`.
- Next: the pull request with the label.
- Open: GEO-013 is `partial`. That hand-drawn items count is read from DACAD's program; the run under DIN described in the rule (window, chimney on the ridge, hand-drawn ridge, hip and face) would settle it.

## 2026-12-29 - no wall without length in a building (branch `worker/ban-point-walls`, hunt 2026-12-29-ban-point-walls)
- Done: no write adds a direction change (`direction_change`) or a wall under 1 cm (`zero_length_wall`) to a building; a stored one opens, is edited, goes with its corner and can be deleted. An edit right after Undo is saved with it. `edit::buildable::point_walls` counts per building, `origins` finds which building each one was (INP-007).
- Known: buildings have no id. The refusal of a marked building beside an equal house moved onto its old place in one save is cured by the next entry.
- Open: BAN-05 (objects on two joined buildings turned one by one) waits for the owner.

## 2026-12-29 - held store fixes for 1.0.0 (branch `worker/held-store-fixes`)
- Done: a save of several edits is judged edit by edit where it is refused as one, with each Undo's own state (INP-007, INP-005; ERR-007, #128, #129, BAN-01); an unread change log or baseline is an error, never "no changes" (DATA-010); a baseline not written is told (DATA-004); settings changes wait 3 s at most (DATA-011); a dormer's window is judged by the dormer's roof; a whole flat roof under a chimney is warned; an import tells a stored result it left out. Ledgers: BAN-01, ISSUE-128, ISSUE-129, ERR-*, HELD-* wait for an independent verifier.
- Fix round 1 (2026-12-30, ledger `2026-12-30-held-store-fixes-r1`): Undo and Redo excuse only what the file held once; a save has one work bound and running out of it saves nothing refused; an MCP write says `review_not_written`; a put-back or a copy whose review cannot be written is not made; an unreadable offer record is kept; files opened from the system say what they lost; a window beside a dormer is accepted in either order.
- Fix round 2 (2026-12-30, same ledger, `HELD-R1-BUG-*`, `HELD-R1-VER-*`): Revert all without a usable baseline answers `revert_conflict` instead of taking the user's edits; Undo to a step between two saves and held edits beside an AI's note are saved by their steps; a refused step is left out; the narrowing of overlaps is counted and the job before a write has a bound of its own; `get_project` answers with `offer_record_unreadable`. Seven entries wait for an independent verifier.
- Fix round 3 (2026-12-30, same ledger, `HELD-R1-CODE-005/006`, `HELD-R1-VER-007/008`): refused old settings are given up one by one; a save over a job that alone was too complex is judged, excusing only what stood unchanged (`edit::held_unchanged`); the narrowing of overlaps is counted for any outline, so a save ends after about two work bounds; `tectora export-job` refuses without the offer's record. They wait for an independent verifier.
- Open after round 3: a damaged, empty or non-UTF-8 `result.json` reads as no record, without a flag; Undo after an AI merge also undoes the AI's writes.
- Fix round 4 (2026-12-30, same ledger, `HELD-R1-NEW-1`, `HELD-R1-NEW-2`): comparing two objects stored in each other has a work bound of its own (`work::one_comparison`); a pair that stands as it stood or moved as one is not measured; a changed pair with too many corners is refused as `objects_too_complex`.
- Open after round 4 (times superseded 2026-12-30: 39.3 s at the worst, main 32.6 s, see the closing entry): chimneys with thin spikes (every second corner at a small part of the radius) still take 47 to 95 s for one work bound, because the clipper does up to 466 ns per counted step there; older than the branch, main is slower (VER-007).
- Open for the owner's list: f5b4aba4 changed `app_commands.rs::the_settings_writers_that_may_replace_a_damaged_file_are_the_users_own` (it still proves the same).
- Open: `WindowCut.window` of the other thread is not used here; #132 (`undo_onto`) is that thread's.

## 2026-12-29 - audit-r2 (second external review, issues #126 to #133)
- Done, on `claude/project-thread-l4r13p` (42bf297..eb8a0a1, not pushed). Per finding, with rules and tests: `memory/hunts/2026-12-29-audit-r2.json`.
  - #126: a window on a split plane was taken for an earlier one of its size on a dormer. `WindowCut` now carries the window's number in the job, and the split and the window warnings go by it (GEO-005; c908dc4, cd7f9b2).
  - #127: a shallow lean-to got the eave of the house above it. `linecover::same_edge` goes by the slope of the face's plane, not by a height within 2 cm (PROD-007; 42bf297, 8b8a864).
  - #130: edits in the bar of a hand-drawn line or face go through the edit queue; `Editor.svelte` keeps the waiting ones by the item's hold, and `numeric` has the option `showsSent` (PROD-002, PROD-006; 4be71f0, 5b8b65d).
  - #131: one live region outside the plan's svg reads why a place or a drawn wall is refused (INP-006; 5972ccd).
  - #132: `undo_onto` leaves impossible stored results out of the logged versions it compares (INP-003; 25f5f9b).
  - #133: a drawing page without a usable size (over 100 m a side too) is refused by name, the others stay usable; `face_to_part` holds pitch, eave height and overhang to the new-wall checks; the Results legend names every code that is not zero in any covering; a closed tower dialog reports no late failure (a89e7a5, 319c46e, 6d63298, 7dc0d0d, 4882bd2, 27c3ac6).
- Figures users can see change, only on roofs of several coverings:
  - Metal house with a shallow tile lean-to: the tiles' eave no longer includes the house's (20 -> 10 m in the test's roof, text list too).
  - The jobs of #126 give the same areas in every window order (`dormer_first`: tiles 32.82 -> 33.62 m², sheet metal 75.57 -> 74.77).
  - A window just under the ridge of a split plane is booked on the covering under its corner. Of 6,444 jobs compared before and after that fix, one list changed: 0.84 m² from tiles to sheet metal.
- State: full `scripts/check.sh` exit 0 on f892a05: Rust 3421 passed, 0 failed, 2 ignored, vitest 1290. From the orchestrator, no log kept: `--changed` OK after the three fix-wave commits on top (319c46e, 4aac070, eb8a0a1), and the final math and architecture reviews approved with minors, fixed in that wave. The oracle helper `materials_at` (`tests/covering_lines.rs`) got finer: height tolerance 0.02 -> 0.003. The ledger's entries are `fixed`, not `verified`.
- Not verified: the `tectora-app` build (no WebKitGTK), macOS and Windows webviews, a real screen reader for #131, the full E2E suite (left to CI), a native reading of the sk and de text `res.warn.window_no_face`.
- Next: push, open the PR and read the full E2E run in CI.
- Open:
  - (superseded 2026-12-30: ERR-004 / OPEN-012 and R2-MATH-001E are fixed and verified) With the thread "Verify everything and release 1.0.0": #128, #129; ERR-004 / OPEN-012 (Revert all still stops at an impossible stored result where `fold_outside` took over another program's save); R2-MATH-001E (`edit::check_windows` refuses a second window on a dormer that calculates without a warning).
  - (superseded 2026-12-30: a wrong test, fixed in 65b48adb) R2-SUSP-UI-01, not investigated: the dormer's type list read "pointed" after "gable" was chosen, in 1 of 12 runs on the base code (5baff68).
## 2026-12-30 - r3-gaps (the last open gaps of issue #120)
- Done, on `work/r3-gaps` (not pushed), each `fixed` in `memory/hunts/2026-12-29-audit.json`, not `verified`:
  - GAP-ARCH-010 (DATA-012, e3ef65d): a second start's relative path is read from the folder it ran in.
  - GAP-UI-001 (PROD-009, c255020): in 3D a window or chimney on a dormer takes height and slope from the dormer's face.
  - GAP-UI-002 (PROD-010, 0d74650): one line while the WebGL context is lost, the picture again when it is back, everything freed on close.
  - `scripts/hunt_ledger.py` looks for tests in `app/src-tauri/src` too.
- `sudo apt-get install -y libwebkit2gtk-4.1-dev librsvg2-dev` worked in the cloud container, so `tectora-app` is built and tested there.
- Not verified: the Windows path test runs only on Windows CI; WebKit and WebView2 with a really lost context.
- Fix round 1 after the review (main merged in): a window begun under a dormer's overhang stays on the house and a chimney comes out of the house's roof (PROD-009, cfef08a); a file name that is no valid Unicode no longer stops the start (DATA-010).
- Open:
  - GAP-UI-003: `windowOutline` turns a window to the dormer's eave, against MODEL-019.
  - GAP-UI-004: `scene3d.ts` `dormerFaces` finds a dormer's faces by its wall lines, so a dormer with an overhang gets none: its roof cannot be picked in 3D and its cheeks and front are not drawn from it.

## 2026-12-30 - hunt-001-straighten, Part B (HUNT-001, HUNT-002, HUNT-006)
- Done, on `claude/project-thread-9yad58` (bbe9b045..6d3c5857, not pushed): a building turned by any angle and stored to 1 mm keeps the roof it had as drawn. Straightening gives back the whole centimetres the drawing was made on, not only its lines, where one turn and move puts every corner in the square of half a step round its own (MODEL-026). The same for buildings turned one after the other, for a house turned by a hundredth of a degree, and for a direction a wall without length says. Far from the origin C59 is calculated (MODEL-021).
- What a user can notice:
  - A house on whole centimetres, drawn along the axes with one corner 1 mm aside, is taken for a turned one and the millimetre goes; 2 mm stay. No wall changes by more than 1.0 mm.
  - Of rectangles typed to the millimetre and turned, 1.6 % are taken for centimetre ones by chance (L, T and U houses 0.03 % or less); no wall comes out more than 2.0 mm other than typed.
  - A step of up to 1 mm between two buildings goes once both are turned one by one, one of up to 2.8 mm in some turns.
- State: `turned_fixtures` with every tenth of a degree, 5,000 property cases and the survey of 2,044 captured roofs pass; no figure of a captured roof differs from c8f9ee0.
- Open: a drawing turned and stored twice comes back only where every corner lies in the squares by chance (588 of 3,592 turns, MODEL-012 Open); a notch tip 0.5 to 2 mm from the wall behind it is judged by the turn.
- Review whole-centimetres-r2 (2026-12-30, d9da7ffe..3c66a52e): 200 houses turned one after the other on two lattices were refused as too complex (CODE-001; 316 M steps, 0.7 M now); a stored drawing turned on by exactly 3-4-5 gets its walls back (MATH-002); a large hall on no grid is no longer read as one on 0.1 mm (MATH-003, `GRID_PART`); no panic where corners are spread by just what a line reaches. A house on no grid at all is taken for a centimetre one in 5 % by chance.
- Ten combs of 196 walls turned by exactly 3-4-5 had a roof at c8f9ee0 and were past the work bound after the hair question (311 M steps); putting equal lines together is cheap now (20.8 M for the whole job, 164.5 M before), with the same lines on 450,000 random drawings.
- Rows of combs with a corner a millimetre aside (18 of 100 walls, 9 of 200) had a roof at c8f9ee0 and were past the work bound after that fix; the search for the two nearest lines now keeps what it asked between two joins (`drawn/nearest.rs`): 16 and 23 M steps for the whole job, 180 and 192 M before, with the same lines on 850,000 random drawings. Open: rows of combs with wide teeth or deep halls are past the bound by the work on the roof itself, as before.
- Next: the review of these fixes, then the pull request.

## 2026-12-30 - one branch for 1.0.0 (hunt-001-straighten, ban-point-walls, held-store-fixes)
- Done: the three pieces of work above and origin/main (1cadebd0, PRs 136 and 137) are merged into `claude/project-thread-9yad58` at fd985f21. PR 139 is open as a draft. Its text lists the tests removed and changed, for the owner's label `human-approved:tests`.
- State: on fd985f21 `scripts/check.sh` exit 0 (Rust 3638 passed, 0 failed, 2 ignored; vitest 1346; check_spec 105 entries, 0 problems) and `make sweeps` exit 0. E2E 566 + 554 passed (two shards) on the held-store branch, before this merge.
- Not verified: the compile of the Tauri crate (no WebKitGTK here), macOS and Windows, the installers, the E2E suite on the merged tip. (superseded 2026-12-30: CI and the round 4 check are in, see below) The independent check of round 4 of the held saves was still running; the entries of the ledgers `2026-12-29-ban-point-walls` and `2026-12-30-held-store-fixes-r1` are `fixed` (BAN-05 `owner`), none `verified`.
- CI on PR 139 is green at fd985f21: check, guard, workflows, windows-tests, E2E 4 of 4 shards. The jobs for macOS, the installers and the signing rehearsal do not run on a pull request and were skipped. This settles the E2E suite on the merged tip and the compile of the Tauri crate (CI builds and tests the whole workspace on Linux and Windows). Still open: macOS, the installers, the app run by hand on either system.
- Round 4 check done (independent verifier, on 18d86284, `target/work/verify-r4/`): `HELD-R1-NEW-1` and `HELD-R1-NEW-2` are fixed for their original inputs and `verified`. 1,751 random writes: none refused that main accepts. 836 fixture lines with 6 checks each differ from main only in 364 intended `direction_change` refusals. New, for the owner: TURN-1, TURN-2, NEAR-1, SLACK-1 below; the fix loop stops here (orchestrator).
- Next (superseded 2026-12-30: done, see the last entry): the check of ERR-004 / OPEN-012 and R2-MATH-001E, then the owner's review of PR 139.
- Open for the owner (the first five: hostile input only, no wrong roof figure is saved; ledger `2026-12-30-held-store-fixes-r1`):
  - VER-007: one check of overlapping chimneys with thin spikes is slow, but ends at the work bound and is refused as too complex: 39.3 s at the worst (main 32.6 s), other shapes 9.6 to 27.7 s (round 4; the 47 to 95 s of round 3 are superseded 2026-12-30).
  - TURN-1 (S3, on main too): a save that turns a building with hundreds of stored overlapping chimneys and adds a bad object saves that object unjudged.
  - TURN-2 (S3, a regression against main): turning a building with stored overlapping objects of many corners is refused as `objects_too_complex` at some angles, where main saves after 7 to 9.4 s.
  - NEAR-1 (S3, on main too): a job near the work bound (24 stacked houses) calculates, but its object rules are skipped.
  - SLACK-1 (S4, by reading only): the 1e-7 m slack of INP-005 can add up over about 50,000 saves per 5 mm.
  - A pointed dormer changed to gable stays pointed without a note (gap in INP-007: the front wall stays 0 m).
  - The dormer kind list jumps back on quick picks (`setKind` in `DormerBar.svelte`, also on main; cosmetic).
  - MODEL-012 open lines: drawings typed to the millimetre.
  - Survey roof 3314_A: 0.378 m of WS (11.6516 for 11.2733 m) not classified as a defect or a spec gap.
  - BAN-05: `transform_part` on joined buildings one by one leaves a chimney behind or turns it twice; spec gap.
  - A damaged `result.json` reads as no record, and the job still exports.
  - The CLI's `import-job` prints no load warnings.
  - The rows kept by the search for the nearest lines (`drawn/nearest.rs`) are not metered as memory, about 64 MB at the worst.
  - (superseded 2026-12-30: both fixed and verified, OPEN-012 is gone, see the last entry) Left from the ledger `2026-12-29-audit-r2`, where both are still `other_thread`: ERR-004 / OPEN-012 (`fold_outside`) and R2-MATH-001E (second dormer window refused). The merged code seems to cure both (5b473bb8 and a27578ee; tests `an_impossible_stored_result_in_the_log_is_no_edit_of_another_program` and `a_dormer_takes_as_many_windows_as_its_own_roof_has_room_for` pass). A verifier has to confirm it before the ledger and OPEN-012 are closed.

## 2026-12-30 - version 1.0.0 (branch `claude/project-thread-9yad58`)
- Done: PR 139 is merged (main e2ffdd58). The version is raised to 1.0.0 (7478fb59). `ENGINE_VERSION` is the package version, so stored results are refreshed.
- ERR-004 / OPEN-012 (5b473bb8) and R2-MATH-001E (a27578ee, 3aed76eb) are verified on 7478fb59 and closed in the ledger `2026-12-29-audit-r2`; OPEN-012 is out of `docs/spec/deviations.md`, and INP-003 says what holds now.
- State: `scripts/check.sh` exit 0 at 1.0.0: Rust 3638 passed, 0 failed, 2 ignored, vitest 1346.
- Windows: `settings_lock.rs::an_allowed_folder_request_makes_its_folder_before_the_lock` failed on main e2ffdd58 (run 52770757150). The test removed the folder between the check's `create_dir_all` and its probe write (`prepare_dir` in `settings.rs`); the app is not at fault. The test now waits for the check to end (helper `checked`), as does `a_folder_is_checked_before_the_lock_is_taken`. That change goes in a commit of its own; no Windows run of it yet.
- Next: a green Windows run with that change, then the owner's release. The owner's list is in the entry before this one.

## 2026-12-30 - ai-real-model (an AI client is led to buildings, not to hand-drawn faces)
- Why: a bug report on 1.0.0. A ChatGPT client entered a roof plan as five hand-drawn faces and 20 hand-drawn lines: no building, so no 3D roof, and line totals that were only what it typed. The lines round the sheet-metal face counted as tiles, and `view_drawing` with `overlay` failed with an uncoded error.
- Done, on `claude/project-thread-vo0o7q` (eec48496..cbb5b7e1); no figure, file format or roof math changes:
  - The MCP server itself says that a roof is modelled as buildings: `initialize` instructions, the descriptions of `set_manual` and `calc`, the guide topic `roof-plan` (PAR-006). The end-user skill is in step.
  - Two notices, in the Results, the roof check, the CLI, MCP `calc` and the answer of every MCP write: `manual_only` (hand-drawn faces, no building; PROD-011) and `manual_line_material` (lines round a face of another covering; PROD-012).
  - An overlay with nothing to draw is refused as `no_roof_to_draw` (PAR-006).
  - Four findings of the bug hunt (AIR-01 to AIR-04) are `fixed`, not `verified`: `memory/hunts/2026-12-30-ai-real-model.json`.
- State: `scripts/check.sh` exit 0 at cbb5b7e1 (Rust 3658 passed, 0 failed, 2 ignored; vitest 1369; check_spec 110 entries, 0 problems), `make sweeps` exit 0. E2E 1128 passed (three shards) at 9d59166c, not rerun after the fix round. Existing tests with changed expectations need the owner's label `human-approved:tests`; list with reasons in `target/work/ai-real-model/changed-tests.md` (git-ignored, copy it into the PR text).
- Trials over MCP with fresh Opus clients that had no skill: before the change one found nothing in the guidance against tracing with `set_manual`. On the fixed server one built three buildings from the same plan, never called `set_manual` and quoted the instructions sentence as decisive: area 244.43 m² (plan 244.87), F 25.07 m (25.06), K 13.63 m (13.61). One client per state, so no rate.
- Not verified: any client that is not Claude (the report came from ChatGPT); the build of the Tauri crate; macOS and Windows.
- Next: the verifier's verdict on AIR-01 to AIR-04, then the pull request; a trial with the Gemini CLI on the owner's machine.
- Decided (built since, next entry): the wall kind "roof continues, not counted" (owner, 2026-12-30). Field `roof_continues` on a plain gable wall, the verge goes to a list of uncounted lines, rule PROD-013, file format 7. Plan: `target/work/continues-edge/plan.md` (git-ignored). Until then the guide has the AI tell the user the length to subtract.
- Open:
  - One outline over several ridges gives a silently wrong roof: the area is close, F and the area by pitch are wrong, no warning. Only the guide's self-check catches it.
  - `inside_another` warns on a shed part built as the guide says (a few centimetres into the slope).
  - A pitch break cannot have a material of its own.
  - `report_finding` and `finish_check` take no `id`; `start_check` needs `summary` and does not say so.
  - The builder steps repeat about 80 KB of text, and the tool list is about 66 KB.
  - A file attached only in the chat needs the user's allow in the app; the guide gives no fallback.
  - No dry run for a trial variant, so a client may create trial jobs; the guide only asks it not to.
  - The PDF renderer drops `ě` and `ř` on a PDF that Tectora made.
  - The Results box shows notices under the heading for warnings.

## 2026-12-30 - continues-edge (a gable past which the roof goes on)
- Done, on the local branch `feat/continues-edge` (868e88b6 to its tip): `roof_continues` on a plain gable (PROD-013, DEP-003). The roof is that of a plain gable; `own/continues.rs` moves the verge stretch along the wall from `geometry.lines` to `geometry.uncounted_lines`, which no sum reads. File format 7: 1.0.0 refuses every job a newer version saved.
- MCP `roof_continues` and `uncounted_lines_m`, CLI `uncounted_lines`, wall bar tick, Results and Calculation rows, history, guide topic `roof-plan` and the end-user skill.
- The ridge height still reads the uncounted lines: a flag never lowers the building.
- The roof of the bug report with the cut edge flagged: tiles OR 13.17 m (18.26 without the flag), OL 13.16 as before, uncounted OR 5.10, area 245.08 as before.
- State: `scripts/check.sh` exit 0 at adb269a3 (Rust 3691 passed, 0 failed, 2 ignored; vitest 1376; check_spec 111 entries, 0 problems), `make sweeps` exit 0, edit fuzzer with 300 cases and three seeds green. E2E 1131 passed, 1 failed (three shards): `roofcontinues.e2e.ts:92` looks for the results row while the app shows its AI tab, as it does after every AI edit; with the Results tab opened first it passes. The test is not changed.
- Open:
  - (settled 2026-12-31, round 1) A gable that still has pitch breaks from a stored job took the flag.
  - The helper "point in space" and snapping to a line read the counted lines, so the eave end of an uncounted verge is offered only as a corner of a face.
  - The owner's labels for the pull request: `human-approved:tests` (`target/work/continues-edge/changed-tests.md`).
- Next (superseded 2026-12-31: the reviews are in, next entry).

## 2026-12-31 - continues-edge, review round 1
- The release that carries format 7 must have a version above 1.0.0: 1.0.0 reads up to format 6, and a second 1.0.0 that writes 7 could not be told from it. Say so in the pull request.
- Done, on the local branch `feat/continues-edge`, after five reviews (`target/work/continues-edge/round1.md`; no S1, three S2 of the bug hunter): PROD-013 amended. `own/continues.rs` finds the stretch on the roof edge the core made instead of trying overhangs, so two walls nearly in line each get their own; openings and dormers stay counted; the top edge of a shed (P) is left out too; a gable with a pitch break is no plain gable; a stored flag does not come to life with another edit; a merged wall continues only where both did, and the history says when it no longer does.
- UI: the ticks show the stored value after a refusal and on the next wall, the dashed edge names itself, the legend and a heading of its own for the "not counted" row, reasons for screen readers.
- State: `scripts/check.sh` exit 0 at a139dd92 (Rust 3705 passed, 0 failed, 2 ignored; vitest 1380; check_spec 111 entries, 0 problems), `make sweeps` exit 0, edit fuzzer with 300 cases and seeds 11, 22, 33 and the `roof_continues` properties with 5000 cases green. E2E at a139dd92: 1141 passed, 2 failed (`audit-r3-ed.e2e.ts:192` and `:270`). Both click a dormer at the place it had before the plan resized after "Accept"; they fail now and then on 40e1fe6f too, before this round (1 of 15 and 3 of 5 runs there). The tests are not changed.
- Open:
  - The helper "point in space" does not offer the eave end of an uncounted verge (as before).
  - The order of the changes inside one `update_edges` call decides what is refused.
  - `merge3` can combine a clad gable of one side with `roof_continues` of the other; the wall then carries both and the flag means nothing.
  - Display rounding: 5.87 counted and 5.87 uncounted against 11.75 without the flag (5.8743 each).
  - A flat roof with a cut edge has no way to say so.
  - The E2E race of the two dormer tests above: wait for the plan to settle before the dormer's place is read.
  - (Superseded by round 2.) A step at the lower side of a stretch with more overhang is an eave (T).
- Next: a check of the fixes in a fresh context, then the pull request.

## 2026-12-31 - continues-edge, review round 2
- Done, on the local branch `feat/continues-edge` (`target/work/continues-edge/round2.md`, E1 to E8; tests in 562bc3ff and cd4379ff): PROD-013 amended. The edge of a continuing wall is cut at the corner itself and never runs along a next wall's line past that wall's end; the step between two continuing walls is left out whatever its code, T too; only an opening that cuts this roof there keeps its edge counted (the roof is calculated once more without openings to tell, only when an opening's side lies on such an edge). `set_outline` spreads no flag, a dropped corner leaves the flag of the stretched wall, the history names only a flag that is really lost. The Priority tick shows the stored value.
- State at 0f151bce: `scripts/check.sh` exit 0 (Rust 3719 passed, 0 failed, 2 ignored; vitest 1380; check_spec 0 problems), `make sweeps` exit 0, E2E 1145 passed, 0 failed (the two dormer tests passed 6 of 6 runs each), edit fuzzer with 300 cases and seeds 41, 42, 43 and the `roof_continues` properties with 5000 cases green.
- Open:
  - The bound of 10 degrees for "in line" is a jump where the overhangs of the two walls differ (`r2_turn9.9` 5.90 m, `r2_turn10.1` 2.21 m uncounted).
  - A recess narrower than the overhang beside a continuing wall is unchecked.
  - (Corrected in round 3, see there.) Bent gable ends with unequal overhangs.
  - UI-007 (S4): a third quick press on a tick while the core answers can be lost; shown and stored agree.
  - The E2E race of the two dormer tests (`audit-r3-ed.e2e.ts:192`, `:270`) stays.

## 2026-12-31 - continues-edge, review round 3 (the last)
- Done, on the local branch `feat/continues-edge` (`target/work/continues-edge/round3.md`, F1 to F3; tests in a21702a5): in `set_outline` a wall continues only where it is made of old walls that all did, and an outline that stands where it stood is no longer read as turned; walls follow each other only in the order of the building's outline, so two houses that touch in a point leave out no eave; the second calculation for an opening's edge has steps of its own (`work::again`), so the flag makes no job too complex.
- State at 23b9a7f6: `scripts/check.sh` is red on one test (below); all else is green: Rust 3725 passed, 1 failed, 2 ignored; vitest; check_spec 0 problems; `make sweeps` exit 0; edit fuzzer with 300 cases and seeds 51, 52, 53; the `roof_continues` properties with 5000 cases. E2E 1142 passed, 3 failed: `audit-r3-ed.e2e.ts:192` and `:270` (5 and 6 of 10 repeats failed) and `audit-r15-b.e2e.ts:99` (9 of 10; 10 of 10 with the Rust code of 46a9d57c too, so not from this round; its click at y = -5 falls below the plan, which is low then).
- Open:
  - On a gable end of two or more walls bent out of line with unequal overhangs, all continuing, part of the verge can stay counted (random ends: over 0.5 m in 0.7 %, up to metres; with two walls up to 0.40 m), and walls flagged one by one can claim the same stretch. With equal overhangs or right-angled steps nothing stays counted. The error is to the counted side.
  - The change list compares walls by index when an edit keeps the wall count (mirror in place, a corner deleted and another added), so it can name `roof_continues` on shifted walls like every other wall field (older than this feature).
  - (superseded 2026-12-31: green since 83961e31, the test's job is smaller and asserts the plain job first) `roof_continues.rs::a_job_near_the_work_bound_calculates_with_a_continuing_wall_too` is red: its job is `too_complex` through `commands::calc` without the flag too (296 million steps against 250, of them 137 million for the roof the objects are measured on). The hunter's file `wk_near123x3_flag` calculates in the CLI.

## 2026-12-31 - continues-edge, final state
- Done, on the local branch `feat/continues-edge` (868e88b6 to 83961e31, then the docs): a plain gable can say that the roof goes on past it (`roof_continues`, PROD-013). The verge or shed top edge along it, and the step between two such walls, is listed apart and in no total. Core, file format 7, MCP (`uncounted_lines_m`), CLI, wall bar tick, plan, 3D, Results, Calculation, history, guide and end-user skill.
- Three rounds of review and fixes, ledger `memory/hunts/2026-12-31-continues-edge.json`. Fresh verifiers: round 1, 11 of 13 fixed; round 2, 9 of 12 fully fixed, code review clean; round 3, NOTICE-04 and NOTICE-06 fixed, `set_outline` partly (first open item). The fix loop ended there.
- The release that carries format 7 must have a version above 1.0.0.
- Gate: see PR
- Open (status `owner` in the ledger):
  - OUTLINE-01 (A): `set_outline` that moves an L, T or Z outline by 3 m or more and drops or adds a corner in the same call can put a wall's whole definition, the flag included, on another wall, sometimes with nothing told. `edit/outline.rs::wall_by_wall` (`Same::Moved`) does not take off the building's own shift first. Older than the flag.
  - NOTICE-05: a bent gable end with unequal overhangs, all continuing, can keep part of its verge counted.
  - GAP-MATH-004: the 10 degree bound of "in line" is a jump where the overhangs differ.
  - UI-007: a third quick press on a tick while the core answers can be lost.
  - LIST-01: the change list goes by wall index when the count of walls stays.
- Open, E2E: `audit-r3-ed.e2e.ts:192`, `:270` and `audit-r15-b.e2e.ts:99` fail on a cold preview server and pass when repeated (the last fails on the first runs and passes on later ones with `--repeat-each 4 --workers=1`). Not from this feature: `app/` is unchanged since the full E2E run at 0f151bce passed. The tests are not changed.
- Next: the pull request, with the labels `human-approved:tests` (`target/work/continues-edge/changed-tests.md`); then OUTLINE-01 in the matching of `set_outline`.

## 2026-12-31 - outline-shift (OUTLINE-01)
- Done, on the local branch `claude/project-thread-vo0o7q` (`target/work/outline-shift/decision.md`; tests in c218a95e and 9bf6c63d): `set_outline` takes the building's own shift off before it matches walls, so an outline moved and changed in one call gives the walls, `new_walls` and told `roof_continues` changes of the same change in place (INP-007). One place does it, `edit::outline::moved_onto`; `diff_outline` uses it for the told changes of the flag.
- Open, as decided: an outline turned or scaled together with a change of its corners is matched as before; the like gable of a symmetric building after a turn (PROD-013 "Open").
- Fix round 1 (tests in d30c8077): the first rule read buildings changed in place as moved. Now a wall that keeps its two corners, the building on its side, rules a shift out; of equal shifts the shortest counts; and only the answer of `set_outline` tells the flags by the shift, every other change list (`diff`: `edit_walls`, the log, reverts, reviews) compares the corners as before. What the corners cannot say is listed as open in INP-007.
- Fix round 2 (tests in 321f61c3): the shortest of equal shifts laid the east wall of a gable house on its new west wall. Now a corner lands only on one whose two walls run the same ways, and a building that keeps such a corner (not only a wall) stands. A merge cannot leave `commit_outline` with a stale building number; its comment says why.
- Verified 2027-01-02 (fresh verifier, re-review): OUTLINE-01 and the four follow-up findings are fixed, every outline that keeps a wall or a same-kind corner matches as on main. Left open for the owner (`memory/hunts/2027-01-02-outline-shift.json`, INP-007 "Open"): SHIFT-06 (one corner dropped and one put in: a piece of a cut eave can become a gable, unnamed; in place on main too) and SHIFT-07 (moved, longer and a porch cut: the gable can go to the porch wall). In a sweep of 258,770 moved and changed outlines 3,393 are worse than main and 33,007 better.
