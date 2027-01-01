# check-credentials Specification

## Purpose
Keeps the credentials of a computer from every check that sluice runs on
it, while the checks keep what they need: their toolchains, their caches,
their own folder and the network that the policy allows
(`a-check-never-reaches-a-credential-of-its-host`,
`an-open-run-is-never-confined-and-every-open-run-has-one-grant`).

## Requirements

### Requirement: One list names every place that a credential lies in

sluice SHALL hold one list of the places in which a computer keeps its
credentials, each with its name and the reason that no check needs it, in
`crates/sluice/src/credentials.rs`. A check's run SHALL reach none of
them under any executor: no file of the list, by its path or by a link,
nor the system's key store, nor the socket of an agent that holds keys,
nor the socket on which sluice's host process takes commands.
The refusal SHALL stand over all else that the run's profile opens.

#### Scenario: Each place of the list

- **WHEN** a check in the sandbox, and one under the open executor, reads
  a file in each place of the list, asks a key store for a key and
  connects to an agent's socket
- **THEN** the system refuses each, and the check reads any other file of
  the home
  (`a_check_in_the_sandbox_or_out_of_it_reaches_no_credential` in
  `crates/sluice/tests/end_to_end/processes.rs`)

#### Scenario: Two computers with one list

- **WHEN** two computers keep one list, in two homes, one with a signing
  key of its own
- **THEN** a sandboxed run has one grant on both
  (`one_list_is_one_text_of_the_grant_wherever_the_home_is` in
  `crates/sluice/src/credentials.rs`)

### Requirement: A place under the home is kept in each home

Each place of the list, and of `[credentials] deny`, that is given by `~`
SHALL be kept from every run in three homes: the one that sluice was started
with, the one that the run's checks get, of the command that asked for it,
and that of the account, whose rights the checks have. Each place is kept
one by one, and no home as a whole.

#### Scenario: Three homes, one inside another

- **WHEN** sluice is started with a home inside its account's, a command
  with a third one asks for a check, in the sandbox and under the open
  executor, and the check reads a file in each place in all three
- **THEN** the system refuses each, the check reads any other file of each
  home and writes in sluice's own where its executor lets it, and a refusal
  is said by the credential's name
  (`a_check_in_the_sandbox_or_out_of_it_reaches_no_credential_of_any_home`
  in `crates/sluice/tests/end_to_end/processes.rs`)

#### Scenario: What each system is told

- **WHEN** a run's hold is written on macOS and on Linux
- **THEN** it names each place in each home, beside the folders that the
  person's variables moved
  (`each_place_is_kept_in_the_accounts_home_too`,
  `each_place_is_kept_in_the_home_of_the_command_that_asked` and
  `bubblewrap_hides_a_place_in_the_accounts_home_too` in
  `crates/sluice/src/credentials.rs`)

#### Scenario: One grant however many homes

- **WHEN** one sluice runs with its account's home and another with a home
  of its own, both with one list and one `deny`
- **THEN** a sandboxed run has one grant under both, so each counts the
  other's results (`each_place_is_kept_in_the_accounts_home_too`)

### Requirement: The folders that the asking command moved are kept too

Where `XDG_CONFIG_HOME`, `XDG_DATA_HOME`, `XDG_CACHE_HOME`,
`XDG_RUNTIME_DIR` or `DOCKER_CONFIG` of the command that asks for a run is a
whole path, each place of the list that lies in such a folder SHALL be kept
from the run there too, beside sluice's own. So SHALL the socket that its
`SSH_AUTH_SOCK` names.

#### Scenario: A command with folders of its own

- **WHEN** a command whose variables name folders that sluice's own do not
  asks for a check, in the sandbox and under the open executor, and the
  check reads a file at a place of the list in each
- **THEN** the system refuses each, and once the run has ended the refusal is
  said by the credential's name and not by its path
  (`a_check_in_the_sandbox_or_out_of_it_reaches_no_credential_of_any_home`
  in `crates/sluice/tests/end_to_end/processes.rs`, and
  `each_place_is_kept_in_the_home_of_the_command_that_asked` in
  `crates/sluice/src/credentials.rs`)

### Requirement: What the asking command moved is no variable of the run

The command SHALL send the variables that say where its credentials lie only
to have them kept, and the run's record SHALL hold them beside the run's
environment. None SHALL reach that environment by it: a run that may reach
the container engine gets `DOCKER_CONFIG` for the engine's client alone.

#### Scenario: A check looks for the variables

- **WHEN** a command whose own variables name such folders asks for a check
- **THEN** the check finds none of them set
  (`a_check_in_the_sandbox_or_out_of_it_reaches_no_credential_of_any_home`)

### Requirement: The account's home comes from the system's record of users

sluice SHALL read the home of its account from the system's own record of
users. No variable SHALL give it in a release. Where the record gives no
home by a whole path, runs SHALL start, kept from the places in the other
homes, and `sluice status` SHALL warn of it with the reason.

#### Scenario: An account with no home

- **WHEN** the record has no account, one with an empty or a relative home,
  or does not read
- **THEN** a run starts and is kept from the places of the home that sluice
  was started with, and the status of the host and of a branch warn of it
  (`a_record_of_users_gives_a_home_or_says_why_it_gives_none` in
  `crates/sluice/src/instance.rs`,
  `bubblewrap_hides_a_place_in_the_accounts_home_too`, and
  `a_status_says_that_the_system_gives_no_home_for_the_account` in
  `crates/sluice/tests/in_process/cli.rs`)

