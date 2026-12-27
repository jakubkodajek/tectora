# Hunt ledger format

`memory/hunts/<run>.json`: a JSON list, one object per finding, checked by
`scripts/hunt_ledger.py` in `make spec` (the gate and CI).

```json
{
  "id": "WALL-01",
  "title": "A building with a hair-thin spike vanishes from the job",
  "severity": "A",
  "source": "target/work/2026-12-26-whole/walls.md",
  "repro": "target/work/2026-12-26-whole/walls/needle.tectora",
  "decision": "refuse+warn",
  "decision_text": "Refuse outline_too_thin below 5 cm; report what calc drops",
  "package": "A",
  "oracle": ["a_needle_outline_is_refused", "mcp_needle_saves_nothing"],
  "status": "verified",
  "verified_by": "tectora-finding-verifier FIXED 2026-12-27"
}
```

| field | meaning |
| --- | --- |
| `id` | `<AREA>-<NN>`, unique in the ledger |
| `severity` | A: silently wrong figures in an offer, data loss, panic or hang. B: nonsense accepted, figures still sane or flagged. C: cosmetic |
| `source`, `repro` | the finder's write-up and the reproduction (scratch paths are fine: the regression test is what lasts) |
| `decision` | `refuse`, `warn`, `refuse+warn`, `fix`, `no_change`, `owner`, `other_thread` (empty while `open`) |
| `decision_text` | the decision in one or two sentences; the reason for `no_change` / `owner` / `other_thread` |
| `package` | the fix package (disjoint files) |
| `oracle` | names of the regression tests (Rust `fn` names or UI test titles) |
| `status` | see below |
| `verified_by` | only on `verified`: the verifier and lens that judged it |
| `reopened_because` | only on `reopened`: the repro or variation that still fails |

## Status moves only forward

```
open -> decided -> fixed -> verified
  \         \        \-> reopened -> fixed
   \         \-> no_change | owner | other_thread
    \-> no_change | owner | other_thread
reopened -> no_change | owner      (the fix cannot be made, or the owner decides)
other_thread -> verified | no_change  (the other work fixed it, or did not)
owner -> decided | no_change        (the owner answered)
verified -> reopened                (a later round broke it again)
```

- Only the orchestrator writes `decided`; only a fixer's report makes an
  entry `fixed`; only a verifier's verdict makes it `verified` or
  `reopened`.
- A pull request may move an entry several steps at once (`owner` on main,
  `fixed` in the PR): the check accepts any status the moves lead to.
- An entry, and a ledger file, is never removed; a wrong one becomes `no_change` with the reason.
- A `fixed` or `verified` entry's oracle tests must exist in the repository.
  Renaming one means updating the ledger in the same commit.
