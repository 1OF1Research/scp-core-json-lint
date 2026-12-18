# Run record — scp-core-json-lint

Re-run 2026-12-18 (quiet climb 2026-12-18-1453) on the Muse VM,
rustc edition 2021, `-Dwarnings` on every build. A sample input is in
`fixtures/` in this folder. Raw outputs below.

## Tests (embedded suite, run through the binary's `--test` shape)

```
rustc --edition=2021 -Dwarnings -O scp-core-json-lint.rs -o scp-core-json-lint
./scp-core-json-lint --test
scp-core-json-lint: all tests passed (ok, null qset, missing qset, unknown validator, bad threshold, duplicate, bad json)
```

Exit 0 — 7/7 cases.

## `./scp-core-json-lint fixtures/ok-system.json` (exit 0)

```
OK: 3 node(s), every qset shaped as core's checker accepts, no divergence warnings
```

## No-argument invocation (exit 2)

```
usage: scp-core-json-lint <file.json> | --test
```

Matches the saved run in `expand-range-2026-12-17/TEST-RECORD.md`.
Sensitivity: the behaviours named here were derived against a real
stellar-core 30.0.0 binary on 2026-12-17 (278/278 status agreements
with the local SCP quorum oracle, P532's record); a different core
version could move an edge behaviour and would need a fresh probe.