### Requirement: What the homes cannot hold together is refused

A `deny` given by `~` SHALL be refused, naming the key, where in any home it
holds the whole home that sluice was started with. So SHALL a
`[[credentials.give]]` file that lies in a place of any home. Where the home
is of the command that asked, which the settings are read without, the run
SHALL not start, and the command SHALL be told the same.

#### Scenario: Settings under two homes

- **WHEN** the settings of a sluice with a home inside its account's name a
  `deny` that holds that home from the account's, or a `give` of a file that
  the list or `deny` holds there
- **THEN** each is refused, naming the key
  (`a_deny_under_the_home_is_read_in_the_accounts_too` in
  `crates/sluice/src/instance.rs`)

#### Scenario: A home that only the command has

- **WHEN** a command asks for a check with a home that a `deny` holds, or in
  which the file given to its repository is a place of the list
- **THEN** the run does not start and the reason names the key
  (`a_run_is_refused_a_home_that_the_settings_cannot_be_read_in` in
  `crates/sluice/src/credentials.rs`)

### Requirement: The system's folder of running services is kept beside a moved one

On Linux each socket of the list in the folder of the user's running
services SHALL be kept from every run in the one that `XDG_RUNTIME_DIR`
names and in the system's own, `/run/user/` and the user's number.

#### Scenario: A moved folder of running services

- **WHEN** `XDG_RUNTIME_DIR` names another folder than the system's
- **THEN** a run is kept from the sockets in both, under one grant
  (`the_systems_folder_of_running_services_is_kept_beside_a_moved_one` in
  `crates/sluice/src/credentials.rs`)

### Requirement: No run reaches the socket on which sluice takes commands

The host process SHALL take commands on one socket, which no run reaches
under any executor, and SHALL judge no asker by the process it is. A
command that a run keeps from it SHALL fail at once, start no host process,
and say which socket it is and to run the command outside the run. A run
SHALL be kept from the command socket of every host process of the user's
that answers as the run starts, whatever its state folder.

#### Scenario: A sluice command in a run

- **WHEN** a check in the sandbox, and one under the open executor, connects
  to that socket and runs a sluice command
- **THEN** the connection is refused and the command says so
  (`a_check_in_the_sandbox_or_out_of_it_reaches_no_socket_but_the_hooks` in
  `crates/sluice/tests/end_to_end/processes.rs`, and
  `a_command_kept_from_the_socket_says_so_and_starts_no_host` in
  `crates/sluice/src/host_process/client.rs`)

#### Scenario: Another state folder's host process

- **WHEN** a second host process of the user's answers, with a state folder
  of its own, and a run starts
- **THEN** the run is kept from its socket too, and from none that nobody
  answers on (`a_run_is_kept_from_every_answering_host_process` in
  `crates/sluice/src/credentials.rs`)

### Requirement: A run finds its host process where the state folder was moved

A run gets no `XDG_STATE_HOME`. Where the person set one for sluice, a run
SHALL be told of it in `SLUICE_RUN_STATE`, and sluice's commands in the run
SHALL look for the host process there, so they start no other. A check that
sets `XDG_STATE_HOME`, or a home of its own, SHALL reach the host process of
its own. git's hook asks the service that installed it.

#### Scenario: A moved state folder

- **WHEN** the host's `XDG_STATE_HOME` is not `~/.local/state` and a run's
  sluice command looks for the host process
- **THEN** it looks in the moved folder
  (`a_run_is_told_of_a_moved_state_folder` in
  `crates/sluice/src/credentials.rs`, and
  `a_command_in_a_run_finds_its_hosts_moved_state_folder` in
  `crates/sluice/src/host_process/client.rs`)

### Requirement: The hook's socket is no tool's socket

A tool's socket is one on which a tool takes a command or gives what it
holds. A socket that takes only git's question whether a write is allowed,
and answers yes or no, is none, so a run MAY reach it. Those of sluice's git
hook SHALL take and give nothing else.

#### Scenario: A command on the hook's socket

- **WHEN** a command of sluice's is sent to the hook's common socket or to a
  run's door
- **THEN** it is refused (`the_hooks_socket_takes_its_transaction_alone` in
  `crates/sluice/src/host_process/mod.rs`)

### Requirement: The host's settings name the sockets of the other tools

The host's settings SHALL name the sockets of the other tools, in
`[credentials] deny`. Sluice names no tool but an agent that holds keys. A
socket that is not there is no tool's socket to sluice
(`a-check-never-reaches-a-credential-of-its-host@9a19d6c34b60`).

#### Scenario: A tool's socket that the settings name

- **WHEN** a check under the open executor connects to a socket in a folder
  of `deny`, and to one that the settings do not name
- **THEN** the first is refused and the second answers
  (`a_check_in_the_sandbox_or_out_of_it_reaches_no_socket_but_the_hooks`)

### Requirement: git's hook asks on a socket of its own

The host process SHALL take the transactions of sluice's git hook on a
second socket, in a folder apart, which SHALL refuse every other request
and SHALL answer one request a connection.
The hook SHALL ask there outside a run and in an open one, so an open run's
write is judged as a person's is, in any repository. In a sandboxed run it
SHALL ask at the run's own door. Where it reaches no host process, the
write SHALL be refused with the reason, never let through.

#### Scenario: A write from inside a run

- **WHEN** a check in the sandbox, under each value of `network`, and one
  under the open executor, writes to a branch of its own and to a protected
  one
