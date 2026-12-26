## REMOVED Requirements

### Requirement: A branch's queue has one home, written in its records

**Reason**: A branch's queue has no home that it moves between: its
records are in the store of the drive that registers its repository,
whatever its policy names.

**Migration**: `drive-store` says which store holds a branch's records.

### Requirement: Every process reads the home from the records

**Reason**: A branch's queue has no home that it moves between: its
records are in the store of the drive that registers its repository,
whatever its policy names.

**Migration**: `drive-store` says which store holds a branch's records.

### Requirement: One queue in two homes is told apart from a queue not yet moved

**Reason**: A branch's queue has no home that it moves between: its
records are in the store of the drive that registers its repository,
whatever its policy names.

**Migration**: `drive-store` says which store holds a branch's records.

### Requirement: A move is written in the current home and opens no combination until the runs under test end

**Reason**: A branch's queue has no home that it moves between: its
records are in the store of the drive that registers its repository,
whatever its policy names.

**Migration**: `drive-store` says which store holds a branch's records.

### Requirement: A move carries every live submission with its number and state, and closes the old home with a pointer

**Reason**: A branch's queue has no home that it moves between: its
records are in the store of the drive that registers its repository,
whatever its policy names.

**Migration**: `drive-store` says which store holds a branch's records.

### Requirement: A move stopped halfway is finished by the next round

**Reason**: A branch's queue has no home that it moves between: its
records are in the store of the drive that registers its repository,
whatever its policy names.

**Migration**: `drive-store` says which store holds a branch's records.

### Requirement: A branch comes home to each host's own files

**Reason**: A branch's queue has no home that it moves between: its
records are in the store of the drive that registers its repository,
whatever its policy names.

**Migration**: `drive-store` says which store holds a branch's records.

### Requirement: A submission whose host never takes it home stays readable

**Reason**: A branch's queue has no home that it moves between: its
records are in the store of the drive that registers its repository,
whatever its policy names.

**Migration**: `drive-store` says which store holds a branch's records.

### Requirement: A carried submission keeps its number

**Reason**: A branch's queue has no home that it moves between: its
records are in the store of the drive that registers its repository,
whatever its policy names.

**Migration**: `drive-store` says which store holds a branch's records.

### Requirement: A carried number the new home holds takes the next one

**Reason**: A branch's queue has no home that it moves between: its
records are in the store of the drive that registers its repository,
whatever its policy names.

**Migration**: `drive-store` says which store holds a branch's records.

### Requirement: A closed home keeps its history

**Reason**: A branch's queue has no home that it moves between: its
records are in the store of the drive that registers its repository,
whatever its policy names.

**Migration**: `drive-store` says which store holds a branch's records.

### Requirement: No setting names how a queue runs

**Reason**: A branch's queue has no home that it moves between: its
records are in the store of the drive that registers its repository,
whatever its policy names.

**Migration**: `peer-lead` states it, under the same name.

### Requirement: A branch's status names its home and its move

**Reason**: A branch's queue has no home that it moves between: its
records are in the store of the drive that registers its repository,
whatever its policy names.

**Migration**: `drive-store` says which store holds a branch's records.

### Requirement: A carry leaves each delivery in its store

**Reason**: A branch's queue has no home that it moves between: its
records are in the store of the drive that registers its repository,
whatever its policy names.

**Migration**: `drive-store` says which store holds a branch's records.
