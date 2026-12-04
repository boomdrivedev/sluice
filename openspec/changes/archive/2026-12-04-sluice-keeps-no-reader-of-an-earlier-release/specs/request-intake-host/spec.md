## ADDED Requirements

### Requirement: A pull request's state across hosts is read from its check's fields alone
A host SHALL read the state of a pull request another host takes in
from the fields of sluice's check on its head alone: taken in and
`failed` or `conflict` is sent back, and `landed` is landed. A check that
carries no fields SHALL read as open, whatever its title (137, C.5;
`a-host-follows-a-request-by-sluices-check-on-its-head@7db6f668371f`,
`an-upgrade-of-flume-or-sluice-starts-with-no-state@3df6bbb4825a`).

#### Scenario: GitHub keeps a run completed
- **WHEN** GitHub shows `#12`'s `sluice` run completed as a failure from an earlier blame, and its block now reads `"taken_in":true,"state":"testing"`
- **THEN** a wait on `#12` on host `a` reads it under test and does not end

#### Scenario: A check with no fields
- **WHEN** `#12`'s check carries no block, titled `failed: app:test`
- **THEN** a wait on `#12` on host `a` reads it open, and does not end
  (`the_fields_decide_over_the_words` in
  `crates/sluice/src/profiles/github/pulls.rs`)

## MODIFIED Requirements

### Requirement: A withdrawal an older sluice wrote for a hand-over holds no pull request
No submission SHALL be withdrawn for a hand-over. A withdrawal whose
record names `withdrawn.handed_over_to` SHALL hold no pull request: the
host that keeps the branch SHALL take it in again at its head, with no
draft. Any other withdrawal SHALL hold one, whatever its words (120;
record 0088 as amended;
`an-upgrade-of-flume-or-sluice-starts-with-no-state@3df6bbb4825a`).

#### Scenario: Carried onto the remote
- **WHEN** main's records, moved onto its remote when its policy named `[signers]`, hold `pull/12`'s submission withdrawn with `handed_over_to` `b`, and the host that keeps main reads `#12` open and ready at that head
- **THEN** it takes `#12` in again, and `#12` is never a draft

#### Scenario: An older operator's withdrawal
- **WHEN** a submission of `pull/12`, opened by `sluice submit`, was withdrawn by the operator before withdrawals named a host
- **THEN** `pull/12` waits for its submitter's act as before

#### Scenario: A hand-over's words with no host named
- **WHEN** a submission of `pull/12` was withdrawn by `b takes main's pull requests in`, and its record names no `handed_over_to`
- **THEN** `pull/12` waits for its submitter's act, as after any other
  withdrawal (`a_hand_overs_withdrawal_holds_no_request` in
  `crates/sluice/src/profiles/github/pulls.rs`)

## REMOVED Requirements

### Requirement: A pull request's state across hosts is read from its check's fields

**Reason**: It read a check with no fields by its title, as an earlier
release posted it, and no host keeps such a check's poster since every
host's reset (`an-upgrade-of-flume-or-sluice-starts-with-no-state@3df6bbb4825a`).

**Migration**: None. See "A pull request's state across hosts is read
from its check's fields alone".
