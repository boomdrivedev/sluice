## RENAMED Requirements

- FROM: `### Requirement: A round that read the state last fetched advances nothing`
- TO: `### Requirement: A refused ask stops a round's acts alone`

## MODIFIED Requirements

### Requirement: A refused ask stops a round's acts alone
While the remote's refusal of the last ask stands, a round of a branch
whose state is on that remote SHALL form and land nothing, and one that
would SHALL fail saying the read failed, once it has kept its lead where
that is due. A round that does not act SHALL read its copy, write this
host's sign of life and keep its lead, as it does while the remote
answers. Every other read SHALL still show the state last fetched and
say it could not refresh it (80, 133).

#### Scenario: A round with the state's fetch refused
- **WHEN** `main`'s state is on `origin`, a fetch made earlier being kept on the host, and a round that would form a combination asks `origin` and is refused
- **THEN** the round forms and lands nothing and fails saying the read failed, while `sluice status main` shows the state last fetched and says it could not refresh it

#### Scenario: A lead whose remote refuses it for ten minutes
- **WHEN** this host leads `main`, whose state is on `origin`, a combination of `main` is under test in a run this host holds, and `origin` refuses every ask for ten minutes
- **THEN** each round reads its copy, this host's sign of life is written each round, the lead's `kept` is written each half lease, and no other host lapses the run's claim or takes the lead (`a_round_that_does_not_act_keeps_its_lead_while_a_refusal_stands` in `crates/sluice-core/src/step.rs`)

#### Scenario: A round that would act keeps its lead
- **WHEN** this host leads `main` with a combination under test in a run it holds, half a lease has passed since its last `kept`, and a round that would form a combination behind it has its ask of `origin` refused
- **THEN** the round writes `kept` and nothing else, and fails saying the read failed (`a_refused_act_still_keeps_the_lead` in `crates/sluice-core/src/step.rs`)
