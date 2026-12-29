# Verify

**The work falls short of one requirement, so the change is not archived.** By
reading, it meets the rest. **No test and no gate check has finished on it**:
they are owed on the Mac Studio, on the bolt's newest head, and the list is
below. Written on 29 December 2026, at `ef09bcfae`, against
`bolt/sluice-29-december` at `2c46fce29`.

## What the apply stage has to do

The requirement "The sign build believes nothing that a run says of itself" of
`codebuild-pool` says that the sign build signs only where the run build's
"image, role, commands, source and every other setting are the run machine's
own". The code compares fewer.

`proof::judged` holds a build to its project by `Settings`, which
`build_of` and `project_of` in
`crates/sluice/src/profiles/codebuild/sdk.rs` fill. They never read these
settings, which `StartBuild` can change and CodeBuild answers for both the
build and the project:

- the time limit and the time limit in the queue
  (`timeoutInMinutesOverride`, `queuedTimeoutInMinutesOverride`);
- the encryption key (`encryptionKeyOverride`);
- the artifacts, the secondary ones too (`artifactsOverride`,
  `secondaryArtifactsOverride`);
- where the log goes (`logsConfigOverride`; `logs` of a build and
  `logsConfig` of a project).

They also leave out the network (`vpcConfig`) and the file systems
(`fileSystemLocations`), which no start changes but which can differ where the
project was changed after the build. Of the source, its `insecureSsl`, its depth
and its credential are not read, nor the versions of the secondary sources.

So a build that ran with another of these is signed for, and the log names
nothing. A pool's door passes variables alone, so only somebody who may call
`StartBuild` past the door can do it. The requirement asks for the check all the
same. `a_run_build_that_a_start_changed_is_refused` can't show the gap: it makes
its own list of settings, and does not go through `sdk.rs`. The fix needs a test
over recorded answers there, one for each setting.

## The checks

`sluice exec bolt/sluice-29-december` was started once and ended by this stage
while it was building `core:test`. Its exit is 143, and no result was seen. It
was ended by the person's word, passed on by boomdrive-ops, that no test and no
whole gate runs on this computer and that a stage which verifies judges by
reading.

## OpenSpec

- `openspec instructions apply --json`: `all_done`, 49 of 49 tasks complete. A
  tick says that the code and its test are written, not that the test passed.
- `openspec validate --strict`: the change is valid.
- `openspec archive`: not run.

## The requirements, by reading

Each test that a task names stands in the tree.

| Spec | Where it is met |
|---|---|
| `codebuild-pool`, the policy and the start | `policy.rs` reads the pool and its key, and refuses each other form. `names.rs` makes each name. `Builds::launch` sends the pack and `run.json`, and starts one build with four texts. `Builds::job` finds it by the claim alone, and `Job::Unstarted` ends a refused start at `dispatch`. |
| `codebuild-pool`, the run build | `source_pack::unpack` checks both commits and every object, and grafts the base. `Build::begin` removes the pool's variables before any thread runs. `setup_install.rs` holds each archive and NAR to its digest. `RunBuild::run` writes the zip once, after the checkout is released. |
| `codebuild-pool`, the sign build | `SignBuild` takes the ten steps in order. `Forge::fetch` refuses a commit that the forge does not hold for the run. `push_with_no_shell` takes the image's program and the project's registry. The result is left last. The one gap is the settings above. |
| `codebuild-pool`, the record and the host | `record_ended` starts the signature, three at most, and `handed` verifies the result and its repository. `Host` takes `[aws]` alone and the starter role. `pool::check` reads the projects and the key, and starts nothing. |
| `run-signing`, `run-claims` | `kms_identity` and `KeyArn` in `policy.rs`, `SignerKey::kms` for the curve, and `POOL_SIGNERS` for the pairs. |
| `actions-pool` | `starts_jobs()` in `step.rs`, `settings_check.rs` and `job.rs`. |
| `pool-hand-over` | `verified_by_key` and `bundled_run` verify the whole result before it is recorded. |

The site's pages, `docs/codebuild-pool.md`, the flake's option and the skill
agree with the code, but for "must have run with each setting of its project" in
part 5 of `docs/codebuild-pool.md`, which is the same gap.

## Smaller things, which keep nothing back

- The words of a lapsed claim name the build by its claim and its log, as the
  approved text of design D15 has them, and not by its ARN.
- `a_source_of_another_commit_is_refused` asserts that an object is lacking, and
  not the file's id, which the scenario "A tree with a hole" asks for. git's own
  words give the id, as a scratch repository showed.
- Nobody has run the whole in AWS, as the design says.

## The runs that are owed

On the bolt's newest head, on the Mac Studio, once the gap is closed:

- `sluice exec bolt/sluice-29-december`, the whole gate: each project's format,
  lint and type check, `root:licenses` with the new AWS crates,
  `root:commits`, and `#check-fast`;
- the command that each task of `tasks.md` names as its check, where the gate
  does not run it: `nix:test`, `site:build` and `plugin-sluice:validate` among
  them.
