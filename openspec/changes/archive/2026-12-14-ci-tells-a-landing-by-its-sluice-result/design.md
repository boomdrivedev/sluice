## Context

sluice's CI tests a tree once. sluice's gate judges each landing before
it moves main, so a push to main that a landing made goes straight to
its release, and a push no landing made is built and tested whole
first. The `landing` job tells the two apart from the head commit's
message, `github.event.head_commit.message`, as `git interpret-trailers
--parse` reads its trailers.

Every landing commit of sluice's carries `Sluice-Submission`,
`Sluice-From` and `Sluice-Result`
(`a-landing-writes-one-commit-per-entry-naming-its-work-and-its-verdict`).
A landing through the queue also carries `Sluice-Tested`, the
combination its checks ran on (`a-landing-commit-holds-the-tested-tree`).
A landing beside the queue never does: its work was in no tested
combination, and its `Sluice-Result` opens `passed (0 run, 0 replayed)
beside the queue` and names the verdict that covers the revision it
landed on (`a-landing-beside-names-its-own-verdict-passed-with-nothing-run`).

The family. crew's release job and Boomdrive's publish job read
`Sluice-Tested` too, to decide whether to publish, and skipped crew's
#81, a landing beside. boomdrive-design's ruling, 2026-12-15: no tool
or job adds a trailer, no job parses "covered by", and whether a head
landed is timber's to judge, through its sluice landing seam, which
reads `refs/sluice/state/<branch>` on the remote. Those publish jobs
move to timber-action's push mode. sluice's CI asks another question:
whether to test a push that no landing made. This design answers it
alone, and no sibling job asks it.

## Goals / Non-Goals

**Goals:**

- CI tests no landing again, through the queue or beside it.
- CI tests whole each push that no landing made.
- `root:release` holds the workflow to both, on three heads.

**Non-Goals:**

- Publishing a landing, which is timber's.
- A change to what sluice writes on a landing.

## Decisions

1. **A landing is told by its `Sluice-Result`.** The `landing` job's
   output `result` is the words of the head's first `Sluice-Result`
   trailer, as `git interpret-trailers --parse` reads the trailers, and
   empty where it has none. sluice writes that line on every landing,
   so it is sluice's own word that a landing made the commit, read from
   the commit itself. The step reads only whether the line is there and
   its first line's words, and parses nothing in them, so it never reads
   "covered by". `sed` prints the first and stops, so two such lines
   give one output line, never a line that `GITHUB_OUTPUT` refuses.
2. **No job reads `Sluice-Tested`.** No job needs the tested tree: the
   release is built from the pushed commit. So the workflow names
   `Sluice-Tested` only in a comment, to say why it is not read.
3. **The output is `result`, not `tested`.** The test jobs run where
   `needs.landing.outputs.result == ''`, and `binaries` goes on without
   them where it is not empty. A job that tests on a condition with
   `||` could run for a landing too, so `root:release` refuses one.
4. **The check runs the step itself.** `check-release.sh` takes the
   lines of the `landing` job's `run: |` and runs them with `bash -e`,
   as the runner runs a step whose shell is not named, with `MESSAGE`
   and `GITHUB_OUTPUT` set as the runner sets them. It runs in a
   scratch folder that is no repository, with the fence of
   `tests/git-fence.sh` as git's global configuration and no system
   configuration, so no trailer setting of the host's or the user's
   changes what git reads. Its three heads are a landing through the
   queue as sluice writes it, crew's #81 beside the queue in sluice's
   words, with no `Sluice-Tested`, and a push made by hand with a
   trailer of its own.

## Alternatives considered

- **Keep `Sluice-Tested`.** It names a tested tree, not a landing, and a
  landing beside has none by rule; it is the cause of this fault.
- **A new trailer that marks a landing.** The ruling rules it out, and
  `Sluice-Result` already says it.
- **Parse "covered by" to read a landing beside's covering verdict.**
  The ruling rules it out, and CI needs no verdict's words: sluice's
  gate judged the landing.
- **Ask timber whether the head landed, or read sluice's log at
  `refs/sluice/state/main`.** That is timber's question, for a publish.
  CI's test-or-not choice needs only sluice's word on the commit, and a
  read of the remote's state ref would add a fetch to every run.

## Risks / Trade-offs

- **A push made by hand that writes a `Sluice-Result` trailer goes
  untested.** main moves only through sluice, and a hand push could
  have written `Sluice-Tested` before as well; the trade is as it was.
- **The check runs the step on the host's `git` and `sed`, not the
  runner's.** `git interpret-trailers --parse` and `sed`'s `{s///p;q;}`
  read alike in GNU's and BSD's tools, and `root:release` is of
  `#check-fast`, which CI's `fast` job runs on Linux and a session runs
  on its macOS host.
