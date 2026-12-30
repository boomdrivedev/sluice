# Spec Delta

## MODIFIED Requirements

### Requirement: The setup says what stays the same and who lands
Where a branch keeps its pull requests, the setup skill SHALL tell the user,
before committing the policy: that requests are opened as always, by a submit
or by hand; that a draft waits, and a ready one waits for a submit or an
approval of its head by somebody who may push, and for the policy's reviews
and checks; that sluice then tests it with what is ahead and lands it with
its own push; and that nobody merges it on GitHub or by hand (127, S62).

#### Scenario: The team is told what changes

- **WHEN** the skill has written `[branches.main.pull_requests]`
- **THEN** before committing it tells the user that only who lands a
  request changes, from GitHub's merge button to sluice's push

#### Scenario: A team that asks for no review

- **WHEN** the skill writes the table with `reviews = 0`
- **THEN** it tells the user that a request opened by hand, a bot's among them, lands only once somebody submits it or somebody who may push approves it

### Requirement: The setup says requests opened by hand need sluice running
Where a branch keeps its pull requests, the setup skill SHALL say that no
submit tells sluice of a request opened by hand once somebody who may push
approved it: sluice's host process takes it in at its passes while it runs for
the repository, any command of sluice's there starts that process, and
`sluice step <branch>` takes the branch's requests in at once. The skill SHALL
NOT tell the user to keep `sluice run` going (135).

#### Scenario: Keeping sluice running

- **WHEN** the skill has written `[branches.main.pull_requests]`
- **THEN** before committing it tells the user that sluice's host process
  takes in a request opened by hand and approved, that any command of sluice's
  there starts that process, and that `sluice step <branch>` takes the
  branch's requests in at once
