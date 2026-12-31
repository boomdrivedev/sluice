# peer-lead Specification

## Purpose
Lets any host running sluice advance a branch with a remote,
one at a time, and lets another take over when it stops or goes
quiet, so a submission reaches its outcome with no host of its submitter
running (72 to 74, 111).

## Requirements

### Requirement: The lease and the sign-of-life bound are the host's settings
The lease and the bound on a host's sign of life SHALL be set in the
host's config under `[peers]`, as `lease` and `alive`, one value each for
every branch the host serves. A branch's policy SHALL NOT set either,
and SHALL bound only how long a combination's checks may run (66, 74).

#### Scenario: A policy that sets the lease
- **WHEN** `.config/sluice.toml` has `lease = "1m"` under `[branches.main]`
- **THEN** the policy is refused, and the message names `lease` and the host's `[peers]` table

#### Scenario: Defaults
- **WHEN** the host's config has no `[peers]` table
- **THEN** the lease is five minutes and the sign-of-life bound is two minutes

### Requirement: A landing lands once whoever lands it

A landing started by one lead and found by the next SHALL be settled by
reading the branch on the remote: recorded landed if the remote holds
the landing commit, formed again otherwise. A submission SHALL be landed
at most once whichever host's push the remote accepts (S17).

#### Scenario: A takeover mid-landing

- **WHEN** host A recorded that it lands a submission, went quiet, and
  host B took `main`
- **THEN** the submission lands exactly once, by whichever push the
  remote accepts, and both hosts read it landed

### Requirement: A submission goes on without its submitter's host

A submission to a branch with signers and a remote SHALL be an event of
the drive's store, its head pushed where remote-heads-and-combinations
says, then wake the host that leads the branch. Once its head is on the
remote or held by the lead, it SHALL reach its outcome with no host of
its submitter running, whenever a host that may lead the branch is
(111).

#### Scenario: Submit and close the laptop

- **WHEN** a session on a host that `main` does not accept as its lead
  submits to `main`, and its host is switched off straight after
- **THEN** another host advances `main`, the submission lands, and its
  session reads it landed when its host returns

#### Scenario: The lead's own submission waits for its host

- **WHEN** host A leads `main`, a session on A submits `#4` to `main`,
  and A is switched off before a run of a combination holding `#4` opens
  to another host or a pool
- **THEN** host B takes `main` after the lease, `#4` waits for its head
  from A, and once A starts again and pushes it, B tests `#4` and lands
  it

#### Scenario: A waiting submit runs rounds

- **WHEN** a session runs `sluice submit main` and waits, and no other
  host is leading `main`
- **THEN** the waiting submit takes `main` and runs rounds while its
  host is up, as any lead does

### Requirement: A lost wake loses nothing

A wake that never arrives SHALL only delay a submission: the branch's
records in the drive's store and the refs on its remote SHALL hold
everything that the next host needs to advance the branch (59).

#### Scenario: The wake is lost

- **WHEN** a submission's wake reaches no host
- **THEN** the submission stays queued in `main`'s records, and the next
  `sluice run` or waiting `sluice submit` that reads `main` advances it

### Requirement: A host whose signature the branch does not accept leads none of its rounds

On a branch with a remote whose policy at its revision names signers, a
host SHALL take or keep the lead only where that policy names the signer
it signs as among those the gate trusts and lists the key it signs with.
Any other host SHALL never write itself as the lead, SHALL take none of
the branch's pull requests in and claim none of its runs, and SHALL
submit and leave the queue to a host the branch accepts (137; record
0093 as amended 2026-11-08; 58, 72).

#### Scenario: A session host submits to a bolt held on origin

- **WHEN** `bolt/x` is on `origin`, its policy trusts only `box`, host S
  signs as no one, and S submits to `bolt/x` while no host leads it
- **THEN** S makes its submission and does not take the lead, and a host
  signing as `box` with its key listed takes the lead at its next round
  and tests the submission

#### Scenario: A host with an unlisted key

- **WHEN** host K signs as `box` with a key `bolt/x`'s policy does not
  list, and `bolt/x`'s lead has been quiet for longer than the lease
- **THEN** K does not take `bolt/x`, and takes none of its pull requests
  in

### Requirement: A step on a host that does not run a branch's queue says another host runs it

A `sluice step` of a branch with signers and a remote, while another
host runs its queue and that host's lease has not passed on this host,
SHALL say `elsewhere`: as its line, `<branch>: elsewhere: another host
runs the branch's queue, and its lease has not passed`, and as the
document's `outcome` under `--json`. Nothing the step prints SHALL say
`led` (72, 73, 75; core.26).

#### Scenario: Host B steps a branch whose queue host A runs

- **WHEN** host A leads `main`, which is on `origin`, and is connected,
  and host B runs `sluice step main`, then
  `sluice step main --json`
- **THEN** B prints `main: elsewhere: another host runs the branch's
  queue, and its lease has not passed`, the document's `outcome` is
  `elsewhere`, and neither says `led`
  (`step_on_a_host_that_does_not_run_the_queue_says_elsewhere` in
  `crates/sluice/tests/in_process/cli.rs`)

### Requirement: A step names no other host where nobody leads

Where nobody leads a branch and its policy does not trust this host's
signer, a step SHALL say `untrusted` in place of `elsewhere`, with the
words of signer-trust's "A computer that nobody trusts says so", under
`--json` also as the document's `untrusted`.

#### Scenario: No lead and an untrusted signer

- **WHEN** nobody leads `main`, which trusts only `box`, and a host that
  signs as `new` runs `sluice step main`
- **THEN** the line starts `main: untrusted: ` and names no other host

### Requirement: No setting names how a queue runs

No key of a host's settings or of a branch's policy SHALL choose how a
branch's queue runs, which host leads it or where it executes. Each
SHALL be refused as a key sluice does not know (137).

#### Scenario: A host's settings name a lead

- **WHEN** `~/.config/sluice/config.toml` has `[peers] lead = true`
- **THEN** sluice refuses the settings naming `lead`

#### Scenario: A policy names how a branch runs

- **WHEN** `.config/sluice.toml` has `[branches.main] runs = "daemon"`
- **THEN** the policy is refused naming `runs`
