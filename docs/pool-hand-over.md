# The hand-over of a pool's run

A pool that starts a job for each run starts one workflow run of two jobs:
the run job runs the checks, and the sign job signs what they came to. The
host that leads the branch then records it. This page is the form of what
passes between them. sluice and sluice's action both read it, and the
action names the commit it read it at. Boom's claims
`a-launched-run-runs-in-one-job-and-is-signed-in-another` and
`the-leading-host-records-a-pools-signed-result` say why it is so.

sluice's types of these documents are in
`crates/sluice/src/pool_hand_over/`, and a test there parses each example
below. All the examples are of one run.

| Step | Who writes | What | Who reads |
|---|---|---|---|
| 1 | the leading host | the inputs of the start | both jobs |
| 2 | the run job | the artifact `sluice-run` | the sign job |
| 3 | the sign job | the artifact `sluice-signed`, after the push of the files | the leading host |

No job reads or writes a record of the branch.

## 1. The inputs of the start

`sluice.yml` declares three inputs of `workflow_dispatch`, each required,
and no other. Together they hold at most 65,535 characters, GitHub's own
bound.

- `claim`: the run's claim. The title of the workflow run is
  `sluice <claim>`, by which the leading host finds it.
- `runner`: the runner that the policy at `base` names for the run's system.
  Each job refuses another. Where there is a policy at `GITHUB_SHA`, the
  sign job signs only if one of its pools on GitHub, by whatever name, names
  this runner for that system.
- `run`: the run, as JSON in one text.

```json start
{
  "claim": "pool/github/12-4f2c9e1b7a30",
  "runner": "ubuntu-24.04",
  "run": "{\"branch\":\"main\",\"base\":\"0d6a1c37e95b4f8820c1d3e5f7a9b1c3d5e7f901\",\"combination\":\"c3\",\"revision\":\"4f2c9e1b7a30d5c86e0f1a2b3c4d5e6f70819203\",\"checks\":[\"cli:build\",\"cli:test\"],\"since\":\"0d6a1c37e95b4f8820c1d3e5f7a9b1c3d5e7f901\",\"system\":\"linux-x64\",\"no_replay\":false}"
}
```

The input `run` holds:

```json run
{
  "branch": "main",
  "base": "0d6a1c37e95b4f8820c1d3e5f7a9b1c3d5e7f901",
  "combination": "c3",
  "revision": "4f2c9e1b7a30d5c86e0f1a2b3c4d5e6f70819203",
  "checks": [
    "cli:build",
    "cli:test"
  ],
  "since": "0d6a1c37e95b4f8820c1d3e5f7a9b1c3d5e7f901",
  "system": "linux-x64",
  "no_replay": false
}
```

- `branch`: the branch the run is for.
- `base`: the branch's revision whose policy and gate decide the run.
- `combination`: the combination's id. Its commit is at
  `refs/sluice/combinations/<branch>/<combination>` on the remote. It is
  null for a revision that the branch holds already.
- `revision`: the commit that the checks run on.
- `checks`: the run's checks, as the gate names them, at most 200. A run
  given none runs every test that the policy names.
- `since`: the revision that the affected checks are taken against, or null
  to run every one.
- `system`: the run's system, or null for any.
- `no_replay`: every check runs, and no result is replayed.
- `always`: those of `checks` that run whether or not the change since
  `since` affects them. They are the checks that make files and that the
  commit at `base` names no signed result for. The key is left out where
  there are none, as in the example.

Each revision is a commit's full id. A key that is not listed here is
refused.

Both jobs read the inputs from the event that started the workflow run, and
never from what the other job left. The inputs say what was asked. The
policy at `base`, which the branch on the remote has to hold, says what the
gate asks of the run.

What the sign job runs, what it installs and where its credentials go come
from the commit that the workflow itself runs from, `GITHUB_SHA`, and from
the policy there. That holds for a run of any branch. Where that policy does
not name the run's pool, or there is none, the sign job installs no setup and
pushes no file, and goes on to sign.

## 2. The artifact of the run job

