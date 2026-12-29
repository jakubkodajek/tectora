# ADR-0016: The format stamp names the lowest reader; job notes and stored figures need no new format

- **Status:** Accepted (2026-12-29)
- **Date:** 2026-12-29
- **Deciders:** Jakub Kodajek (drafted by Fable on his message of 2026-12-29)
- **Amends:** ADR-0004

## Context

ADR-0004 raises the format with every model change and stamps every saved
file with the current format, so each such release makes colleagues on a
shared folder update before they can open what the others saved. Format 6
(coverings of hand-drawn lines and faces, PR #124) is the fifth time. The
owner asked for a format that is final or universal, so later changes stay
compatible. Released versions cannot be changed: 0.15.1 refuses a
`schema_version` above 5, keeps unknown top-level keys (`Project::extra`),
and drops unknown nested keys.

A job is its file and its history: the change log and the review baseline
hold whole project copies, read without a version check and written back
from the parsed structs (`trim_log`, the baseline's rebase), in 0.15.1 too.
The review compares the bytes `Project::to_json` gives with the file.

## Options considered

1. **A `min_reader` field beside `schema_version`.** 0.15.1 reads only
   `schema_version`; for later readers the field would repeat it.
2. **Stamp the lowest format the job needs** (5 while no hand-drawn item has
   another covering). Sound for the file alone. Not for the job: with the
   file at 5 and a covering in the change log, 0.15.1 reverts to that state
   without the covering and saves sheet metal as tiles.
3. **Option 2 with a stamp that never goes down per job.** Sound. The
   file's text then depends on the file it replaces, so the review's digest
   comparisons, `is_open` and three tests have to change, in the store code
   that issues #108 and #109 are changing.
4. **Open a newer job read-only.** The reader cannot tell whether what it
   does not know changes the roof; it would show figures that may be wrong.
5. **Catch-all fields on nested structs.** ADR-0004's risk stands: a kept
   key belongs to its wall by position.
6. **Keep the reader as it is and sort changes into two classes.** Job
   notes go to the top level, where every version since 0.7 keeps them;
   roof input raises the format.

## Decision

Option 6.

- `schema_version` is the only version field: the lowest format whose
  reader reads and rewrites the job with its history. A reader refuses a
  higher stamp whole: not opened, not opened read-only, not overwritten.
- A Tectora stamps every job it saves with its own format. Format 6 is
  stamped by the release after 0.15.1 on every save.
- A later change that adds a job note (a top-level key that is not roof
  input, changes no figure, stays true under an older version's edits or
  names the input digest it belongs to, within the bounds of unknown keys)
  raises `SCHEMA_VERSION` in the code and its hash entry, as ADR-0004 asks,
  but not the stamp of the files written. The release that first does this
  splits the constant in two (the model's version, the stamp) and changes
  the tests that assert the stamp, with the owner's label.
- Roof input, and every key below the top level, raises the stamp. Older
  versions refuse those jobs.
- The stored result gets `figures`, an open map of further figures by key
  (`DATA-009`), in format 6. A later family of stored figures is a new key
  in that map, not a new field: older versions keep it and do not compare it.
- Nested unknown keys are still not kept (ADR-0004 follow-up closed: no).

If a later roof-input change should leave jobs that do not use it open to
older versions, the way is option 3, built in that later version alone. Its
invariants: (1) the stamp is at least what the content needs; (2) the stamp
of a job never goes down while its log, baseline or a copy of them exists,
copies and bundles included; (3) a field at its default is not written, so
a file stamped N holds nothing format N lacks, checked against the frozen
schema of N. Option 2 without (2) must not be built.

- `snapshot::input_digest` stamps a fixed format, so a raised format does not
  make every stored result and roof check look like another design's.

## Consequences

- Positive: no new mechanism and no new failure mode in the store; job
  notes and stored figures stop forcing an update; what a version does with
  a newer job is one sentence; the unknown-key routes are tested.
- Negative / risks: format 6 still closes each job to 0.15.1 from its first
  save by the new version; a future roof-input change will do the same
  until option 3 is built; a job note must be designed to survive an older
  version's edits, which rules out anything tied to a wall by position.
- Follow-ups: stable ids for walls and hand-drawn items would make
  per-item notes possible and are the precondition for more; keep raw
  lines in `trim_log` if option 3 is ever wanted without invariant (2).

## Sources

- ADR-0004; `docs/spec/app.md` DATA-001, DATA-008, DATA-009, PROD-007, PROD-008.
- `git show v0.15.1:crates/tectora-core/src/store/activity.rs` (`parse_log`,
  `trim_log`), `.../store/save.rs` (`newer_format`), `.../model/mod.rs`
  (`extra`, the stamp in `to_json`).
- `crates/tectora-core/src/store/baseline.rs` (`digest_of`, `rebased`,
  `undo_onto`), `crates/tectora-core/src/snapshot.rs`,
  `crates/tectora-core/src/export/list.rs` (`covering_lines_of`).
- The owner's message of 2026-12-29 (project thread).
