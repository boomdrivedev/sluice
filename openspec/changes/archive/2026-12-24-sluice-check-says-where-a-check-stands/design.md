# Design

## Context

See proposal.md for why and for the form, and `specs/` for what. What shapes the
approach, in the code as it stands:

- **The read half exists.** `Sluice::answer` in `crates/sluice-core/src/asked.rs`
  says where the checks of an `Asked` stand and asks for none. `Request::Checks`,
  the step of `sluice check --wait`, uses it.
- **What comes before it is no read.** `read_ask` fetches the branch, asks the
  remote for a tag, and asks the runner which tasks each name has.
- **`answer` itself has one write.** `unled` notes this host's observation of the
  lead's sign of life (`observe_beat`) in a file of the host's.
- **`Sluice::holding()`** marks a sluice that reads each branch as the host holds
  it, and `dispatch` runs each one-shot read under it.
- **`CheckAsk` is read with defaults for what it lacks**, and a `sluice host`
  that does not know a new field of it would ignore the field.

## Goals / Non-Goals

**Goals:** one computation of where a check stands, for an ask and for a status;
the path of a status is that of `sluice status`, so the guards of a read hold for
it with no second copy.

**Non-Goals:** a way to follow a check with no ask; any change to what an ask,
its wait or a round does.

## Decisions

**1. A status is a request of its own.** `Request::CheckStatus` holds `folder`,
`caller`, `branch`, `revision`, `checks` and `json`, and is a read in
`host_process/reads.rs`. `read_request` in `asks.rs` builds it, so `asked_read`
sends it: only to a host that answers, with the words and exit `3` where none
does. `cli_of` turns it back into the command, and `dispatch` runs it among the
one-shot reads, under `holding()`, with the reading the host keeps. The hook's
`asked` in `protection.rs` lists it with the reads. A host that does not know the
request answers with an error, as for any read it does not know.

*Not taken:* a `status` field in `CheckAsk`, as `SubmitAsk` has. A host that does
not know the field would ask for the checks, which starts them.

**2. The revision is read on the host.** `read_ask`'s first part, from the branch
to the commit it holds, becomes one function that `read_ask` and the status both
call. Under `holding()` it reads the branch by `held` and the commit by a new
method of the branch seam, `named_here`: as `named`, with a tag read from the
host's own `refs/tags/`. `PushedRefs` gives it by `LocalRefs::named_by`, with the
host's tag in place of the fetch. The method has no default, so no implementation
fetches by omission.

A tag that the host lacks is refused, exit `2`, with words of its own: a status
asks no remote, so name the commit. Where the host's tag is older than the
remote's, the answer names the commit it read, as every answer does. A tool that
knows the commit gives it.

`Refused::of` writes the commands that would answer. For a status each ends in
`--status`, so that following one asks for nothing.

**3. The tasks of a name, with no runner.** For each name, once, in the order
given:

- the revision's entry in `asked` holds a check of that name: its `tasks`;
- else the name begins with `#`: none are known, and the check is `not_asked` on
  each system the policy asks it on, with nothing else read;
- else the name is a task: itself.

The second case returns before `standing`, since `chain_of` finds that any chain
holds all of no tasks. The passes of single tasks are not read as a tag's where
the tag's tasks are not known: a guess that lacks one would say passed.

An entry is kept for the last 20 asks that ended. A tag whose entry is gone reads
as not asked, and its tasks, named one by one, still read from their signed
results.

**4. `Stands::NotAsked`.** Only a status gives it. It takes the place of the arm of
`run_answer` where a check has no result that counts, no run that holds it and no
ask that waits for a round. An ask keeps that arm's words, "ask for it again", so
its document keeps its four states. `CheckAnswer::of` looks for `Failed`,
`Running`, `Waiting`, then `NotAsked`, else `Passed`. In words it is `not asked`,
and it has no `why`.

An ask that no round has taken up is found by the check's name today. A status of
a task also finds a wanted ask whose `tasks` hold it, on a system that ask is for,
so a task does not read as not asked while its tag waits. Once a round opened the
run, `chain_of` finds it by its tasks already.

**5. No note of the lead's sign of life.** Under `holding()`, `unled` compares the
lead's marker with this host's last observation and notes nothing. With none, or
with one of another marker, the lead is taken as alive, as on a first look today.
An ask and a wait's step note it as they do now.

**6. The example is a fixture.** `crates/sluice/tests/docs/check/not_asked.json` is
the document in proposal.md. The command's test compares its output with it, and
`plugin_docs` compares the site's page, as for the four there.

## Risks / Trade-offs

- [A mistyped name reads as not asked] → only the runner knows, and asking it can
  take minutes. The site says so, and `sluice check` refuses the name.
- [The answer is as old as the host's last ask of the remote] → so is every
  read's. `sluice refresh` brings the copy up, and the site names it.
- [A lead that stopped is not said by a status on a host that never observed it] →
  the check still reads as waiting, with the next reason that holds. A read that
  noted the observation would write.
- [A run that ended by the time limit or with no result leaves no signed record] →
  it reads as failed while its entry is kept, and as not asked after.

## Migration Plan

Nothing changes until someone gives `--status`. No record changes, so an older
sluice reads every branch as before.
