# Design

## Context

See proposal.md for why. The change builds the parts of these claims that
need no ledger and no provider:
`a-policy-lists-where-a-check-may-run@840893b4924b`, `pool@421ba7729b30`,
`a-pools-type-decides-its-signers-type@86d32ddbc38a`,
`a-pool-gets-a-run-only-when-no-live-host-has-room@2ae0b07cff0f`,
`a-run-is-taken-only-by-its-system-and-a-listed-key@56bd1a310bb0` and
`a-run-counts-only-through-a-signer-the-gate-trusts@0c24660ec0e1`.

Where the code stands:

- `Policy::parse` (`crates/sluice-core/src/policy.rs`) reads `[place]`
  after `[pools]` into `CheckPlace { Hosts, Pool(name) }` lists, copied
  into each branch's `Rules`. `FileForm` refuses a table it does not
  know. `Rules::places_of(check)` intersects the lists of every key that
  names a check; `may_run_on_hosts` and `may_run_in_pool` read it.
- Every pool has `runners`, and `POOL_SIGNERS` pairs a pool's kind with
  its signer's. `Rules::claims` holds each trusted signer's claims.
- In `step.rs`, `may_claim` decides this host's claim, `launch_on_pools`
  counts this host's room and each live host's by its sign of life,
  which names its signer, and `takeable` says whether anyone live may
  take a run. All three ask `may_run_on_hosts`, which knows no host from
  another. `open_runs` already divides a combination's runs by their
  checks' places, so a check kept to a pool never shares a run with one
  that is not.
- What counts is decided in two places by `Rules::trusts_signed`:
  `verdict::read` at a run's end and for a worktree's replays, and
  `unsigned_checks` at the landing. Neither reads a check's places.
- `SessionPlan::elsewhere` (`session.rs`) leaves out of a worktree's run
  each check whose places lack `Hosts`.
- A submit wakes `policy.pools.first()` (`ops.rs`).

## Goals / Non-Goals

**Goals:**

- One answer to "may this signer run this check", asked by the claim,
  the lead's count, a worktree's run and the gate.
- A policy with no pool of hosts, and one that writes `[place]`, runs as
  before.

**Non-Goals:**

- A new field in a record, a sign of life or an event.
- A run's places in `sluice status` or `sluice overview`.
- A refusal of a policy that keeps a check to a pool its branch does not
  trust. A pool on GitHub is not refused so today; `sluice pool check`
  names it.

## Decisions

### 1. A pool of hosts is a kind of pool, `hosts = {}`

`[pools.<name>]` takes the kind `hosts`, whose value is an empty table,
as the claim writes it. `POOL_SIGNERS` gains `("hosts", "ssh")`. The pool
names no `runners`, so `Pool::runners` is empty for it, and no `setup`;
each is refused, as is any key in `hosts`. `Pool::starts_jobs()` is false
for this kind alone, and each reader that starts, wakes or asks a job
service passes over a pool for which it is false: `launch_on_pools`,
`takeable`'s pools and the wake of a submit, which takes the first pool
that starts jobs.

Its machines are told by their signer. A host signs as one signer, its
sign of life names it, and each record's signature proves it, so nothing
new is written or read to know a machine of the pool.

- Not taken: machines listed by host name in the pool. A name is what a
  host says of itself; only its signature is proven, and `pool`'s claim
  breaks on a list of hosts written out by name.
- Not taken: `runners` with an empty table. A key that must be empty
  tells a reader nothing.

### 2. One question: do a check's places admit a signer

`Rules` gains, beside `claims`, what each signer of the policy stands
for: an `ssh` signer `Hosts` and each pool of hosts that names it, any
other signer the pools that name it. Whether the branch trusts a signer
is asked beside it, as it is today. A host whose signer the policy does
not name stands for `Hosts` alone. From it:

- `Rules::admits(places, signer)`: true where `places` is `None`, else
  where the signer stands for one of them.
- `Rules::may_run_on(checks, signer)`: whether every check of a run may
  run on a host that signs as `signer`. It takes the place of
  `may_run_on_hosts` in `may_claim`, in `launch_on_pools` for this host
  and for each host's sign of life, and in `takeable`. With no signer it
  is true where the places are `None` or hold `Hosts`, so a branch in a
  host's own files runs as it does today, and a check kept to a pool of
  hosts there runs nowhere, as one kept to a pool on GitHub does.

`may_run_in_pool` stays for the pools that start jobs.

- Not taken: a check of the lead alone. The claim binds every host, and
  a host claims for itself.

### 3. `"hosts"` holds each pool of hosts

