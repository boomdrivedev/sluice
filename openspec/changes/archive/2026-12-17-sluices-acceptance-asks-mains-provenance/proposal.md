# Proposal

## Why

sluice's beta refuses every version that main publishes. The latest is
sluice 0.137.0, from main d38a011 (GitHub run 50180173241):

```
sluice/beta:
  the policy (bound) refused: no verdict of cli:dist-x86_64-linux counts under the policy, which lets forge make it
the artifact sha256:ddeb71cf8e237a74d002121d1bb32572a19f4915d0aba74ef75a28191bfbafd0 lacks verdict of cli:dist-x86_64-linux: no claim attached counts for it
```

timber's fix `main--a-move-counts-the-verdicts-its-publish-counted`
makes a move's check count a pool's verdict that a publish carries. It
also asks a verdict of an output's task of that output's artifact alone,
and tells an artifact's output from the counted provenance on it. That
rests on a new version of
`the-policy-names-the-artifacts-each-claim-is-asked-of`
(0aa230145305, proposed over the accepted 16dcb406d0ae). A built
artifact whose counted provenance names no output that the policy
declares is asked every per-output verdict.

`.config/timber.toml`'s `[acceptance]` asks the two Linux verdicts by
`forge`, and no provenance. So no provenance counts, no archive is told
as its output, and each archive is asked both verdicts. Each archive
carries only its own task's verdict, so no version of sluice can pass.
timber's own `[acceptance]` requires main's provenance for the same
reason.

## What Changes

- **`[acceptance]` requires main's provenance.** It requires
  `{ kind = "provenance", signers = ["main"] }` beside the two verdicts.
  `[signers.main]` already claims provenance as the workflow identity of
  `.github/workflows/ci.yml` on main. main's counted provenance tells
  each archive's output, so each archive is asked its own task's verdict
  alone, and tells the notes rendered, so they are asked none. Its
  comment says so and names
  `the-policy-names-the-artifacts-each-claim-is-asked-of`.
- **`root:release` holds it.** `check-release.sh` fails where
  `[acceptance]` requires no provenance by `main`, saying so, and
  `check-release-cases.sh` plants that break.

Claims: none proposed. This change relies on
`the-policy-names-the-artifacts-each-claim-is-asked-of` at the version
timber's fix drafted, which waits for the person to accept it.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `releases`: a version is accepted on main's provenance of every
  artifact and the pool's verdict of each archive's task.

## Out of scope

- **timber's check.** It changes in timber's fix, which lands with this
  one, held for the person's send.
- **`.github/workflows/`.** The publish job's identity and steps stay as
  they are.

## Impact

- `.config/timber.toml`: `[acceptance]` and its comment.
- `check-release.sh`, `check-release-cases.sh`: the check and its case.
