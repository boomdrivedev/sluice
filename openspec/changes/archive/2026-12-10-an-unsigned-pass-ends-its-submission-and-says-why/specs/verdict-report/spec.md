## ADDED Requirements

### Requirement: The report says why a check's pass is not signed

The report SHALL list a required check whose pass no signed result the
gate counts bears out, as a landing reads it again, as failed with no key
and with why, as the blamed submission's record keeps it under
`unsigned_pass`. Why SHALL name the branch's policy at the revision its
gate was read at, and the signers that policy trusts
(`a-landing-reads-its-verdict-again-from-the-signed-runs`).

#### Scenario: The pull request's row

- **WHEN** a submission from a pull request is blamed for a pass of `#gate` that no signer the policy trusts signed for its combination
- **THEN** its report's row for `#gate` says `no signed result the gate counts bears out its pass:` and why in its Info (`a_check_whose_pass_is_not_signed_says_why` in `crates/sluice/src/profiles/github/render.rs`)

#### Scenario: A signed fail

- **WHEN** the only result a trusted signer signed for a check on the combination failed
- **THEN** why says `its signed result on this combination failed` (`a_landing_says_why_each_pass_is_not_signed` in `crates/sluice-core/src/step.rs`)

### Requirement: A wait says a pass is not signed and that nothing runs it again

`sluice wait` and `sluice status <n>` SHALL say `not signed:` with each
check whose pass no signed result bears out, each check with why, and
SHALL end with the way on, which says that sluice does not run the same
combination again.

#### Scenario: A wait on a pass no signed result bears out

- **WHEN** `#1` on `bolt/x` is blamed for a pass of `#gate` that no signer the policy trusts signed for its combination
- **THEN** `sluice wait 1` exits 1 and prints `not signed: #gate`, then `#gate: no signed result the gate counts bears out its pass: no result of it on this combination is signed by a signer bolt/x's policy at <revision> trusts (box)`, never `not run:`, and ends with `sluice does not run the same combination again, which signs nothing new: once a host that signs as a signer the branch's policy trusts can run it, or the policy trusts the signer that ran it, the agent working in unit/a submits again` (`wait_says_why_a_pass_is_not_signed_and_what_to_do` in `crates/sluice/tests/cli.rs`)