- **THEN** its own branch moves, and the protected one is refused in the
  hook's words
  (`a_sandboxed_run_writes_its_own_repository_by_a_door_of_its_own` in
  `crates/sluice/tests/end_to_end/processes.rs`, and
  `a_check_in_the_sandbox_or_out_of_it_reaches_no_socket_but_the_hooks`)

#### Scenario: Another request on the hook's socket

- **WHEN** a request that is no transaction of the hook's comes by its
  socket
- **THEN** it is refused before anything is made of it
  (`the_hooks_socket_takes_its_transaction_alone` in
  `crates/sluice/src/host_process/mod.rs`, and
  `the_hooks_socket_answers_one_transaction_and_nothing_else` in
  `crates/sluice/tests/end_to_end/processes.rs`)

#### Scenario: A host process with no socket for the hook

- **WHEN** the hook finds only the one socket of an older sluice's host
  process
- **THEN** outside a run it is judged there
  (`the_hook_asks_on_its_own_socket_and_an_older_host_on_its_one`), and in
  a run its write is refused with the reason
  (`a_command_kept_from_the_socket_says_so_and_starts_no_host`), both in
  `crates/sluice/src/host_process/client.rs`

### Requirement: The host's log holds no word that a connection chose

What a connection sends that does not read SHALL be said on the host's log by
a phrase of sluice's own and its length alone, on each socket.

#### Scenario: A hello that does not read

- **WHEN** a connection's first line is no hello of sluice's
- **THEN** the host's log says that a hello of so many bytes does not read, and
  holds no word of it
  (`a_hello_that_does_not_read_is_told_by_its_length_alone` in
  `crates/sluice/src/host_process/mod.rs`)

### Requirement: A sandboxed run has a door bound to its repository

The host process SHALL open one socket for each sandboxed run, its door.
The door SHALL take what the hook's common socket takes, and SHALL be bound
to the repository of the run's checkout, which the host process reads from
the run's folder, once as the door opens, and from nothing that is asked. The run
SHALL reach its own door and neither the common socket nor another run's
door.

#### Scenario: A checkout's git directory replaced

- **WHEN** a run of a plain clone puts a link to another repository in the
  place of the clone's git directory
- **THEN** its door stays bound to the clone's
  (`a_door_stays_bound_to_the_repository_it_was_opened_for` in
  `crates/sluice/src/host_process/doors.rs`)

#### Scenario: Two runs of one repository at once

- **WHEN** two sandboxed runs of one repository go on at once, and one ends
- **THEN** each had a door of its own, and the other's still answers
  (`each_run_has_a_door_bound_to_its_repository_and_closed_with_it` in
  `crates/sluice/src/host_process/doors.rs`)

### Requirement: The host process decides on each transaction at a door

The host process SHALL decide on each transaction that comes to a run's
door (`the-git-hook-asks-sluice-host@33bf194a52c8`). A write in the
repository of the run's checkout, or in one that this host has a queue for,
SHALL be judged and recorded as any write is, wherever that repository lies.
For any other the decision SHALL be that sluice lands on no such repository
here: the write passes, unjudged and unrecorded.

#### Scenario: A repository that the host lands on, inside the checkout

- **WHEN** a sandboxed check writes to a protected branch of a repository
  that the host has a queue for, cloned into the check's checkout, and makes
  the same write in a clone of its own beside it
- **THEN** the first is refused and counted in that repository's records, and
  the second passes
  (`a-session-submits-a-head-and-never-moves-a-branch@45520757d788`,
  `a_sandboxed_run_writes_its_own_repository_by_a_door_of_its_own` in
  `crates/sluice/tests/end_to_end/processes.rs`)

#### Scenario: A repository that a test makes

- **WHEN** a check commits in a repository in its checkout's `target` folder
  and in one that it makes under `SLUICE_TMP`, sluice's hook running in each
- **THEN** each commit passes under each value of `network`, and under the
  open executor
  (`a_runs_door_judges_its_own_repository_and_each_that_the_host_lands_on` in
  `crates/sluice/src/host_process/transaction.rs`, and
  `a_sandboxed_run_writes_its_own_repository_by_a_door_of_its_own`)

#### Scenario: A repository that the host lands on none of and cannot open

- **WHEN** a check writes in a repository of its own whose configuration the
  host process cannot read
- **THEN** the write passes, unjudged, since what the repository is needs none
  of its configuration
  (`a_runs_door_judges_its_own_repository_and_each_that_the_host_lands_on`)

#### Scenario: A second repository of the host

- **WHEN** a sandboxed run, under each value of `network`, writes to a
  protected branch and to another of a repository outside the folders it may
  write, and an open run writes to that protected branch
- **THEN** the system refuses the sandboxed run's as git takes the ref's
  lock, before sluice's hook asks, each ref stays where it was, and no record
  says anything of it; the open run's is judged, refused and recorded
  (`a_sandboxed_run_writes_its_own_repository_by_a_door_of_its_own`)

### Requirement: A repository is found as git finds it

At a door the host process SHALL find the repository of a transaction as git
finds it, one with no `objects` folder of its own among them, as git allows
where `GIT_OBJECT_DIRECTORY` names its objects.

#### Scenario: A repository whose objects lie elsewhere

- **WHEN** a check commits in a repository that it made in its checkout, with
  no `objects` folder and its objects named by `GIT_OBJECT_DIRECTORY`
