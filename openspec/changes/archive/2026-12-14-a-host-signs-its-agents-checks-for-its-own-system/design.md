## Context

See proposal.md for why. An agent's `sluice exec <branch>` builds a
`SessionPlan` from the branch's revision as this host last fetched it
(`Sluice::session_plan` in `crates/sluice-core/src/session.rs`), refuses
the branch's checks where the host lacks a container engine the policy
asks for (`Sluice::session_unmet`, refused in `Exec::exec` in
`crates/sluice/src/exec.rs`), then runs them. A clean run's results are
recorded by `Sluice::record_session` on `Sluice::home_system(&plan.base)`,
the policy's name for this host's system or none, and signed by the
records seam as the signer this host's `[signing]` names, which reaches
the core as `Peer::signer` through `Host::peer`.

Whether a signed result counts is read later, by the gate, with
`Rules::may_claim(signer, system)` in `crates/sluice-core/src/policy.rs`:
for a signer in the branch's trust, every system where it names no
`systems`, those it names otherwise, and none at all where it names an
empty list. `Rules::claims` holds the trusted signers alone.

Claims this design rests on:
`a-host-where-agents-run-checks-signs-for-its-own-system@17a997c1608a`,
`a-signer-with-no-systems-claims-no-run@6c05029bd8c1`,
`a-claim-counts-only-when-its-signer-may-make-it@e1caead038ec`,
`a-pool-gets-a-run-only-when-no-live-host-has-room@fb8c3fdc5c74`,
`a-run-that-needs-an-engine-goes-only-to-a-host-with-one` (the refusal
this one sits beside) and
`a-branchs-gate-is-read-from-its-current-revision@69972742d595`.

## Goals / Non-Goals

**Goals:**

- exec and the gate read whether a host's pass counts in one way, so
  exec never refuses a run whose passes the gate would count, and never
  runs one whose passes it would count for nothing for its system.
- sluice's own advice never tells a host where agents run their checks
  to sign with `systems = []`.

**Non-Goals:**

- A new key in the host's config or the policy. Which hosts run agents'
  checks is shown by the act of running them, not declared.
- Any change to how the gate, the lead or a pool reads a signer's
  `systems`.

## Decisions

### 1. exec refuses the checks; it does not run them and warn

A run of the checks on such a host is refused before anything is
equipped, run or recorded, with exit 2, as the engine's refusal is.

The claim names a host where agents run their checks with a signer that
may claim no system as breaking it. `sluice exec` is that act: refusing
it keeps a host whose signer claims nothing a host that only runs the
queue, which the claim allows.

Paths not taken:

- **Run, record, and warn.** The agent would see a pass that the gate
  counts for nothing; the gate's run, or a pool, runs those checks again,
  which is what the claim exists to stop, and the warning scrolls past an
  agent that reads only the exit.
- **Refuse at the host process's start**, as `check_host_systems` refuses
  a `[runs] systems` the host is not. The host cannot know whether agents
  will run checks on it, and a host that only runs the queue rightly
  signs with `systems = []`.
- **Refuse at `sluice submit`.** The submission's checks run in the
  combination under the gate, signed by whichever host or pool takes
  them; whether this host's passes count changes nothing of the
  submission.

### 2. One reading: the gate's own

The core asks `rules.signed`, then whether `rules.claims` holds the
peer's signer, then `!rules.may_claim(signer, home)` with `home` from
`home_system(&plan.base)`, the same system `record_session` writes on
each result. So:

| signer's `systems` in the policy | host's system | refused |
|---|---|---|
| none | any, or none | no |
| `[]` | any, or none | yes |
| `["linux-x64", "macos-arm64"]` | `macos-arm64` | no |
| `["linux-x64"]` | `macos-arm64` | yes |
| `["macos-arm64"]` | none (the policy names no system for it) | no |

The last row follows `may_claim`: a signer that names systems may claim a
run that names none, and that pass counts for a check that needs no
system. Refusing it would make exec stricter than the gate.

Only a signer the branch trusts is looked at. A signer the branch does
not trust counts for nothing on every system, and that is often meant:
the executors-and-systems guide has agents' hosts sign as `sessions`,
which `main` does not trust, so their passes land work on the feature
branches alone. Refusing there would break that setup. A host with no
`[signing]`, or a branch in the host's own files, has no signer to read.

### 3. The core gives facts; the command says the words

`Sluice::session_uncounted(&self, plan: &SessionPlan) ->
Result<Option<Uncounted>>`, beside `session_unmet`, returns
`Uncounted { signer, systems, home }`: the signer, the systems the
policy lets it claim, and this host's system, or `None` where the
passes would count. `exec.rs` turns it into the two forms the spec
gives, one for an empty list and one for a list that lacks the host's
system, its systems joined with `, `.

`Exec::exec` asks it only where `self.command` is empty, after the
engine's refusal and before the line naming the copy it read. A run
carried at a hand-over (`Exec::resume`) is not asked again: it was asked
at its start, and its plan is the one it started under.

### 4. The advice names the hosts' system

`sluice pool check`'s failure for a branch whose trust names no signer a
host signs as, and `sluice init codebuild --stack`'s line once it appends
the pool, keep their sentences and replace `with systems = [] so it
claims no run` (and its init form) with the two cases: naming their
system where agents run their checks on them, `systems = []` where they
only run the queue. The exact words are the spec's.

The pools guide's "Test side by side" shows both signers: hosts that
only run the queue with `systems = []`, and hosts where agents run their
checks with `systems` naming their system, which the lead gives runs to
first and the pool takes only what none of them has room for. The
configuration reference's `systems` row, the executors-and-systems
guide's "When no box has room", and the setup skill's two lines on a
CodeBuild fleet say the same. The site's commands reference and the
using-sluice exec reference name the refusal.

### 5. The decision goes to Boom

Decision 1 is proposed to Boom as a decision binding sluice,
`exec-refuses-the-checks-of-a-host-whose-signer-may-not-claim-its-system`,
sourced on
`a-host-where-agents-run-checks-signs-for-its-own-system@17a997c1608a`
and `a-signer-with-no-systems-claims-no-run@6c05029bd8c1`, with this
change's design as its origin.

## Risks / Trade-offs

- [A team on a CodeBuild fleet whose agents run on the hosts that run its
  queue, signing with `systems = []` as the old advice said, has its
  agents' `sluice exec` refused.] → The refusal names the signer and says
  to sign as one that names the host's system; a command after `--` still
  runs. No policy of the family names `systems` on a signer, so no host
  of the family is refused.
- [Once those hosts sign for their system, the lead gives them runs
  before the pool.] → That is
  `a-pool-gets-a-run-only-when-no-live-host-has-room@fb8c3fdc5c74`; the
  guide says so beside the setup.
- [exec reads the policy from this host's copy of the branch, which may
  be older than the gate's.] → The same copy decides the rest of exec's
  plan; the gate reads its own revision, as it always has.
