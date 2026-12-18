# scp-core-json-lint

A dev-support lint for the JSON input of stellar-core's offline
`check-quorum-intersection` command.

That command's input format and edge behaviour are not spelled out in the
Stellar developer docs. The behaviours this lint names were derived firsthand
on 2026-12-17 by running a real stellar-core 30.0.0 binary against a local SCP
quorum oracle (278/278 status agreements) and probing its error paths:

1. A node whose `qset` is missing or null is rejected by core — a system with
   a missing quorum set cannot be expressed in this format at all.
2. A validator named in a qset but absent from the `nodes` list is accepted
   by core, while stricter local models refuse it; the lint warns instead of
   guessing which reading a caller wants.
3. A threshold of 0, or above the number of entries at its level, can never
   describe a working slice at that level.

## Build and run

```sh
rustc --edition=2021 -Dwarnings -O scp-core-json-lint.rs -o scp-core-json-lint
./scp-core-json-lint <system.json>
```

Single file, Rust standard library only, no network access.

## Licence

MIT — see `LICENSE` in this folder.