- **THEN** the commit passes, judged as neither the checkout's nor one that
  cannot be found
  (`a_runs_door_judges_its_own_repository_and_each_that_the_host_lands_on` in
  `crates/sluice/src/host_process/transaction.rs`, and
  `a_repository_with_its_objects_elsewhere_is_found` in
  `crates/sluice/src/profiles/git_read.rs`)

### Requirement: A door has a bound on its connections

A door SHALL have at most sixteen connections open at once. One past them
SHALL wait and take no descriptor of the host process, and the hook SHALL
refuse its write where it is not answered in ten seconds.

#### Scenario: More connections than the bound

- **WHEN** a run holds sixteen connections open at its door and makes one more
- **THEN** the host process takes the last only once another is closed, and
  another run's door answers meanwhile
  (`a_door_takes_so_many_connections_at_once_and_no_more` in
  `crates/sluice/src/host_process/doors.rs`)

### Requirement: A sandboxed run's write that cannot be judged is refused

A write at a run's door that the host process cannot judge SHALL be refused,
whatever the reason, and whoever ran it told what the host process found
(`the-protection-passes-what-it-cannot-read-said-once`). A repository that it
cannot find, or cannot look up in its own list, SHALL count as one that it
serves. So SHALL one that it does not know, at a door that opened while it
could not read which repositories it serves. No record SHALL hold such a
refusal.

#### Scenario: Settings, a policy or a repository that does not read

- **WHEN** the host's settings, the branch's policy or the repository does not
  read, or the judgment ends, for a write that a sandboxed check makes in a
  repository that the host serves
- **THEN** the write is refused in the words of what the host process found
  (`a_transaction_with_no_descriptor_to_read_it_is_refused` and
  `a_refusal_is_said_and_recorded_in_the_branchs_log` in
  `crates/sluice/src/protect.rs`, and
  `a_runs_door_judges_its_own_repository_and_each_that_the_host_lands_on`)

#### Scenario: The host's list does not read

- **WHEN** the host process cannot read its own list, and a transaction of
  another repository than the run's own comes to its door, then one of its own
- **THEN** the first is refused in words that say so, and the second is judged
  without that list
  (`a_runs_door_judges_its_own_repository_and_each_that_the_host_lands_on`)

### Requirement: A write that the host has no descriptor to judge is refused

Where the host process may open no more files, a write that it so cannot
judge SHALL be refused on each socket: in its own words where it can still
answer, and by the hook, after ten seconds, where it cannot take the
connection (`the-git-hook-asks-sluice-host@33bf194a52c8`). Such a write is
none of those that pass unread
(`the-protection-passes-what-it-cannot-read-said-once`).

#### Scenario: No descriptor left

- **WHEN** the host process may open no more files, and a transaction of the
  run's own repository, or of another, comes to a door
- **THEN** each is refused, and once files open again the first is judged
  (`a_door_lets_no_write_go_for_want_of_a_descriptor` in
  `crates/sluice/src/host_process/transaction.rs`, and
  `a_transaction_with_no_descriptor_to_read_it_is_refused` in
  `crates/sluice/src/protect.rs`)

### Requirement: A shortage of descriptors is known where it arises

A read that failed for want of a descriptor SHALL count as such though files
open again by the time it is answered. A socket that gives the host process
no connection SHALL be asked again only after a tenth of a second.

#### Scenario: A shortage that is over

- **WHEN** a read of the repository fails for want of a descriptor, and one is
  free again before the host process answers
- **THEN** the failure is known for a shortage still
  (`a_failure_keeps_the_shortage_that_it_came_of` in
  `crates/sluice/src/descriptors.rs`)

### Requirement: The host knows a repository by what it is, never by its path

At a door the host process SHALL compare the device and the inode of the
repository's common git directory, and on Linux, which may give an inode
again, the time at which it was made, with those of the run's own, read as the
door opened, and with those of each repository that it serves: one that a
command which changes it noted on this host, or that the host's drives
register. It SHALL read no record and no policy to find out.

#### Scenario: A repository noted by a link

- **WHEN** the host's list holds a repository by a link to it, one by its own
  path and one that is gone
- **THEN** the first two are found by what they are, and the third and one
  that is not on the list are not
  (`a_listed_repository_is_found_by_what_it_is` in
  `crates/sluice/src/host_process/index.rs`)

### Requirement: The host knows a repository that a run renamed

The host process SHALL read what each repository that it serves is before a run
starts, and SHALL keep it while the host process lives and in `host/served`,
which the next host process reads where a run goes on past the last, so one
that a run renames is known still. The sandbox SHALL keep a run from writing
outside its place, whatever a door decides
(`a-sandboxed-run-writes-only-where-its-profile-allows@4735b5caf8bd`).

#### Scenario: A host process that starts after the rename

- **WHEN** a run renamed a repository that the host serves, and another host
  process starts while a run goes on
- **THEN** it knows the repository; and while `host/served` does not read, a
  door opens as one that opened while the host could not read what it serves
  (`a_renamed_repository_is_known_to_the_next_image` in
  `crates/sluice/src/host_process/index.rs`)

#### Scenario: Another path to a repository

- **WHEN** a transaction at a door names the run's own repository, or one that
  the host has a queue for, by a link, by the path through its volume on
  macOS, or by the name that the run gave it since the door opened
- **THEN** it is judged, a refusal is counted in that repository's records
  whatever the run called it, and the host's log names it by the path that the
  host knows
  (`a_runs_door_knows_a_repository_by_any_path_to_it` in
  `crates/sluice/src/host_process/transaction.rs`, and
  `a_sandboxed_run_writes_its_own_repository_by_a_door_of_its_own` in
  `crates/sluice/tests/end_to_end/processes.rs`)