The run job leaves one artifact of its workflow run, `sluice-run`, kept for
one day. It holds these names and no other:

| Name | What it holds |
|---|---|
| `hand-over.json` | how the run ended |
| `proof/` | what proves the checks' keys, in the form of the check profile |
| `files/` | the files that the passed checks made, each named by its check's key, alone or followed by `.` and an ending |

`hand-over.json` holds the claim, the system of the job's machine by Nix's
name for it, and the run's end. A run that ran holds its report. A check that failed is a result, and fails no step:

```json reported
{
  "claim": "pool/github/12-4f2c9e1b7a30",
  "platform": "x86_64-linux",
  "end": {
    "reported": {
      "tasks": [
        {
          "task": "cli:build",
          "hash": "44575cf5b28512d75644bf54a517dcef304ff809fd511747621b4d64f19aac66",
          "outcome": "pass",
          "source": {
            "ran": {
              "host": "runner-1"
            }
          },
          "took_ms": 41000,
          "attempts": 1
        },
        {
          "task": "cli:test",
          "hash": "9f86d081884c7d659a2feaa0c55ad015a3bf4f1b2b0b822cd15d6c15b0f00a08",
          "outcome": "fail",
          "source": {
            "ran": {
              "host": "runner-1"
            }
          },
          "took_ms": 9000,
          "attempts": 1
        }
      ],
      "executor": {
        "kind": "open",
        "confined": false
      },
      "missing": [],
      "not_run": [],
      "dependencies": [],
      "failed_by": [],
      "timed_out": false,
      "detail": null,
      "kept_out": [],
      "refusals_unread": null
    }
  }
}
```

A run that could not start holds the step that failed, one of `equip`,
`runner`, `executor`, `checkout`, `room`, `setup` and `start`, and what it
said:

```json unstarted
{
  "claim": "pool/github/12-4f2c9e1b7a30",
  "platform": "x86_64-linux",
  "end": {
    "unstarted": {
      "failed": {
        "step": "setup",
        "words": "the release holds no archive for linux-x64"
      }
    }
  }
}
```

A run whose tree fails the settings check holds what was refused:

```json refused
{
  "claim": "pool/github/12-4f2c9e1b7a30",
  "platform": "x86_64-linux",
  "end": {
    "unstarted": {
      "settings": [
        {
          "file": ".config/sluice.toml",
          "line": 12,
          "gate": "main",
          "entry": "#nope",
          "why": "no task of the tree has the tag nope"
        }
      ]
    }
  }
}
```

A run that was lost, by a stop of its job or of its executor, leaves no
`hand-over.json`, and its job fails. So does a job of which any step
failed, the repository's own steps among them.

## 3. What the sign job does

The sign job starts only once the run job ended with success. It runs on a
machine of its own, runs no file of the combination's tree, and has the
rights `actions: read`, `contents: read`, `id-token: write` and
`packages: write`, the last for a push of the files to the repository's
own packages. The artifact is data from a job that ran the combination's
code. The action downloads its zip, and
sluice takes it apart.

1. sluice refuses the whole artifact where it holds a path that leaves its
   folder, a link, another name than the three above, more than 20,000
   files, or more than 2 GiB unpacked. A `hand-over.json` of
   more than 16 MiB, or of another claim, is refused too. The job then
   fails, and nothing is signed.
2. It drops, and names in its log with why:
   - each result of a check that the run did not hold, but for a task that
     failed such a check. A run given no check holds each one. What a `#tag` holds is known only by running the
     tree's runner, so a run given a tag drops none for this, and the
     leading host leaves out what the tag does not hold;
   - each result whose key the tree does not bear out;
   - each file that is no regular file directly in `files/` bearing the key
     of a check that ran and passed.
   - each result that names a file and whose key the tree does not bear out
     under the `[tests]` of the policy at `GITHUB_SHA`, with its files. The
     branch of the run can name another runner there.
3. It names each file that is left as a subject after its check's, with its
   SHA-256, and leaves those files in the folder `files/` beside what is
   signed.
4. The action signs the statement below: the bytes of the one file
   `statement.json` that sluice writes, as they are.
