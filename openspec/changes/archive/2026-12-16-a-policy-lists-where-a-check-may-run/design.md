# Design

## Context

See proposal.md for why. The claims this change builds are
`a-policy-lists-where-a-check-may-run@45e88444965b` and the place
clauses of `a-pool-gets-a-run-only-when-no-live-host-has-room@1ae7e9f4251b`.
It also rests on `a-pass-on-one-system-never-stands-for-another@d3e870c68add`
(runs per system), `a-claim-counts-only-when-its-signer-may-make-it@e1caead038ec`
and `a-run-is-taken-only-by-its-system-and-a-listed-key@0ca4ea25ad0c`
(who may claim), and `a-pull-requests-head-run-counts-by-its-key@4d3bfb2a77fd`.

Where the code stands:

- `Policy::parse` (`crates/sluice-core/src/policy.rs`) reads a
  `FileForm` that refuses unknown tables. `[costs]` is read by hand, so
  each refusal names `[costs]` and the check, and copied into every
  branch's `Rules`. `names(key, check)` is "the one matcher of a key to a
  check": the same task or tag, or a `*` pattern of a task. `[pools]` keep
  the order written.
- `open_runs` (`step.rs`) opens one `SystemRun` per system that some
  required check needs (`Rules::systems_of`); checks needing no system
  ride in this host's system's run, else the first, else in one run of
  any system. A run's checks are recorded on it, `given_checks` reading
  an empty list as every required check.
- A host claims through `may_claim` (`runs_system` and `counts_here`).
  `takeable` says whether any live executor may take a run: this host, a
  pool whose runner and signer fit, or a live host of the system.
  `launch_on_pools` counts this host's own room, then each live host's
  room from its sign of life, and else takes the first pool in the
  policy's order with a runner of the run's system and a trusted signer;
  `could` (some live host may take it) decides whether the run waits the
  pool's usual start.
- `SessionPlan` (`session.rs`) holds a worktree's run to the gate:
  `session_request` and `cost_of` read `rules.require` whole. `sluice
  exec` (`crates/sluice/src/exec.rs`) prints an opening line and, with
  `--json`, a document.
- `start_head` (`step.rs`) runs a pull request's head with every
  required check. `sluice job run --head` calls it; `job.rs` finds the
  branch's one pool on GitHub (`pool_on_github`) for `sluice job setup`.

Constraint: a policy file read by this code before this change reads the
same after it. sluice's own `.config/sluice.toml`, which names
`pool-macos-arm64` beside `macos-arm64`, reads unchanged as data, as
`policy::tests::sluices_own_policy_reads` shows, and opens the same runs.

## Goals / Non-Goals

**Goals:**

- `[place]` read and refused as the specs say, and honoured by every
  run sluice starts: a host's claim, the lead's pool, a worktree's run
  and a pull request's head run.
- No change to records, signs of life or events.

**Non-Goals:**

- A refusal of two system names of one operating system and
  architecture.
- Showing a run's places in `sluice status` or `sluice overview`.
- Any change to `sluice init actions` or `sluice init codebuild`: a
  pool's runners stay one per system the policy names, and neither
  writes `[place]`.

## Decisions

### 1. `[place]` is read beside `[costs]`, by the same matcher

`FileForm` gains `place: BTreeMap<String, toml::Value>`, read by hand
after `[pools]` so a name can be checked against them. Each value is a
list of strings, read into `CheckPlace { Hosts, Pool(String) }`.
`CheckPlace`, not `Place`, since `Place` is already a run's checkout in
`sluice-seams`. The table is policy-wide, as `[costs]` is, and copied
into each branch's `Rules` as `place`, so every reader of the gate has
it. Keys match a check through `names`, so a `[place]` key and a
`[costs]` key mean the same thing by the same text.

Refused, naming `[place]` and the key: a value that is not a list of
strings, an empty list, a name that is neither `"hosts"` nor a pool of
the policy (the message lists the pools), a name twice, an empty key,
and `"hosts"` in a policy that names `[pools.hosts]`.

- Not taken: `[place]` under each `[branches]` table, as `systems_for`
  is. The claim gives one table for the policy, and where a check may
  run is the machine's question, not the branch's.
- Not taken: refusing `[pools.hosts]` outright. A policy that names such
  a pool and no `[place]` reads today; only a `[place]` that names
  `"hosts"` beside it is ambiguous.

