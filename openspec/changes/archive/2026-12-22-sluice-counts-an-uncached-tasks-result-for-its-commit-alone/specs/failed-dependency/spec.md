# Spec Delta

## MODIFIED Requirements

### Requirement: A failure through a dependency is weighed under the dependency's key

sluice SHALL read the key of a task a required check is failed by as it
reads a required check's key: across every recorded result under it the
gate trusts, held to the run's limits and grant, on the run's system, and
on the run's commit alone where the task's runner never caches it. A key
with a pass and a fail SHALL read as the branch's `flaky` says (19, 138;
rule core.34). Where that key reads failed, the check is failed by the
task.

#### Scenario: A flaky dependency read as failed

- **WHEN** `api:integration`'s key holds a pass a trusted run recorded, `main` says `flaky = "fail"`, and a run fails it and skips `root:integration`
- **THEN** `api:integration` is listed flaky, naming the pass, and `root:integration` is failed by it

#### Scenario: A pass under other limits

- **WHEN** `api:integration`'s key holds a pass from a run with `docker = false`, and a run with `docker = true` fails it
- **THEN** the pass is not weighed, and `root:integration` is failed by `api:integration`

#### Scenario: Never under the skipped check's key

- **WHEN** `root:integration`'s key holds a pass, and a later run is failed by `api:integration`
- **THEN** no result is recorded or read under `root:integration`'s key, and `root:integration` does not read flaky

#### Scenario: A dependency never cached that passed on another commit

- **WHEN** `api:integration` is never cached, its key holds a pass on another commit, `main` says `flaky = "pass"`, and a run fails it and skips `root:integration`
- **THEN** the pass is not weighed, and `root:integration` is failed by `api:integration` (`a_never_cached_dependencys_pass_on_another_commit_is_not_weighed` in `crates/sluice-core/src/verdict.rs`)
