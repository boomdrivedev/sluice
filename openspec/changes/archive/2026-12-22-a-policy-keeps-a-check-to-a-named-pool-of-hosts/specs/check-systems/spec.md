# Spec Delta

## MODIFIED Requirements

### Requirement: A combination opens one run per system and place
The lead SHALL open, for each combination, one run per system some
required check needs and per list of places its checks may run in,
holding the checks that need that system and may run in those places.
Checks needing no system SHALL go in one of the runs of their places,
or in a run any system may take when there is none (86;
`a-policy-lists-where-a-check-may-run@840893b4924b`).

#### Scenario: Runs of one combination
- **WHEN** a combination of `main` is opened under the policy above
- **THEN** three runs are open: `linux-x64` with every required check, `linux-arm64` and `macos-arm64` with `cli:build` alone

#### Scenario: Two places on one system
- **WHEN** `main` requires `#check-static` and `cli:dist-aarch64-darwin`, each on `macos-arm64`, and `[runs_on]` gives `"cli:dist-*" = ["github"]` alone
- **THEN** two runs of `macos-arm64` are open: one with `#check-static`, which a host or a pool may take, and one with `cli:dist-aarch64-darwin`, which only `github` may take

#### Scenario: A pool of hosts on one system
- **WHEN** `main` requires `#check-static` and `a:test`, each on `macos-arm64`, `[pools.studio]` is a pool of hosts, and `[runs_on]` gives `"a:test" = ["studio"]` alone
- **THEN** two runs of `macos-arm64` are open: one with `#check-static`, which any trusted host may take, and one with `a:test`, which only `studio`'s machines may take
