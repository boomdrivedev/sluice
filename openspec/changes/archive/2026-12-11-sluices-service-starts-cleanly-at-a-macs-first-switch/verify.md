# Verify

The change `sluices-service-starts-cleanly-at-a-macs-first-switch`, on
`change/sluices-service-starts-cleanly-at-a-macs-first-switch` at
`da1275265`, cut from `bolt/a-macs-first-switch-starts-sluice` at
`da1601242`. Verified 2026-12-11.

The work holds. The checks pass, every task is done, the change is valid,
and every requirement and scenario is met.

## The whole checks

`sluice exec bolt/a-macs-first-switch-starts-sluice` ran once and passed
with exit 0. It ran the gate `#check-static` for the projects that the
branch affects since `da16012`:

- `nix:lint` passed.
- `nix:typecheck` passed: "nix: typecheck: every case holds".
- `root:format` passed: it formatted 562 files, and 0 changed.

sluice recorded 3 results under their keys for `da12752`.

## OpenSpec

- `openspec instructions apply --change sluices-service-starts-cleanly-at-a-macs-first-switch --json`
  gives `state: all_done` and progress 4 of 4: tasks 1.1, 1.2, 2.1 and
  3.1 are done.
- `openspec validate sluices-service-starts-cleanly-at-a-macs-first-switch --strict`
  says "Change 'sluices-service-starts-cleanly-at-a-macs-first-switch' is
  valid", with exit 0.

## The tasks' own proofs

- `sluice exec bolt/a-macs-first-switch-starts-sluice -- moon run nix:test`
  passed: "nix: test: every case holds". The result was cached under hash
  `39bf4b9c` for these same inputs. This task holds the cases of
  `nix/tests/darwin.nix` and runs the new `nix/tests/agent.sh`.
- `vale site/src/content/docs/reference/configuration.md` gives 0 errors
  and 0 warnings. It gives 7 suggestions, and none of them is on the
  changed paragraph.
- The gate's `root:format` and `nix:lint` cover the format and lint of
  `nix/tests/agent.sh`, `nix/check.sh` and `nix/tests/default.nix`.

## Requirements and scenarios

`daemon-service`. Requirement: "On nix-darwin the daemon is a launchd
agent of the primary user"

- **The agent.** `nix/modules/darwin.nix` builds `daemonLine` from one
  check, `inPlace`, and one phrase, `waitingFor`. The case "The daemon on
  nix-darwin" holds that `ProgramArguments` is `/bin/sh -c` with design
  D1's line. The case also holds `RunAtLoad`, `KeepAlive`, a false
  `AbandonProcessGroup`, `ThrottleInterval` 30, `HOME` and `PATH`. Met.
- **A first switch.** In `agent.sh`, the case "A first switch" starts
  the line with the scratch link on a folder that has no program. The
  line still runs, has said only "sluice daemon: waiting for …, which a
  switch puts in place", and has run nothing. Within two seconds after
  the link moves, the stand-in runs with `daemon`, and the line exits
  with the stand-in's status. The agent's output goes to
  `~/Library/Logs/sluice-daemon.log` (`StandardOutPath`). The line does
  not exit before its program is in place, so launchd has no start that
  fails. A live switch on a Mac is not part of this proof: design D4
  tests the shell's wait, not launchd's watch. Met.
- **sluice in place.** The case "The program in place" in `agent.sh`
  runs the stand-in with `daemon` at once, and the line says nothing.
  Met.

`daemon-service`. Requirement: "The daemon's service runs the module's
sluice"

- **A new package.** The agent's line and the activation's text name no
  store path. "A new package changes no agent" and "A host's own sluice"
  still hold in `nix/tests/darwin.nix`. The test
  `the_host_process_hands_over` in
  `crates/sluice/tests/end_to_end/resident.rs` proves that a hand-over
  keeps the same pid and the check. Met.
- **No package.** "The daemon with no package" holds the line that waits
  on `command -v sluice` and holds the activation's
  `sluice hand-over || true` from the `PATH`. The case "No package" in
  `agent.sh` runs a `sluice` that the `PATH` gets later, with `daemon`.
  Met.
- **The hand-over on nix-darwin.** The activation runs
  `"$systemConfig/sw/bin/sluice" hand-over` as alice, with the same
  `HOME` and `PATH`. It runs no `/run/current-system/sw/bin/sluice
  hand-over`. nix-darwin's whole script sets `systemConfig=` before the
  hand-over's line. The activation is the same with another package. All
  of these are held in "The daemon on nix-darwin". Met.
- **The hand-over at a first switch.** `the_host_process_hands_over`
  holds that a hand-over that no host process answers succeeds, says
  nothing and starts none. The module installs the package in
  `environment.systemPackages`, so `$systemConfig/sw/bin/sluice` is in
  the store before the activation. The switch thus prints no line that
  the program is not found. Met.

## Notes

- The site's change also edits an unrelated sentence on line 210: "a
  link there leads" becomes "a link there points". This edit is outside
  the paragraph that the task names, but it is harmless.
- The decision
  `sluices-agent-on-a-mac-starts-once-the-switch-has-put-sluice-in-place@9f30f71b601e`
  is proposed in Boom, entry 4256, and it is not accepted yet. The code
  and the module's comment cite it.
