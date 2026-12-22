# Design

## Context

See proposal.md for why, and for the form of a signed run, which is
fixed there. The claims it rests on:
`a-run-ends-with-the-push-of-its-cache-entries@ee8b1cb91132`, points 1,
2, 3 and 4,
`a-pass-names-the-digest-of-each-file-its-check-made@57ec1c98b5a8` and
`a-run-record-is-an-in-toto-statement-in-a-dsse-envelope@1b7ced394205`.

Where the code stands:

- `Statement::of(Run)` (`crates/sluice/src/signing/statement.rs`) makes
  the subjects from the results, and `Statement::checked` refuses a
  statement whose subjects are any others. serde passes over a member of
  the predicate that it does not know, so today only the subjects of the
  new form make it refused.
- Every reader goes through `checked`: `verify` in
  `profiles/remote_refs.rs`, for an SSH, a keyless and a KMS signer, and
  `bundled_run` in `job.rs`, for `sluice job record`.
- `verify` turns each `RunResult` into a `ResultLine`, and a gate, a
  replay, a landing and `sluice` commands read only those lines.
- Two places make a signer's `Run`: `statements` in `remote_refs.rs` for
  a host, and `kept` with `statement_of` in `job.rs` for a pool.
- `FileForm` in `crates/sluice-core/src/policy.rs` refuses a table that
  it does not know, and `[quarantine]` and `[costs]` are read by hand so
  a refusal names the table and the key. `Policy::guarding` passes over
  every table but `[branches]` and `[signers]`.

## Goals / Non-Goals

**Goals:**

- The predicate alone gives the subjects, as it does today, so neither
  can say what the other does not.
- One reader of the form, so every kind of signer is held to it alike.

**Non-Goals:**

- A file, a digest or the push in a `ResultLine`, the state, an event or
  a command's output. Nothing reads one yet.
- A warning for a policy whose push this version does not run. The
  reference says it, and no repository writes the line before the later
  change.

## Decisions

1. **The predicate says the files, and the subjects repeat them.**
   `RunResult` gains `files: BTreeMap<String, String>`, a name to a
   SHA-256, left out where empty, after `replayed`. `Run` gains
   `pushed: Option<bool>`, left out where `None`, last. `Statement::of`
   gives each result's subject and then one per entry of its `files`,
   and `checked` compares the whole list as it does now. A map gives one
   order, the byte order of the names, and holds no name twice.
   - Not taken: the files as subjects alone. A reader would parse a
     subject's name to find its check, and a signer's mistake would read
     as another check's file.
   - Not taken: the files in the predicate alone. An accepted claim makes
     each file's digest a subject, and a tool that verifies a file by its
     digest looks for it there.
2. **A file is named by the check's key, as the runner names it.** For
   moon that is `<key>.tar.gz`. It is the name in the folder that the
   push takes, so the signed run and the folder say one name, and it is a
   build's identity, by which timber finds an entry. The key at its start
   keeps one check from naming another's file. The set of characters
   keeps a name one line of the checksums file that `actions/attest`
   reads, and one component of a path.
   - Not taken: `<check>@<system>/<file>` as the subject's name. It says
     again what the result says, and a file's own name is what in-toto
     gives a file.
3. **The order stays part of the form.** `actions/attest` keeps the order
   of its checksums file and drops a line that repeats a name and a
   digest. So a run names a file once, or a pool's bundle would hold
   fewer subjects than its predicate gives.
4. **`pushed` stands beside `held`, not in `claims`.** Each member of
   `claims` counts only where the policy lets the signer make it. The
   push is what the signer did itself, and no table of the policy speaks
   of it. It has three readings: absent, a run that names no file;
   `false`, files named and not pushed; `true`, all of them pushed. A
   push that failed signs nothing, so there is no fourth.
   - Not taken: `pushed` on each result. sluice runs one push for a run.
5. **`checked` holds the form, in this order:** the types, as now; each
   result's files, which only a result that passed and was not replayed
   names, each name in its form with the result's key at its start, each
   digest 64 lowercase hex digits; no file named by two results; `pushed`
   exactly where a file is named; then the subjects. Each refusal names
   the check and the file where it has them. The last one's words become
   `the statement's subjects are not its results and their files`. A
   result with no files is held to nothing new, so each statement that
   reads today reads the same.
6. **`verify` and `job record` leave the files and `pushed` where they
   are.** `verify` builds the same `ResultLine`s, so nothing after it can
   tell the two forms apart, which is the proof this change owes. `job
   record` adds the bytes it was given.
7. **The signers write neither.** `statements` and `kept` give empty
   `files`, and both `Run`s give `pushed: None`.
8. **`[cache]` is read by hand into `Policy::cache: Option<Cache>`**, with
   `Cache { push: String }`. `push` is a string alone, as the claim
   writes it. One with no `{folder}` is refused, since it could not find
   the run's files. No code reads `Policy::cache`, so no `Rules` changes.
   How the command is run is the later change's. The tests and the site
   use `scripts/push-cache {folder}`, since sluice names no tool that
   pushes.
9. **The example is signed for real, once.** `signed-run.json` was signed
   by `ssh-keygen -Y sign -n sluice-run` with a key that is gone, over
   the envelope's pre-authentication encoding. So it tests the reading of
   a form that this code did not write. The first task moves it with
   `git mv` to `crates/sluice/tests/signing/run-with-files/`, which the
   tests' tasks already list as an input. Its public line is a constant
   of the test, as proposal.md gives it.

## Risks / Trade-offs

- [A later signer needs a form that this version refuses, and every host
  must then read first again] → The form covers a check with several
  files and a run with no push, which no runner and no policy has today.
- [A host that runs an older sluice refuses a run in the new form] → No
  signer writes it until every reading host runs this version, by the
  order of the plan.
- [A repository writes `[cache]` now and expects a push] → The reference
  says that this version reads the table and runs nothing.

## Migration Plan

This version is released, and every host that reads the branches' records
runs it, before the later change is on any signer. Nothing is written in
the new form, so going back to an older version needs no step.
