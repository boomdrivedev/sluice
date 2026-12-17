# Tasks

Work in the place on `fix/main--sluices-acceptance-asks-mains-provenance`,
cut from `main`, the base every `sluice exec` below names.

## 1. The acceptance

- [x] 1.1 `.config/timber.toml`'s `[acceptance]` requires `{ kind = "provenance", signers = ["main"] }` beside the two verdicts, and its comment says why, naming `the-policy-names-the-artifacts-each-claim-is-asked-of`. True when timber's check at the head of timber's fix, given this file and sluice 0.135.0's two pool records, moves beta with both Linux verdicts counted, and refuses under the file at main d38a011, naming the artifact and the check.

## 2. root:release holds it

- [x] 2.1 `check-release.sh` fails where `[acceptance]` requires no provenance by `main`, and `check-release-cases.sh` holds "An acceptance that asks no provenance". True when `sluice exec main -- moon run root:release root:release-cases` passes.

## 3. The spec

- [x] 3.1 The change validates strictly and archives cleanly. True when `openspec validate sluices-acceptance-asks-mains-provenance --strict` and `moon run root:changes` pass.