### Requirement: A door is open while its run is

The host process SHALL open a run's door before the run starts, SHALL
close it with the run, and SHALL open it again while the run's release
command runs. An open run SHALL have none, since it is confined in nothing
else. A sandboxed run that no host process starts, as a pool's job starts
one, SHALL have none, and reaches no socket of the hook's.

#### Scenario: A run that goes on past its host process's image

- **WHEN** the host process starts afresh in place while a sandboxed run
  goes on
- **THEN** the new image opens the run's door again at the same path, for
  the same repository, and closes it once the run has ended
  (`a_host_started_afresh_opens_the_doors_of_its_runs_again`), and a write
  that the run makes meanwhile asks again until the door answers, for ten
  seconds (`a_sandboxed_runs_hook_asks_at_its_door_alone` in
  `crates/sluice/src/host_process/client.rs`)

### Requirement: A door lies where no run writes

A door SHALL lie beside the hook's common socket, in a folder that no
sandboxed run writes, named by a digest of the run's folder: that folder's
own path can be longer than the 104 bytes that macOS gives a socket's. The
run SHALL be told of it in `SLUICE_RUN_DOOR`.

#### Scenario: A path that is too long

- **WHEN** a run's folder is deeper than a socket's path may be
- **THEN** its door's path is as short as any other's; and where a door
  cannot be opened, the host's log says why, the run goes on, and its git
  writes to no branch
  (`a_doors_path_fits_a_socket_whatever_the_runs_folder`)

### Requirement: A sandboxed run reaches no server's socket that it is not given

A sandboxed run SHALL be refused every unix socket, whatever its `network`
says, but these: those in a folder it may write, unless `network` is
`false`; the container engine's, where the policy says `docker = true`;
those that the host's settings give as a cache's `socket`; and its own
door for the git hook, which is no network of the check's. Where `network` is unset or `true` it SHALL also reach the
name resolver's, the system log's and the Nix daemon's.

#### Scenario: Each network

- **WHEN** a sandboxed run's profile is written under each `network`, with
  the container engine and without it
- **THEN** the refusal of every socket stands before each rule that opens
  one, and only those named above are opened
  (`a_sandboxed_run_is_refused_every_other_socket` in
  `crates/sluice/src/profiles/checks.rs`)

#### Scenario: A server's socket

- **WHEN** a sandboxed check connects to a server's socket outside its
  folders, to one that the settings give and to one of its own
- **THEN** the first is refused and the others answer
  (`a_check_in_the_sandbox_or_out_of_it_reaches_no_socket_but_the_hooks`)

### Requirement: A sandboxed run starts no job of launchd and reads none

On macOS a sandboxed run SHALL start no job of the user's launchd by a
command, a message to its service or a notification, and SHALL read none,
whichever program asks. Each try SHALL be refused at once. One function
SHALL write the lines for each check, `sluice exec`, preview, release command
and copy of a run's files
(`a-check-never-reaches-a-credential-of-its-host@9a19d6c34b60`). An open run
SHALL have none of them.

#### Scenario: An idle job

- **WHEN** a job of the test's own stands loaded and idle, in the domain of
  the user's login and in their own, and a sandboxed check asks for it by
  `launchctl`, looks up its service and posts its notification
- **THEN** it never starts and nothing of its environment is read, and from
  outside it starts and tells it
  (`a_check_in_the_sandbox_starts_and_reads_no_job_of_launchd` in
  `crates/sluice/tests/end_to_end/processes.rs`)

#### Scenario: One text

- **WHEN** a sandboxed profile is written under each `network`, and for the
  copy of a run's files
- **THEN** each holds the same lines, before the credentials' own
  (`a_runs_profile_keeps_it_from_each_job_of_launchd` in
  `crates/sluice/src/profiles/checks.rs`)

### Requirement: A sandboxed run finds the services that a build needs

On macOS a sandboxed run SHALL find a service of launchd's only by a name
that begins with `com.apple.`, inside an app's or a framework's own bundle,
or by which the processes of a Chromium that it started find each other. Of
these it SHALL find neither the two that pass on notifications nor the one
that registers an app's jobs. It SHALL read a process outside the run as
before.

#### Scenario: A build in the sandbox

- **WHEN** a sandboxed check compiles, links and signs a program with no
  identity, starts it, commits with git and reads a process outside its run
- **THEN** each succeeds
  (`a_check_in_the_sandbox_starts_and_reads_no_job_of_launchd`)

### Requirement: What the sandbox leaves of launchd is said

The configuration reference SHALL name what of launchd macOS gives no way to
refuse a sandboxed run, or a run needs: macOS's own services, a job that
waits on a port of localhost, on a path the run may write or at a socket it is given, and the steps
that equip a checkout.

#### Scenario: A person reads what is left

- **WHEN** a person reads what a sandboxed test reaches of launchd
- **THEN** the reference names each, with its reason

### Requirement: An open run is kept from the listed sockets alone

An open run SHALL be kept only from the sockets of the list and of
`[credentials] deny`, since it is confined in nothing else. Sluice names no
tool but an agent that holds keys. A socket of either that is removed and
bound again while the run goes on SHALL be kept from it still on macOS, and on
Linux where it lies in a folder that the list or `deny` names.

#### Scenario: A server's socket and an open run

