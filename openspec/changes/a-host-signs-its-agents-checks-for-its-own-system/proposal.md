## Why

A pass counts at a gate only when its signer may claim the run's system
(`a-signer-with-no-systems-claims-no-run@6c05029bd8c1`). An agent's
`sluice exec <branch>` on a host that signs as a signer the gate trusts
but that may not claim the host's system records passes the gate counts
for nothing, so the gate's run, or a pool, runs those checks again. The
accepted invariant
`a-host-where-agents-run-checks-signs-for-its-own-system@17a997c1608a`
says such a host breaks the rule. Today sluice runs those checks and says
nothing, and its pool advice, in `sluice init codebuild`, `sluice pool
check`, the site and the setup skill, tells every host that runs a
branch's queue to sign as a signer with `systems = []`, the agents' hosts
among them.

## What Changes

- `sluice exec <branch>`, running the branch's checks, refuses before
  anything runs or is recorded where the branch's records are on its
  remote, its policy at the revision exec read trusts the signer this host
  signs as, and that signer may not claim this host's system: its
  `systems` is empty, or names systems and not the one the policy names
  for this host. The refusal names the signer, what it may claim and this
  host's system, says the gate would count none of the passes, and says
  what to change. It exits as every refusal of exec does.
- A command after `--` is never refused for it, since it records nothing.
  A run taken over at a hand-over is not looked at again.
- `sluice pool check <branch>`'s advice where no host can run a branch's
  queue, and `sluice init codebuild --stack`'s line once the pool is
  appended, say the hosts' signer names their system where agents run
  their checks on them, and is `systems = []` only where the hosts run the
  queue alone.
- The site's pools guide, executors-and-systems guide and configuration
  reference, and the plugin's setup skill, say the same, and the site's
  commands reference and the plugin's exec reference name the refusal.
- The decision to refuse, rather than to run and warn, is proposed to Boom
  as a claim.

Out of scope:

- A host whose signer the branch does not trust, or whose key its policy
  does not list. Its passes count for nothing too, but by
  `a-run-counts-only-through-a-signer-the-gate-trusts@40b9459a228e` and
  `a-run-is-taken-only-by-its-system-and-a-listed-key@0ca4ea25ad0c`, which
  the gate already holds to; exec telling of them waits on a later change
  that reads the host's trust and key for a session's run.
- A host with no `[signing]` on a branch whose records are on its remote.
  It records nothing and says so, as `run-signing` already has it.
- A branch whose records are in the host's own files. Its results count
  unsigned, so no signer's systems apply.
- The host process at its start. It cannot know whether agents will run
  checks on it, and a host that only runs the queue keeps `systems = []`.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `run-signing`: a new requirement, that `sluice exec` refuses an agent's
  run of the checks on a host whose trusted signer may not claim the
  host's system, with what it says and what it never refuses. The
  requirement `A claim counts only when its signer may make it`, at 687
  characters past the 500 a requirement holds, keeps its claims of
  confinement and of the systems a signer may claim with every scenario,
  and its rule on the system every host reads a signed result on becomes
  a requirement of its own in the same words.
- `codebuild-pool`: `sluice pool check`'s advice for a branch whose queue
  no host can run, and what `sluice init codebuild --stack` prints once it
  appends the pool, name the hosts' system for a signer of hosts where
  agents run their checks.

## Impact

- `crates/sluice-core/src/session.rs`: a method beside `session_unmet`
  that reads, from the plan's rules and this host's signer and system,
  whether the gate would count none of the session's passes, and what to
  say.
- `crates/sluice/src/exec.rs`: the refusal, for a run of the checks, after
  the engine's.
- `crates/sluice/src/pool.rs` and `crates/sluice/src/init.rs`: the advice
  lines.
- Tests: `crates/sluice-core/src/session.rs`, `crates/sluice/tests/exec.rs`
  and `crates/sluice/tests/cli.rs`.
- Site: `site/src/content/docs/guides/pools.md`,
  `site/src/content/docs/guides/executors-and-systems.md`,
  `site/src/content/docs/reference/configuration.md` and
  `site/src/content/docs/reference/commands.md`.
- Plugins: `plugins/sluice/skills/setting-up-sluice/SKILL.md` and
  `plugins/sluice/skills/using-sluice/references/exec.md`.
- The family's policies name `[signers.sessions]` with no `systems`, which
  may claim every system, so no host of the family is refused. A team on a
  CodeBuild fleet whose agents run on the hosts that run its queue is
  refused until it gives those hosts a signer that names their system; the
  pool then takes only the runs no such host has room for
  (`a-pool-gets-a-run-only-when-no-live-host-has-room@fb8c3fdc5c74`).
