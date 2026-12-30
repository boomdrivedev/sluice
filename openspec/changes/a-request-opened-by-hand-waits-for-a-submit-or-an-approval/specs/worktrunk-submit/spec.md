# Spec Delta

## MODIFIED Requirements

### Requirement: A pull request stands while it is open and ready at the revision a submit would send
On a branch that takes pull requests, on every host (137), the worktree's
submission SHALL stand while its pull request is open, out of draft, offered
or approved, and at the revision a submit would send, taken in yet or not,
and once it landed there. `wt submit <branch>` run again SHALL follow it as
`sluice wait <branch>` does, and under `--no-wait` answer with it. A draft,
another head, one with no word, or one sent back SHALL be submitted.

#### Scenario: Waiting for a review, run again under a time limit

- **WHEN** an agent's `wt submit main --no-wait` opened pull request `<n>`, which waits for a review, and the agent runs `wt submit main --timeout 2s --json`
- **THEN** nothing is pushed and the pull request is not edited, the command exits 5, and it prints `pull_request` `<n>`, `branch` and `state` `waiting: needs 1 review`

#### Scenario: Waiting for a review, run again without waiting

- **WHEN** an agent's pull request `<n>` waits for a review, and the agent runs `wt submit main --no-wait --json` with nothing committed since
- **THEN** nothing is pushed and the pull request is not edited, the command exits 0, and it prints `pull_request` `<n>` with its `state`

#### Scenario: Sent back as a draft

- **WHEN** an agent's pull request was blamed and marked a draft, and the agent runs `wt submit main` with nothing committed since
- **THEN** the pull request is marked ready for review at that head, as a submit does

#### Scenario: Run again before the other host takes it in again

- **WHEN** a `wt submit main --no-wait` on host A marked `<n>` ready after B sent it back, B has not taken it in again, and the agent runs `wt submit main --timeout 2s --json` on A with nothing committed since
- **THEN** nothing is pushed and `<n>` is not marked again, the command exits 5, and it prints `pull_request` `<n>` with `state` `waiting to be taken in by b`

#### Scenario: Offered since the other host looked

- **WHEN** B's check on `<n>`, a request opened by hand, reads `waiting: needs a submit or an approval`, a `wt submit main --no-wait` on A offers that head, and the agent runs `wt submit main --no-wait --json` on A again before B's next pass
- **THEN** nothing is offered or pushed again, and it prints `pull_request` `<n>` with `state` `waiting to be taken in by b`

#### Scenario: Withdrawn where GitHub refuses the draft

- **WHEN** the submission of a request that `wt submit` opened was withdrawn, GitHub would not mark the request a draft, its check on the host that leads reads `waiting: the next submit`, and the agent runs `wt submit main --no-wait` there with nothing committed since
- **THEN** the head is offered again

#### Scenario: Held on the other host, and out of draft with no word

- **WHEN** B's check on `<n>`, a request that `wt submit` on A opened, reads `waiting: the next submit`, `<n>` is out of draft because GitHub refused the draft of a withdrawn request, or because a person marked a withdrawn request or a new head ready, and the agent runs `wt submit main --no-wait` on A with nothing committed since, before B's next pass
- **THEN** the head is offered again

#### Scenario: Opened by hand, then submitted

- **WHEN** a person opened a ready pull request from the worktree's branch, no submit offered its head, and an agent runs `wt submit main --no-wait` with nothing committed since
- **THEN** the head is offered in the agent's name, and the next round submits it once its conditions hold
