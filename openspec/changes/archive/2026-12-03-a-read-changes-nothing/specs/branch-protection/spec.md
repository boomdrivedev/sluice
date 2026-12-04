# Spec Delta

## MODIFIED Requirements

### Requirement: The hook runs the sluice that installed it
The hook SHALL run the sluice that installed it, by the path it was
installed with, never a `sluice` found where the command that ran git
looks for one, since what the hook refuses may not turn on who ran git.
Every command of sluice that changes something in a repository SHALL
re-install the hook there for itself where sluice's hook stands for
another sluice; a read SHALL leave the hook as it stands. A repository
with no sluice hook gets one only from `sluice protect`, `submit`,
`wait`, `step` and `run` (1, 124; `the-hook-runs-the-sluice-that-installed-it`,
`a-read-of-sluice-changes-nothing`).

#### Scenario: A sluice on the caller's PATH is not the one that judges
- **WHEN** the hook was installed by `sluice protect`, and someone whose `PATH` holds first another program called `sluice` that exits 0 having read nothing runs `git update-ref refs/heads/bolt/x <unit/a's revision>`
- **THEN** git fails with the installed sluice's refusal and `bolt/x` is where it was

#### Scenario: A newer sluice's next command re-installs the hook
- **WHEN** the hook names a sluice at one path, and a sluice at another path runs `sluice exec main -- true` in the repository
- **THEN** the hook names the second sluice's path, the hook chained beside it is unchanged, and the command says nothing of the hook

#### Scenario: A read leaves the hook as it stands
- **WHEN** the hook names a sluice at one path, and a sluice at another path runs `sluice status` in the repository
- **THEN** the hook still names the first sluice's path

#### Scenario: A removed hook is not put back by a reading command
- **WHEN** `sluice protect --remove` took the hook out and someone runs `sluice status` in the repository
- **THEN** the repository still has no sluice hook
