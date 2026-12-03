# Spec Delta

## MODIFIED Requirements

### Requirement: A worktree is forecast once and follows its head

A worktree SHALL be forecast once, whichever herdr servers' panes are in
it, and its count SHALL follow its head within a second of the
worktree's line that names the new head. The head and the count SHALL
come from the worktree's line, and the forecast SHALL be asked on the
source's input; the plugin SHALL start no git for them.

#### Scenario: Two servers, one worktree

- **WHEN** two herdr servers each have a pane in a worktree 3 commits
  ahead of `main`
- **THEN** one `forecast main <worktree>` line is asked on the source's
  input, and both panes' tokens are `3 ahead · clean`

#### Scenario: A commit

- **WHEN** the pane's worktree, `3 ahead · clean`, gets one more commit
  and no document or herdr event follows
- **THEN** within a second of the worktree's line the forecast is asked
  again and the token is `4 ahead · clean`, and no git ran
