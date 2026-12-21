## MODIFIED Requirements

### Requirement: The overview shows hosts and their room
`sluice overview` SHALL show, for a repository whose state is on its
remote, each host's signer, systems, runs held, and the cores and memory
its runs hold of its allocation, by its last sign of life, and mark a
host whose sign of life has lapsed. Where a host's runs hold no memory,
its line SHALL say memory is not declared. `--json` SHALL give each
host's `allocation` and `holds`, each `{cores, memory}`, memory in bytes.

#### Scenario: A host gone quiet
- **WHEN** host A has not rewritten its sign of life for the bound
- **THEN** `sluice overview` marks host A lapsed and shows none of its room as free

#### Scenario: A host's cores and memory
- **WHEN** the box's last sign of life gives an allocation of twelve
  cores and 48 GiB, and one run holding eight cores and 12 GiB
- **THEN** `sluice overview` shows the box with one run held and eight
  of twelve cores and 12G of 48G held, and `--json` gives its
  `allocation` and `holds`

#### Scenario: A host whose runs declare no memory
- **WHEN** the box's last sign of life gives an allocation of twelve
  cores and 48 GiB, and one run holding four cores and no memory
- **THEN** `sluice overview` shows the box with `4 of 12 cores held,
  memory not declared`, and no `0B of 48G`
  (`overview_says_a_hosts_memory_is_not_declared` in
  `crates/sluice/tests/cli.rs`)
