# Spec Delta

## MODIFIED Requirements

### Requirement: A listing of previews or a wait starts no queue

`sluice previews` and `sluice wait` SHALL start no queue. Where the host serves no queue of the repository, `sluice host` SHALL note nothing, put back no hook, make none of the queue's state and take no pass for either. `sluice previews` SHALL say that the repository has no queue on this host and exit 0, and `--json` SHALL print `[]`. `sluice wait` SHALL say that there is nothing to wait for and exit 1. (`a-read-of-sluice-changes-nothing`)

#### Scenario: A listing and a wait in a repository with no queue

- **WHEN** `sluice host` runs, its index lists no repository, no drive of the host registers one, and `sluice previews`, `sluice previews --json` and `sluice wait main` run in a worktree of a repository with a policy
- **THEN** the listing says `no previews: this repository has no queue on this host` and exits 0, its JSON is `[]`, and the wait says that there is nothing to wait for and exits 1
- **AND** the index, sluice's state in the repository, the hook and the refs are as they were
  (`a_listing_or_a_wait_starts_no_queue` in `crates/sluice/tests/end_to_end/commands.rs`)

#### Scenario: What a listing and a wait say

- **WHEN** `sluice host` answers a listing or a wait of a repository that its index does not list and its drives do not register, with `--json` or without
- **THEN** the wait's error document is of kind `not_found`, and names `sluice submit <branch>` where the wait names a branch
- **AND** a repository that the index lists is answered as before, and one that the host serves for a drive that registers it is answered the same way
  (`a_listing_or_a_wait_of_a_repository_with_no_queue_says_so` in `crates/sluice/src/host_process/no_queue.rs`)

#### Scenario: An index that cannot be read

- **WHEN** `sluice host` cannot read its index as it answers a listing or a wait
- **THEN** the command starts no queue, says what could not be read, and exits 3
  (`an_index_that_cannot_be_read_starts_no_queue` in `crates/sluice/src/host_process/no_queue.rs`)
