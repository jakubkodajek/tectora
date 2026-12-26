---
paths:
  - "crates/*/tests/**"
  - "tests/fixtures/**"
  - "app/src/**/*.test.ts"
---

# Rules for tests and fixtures

- Expected outputs in `tests/fixtures/` come from DACAD only (in
  `port_frozen/` from the former core, records no one can write anew). Never
  regenerate or edit one to match Tectora; a changed fixture is a human
  decision written in the PR.
- Never delete, skip, `#[ignore]` or loosen an assertion to make a change
  pass.
- One behaviour per test; the name says the behaviour or the DACAD case.
- Deterministic: fixed proptest seed, no network, no wall clock, scratch
  folders (`TECTORA_CONFIG_DIR`, a temp library), never the user's files.
- Tests that need private DACAD samples read their folder from an env var
  (`TECTORA_OWN_ROOFS`, `DACAD_ROUND`) and are ignored without it. Never
  commit DACAD material.
- A bug fix starts with a test that fails on the old code.
