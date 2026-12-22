# Proposal

## Why

A publish takes each output by the digest that a trusted pass names, and
a run will push its files before its passes are signed
(`a-pass-names-the-digest-of-each-file-its-check-made@57ec1c98b5a8`,
`a-run-ends-with-the-push-of-its-cache-entries@ee8b1cb91132`). A sluice
of today refuses such a signed run whole, and refuses a policy that names
the push. So every host has to read both before any signer or any policy
writes them.

## What Changes

- sluice reads a signed run whose results name the digest of each file
  that the check made, and that says whether the run pushed its files.
  Its results count as the same run's would with neither.
- A signed run with neither reads as it does today.
- A signed run that names anything that is neither one of its checks nor
  a file of one of them is still refused whole, and counts for nothing.
- sluice reads a policy with a table `[cache]` whose one key, `push`,
  names the command that ends each run. It runs no push, and every gate
  stays as it is without the table.

Nothing writes either form yet: every run that this sluice signs has the
form it has today.

## The form of a signed run that names its files

Every later signer of sluice writes this form, and timber reads it. It
adds two members to the predicate and one kind of subject to the
statement. The types, `https://in-toto.io/Statement/v1` and
`https://agentplot.github.io/sluice/run/v1`, stay.

1. **`files`, on a result.** An object that gives each file's name the
   SHA-256 of its bytes, 64 lowercase hex digits. A result that names no
   file leaves it out. Only a result that ran and passed names files: not
   a failed one, and not a replayed one.
2. **A file's name.** The result's key, alone or followed by `.` and an
   ending. The whole name holds only ASCII letters, digits, `.`, `_` and
   `-`. The one file of a moon task is `<key>.tar.gz`, the name moon
   gives it, and the name it has in the folder that the push is given. A
   run names a file once.
3. **A file's subject.** Its `name` is the file's name, and its `digest`
   is `{"sha256": <the SHA-256 of its bytes>}`. A check's subject stays
   `<check>@<system>` with the key as its `sha256`.
4. **The order of the subjects.** One subject for each result, in the
   order of `results`, each followed by one for each of its files, in the
   byte order of their names. The statement has no other subject.
5. **`pushed`, on the predicate.** `true` where the run pushed the files
   that its results name, all of them, and `false` where it pushed none.
   It stands where a result names a file, and only there.

A reader takes the files of a check from `files` and the digest there,
and reads no name apart to find its check. It refuses a statement that
breaks a point above.

One whole signed run, its statement decoded. `cli:build` ran, passed and
made one file, `cli:lint` passed and made none, `cli:test` failed, and
`site:archive` was replayed. The run pushed its file:

```json
{
  "_type": "https://in-toto.io/Statement/v1",
  "subject": [
    { "name": "cli:build@linux-x64",
      "digest": { "sha256": "8819760256c2c828f9a1c02b8f9777612e7213963d15f36459b93c95df283a0d" } },
    { "name": "8819760256c2c828f9a1c02b8f9777612e7213963d15f36459b93c95df283a0d.tar.gz",
      "digest": { "sha256": "e81556d3a54a48b644d8aef915838eb0083fbd34586446d1798344faf6b7407e" } },
    { "name": "cli:lint@linux-x64",
      "digest": { "sha256": "6b88148335eb09484dfc9b4a994a543a984b85e3e8debd076b6e27bcbe859667" } },
    { "name": "cli:test@linux-x64",
      "digest": { "sha256": "422ef5165bdbf037b64a247f9ee6c72b526651410c2f2491eb9b232e5fb4fc7f" } },
    { "name": "site:archive@linux-x64",
      "digest": { "sha256": "f22f0a1d360fa589fb0c2581f4a49c4d81c9c365b5796cb9bb5691595987ada3" } }
  ],
  "predicateType": "https://agentplot.github.io/sluice/run/v1",
  "predicate": {
    "results": [
      { "check": "cli:build",
        "key": "8819760256c2c828f9a1c02b8f9777612e7213963d15f36459b93c95df283a0d",
        "outcome": "pass",
        "files": {
          "8819760256c2c828f9a1c02b8f9777612e7213963d15f36459b93c95df283a0d.tar.gz":
            "e81556d3a54a48b644d8aef915838eb0083fbd34586446d1798344faf6b7407e"
        },
        "took_ms": 84210, "attempts": 1 },
      { "check": "cli:lint",
        "key": "6b88148335eb09484dfc9b4a994a543a984b85e3e8debd076b6e27bcbe859667",
        "outcome": "pass", "took_ms": 3120, "attempts": 1 },
      { "check": "cli:test",
        "key": "422ef5165bdbf037b64a247f9ee6c72b526651410c2f2491eb9b232e5fb4fc7f",
        "outcome": "fail", "took_ms": 41007, "attempts": 1 },
      { "check": "site:archive",
        "key": "f22f0a1d360fa589fb0c2581f4a49c4d81c9c365b5796cb9bb5691595987ada3",
        "outcome": "pass", "replayed": true }
    ],
    "claims": { "executor": "container", "confined": true, "system": "linux-x64" },
    "branch": "main",
    "combination": "f0b4e0048365b49a1ca11509b749ce04bbb4170e",
    "at": "2026-12-22T12:00:00Z",
    "held": { "memory": 8589934592, "network": "localhost" },
    "pushed": true
  }
}
```

**Where the example stands.** The same run stands in this change as two
files, and the change's first task moves them to
`crates/sluice/tests/signing/run-with-files/`, where they stay:

- `signed-run.json`: the signed run as a signer's ref holds it, a DSSE
  envelope over that statement.
- `statement.json`: the statement, decoded.

Until that task they are in this change's folder, under `example/`. A key
made for the example alone, and thrown away, signed the envelope as a
host signs, in the namespace `sluice-run`. Its line in a policy is:

```
exec@build-1 ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIKsPoRE1n3H/52LTPidFwYDcHGgPs2xXBYxBVWai5Qp6
```

timber's reader takes both files as its test. A pool's signed run holds
the same statement in a Sigstore bundle.

## Out of scope

- Taking a check's files, naming their digests in a run that sluice
  signs, running the push and a run that ends as `push failed`: sluice's
  later change for the rest of the push, which waits for this one to run
  on every host that reads the branches' records.
- Counting a pass only where it names its files and its run pushed them,
  on a branch whose policy names a push: the same later change.
- timber's reading of the form, which is timber's own unit.
- Any repository's `[cache]` line, this one's among them. A sluice older
  than this one refuses the whole policy for it, so each waits for the
  later change and for its hosts.

## Capabilities

### New Capabilities

- `cache-push`: the policy's `[cache]` table, which names the one command
  that pushes a run's files to the cache.

### Modified Capabilities

- `run-signing`: a signed run's subjects are its checks and the files its
  results name; it says whether it pushed those files; and its results
  count as they would with neither.

## Impact

- `crates/sluice/src/signing/statement.rs`: the two members, the subjects
  and what is refused. Every reader of a signed run, a host's, a
  keyless signer's and a key service's, and `sluice job record`, goes
  through it.
- `crates/sluice-core/src/policy.rs`: the `[cache]` table.
- `crates/sluice/tests/signing/run-with-files/`: the example.
- Site: `reference/state.md` and `reference/configuration.md`.
- No line of the results log, state file or event changes.
