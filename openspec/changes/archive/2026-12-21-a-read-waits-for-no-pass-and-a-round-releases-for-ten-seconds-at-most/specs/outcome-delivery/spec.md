# Spec Delta

## ADDED Requirements

### Requirement: A notice's push holds no inbox

A round SHALL decide to push an outcome from what its store holds, and SHALL record what became of the push after it. `sluice inbox`, a wait's hand-over, a confirmation and a submit SHALL NOT wait for the push. Where `sluice inbox` hands over an outcome while its push runs, the outcome SHALL hold both hand-overs. (`a-read-holds-each-change-before-its-ask-and-waits-for-no-pass@02f08bc0be1a`)

#### Scenario: An inbox during a push

- **WHEN** the push of `12:landed` into its submitter's pane has not been answered, and `sluice inbox` runs in submission 12's worktree
- **THEN** the inbox gives `12:landed` before the push ends, and once the push is taken 12's `delivery` holds one hand-over by `inbox` and one by the push
  (`an_inbox_waits_for_no_push_of_a_notice` in `crates/sluice-core/src/step.rs`)

#### Scenario: A confirmation during a push

- **WHEN** 12's reader confirms `12:landed` while its push runs, and the push is then taken
- **THEN** 12's outcome stays confirmed at the time of that confirmation, with no hand-over by the push, and no later round pushes it
  (`a_confirmation_during_a_push_stands` in `crates/sluice-core/src/step.rs`)