- **WHEN** a check under the open executor connects to a server's socket,
  and to one in a folder of `deny`
- **THEN** the first answers and the second is refused
  (`a_check_in_the_sandbox_or_out_of_it_reaches_no_socket_but_the_hooks`)

#### Scenario: A listed socket bound again during an open run

- **WHEN** a socket in a folder of `deny` is removed and bound again while a
  check under the open executor runs on Linux
- **THEN** the check finds no socket there
  (`an_open_run_is_kept_from_a_socket_bound_again_in_a_listed_folder` in
  `crates/sluice/tests/end_to_end/processes.rs`)

### Requirement: Linux does not keep a socket listed by its own path once it is bound again

On Linux an open run SHALL be kept from a socket that is listed by its own
path until that socket is removed: the system then takes away what covered
the path, and the run reaches the one bound there next. Sluice's host
process's is such a socket, since its folder holds the scratch of every run.
It SHALL stay bound while the host process starts afresh in place. A run that
goes on past the end of its host process reaches the next one's.

#### Scenario: A socket that is listed by its own path, on Linux

- **WHEN** a socket that `deny` names itself is removed and bound again while
  a check under the open executor runs on Linux
- **THEN** the check found none there at its start and finds the new one,
  which is what Linux does not hold
  (`on_linux_an_open_run_finds_a_socket_listed_by_its_own_path_once_bound_again`
  in `crates/sluice/tests/end_to_end/processes.rs`)

### Requirement: A place is kept wherever its folder is

On macOS a run SHALL neither move, remove nor copy whole a folder above a
place of the list, and SHALL be kept from a file that comes into being
there during the run. A folder that `XDG_CONFIG_HOME`, `XDG_DATA_HOME`,
`XDG_CACHE_HOME` or `DOCKER_CONFIG` moved SHALL be kept where it is too.

#### Scenario: A folder above a place

- **WHEN** a check moves the folder that holds a place of the list, or
  copies that folder whole
- **THEN** it reads the place at no new path
  (`a_check_in_the_sandbox_or_out_of_it_reaches_no_credential`), and the
  profile names each folder above each place
  (`the_profile_refuses_every_place_of_the_list` in
  `crates/sluice/src/credentials.rs`)

### Requirement: A run takes no other user's rights

A run SHALL start no program that takes another user's or group's rights,
under any executor, since root reads every place of the list. On macOS
each profile SHALL refuse a program whose file's mode sets its user or
its group, as `sudo`, `su`, `login` and `doas`, and an open run's SHALL
except `/bin/ps` alone. On Linux bubblewrap gives this by itself: it sets
`no_new_privs` before it starts the run.

#### Scenario: sudo in a run

- **WHEN** a check in the sandbox, and one under the open executor, runs
  `sudo`
- **THEN** on macOS the system refuses to start it, and on Linux the run
  has `no_new_privs` set
  (`a_check_in_the_sandbox_or_out_of_it_reaches_no_credential` in
  `crates/sluice/tests/end_to_end/processes.rs`)

#### Scenario: The refusal is named

- **WHEN** macOS refused a failing check another user's rights
- **THEN** its words name the program that asked and no path, and say
  that a check runs without administrator rights
  (`a_credential_that_a_run_reached_for_is_named_and_never_shown` in
  `crates/sluice/src/profiles/refusals.rs`)

### Requirement: No service raises a run's rights

A run SHALL NOT ask the system's own service for another user's rights,
which needs no program that takes them. On macOS each profile SHALL
refuse the service that gives administrator rights, as `osascript` asks
it. On Linux the system bus and the service manager's sockets SHALL be
hidden from the run, since `no_new_privs` stops no service.

#### Scenario: The service for administrator rights

- **WHEN** a profile is written, and the system reports that it refused a
  run `com.apple.authd`
- **THEN** the profile refuses that service, and the refusal is named as
  another user's rights
  (`the_profile_refuses_every_place_of_the_list` and
  `a_refusal_names_the_credential_that_it_kept` in
  `crates/sluice/src/credentials.rs`)

#### Scenario: The system bus on Linux

- **WHEN** a check on Linux looks for the system bus's socket
- **THEN** it finds none
  (`a_check_in_the_sandbox_or_out_of_it_reaches_no_credential`)

### Requirement: A run signals nothing outside itself

A run SHALL send no signal to a process outside itself, under any executor,
and SHALL still end each process of its own, as sluice SHALL still end the
run. On macOS it SHALL also take no task port of such a process, set no
scheduling of it and suspend none.

#### Scenario: Both sides of a run

- **WHEN** a check in the sandbox, and one under the open executor, signals
  a process outside its run, then a child and a server of its own, and
  another runs over its limit
- **THEN** the process outside goes on, the check's own end, and sluice ends
  the run that is over its limit
  (`a_check_in_the_sandbox_or_out_of_it_signals_nothing_outside_its_run` in
  `crates/sluice/tests/end_to_end/processes.rs`)

#### Scenario: The rules of a profile

- **WHEN** a profile is written on macOS
- **THEN** it refuses the call that suspends a process, then every task
  port, every scheduling of a process and every signal, each but to the
  program itself and within its own sandbox, after every rule that allows
  more
  (`the_profile_refuses_every_place_of_the_list` in
  `crates/sluice/src/credentials.rs`)

#### Scenario: The control groups on Linux

- **WHEN** a check on Linux reads how its control groups are mounted
- **THEN** they are mounted to read alone, since bubblewrap binds them so
  (`a_check_in_the_sandbox_or_out_of_it_signals_nothing_outside_its_run`)