The claim says `"hosts"` is every host whose signer the branch trusts, so
a pool's machine is among them. `places_of` therefore reads a list with
`"hosts"` as holding every pool of hosts of the policy too, before it
intersects. `"cli:*" = ["hosts"]` with `"cli:test" = ["studio"]` leaves
`studio`, where a comparison by name would leave nothing and refuse the
policy. The lists stay as written on `Policy`, so a refusal shows what
the file says.

### 4. The gate counts a result only from a signer its check admits

`verdict::read` and `unsigned_checks` ask `admits` beside
`trusts_signed`. A result names a task, and a run is given checks that
may be tags, so the places of a task are read in one function from the
checks the run holds: the task's own where it is one of them, else the
places common to all of them. A combination's run holds checks of one set
of places, so for it the two are the same. A worktree's run may hold
checks of several; a task it reached through a tag then counts only under
a signer that every check it holds admits, which can run a check again
and never counts one wrongly. `read` takes the held checks as an argument
of its own, since a worktree's reading passes an empty `given`.

A follow-up run holds the tasks its first run left undecided, by their
own names, so a task of a tag kept to a pool would lose the tag's places
there. A follow-up's places are therefore read from its own checks only
where the run it first follows was given each of them, else from that
run's checks. The claim, the lead's count, a run's end and the landing all
read them so.

A pass by a signer not admitted is missing, as one by an unlisted key is:
the run ends with no outcome for it and its follow-up is open to the
hosts that may take it. A replay that only such a pass bears out is
unproven and runs again. `why_unproven` gains `no result of its key is
signed by a signer its [runs_on] admits`, after the reason for a signer
the branch does not count and before the reason for limits. At a landing,
the why names the signer and `[runs_on]`.

- Not taken: only refusing the claim. A record is written by its host, so
  a host with another sluice could still sign one; the gate is what
  decides (`a-policy-lists-where-a-check-may-run`, its fifth point).

### 5. A worktree's run asks for its own host

`SessionPlan` carries the signer this host signs as, and `elsewhere`
leaves out a check whose places do not admit it, with its places. On a
machine of the pool the check is held; on any other host it is named
`runs only in studio`. With no signer, it reads as design 2 has it. The
words and `--json` of `sluice exec` keep their form.

### 6. `[place]` is read as `[runs_on]`, with a warning

A gate is read from its branch's own revision, so refusing `[place]`
would stop every landing of eleven repositories before any could change
its file. `FileForm` takes both tables. Where only `[place]` is written
it is read as `[runs_on]` and `Policy::warnings` gains `[place] is named
[runs_on]; rename the table`, as the table's old word `required` is read
(branch-gate, "A table that writes required is read as require"). Both
are refused. The parser is given the name the file wrote, so a refusal
names the table a reader will find. `Policy` and `Rules` hold one field,
`runs_on`; nothing past the parser knows the old name.

This repository's `.config/sluice.toml` keeps `[place]`: the host that
gates it runs a released sluice that refuses `[runs_on]`, and its pool's
jobs install a fix build that does too.

- Not taken: merging the two tables where both are written. A reader
  could not tell which entry holds.

### 7. What stays in this change

How the old name is read, how `"hosts"` meets a pool of hosts and how a
task under a tag is admitted are this change's own, and stay here. The
rules that guide other work are the accepted claims above, so nothing is
proposed to Boom.

## Risks / Trade-offs

- [Every machine of the pool is down, and its checks wait though another
  host has room] → The claim accepts it. The run ends at the branch's
  `timeout`, saying no host that may take it was live, and blames nobody.
- [A landing keeps a check to a pool while a combination behind it has
  already passed that check on another host] → That combination's landing
  reads the pass as not borne out and blames its newest submission once,
  with why, as a landing that drops a signer from `trust` does
  (`a-pass-no-signed-result-bears-out-blames-its-entry-once-with-why@243197fb1de2`).
  Submitted again, it runs on the pool. The site says to land such a
  change with nothing queued behind it.
- [A repository renames its table before its hosts run this release, and
  its whole policy is refused] → The warning is all this change asks. The
  site says to rename only once every host, and any fix build a pool's
  jobs install, runs a sluice that reads `[runs_on]`.
- [A pool's signer shared with hosts outside the pool, as
  `signer = "sessions"`] → Those hosts are the pool's machines, by its
  definition. The site says to give a pool a signer of its own.

## Migration Plan

No record changes, so nothing is migrated, and an older sluice reads what
this one writes. Going back is installing the older release, which
refuses a policy that by then names a pool of hosts or `[runs_on]`.