### 2. Several keys: a check runs only where every one lets it

`Rules::places_of(check)` is `None` where no key names the check, else
the places common to every key that does. `Rules::run_places(checks)`
does the same over a run's checks, so a run may run only where each of
its checks may. Where a branch requires a check whose keys leave nothing
in common, the policy is refused, naming the branch, the check and the
keys: such a check could never run, and every combination of the branch
would end with no outcome.

- Not taken: the most specific key wins. Which of `cli:*` and
  `cli:dist-*` is more specific is plain to a reader, but `#tag` against
  a task is not, and the claim's "a run runs only where every one of its
  checks may run" already reads lists as limits that add up.
- Not taken: the order of a list as a preference. The claim orders hosts
  before pools and pools by the policy; a list's order deciding too
  would give two orders.

### 3. Runs are formed per place list, then per system

`open_runs` first groups the required checks by `places_of`, the checks
no key names forming a group of their own, then applies today's grouping
by system within each group. A run's checks therefore share one list,
and a host's checks never ride in a pool's run, nor the reverse. A
policy with no `[place]` has one group and opens exactly the runs it
opens today. The groups go in a fixed order, the unplaced group first
and the rest by their lists, so a combination's runs are numbered the
same on every host.

A run's places are not recorded on the run: they are read from its
checks and the policy at its combination's base, which is where its gate
is read (`a-branchs-gate-is-read-from-its-current-revision@69972742d595`).
No record changes shape.

- Not taken: unplaced checks riding in a placed run of their system.
  It opens fewer runs, but pulls `#check-static` into a pool's run, the
  opposite of "on a host first".

### 4. Hosts, pools and the lead

- `may_claim` adds that every check of the run may run on hosts. That
  one test covers this host's claim, `claimable`, `takeable`'s own
  branch, and `note_declined`, so a host never says it declined a run it
  was never allowed.
- `takeable` counts live hosts only where the run may run on hosts, and
  pools only where the run may run in them.
- `launch_on_pools` counts this host's room and each live host's room
  only where the run may run on hosts, so `could` stays false for a run
  kept to pools, and it goes to its pool at once. The pool is the first
  in the policy's order with a runner of the run's system, a trusted
  signer, and in the run's places.
- The pool's job takes what the lead claimed for it; it checks no place.

### 5. A worktree's run and a pull request's head run

`SessionPlan` gains the gate's checks that may run on hosts and the
checks it leaves out, each with its places. `session_request` and
`cost_of` read the first; `sluice exec` prints `left out: <check> runs
only in <places>` before it runs, and gives `left_out` in `--json`.

This departs from `work-with-no-gate-run-at-its-head-runs-the-gate-before-the-queue@aa86db30e204`
and `a-branchs-gate-is-its-policys@7356e93803fa`, which say work runs
"the gate's checks in the worktree". A worktree is on a host, and
`a-policy-lists-where-a-check-may-run@45e88444965b` says a check runs only
in a place its list names, which a check kept to pools never names. The
change proposes a new version of each, saying the worktree runs the
gate's checks that may run on hosts.

`start_head` takes the name of the pool the head runs in, and holds only
the required checks that may run in it. `sluice job run --head` passes
the pool `pool_on_github` finds, as `sluice job setup` does.

- Not taken: running every gate check in the worktree and recording
  nothing for a check kept to pools. The host's cores would still go to
  the release build the policy keeps off it.

## Risks / Trade-offs

- [A check kept to pools waits while every pool is down, though a host
  of its system has room] → as the claim says it does; the run ends with
  no outcome at the branch's `timeout`, and nobody is blamed.
- [A key matches no task under a tag, so `"cli:lint" = ["github"]` does
  nothing for a branch that requires `#check-static`] → the same reading
  as `[costs]`, and the site's `[place]` section says so, with the fix:
  require the task by name, or place the tag.
- [More runs per combination where checks of one system have different
  places] → only where `[place]` asks for it; each run holds its own
  checkout, which is the point of keeping the checks apart.
- [A policy with `[place]` is refused by a sluice older than this
  change, as any table it does not know is] → as
  `a-policy-names-its-format-and-every-released-format-stays-readable@5e3ae9599a1f`
  allows, and that refusal names the table.