5. sluice reads the bundle that the action made, and fails the job where
   it is of another run, or too large for a record of the store. Then it
   pushes. Where the policy at `GITHUB_SHA` names a push of the files, it lays
   out one folder with each file that the statement names, held to its SHA-256,
   and the signed result as `signed-result.json`, in the form of part 5, and
   runs that command once in a
   checkout of that commit. A push that fails, takes more than 15 minutes or
   has more than 2 GiB of files fails the job. So does a run that made files
   where the action gives no folder `files/` and that policy names a push.
6. The action leaves the bundle as the artifact `sluice-signed`. It does so
   only after the push, so a result that names files is there only once they
   are pushed.

It always signs the result of its own attempt, whatever else is known of the
combination. The leading host alone leaves out a result that came late.

A pull request's own run is never signed: no start names it, and it has no
claim.

## 4. The signed result

The statement is an in-toto statement of the kind that every signed result
of sluice's has, in-toto's
[Test Result](https://github.com/in-toto/attestation/blob/main/spec/predicates/test-result.md).
It names a subject for each check, with its key, and one for each file, after
its check's. A check that ran is in `passedTests` or in `failedTests`. One that
was replayed is in neither, and its subject has the annotation `replayed`.
`result` is `PASSED` where a check is named and none failed. The statement
holds at most 1,024 subjects and 150,000 bytes; a larger one is not signed,
and the job fails.

```json statement
{
  "_type": "https://in-toto.io/Statement/v1",
  "subject": [
    {
      "name": "cli:build@linux-x64",
      "digest": {
        "sha256": "44575cf5b28512d75644bf54a517dcef304ff809fd511747621b4d64f19aac66"
      },
      "annotations": {
        "took_ms": 41000,
        "attempts": 1
      }
    },
    {
      "name": "44575cf5b28512d75644bf54a517dcef304ff809fd511747621b4d64f19aac66.tar.gz",
      "digest": {
        "sha256": "e0ee8bb50685e05fa0f47ed04203ae953fdfd055f5bd2892ea186504254f8c3a"
      }
    },
    {
      "name": "cli:test@linux-x64",
      "digest": {
        "sha256": "9f86d081884c7d659a2feaa0c55ad015a3bf4f1b2b0b822cd15d6c15b0f00a08"
      },
      "annotations": {
        "took_ms": 9000,
        "attempts": 1
      }
    }
  ],
  "predicateType": "https://in-toto.io/attestation/test-result/v0.1",
  "predicate": {
    "result": "FAILED",
    "configuration": [
      {
        "name": "combination",
        "digest": {
          "gitCommit": "4f2c9e1b7a30d5c86e0f1a2b3c4d5e6f70819203"
        },
        "annotations": {
          "branch": "main"
        }
      },
      {
        "name": "executor",
        "content": "b3Blbg==",
        "annotations": {
          "repository": "https://github.com/acme/shop",
          "platform": "x86_64-linux",
          "system": "linux-x64",
          "confined": false,
          "claim": "pool/github/12-4f2c9e1b7a30",
          "at": "2026-12-25T12:00:00Z",
          "checks": [
            "cli:build",
            "cli:test"
          ],
          "base": "0d6a1c37e95b4f8820c1d3e5f7a9b1c3d5e7f901",
          "since": "0d6a1c37e95b4f8820c1d3e5f7a9b1c3d5e7f901",
          "left": [
            {
              "task": "cli:lint",
              "reason": "its run did not hold it",
              "key": "da966368ea663ea591cb8252f53a8e9c266b4f5110c97322acf005371858952c"
            }
          ]
        }
      }
    ],
    "passedTests": [
      "cli:build@linux-x64"
    ],
    "warnedTests": [],
    "failedTests": [
      "cli:test@linux-x64"
    ]
  }
}
```

`configuration` has the two entries `combination`, the revision under test, and
`executor`, whose `content` is the executor's kind in base64. The annotations of
`executor` name the `repository` that the run is of, and say what the signer
claims of the run: its `platform` by Nix's name,
its `system` by the policy's, `confined`, what the executor held it to
(`memory_bytes`, `network`, `docker` and `grant`), its `claim` and `at`.

`repository` is the repository's address, since one key can sign for many
repositories. It is the text that Timber writes in each record that it signs,
by Timber's rule: `https://<host>/<path>`, the host in lowercase, with no user,
password, query, end `/` or end `.git`. The sign job makes it of
`GITHUB_SERVER_URL` and `GITHUB_REPOSITORY`, and never of its inputs. A host
that signs with its own key makes it of the branch's remote, as git's
configuration writes it, and signs nothing where git's settings send a fetch or
a push to another repository. An SSH address is at the host that `ssh -G` says,
with its port where that is not 22. For an SSH address at an IP address or at
`localhost`, a host signs nothing. A repository whose remote gives no address,
such as a path, has `null` there, and no signer leaves the field out.

sluice counts a signed result only for the repository that it names. It refuses
one that names another, one that has `null` where the reader's repository has
an address, and one without the field, however true its signature is. Where both
have none, it counts only a result that the reading computer's own key signed.
A workflow's result never counts there. No older form is read, so after an
update to the version that brings the field, every check runs once more. Nobody
is blamed for it.

Beside those, the annotations of `executor` hold what the leading host needs of
the run, so that it reads no report:

- `checks`, `base` and `since`: what the run was given, as its start states it.
- `left`: each check without a result, with why. Its words are cut at 200
  characters. A check whose key names a file that the combination does not
  hold has that file as `file`: the branch then waits, and no submission is
  blamed.
- `missing`: the checks that the run left without a result.
- `failed_by`: which tasks failed a check that depends on them.
- `never_cached`: the tasks that the runner never caches.
- `kept_out`: the checks that the runner keeps out of its CI mode.
- `timed_out`: the run was ended by its time limit.
- `unstarted`: why the run started none of its checks.

A list that is empty, a `timed_out` that is false and an `unstarted` that
is null are left out. The sign job proves none of them: it signs that the
run job said so, and no check passes by them.

The statement says nothing of a push, which comes after the signature: the
record of the run's end says whether its files were pushed. A check names
its files whether or not the policy names a push.

A run with no result is signed too, so that the leading host learns why. A
statement needs a subject, so it names its claim, by the SHA-256 of the
claim's text:

```json statement-unstarted
{
  "_type": "https://in-toto.io/Statement/v1",
  "subject": [
    {
      "name": "pool/github/12-4f2c9e1b7a30",
      "digest": {
        "sha256": "6095ba9d317cfa7713b59797156f7b01479c7b2832f4c97ee1679214964352bd"
      }
    }
  ],
  "predicateType": "https://in-toto.io/attestation/test-result/v0.1",
  "predicate": {
    "result": "FAILED",
    "configuration": [
      {
        "name": "combination",
        "digest": {
          "gitCommit": "4f2c9e1b7a30d5c86e0f1a2b3c4d5e6f70819203"
        },
        "annotations": {
          "branch": "main"
        }
      },
      {
        "name": "executor",
        "content": "b3Blbg==",
        "annotations": {
          "repository": "https://github.com/acme/shop",
          "platform": "x86_64-linux",
          "system": "linux-x64",
          "confined": false,
          "claim": "pool/github/12-4f2c9e1b7a30",
          "at": "2026-12-25T12:00:00Z",
          "checks": [
            "cli:build",
            "cli:test"
          ],
          "base": "0d6a1c37e95b4f8820c1d3e5f7a9b1c3d5e7f901",
          "since": "0d6a1c37e95b4f8820c1d3e5f7a9b1c3d5e7f901",
          "unstarted": {
            "failed": {
              "step": "setup",
              "words": "the release holds no archive for linux-x64"
            }
          }
        }
      }
    ],
    "passedTests": [],
    "warnedTests": [],
    "failedTests": []
  }
}
```

## 5. The artifact of the sign job

The sign job leaves the bundle that the action made, as it made it, in
the one file `bundle.json` of the artifact `sluice-signed` of the same
workflow run. The action names no retention, so the artifact stays for as long
as the repository keeps its artifacts. An attempt that was started again
leaves one of its own.

sluice reads the bundle into the one envelope that every signed result has,
whether a key signed it or a workflow did: the payload once, and each signature
with its signer. What proves a workflow's signature stands beside it as its
`material`: the bundle's `mediaType`, which names the form, and its
`verificationMaterial`, and nothing else. With `dsseEnvelope` beside the two it
is Sigstore's bundle again. sluice refuses a material in any other form:

```json
{
  "payload": "eyJfdHlwZSI6Imh0dHBzOi8vaW4tdG90by5pby9TdGF0ZW1lbnQvdjEiLC…",
  "payloadType": "application/vnd.in-toto+json",
  "signatures": [
    {
      "sig": "MEUCIQDx…",
      "signer": "forge",
      "material": {
        "mediaType": "application/vnd.dev.sigstore.bundle.v0.3+json",
        "verificationMaterial": {
          "certificate": { "rawBytes": "MIIG6zCC…" },
          "tlogEntries": []
        }
      }
    }
  ]
}
```

A signature by an SSH key has no `material`. Its `sig` is the base64 of the
whole `.sig` file, as `ssh-keygen` writes it.

The event of the store holds the material in at most 64,000 characters of
base64. The sign job fails, with the number, where there are more. Nothing of
it is cleaned or cut.

The leading host learns from GitHub that the workflow run ended with its sign
job done. It reads the artifacts of that name as sluice's app, with the right
`actions: read`, the newest first, and takes the first bundle of which all of
this holds:

1. its signature is that of the pool's signer in the policy, and its
   `repository` is the one that the branch's remote names;
2. its claim, branch, revision and system are those of the run that its own
   store holds under that claim;
3. its `checks` hold each check that the leading host gives that run;
4. its `base` is a revision of the branch that the combination stands on, or
   stood on before work landed ahead of it, and its `since` is null or one of
   those that was verified. No other older revision of the branch counts.

Any job of a workflow run can leave an artifact of that name, and nothing but
this says who signed it. Where the sign job did not end with success, there is
nothing to read, and the claim lapses. Where it did, and none of the bundles
counts, the run ends with no outcome, and its record says why the newest does
not.

The leading host records the signed result whole with the run's end: the
envelope, with the material of its signature. So every
computer checks the signature again from the store alone, and asks nobody.

What GitHub answers in place of the artifact is in the branch's status from the
first time, with its words:

- 404 or 410, or an artifact past its days: the leading host asks again after
  a minute. Where it is gone then too, the run is lost, and its record says that
  its result was refused, with those words. It counts as one of the three runs
  in a row with no outcome.
- 401, or a 403 that is no rate limit: the run waits, and nobody is blamed,
  until the app has the right or somebody withdraws the work.
- No answer, a 5xx or a rate limit: the leading host waits it out.

## 6. The commands

sluice's action runs these, each with the file at `GITHUB_EVENT_PATH`:

| Job | Command | What it does |
|---|---|---|
| run | `sluice job setup --event <file> --json` | names the setup that the action installs |
| run | `sluice job run --event <file> --out <folder> --checkout <file>` | runs the checks, and leaves in the folder what the artifact holds |
| run | `sluice job release --checkout <file>` | releases the checkout, after the repository's own steps |
| sign | `sluice job setup --event <file> --sign --json` | names the setup that the action installs in this job, from the commit at `GITHUB_SHA` |
| sign | `sluice job sign --event <file> --from <zip> --out <folder>` | steps 1 to 3: the files that the action signs, and the folder `files/` |
| sign | `sluice job bundle --event <file> --bundle <file> --files <folder>` | step 5, with the folder `files/` that `sluice job sign` left |

`sluice job run` exits 0 where a check failed and where the run could not
start, since the sign job signs that too. It exits with another status only
where it leaves no `hand-over.json`. Its log ends with what each failed check
printed last, cleaned of secrets, since anyone may read the log of a public
repository's job. No document of the hand-over holds those words.
