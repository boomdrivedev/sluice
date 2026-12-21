## ADDED Requirements

### Requirement: Each commit since the last version is a Conventional Commit

The check-static task `root:commits` SHALL fail where a commit since the
newest `v*` tag by version is no Conventional Commit as `.versionrc`
says one is, naming the commit, by the convco and the configuration of
the commit-msg hook. It SHALL check no merge commit, and SHALL take a
commit that `git revert` wrote, as the hook does. With no `v*` tag, it
SHALL check the whole history.

#### Scenario: A subject that is no Conventional Commit

- **WHEN** a commit since the newest `v*` tag has the subject `fixed
  the hook`
- **THEN** `moon run root:commits` fails, naming the commit

#### Scenario: A revert

- **WHEN** a commit since the newest `v*` tag has the subject `Revert
  "fix(cli): a fix"`
- **THEN** `moon run root:commits` passes it
