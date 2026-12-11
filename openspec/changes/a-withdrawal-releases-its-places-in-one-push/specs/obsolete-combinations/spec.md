# Spec Delta

## MODIFIED Requirements

### Requirement: An obsolete combination's run is ended and its checkout released
For an obsolete combination, the host SHALL end its own run of it with
everything the run started, and SHALL release the checkout it made for
each of its runs not yet closed, or hold the checkout named with what
failed (123), before it starts or claims another run. A closed run's
checkout was released as the run closed, and SHALL NOT be released
again. It SHALL end no run and release no checkout of another host's
(rules core.10, core.16, core.23).

#### Scenario: Its run still going
- **WHEN** `#5` is withdrawn while its run is still going on this host
- **THEN** at the host's next round the run's processes are gone and its checkout is released, before any other run starts

#### Scenario: Its release fails
- **WHEN** the release of the obsolete combination's checkout fails
- **THEN** the checkout is held, named with what failed, and tried again as any failed release is (123)

#### Scenario: Tested many times
- **WHEN** `#5`'s combination was tested forty times on this host, each run closed and its checkout released, and `#5` is withdrawn while its forty-first run goes on
- **THEN** the next round releases that run's checkout alone, its log holds one `released`, and the withdrawal and the round write `main`'s records three times (`a_withdrawal_releases_only_the_places_its_runs_still_hold` in `crates/sluice-core/src/step.rs`)