#### Scenario: A program built to be debugged

- **WHEN** a check on macOS asks for the task port of such a program outside
  its run, then for that of a child of its own
- **THEN** macOS refuses the first and gives the second
  (`a_check_takes_no_task_port_of_a_process_outside_its_run`)

#### Scenario: A release command that signals a server

- **WHEN** a check on macOS leaves a server running in a session of its own,
  and the release command signals it by its process ID and fails
- **THEN** sluice had ended the server before the command ran, and the
  failed release's words say that it has ended already
  (`a_release_command_that_signals_an_ended_server_is_told_so`)

#### Scenario: A refused signal is said

- **WHEN** macOS refused a failing check a signal, or a task port
- **THEN** its words name the program that tried, and no process outside
  the run (`a_refused_signal_names_no_process_outside_the_run` in
  `crates/sluice/src/profiles/refusals.rs`)

### Requirement: No run is told where an agent is

A run SHALL get no variable that names an agent which holds keys,
whatever the computer's settings declare.

#### Scenario: An agent of ssh

- **WHEN** `SSH_AUTH_SOCK` is set where sluice starts, and a cache's `env`
  could set it for a run
- **THEN** the run's environment does not hold it
  (`a_given_file_is_told_to_one_repository_and_every_run_is_kept_from_the_same`
  in `crates/sluice/src/credentials.rs`)

### Requirement: The computer's settings add to the list

`[credentials] deny` of the host's own settings SHALL add its files and
folders to what no check reaches, and nothing SHALL take a place from it.
A `deny` that holds the whole home SHALL be refused, naming the key.

#### Scenario: A file of the computer's own

- **WHEN** `deny` names a file
- **THEN** the runs of every repository are kept from it
  (`a_given_file_is_told_to_one_repository_and_every_run_is_kept_from_the_same`)

### Requirement: A credential is given to one repository's checks

Each `[[credentials.give]]` of the host's own settings SHALL name a
credential made for the checks of one repository: the runs of its
`repository` alone SHALL get its `variable`, holding the path of its
`file`. sluice SHALL never read the file, and SHALL keep every open run
from the same places whatever is given. No repository's policy SHALL name
a credential.

#### Scenario: A credential made for one repository

- **WHEN** the settings give a file to one of two repositories
- **THEN** only that one's runs get the variable, and both are kept from
  the same places
  (`a_given_file_is_told_to_one_repository_and_every_run_is_kept_from_the_same`
  in `crates/sluice/src/credentials.rs`)

### Requirement: No setting gives what the list keeps

The settings SHALL be refused, naming the key, where a given `file` lies
in or holds a place that no check reaches, and where its `variable` is
one that sluice or a cache sets.

#### Scenario: A credential that cannot be given

- **WHEN** a `give` names a file of the list, of `deny` or of sluice's own
  keys
- **THEN** the settings are refused, naming the file and what holds it
  (`a_credential_the_settings_cannot_give_is_refused` in
  `crates/sluice/src/instance.rs`)

### Requirement: A check that reached for a credential is told so by its name

Where the system reports what it refused a run, on macOS, sluice SHALL
say beside the fail of a check that the run reached for a credential of
the computer, by the credential's name and the program that reached, and
never by its path or its content. A place that `deny` adds is named as the
settings give it. The words SHALL name `[[credentials.give]]` as the way
to give a check a credential of its own.

#### Scenario: A check that reads a key

- **WHEN** a check fails after it was refused a file among the keys of ssh
- **THEN** its words name the keys of ssh, the program and
  `[[credentials.give]]`, and not the file
  (`a_credential_that_a_run_reached_for_is_named_and_never_shown` in
  `crates/sluice/src/profiles/refusals.rs`)

### Requirement: A refused socket is named with the way to it

Of a server's socket the words SHALL name the socket, or the place of
`deny` that holds it, and the way to it: the exact line that allows it, a
cache's `socket` in the computer's settings, or, for the container engine, `docker = true` on the
branch, saying that a submission which adds that line is tested without it;
for one in `deny`, taking it out there; for sluice's host process none, but to run
the command outside the run.

#### Scenario: A server's socket is named with the way to it

- **WHEN** macOS refused a failing check a server's socket, one in `deny`,
  or that of sluice's host process
- **THEN** its words name it and the way
  (`a_credential_that_a_run_reached_for_is_named_and_never_shown` and
  `a_check_in_the_sandbox_or_out_of_it_reaches_no_socket_but_the_hooks`)

### Requirement: Linux holds a run with bubblewrap

On Linux, sluice SHALL start each run in bubblewrap, found on its `PATH`,
with an empty folder over each folder of the list that is there, an empty
file over each other file or socket of it, and a view of the run's own
processes alone. It SHALL make nothing on the computer for a place that is
not there, so a file made or replaced during the run is not covered, and
the reference SHALL say so. The NixOS module SHALL install bubblewrap
with sluice.

#### Scenario: What is there is hidden

- **WHEN** a folder, a file in it, a file beside it and a missing path are
  hidden
- **THEN** the folder and the file beside it are covered, once each, and
  the missing path stays missing (`bubblewrap_hides_what_is_there` in
  `crates/sluice/src/credentials.rs`)

### Requirement: All that runs a repository's own code is held

