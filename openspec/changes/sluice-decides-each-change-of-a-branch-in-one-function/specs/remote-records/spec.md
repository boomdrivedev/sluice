## REMOVED Requirements

### Requirement: A policy with signers keeps a remote branch's state on the remote

**Reason**: A branch's records and its signed results are in the store
of its drive, and no ref on its remote holds them.

**Migration**: `drive-store` and `run-records` say where they are.

### Requirement: The branch's state is one ref written only from the version read

**Reason**: A branch's records and its signed results are in the store
of its drive, and no ref on its remote holds them.

**Migration**: `decision-events` says when a decision stands.

### Requirement: The signers' runs are read as new as the state beside them

**Reason**: A branch's records and its signed results are in the store
of its drive, and no ref on its remote holds them.

**Migration**: `drive-store` and `run-records` say where they are.

### Requirement: Each signer's runs have a ref of their own

**Reason**: A branch's records and its signed results are in the store
of its drive, and no ref on its remote holds them.

**Migration**: `drive-store` and `run-records` say where they are.

### Requirement: A failed result's output is kept on the remote

**Reason**: A branch's records and its signed results are in the store
of its drive, and no ref on its remote holds them.

**Migration**: `failed-check-output` and `failed-output` say where a
failure's output is, and for how long.

### Requirement: The state is readable from any host while another is unreachable

**Reason**: A branch's records and its signed results are in the store
of its drive, and no ref on its remote holds them.

**Migration**: `branch-reads` says what a read shows.

### Requirement: A refused ask stops a round's acts alone

**Reason**: A branch's records and its signed results are in the store
of its drive, and no ref on its remote holds them.

**Migration**: `remote-branch` states it, under the same name.

### Requirement: The signers a branch's records count are read from its revision on the remote

**Reason**: A branch's records and its signed results are in the store
of its drive, and no ref on its remote holds them.

**Migration**: `run-signing` states it, in "The signers a branch counts
are read from its revision on the remote".

### Requirement: A branch's runs are verified with its own policy's signers alone

**Reason**: A branch's records and its signed results are in the store
of its drive, and no ref on its remote holds them.

**Migration**: `run-signing` states it, in "The signers a branch counts
are read from its revision on the remote".
