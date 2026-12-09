## ADDED Requirements

### Requirement: A hand-over passes a session's exec on

A host process that hands over while it runs a `sluice exec` SHALL pass it to the next host process from where it had got. Its command SHALL continue, its client SHALL read the rest of the command's output and its exit on the connection it opened, and its run SHALL count toward the next host process's bound. The client SHALL not run the exec again, and the hand-over SHALL wait for no run to end. (`sluices-runs-end-with-its-host-process@8c04415934c9`)

#### Scenario: An upgrade while a session's command runs

- **WHEN** a host process runs `sluice exec main -- <command>` for a session's worktree, and a command of a newer version asks it to hand over while the command runs
- **THEN** a host process of the newer version answers with the same pid, the command continues as its child, and the room counts its run
- **AND** the session's `sluice exec` prints the command's output from before and after the hand-over, exits with the command's exit code, and says nothing of the host process ending (`a_hand_over_passes_a_running_exec_on` in `crates/sluice/tests/end_to_end/resident.rs`)