Each step that equips a working copy, its setup among them, each question
that sluice asks the runner there, a command given to `sluice exec`, a
server kept up by one, a preview's command and the release command SHALL
be kept from the same places, since each runs the repository's own code.
On macOS the steps that fetch the tools reach one service of the system
that a check does not, and no key by it (spec `equip`, "The steps that
fetch the tools reach one service more than a check").

#### Scenario: A toolchain

- **WHEN** a policy's `[tests] toolchain` reads a file of the list
- **THEN** the system refuses it, and the toolchain goes on without it
  (`a_check_in_the_sandbox_or_out_of_it_reaches_no_credential`)

### Requirement: What the hold does not cover is said

The configuration reference and the skill that sets a repository up SHALL
say that the hold covers no container engine, which a run reaches with
`docker = true` and an open run reaches without it, nor what a preview's
command hands to an engine or a process manager, nor what an open run
writes. Both SHALL say that a computer which keeps a release key runs
every repository's checks in the sandbox, with no container engine and
with `network` `false` or `"localhost"`.

#### Scenario: A computer that keeps a release key

- **WHEN** a person reads what an open run can do
- **THEN** both pages say that it writes what its user can and reaches the
  container engine and other servers' sockets, and which settings a
  computer with a release key runs every repository's checks under

#### Scenario: A token among ordinary settings

- **WHEN** a person reads what the hold does not cover
- **THEN** the reference names `nix.conf`, `~/.gitconfig`, `NuGet.Config`
  and `~/.claude.json` as files whose tokens a check can read

#### Scenario: A secret in a process's environment

- **WHEN** a person reads what the hold does not cover
- **THEN** both pages say that on macOS a run, a sandboxed one too, reads
  the environment of its user's other processes, and that only a user of
  the checks' own keeps a secret there from them

#### Scenario: A repository that uses the container engine

- **WHEN** a person reads what `docker = true` and `[preview]` give a run
- **THEN** both pages say that a container may mount any path of the host,
  and that what a preview hands off runs outside the hold

### Requirement: The open executor confines nothing else

An open run SHALL be refused nothing else but what would take it past the
hold: to have a service or another app start a program for it, to start a
program that takes another user's rights, except macOS's `ps`, to act on a
process outside the run, to write Linux's control groups, to start a
sandbox inside macOS's own, and, on macOS, to move, remove or copy whole a
folder above a credential. It SHALL be recorded as open, never as
confined, with the one grant of every open run.

#### Scenario: The tools of a check

- **WHEN** a check under the open executor runs git, cargo and moon, and
  `ps` on macOS
- **THEN** each runs as before
  (`a_check_in_the_sandbox_or_out_of_it_reaches_no_credential`)

#### Scenario: ps in the sandbox

- **WHEN** a sandboxed check runs `ps` on macOS
- **THEN** the system refuses to start it
  (`a_check_in_the_sandbox_or_out_of_it_reaches_no_credential`)

### Requirement: A computer that cannot hold a run refuses it

Where a computer cannot keep its credentials from a run, sluice SHALL
start none there, nor anything else of a repository's own code. The words
SHALL name what is missing and what installs it: on Linux `bwrap`, by the
package `bubblewrap`. The process that starts the runs SHALL say so once
in its log as it starts, and SHALL look again before each run it would
take, so a computer that can hold one again needs no restart. No open run
SHALL have a grant of its own for it.

#### Scenario: A Linux computer with no bubblewrap

- **WHEN** sluice looks for `bwrap` on a `PATH` that holds none
- **THEN** the hold is refused, naming `bwrap` and the package
  `bubblewrap`, and a run is held once `bwrap` is there
  (`a_computer_that_cannot_hold_a_run_starts_none` in
  `crates/sluice/src/credentials.rs`)

#### Scenario: A process that is itself in a sandbox

- **WHEN** sluice's host process starts where macOS lets it start no
  sandbox
- **THEN** its log says once that it runs no check, with the system's
  words

### Requirement: The refusal reaches the submitter and fails no check

A host that cannot hold a run SHALL claim none and make no checkout. It
SHALL be named with its reason in the branch's state, once for each
reason, so the submission's `sluice status` and `sluice wait` show it. No
check SHALL be recorded, no submission blamed, and a host that can hold
the run SHALL take it, within the time that host-requirements gives a run
turned down. `sluice exec` SHALL refuse the branch's tests and a
command after `--` with the same words.

#### Scenario: A submission on such a host

- **WHEN** work is submitted where the only host cannot hold a run, and
  four rounds pass
- **THEN** nothing is claimed or recorded, nobody is blamed, the reason is
  written once and the status shows it, and the work lands once the host
  can hold a run
  (`a_host_that_cannot_hold_a_run_claims_none_and_says_why_once` in
  `crates/sluice-conformance/tests/conformance/engine.rs`)

#### Scenario: A session's run on such a host

- **WHEN** a session runs `sluice exec` there, with a command or without
- **THEN** it is refused with the reason, and nothing runs or is recorded
  (`exec_runs_nothing_on_a_host_that_cannot_hold_a_run` in
  `crates/sluice/tests/in_process/exec.rs`)

### Requirement: A machine made for one run holds none

On a machine that is made for the one run and gone after it, sluice SHALL
start the run in no hold, since the machine holds no credential of
anyone's (`a-pools-runner-holds-the-sandbox-as-the-runs-own-machine`).

#### Scenario: A pool's runner

- **WHEN** a run starts on its own machine
- **THEN** its command starts as the policy writes it
  (`a_held_command_starts_under_its_profile` in
  `crates/sluice/src/credentials.rs`)
