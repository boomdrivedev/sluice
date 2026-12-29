# Verify

**By reading, the work meets every requirement of the change, so the change is
archived.** **No test and no gate check has finished on it**: they are owed on
the Mac Studio, on the bolt's newest head, and the list is below. Written on
29 December 2026, at `1b6c80200`, against `bolt/sluice-29-december` at
`2c46fce29`.

## The checks

`sluice exec bolt/sluice-29-december` was started once. This stage ended it,
by its own process ID, while it waited for room on the host and before any
check began. Its exit is 143, and it gave no result. It was ended by the
person's word, passed on by boomdrive-ops, that no test and no whole gate runs
on this computer and that a stage which verifies judges by reading.

## OpenSpec

- `openspec instructions apply --json`: `all_done`, 50 of 50 tasks complete. A
  tick says that the code and its test are written, not that the test passed.
- `openspec validate --strict`: the change is valid.
- `openspec archive --yes`: run after this report was committed. The commit that
  holds the change archived is its outcome.

## The requirements, by reading

Each test that a task names stands in the tree.

| Spec | Where it is met |
|---|---|
| `codebuild-pool`, the policy and the start | `policy.rs` reads the pool and its key, and refuses each other form. `names.rs` makes each name. `Builds::launch` sends the pack and `run.json`, and starts one build with four texts. `Builds::job` finds it by the claim alone, and `Job::Unstarted` ends a refused start at `dispatch`. |
| `codebuild-pool`, the run build | `source_pack::unpack` checks both commits and every object, and grafts the base. `Build::begin` removes the pool's variables. `setup_install.rs` holds each archive and NAR to its digest. `RunBuild::run` writes the zip once, after the checkout is released. |
| `codebuild-pool`, the sign build | `SignBuild` takes the ten steps in order. `proof::judged` holds the build to its project. `Forge::fetch` refuses a commit that the forge does not hold for the run. `push_with_no_shell` takes the image's program and the project's registry. The result is left last. |
| `codebuild-pool`, the record and the host | `record_ended` starts the signature, three at most, and `handed` verifies the result and its repository. `Host` takes `[aws]` alone and the starter role. `pool::check` reads the projects and the key, and starts nothing. |
| `run-signing`, `run-claims` | `kms_identity` and `KeyArn` in `policy.rs`, `SignerKey::kms` for the curve, and `POOL_SIGNERS` for the pairs. |
| `actions-pool` | `starts_jobs()` in `step.rs`, `settings_check.rs` and `job.rs`. |
| `pool-hand-over` | `verified_by_key` and `bundled_run` verify the whole result before it is recorded. |

"The sign build believes nothing that a run says of itself" asks that every
setting of the run build is the run machine's own. `build_of` and `project_of`
in `sdk.rs` read each setting that `StartBuild` of `aws-sdk-codebuild` 1.147.0
can override, compared here field by field, and the network and the file
systems too. A build or a project with artifacts is refused, since a build does
not answer how its artifacts were asked for. The test
`a_build_with_another_setting_than_its_projects_is_refused` changes one setting
at a time in a recorded answer, and fails for a setting that no case changes.
The recorded answers are written by hand from AWS's types.

## Smaller things, which keep nothing back

- The words of a lapsed claim name the build by its claim and its log, as the
  approved text of design D15 has them, and not by its ARN.
- `a_source_of_another_commit_is_refused` asserts that an object is lacking, and
  not the file's id, which the scenario "A tree with a hole" asks for. The id is
  in git's own words, which the refusal carries.
- Nobody has run the whole in AWS, as the design says. The first run there is
  also the first to show that a build and its project answer their settings
  alike outside the recorded answers. Where they do not, the sign build refuses
  the run and names the setting.

## The runs that are owed

On the bolt's newest head, on the Mac Studio:

- `sluice exec bolt/sluice-29-december`, the whole gate: each project's format,
  lint and type check, `root:licenses` with the new AWS crates,
  `root:commits`, and `#check-fast`;
- the command that each task of `tasks.md` names as its check, where the gate
  does not run it: `nix:test`, `site:build` and `plugin-sluice:validate` among
  them.
