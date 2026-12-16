## MODIFIED Requirements

### Requirement: Runs go to standing hosts before pools
The lead SHALL start a run on a pool only when no live host able to take
it has room by its last sign of life. Among pools, the order the policy
lists them SHALL decide (107;
`a-pool-gets-a-run-only-when-no-live-host-has-room@fb8c3fdc5c74`).

#### Scenario: The box has room
- **WHEN** a run needs `linux-x64`, and the `box` host signs for `linux-x64`, is trusted by `main`, and has room
- **THEN** the box claims the run and no job starts on the pool (S41)

#### Scenario: The box is full
- **WHEN** the same run is open and the box has no room
- **THEN** the lead starts the run on the first pool the policy lists that runs `linux-x64`

## ADDED Requirements

### Requirement: A live host can take a run of its systems that it has not turned down
A live host SHALL be read able to take a run when it runs the run's
system, it signs as a signer the branch trusts for that system, and the
run's `declined` does not name it. A host runs the systems its `[runs]
systems` names, or the one system it is where it names none, as it reads
itself when it claims. The lead's launch on a pool and its read of
whether a run waits for a live executor SHALL read each host this one
way (`a-run-is-taken-only-by-its-system-and-a-listed-key@0ca4ea25ad0c`).

#### Scenario: The host with room turned the run down
- **WHEN** a run asks for a container engine, and the only live host
  with room turned it down because no engine answers there
- **THEN** the lead starts the run on the pool
  (`a_host_that_turned_the_run_down_leaves_it_to_the_pool` in
  `crates/sluice-conformance/tests/engine.rs`)

#### Scenario: A host's systems name the run's
- **WHEN** a run needs `linux-x64-big`, a second name for the system the
  hosts are, and a live host with room whose `[runs] systems` names
  `linux-x64` and `linux-x64-big`, trusted by `main`, is `linux-x64`
- **THEN** that host claims the run and no job starts on the pool
  (`a_host_whose_systems_name_the_runs_takes_it_before_the_pool` in
  `crates/sluice-conformance/tests/peers.rs`)
