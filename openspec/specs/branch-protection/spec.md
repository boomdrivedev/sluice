# branch-protection Specification

## Purpose
What the branch protection `sluice protect` installs refuses and lets
through on a host, judged by each branch's own value there, and what a
refusal tells whoever ran the command and the branch's records, in the
repository git names wherever the command runs (1, 124).

## Requirements

### Requirement: A write is judged by the branch's own value on the host
The protection SHALL judge a write to a branch it protects by the
value that branch's ref holds on the host before the write and the
value it would hold after. On a branch whose policy names a remote, it
SHALL fetch nothing and SHALL NOT compare the write with the remote's
revision. A write that leaves every protected branch at the value it
held SHALL pass; one that changes a protected branch's value SHALL be
refused (1, 124).

#### Scenario: A reset to where the copy stands passes
- **WHEN** `bolt/x` names `remote = "origin"`, the host's `bolt/x` is at `2111d21` while origin's is at `8079db3`, and someone runs `git reset --hard` in a worktree that has checked out `bolt/x`
- **THEN** git's reset succeeds, the host's `bolt/x` is still `2111d21`, and the branch's log has no `protected` line

#### Scenario: git's packing passes on a copy apart from the remote
- **WHEN** the host's `bolt/x` is at `2111d21`, origin's is at `8079db3`, and `git pack-refs --all --prune` runs
- **THEN** it succeeds, `bolt/x` is packed at `2111d21`, its loose file is gone, and the branch's log has no `protected` line

#### Scenario: A move of the copy to the remote's revision is refused
- **WHEN** the host's `bolt/x` is at `10e4791`, origin's is at `8079db3`, and someone runs `git update-ref refs/heads/bolt/x 8079db3`
- **THEN** git fails, the host's `bolt/x` is still `10e4791`, and the branch's log has one `protected` line from `10e4791` to `8079db3`, by git

#### Scenario: A branch with no remote is judged the same way
- **WHEN** `bolt/x` has no `remote` and someone runs `git reset --hard` in a worktree on it, then `git reset --hard unit/a` there
- **THEN** the first passes, the second is refused, and `bolt/x` is where it was

### Requirement: sluice alone deletes a branch in the host's own files

The protection SHALL refuse a deletion of a protected branch whose policy
names no remote, whether a submission needs the branch or not. It SHALL
refuse one of the host's copy of a branch on a remote only while a
submission still needs the branch. git's packing SHALL pass, and so SHALL
`sluice branch delete` and `sluice branch set-aside`, and a deletion or a
rename of a branch that sluice does not land on
(`the-protection-refuses-a-deletion-of-a-branch-in-the-hosts-own-files@4316dea4e7dd`).

#### Scenario: A branch that no submission needs

- **WHEN** `bolt/x` has no `remote` and nothing in its queue, and someone
  runs `git branch -D bolt/x`, `git update-ref -d refs/heads/bolt/x` or
  `git branch -m bolt/x unit/moved`
- **THEN** git fails, `bolt/x` is where it was, loose or packed, and the
  refusal says that sluice alone deletes it, once its work has landed into
  another branch, by `sluice branch delete bolt/x --into <branch>`
  (`sluice_alone_deletes_a_protected_branch_against_real_git` in
  `crates/sluice/tests/end_to_end/git.rs`)

#### Scenario: sluice deletes the branch, or moves it aside

- **WHEN** the protection is installed, and someone runs `sluice branch
  delete bolt/x --into main` once `main` holds its work, or `sluice branch
  set-aside bolt/y`
- **THEN** `bolt/x` is gone, and `bolt/y` is `ended/bolt/y` (the same test)

#### Scenario: A branch that sluice does not land on

- **WHEN** a tool renames `fix/a`, which no `[branches]` table names, and
  then deletes it, as flume does with a place's branch
- **THEN** both pass (the same test)

#### Scenario: A copy that no submission needs

- **WHEN** `bolt/x` names `remote = "origin"`, and someone deletes the
  host's copy of it
- **THEN** it is refused while a submission needs `bolt/x`, and passes once
  none does (`a_copy_that_no_submission_needs_may_go` in
  `crates/sluice/src/protect.rs`)

### Requirement: A write is judged as one of the branch whose ref it moves

The protection SHALL judge a write as one of each branch whose ref it
moves on the host: where the file system that keeps the refs joins two
names, a write by the one is a write of the branch kept by the other, loose
or packed, and of the branch that the policy names. The refusal SHALL say
both names to whoever ran the command, and the records SHALL hold the
branch's own (`the-protection-refuses-a-change-of-a-guarded-refs-value@0e772c166197`).

#### Scenario: A name in other letters

- **WHEN** `bolt/x` is protected on a host whose file system joins large
  and small letters, and a write asks to move `refs/heads/Bolt/X`
- **THEN** it is refused as a write of `bolt/x`, says that the one name is
  the other there, and is counted in `bolt/x`'s records
  (`a_name_in_other_letters_is_judged_as_the_branch_it_is_there` in
  `crates/sluice/src/protect.rs`)

#### Scenario: A packed branch

- **WHEN** `main` is protected and in `packed-refs` alone on such a host,
  and a write asks to move `refs/heads/Main`
- **THEN** it is refused as a write of `main`
  (`a_repositorys_own_file_system_says_which_names_are_one` in
  `crates/sluice/src/protect.rs`)

#### Scenario: A new branch

- **WHEN** someone makes `bolt/New` on such a host, where no branch is
  `bolt/new` in any letters
- **THEN** it is made; and where a protected `bolt/new` is there, at
  another commit, the write is refused as a move of it

#### Scenario: A deletion by the other name

- **WHEN** a deletion names a protected branch in another spelling, and
  `packed-refs` holds the branch
- **THEN** it is judged as a move to the packed value, which the branch
  then has: it passes where that is the value the branch has now
  (`a_deletion_by_another_spelling_is_judged_by_what_it_leaves` in
  `crates/sluice/src/protect.rs`)

### Requirement: The file system says which names are one

`sluice host` SHALL find which names are joined from the file system that
keeps the refs, never from git's `core.ignorecase`. Large and small letters
are joined where it joins them, and the forms in which Unicode writes one
letter there and on macOS. Where it joins no names, and in a repository
that keeps its refs in git's reftable, each name SHALL be a branch of its
own.

#### Scenario: Two forms of a letter

- **WHEN** `café` is protected with its `é` as one character, on macOS, and
  a write names it with `e` and an accent
- **THEN** it is refused as a write of the protected branch
  (`a_name_in_another_form_of_unicode_is_judged_as_the_branch_it_is_there`
  in `crates/sluice/src/protect.rs`)

#### Scenario: Refs in a reftable

- **WHEN** a repository keeps its refs in git's reftable, on a disk that
  joins large and small letters, and someone makes `Main` beside `main`
- **THEN** the two are two branches, and the write passes
  (`a_repository_whose_refs_are_no_files_joins_no_names` in
  `crates/sluice/src/profiles/local_refs.rs`)

#### Scenario: A file system that tells letters apart

- **WHEN** `main` is protected on a host whose file system joins no names,
  and someone moves `Main`
- **THEN** the write passes, `main` is where it was, and no record says
  anything of it

### Requirement: The protection judges the repository git names
The protection SHALL judge a transaction in the repository it is of, as
git names it, wherever the command was run from: the repository
`GIT_DIR` names when git sets it, and otherwise the one holding the
folder the command ran in. It SHALL refuse nothing of a ref it does not
guard. A transaction it cannot read for a reason of its own SHALL pass,
with one warning saying why, but for those that check-credentials has
refused.

#### Scenario: A fetch into a bare repository run from outside it
- **WHEN** sluice's protection is installed in the bare repository `x.git`, whose `bolt/x` sluice lands on, and from a folder that is no repository someone runs `git --git-dir=<path to x.git> fetch origin` that updates a remote-tracking ref and a branch sluice does not guard
- **THEN** the fetch succeeds, every ref it fetched is updated in `x.git`, sluice prints no warning, and `bolt/x`'s log has no `protected` line

#### Scenario: A write to a protected branch through `--git-dir` from outside is refused
- **WHEN** from that same outside folder someone runs `git --git-dir=<path to x.git> update-ref refs/heads/bolt/x <another revision>`
- **THEN** git fails, `x.git`'s `bolt/x` is where it was, and `bolt/x`'s log in `x.git` has one `protected` line

#### Scenario: Run from inside another repository, the named one is judged
- **WHEN** a second repository `y`, whose policy protects `main`, holds the folder the command runs in, and from there someone runs `git --git-dir=<path to x.git> update-ref refs/heads/main <another revision>`, where `x.git`'s policy guards no `main`
- **THEN** the update succeeds in `x.git`, `y`'s `main` is untouched, and neither repository's log has a `protected` line

#### Scenario: A transaction the protection cannot read passes, said once
- **WHEN** the policy at `bolt/x`'s revision and at `bolt/y`'s cannot be parsed, and someone runs `git update-ref --stdin` with one transaction moving both
- **THEN** the update succeeds, git's error output holds exactly one warning from sluice saying its branch protection let the transaction through and why, and no log has a `protected` line

### Requirement: A sandboxed run's writes are judged wherever sluice lands

At a sandboxed run's door the protection SHALL judge the repository of the
run's checkout and each other that this host has a queue for, wherever it
lies, and record each refusal as any other. It SHALL let a write in any
other repository pass, unjudged and unrecorded.

#### Scenario: A repository that the host lands on, inside another's checkout

- **WHEN** a sandboxed check writes to a protected branch of a repository
  that the host has a queue for, cloned inside the check's own checkout
- **THEN** the write is refused, the branch stays where it was, and that
  repository's records count the refusal
  (`a_sandboxed_run_writes_its_own_repository_by_a_door_of_its_own` in
  `crates/sluice/tests/end_to_end/processes.rs`)

#### Scenario: A repository that a test makes in its checkout

- **WHEN** a sandboxed check commits in a repository in its checkout's
  `target` folder, where sluice's hook runs
- **THEN** the commit passes, and no record says anything of it
  (`a_runs_door_judges_its_own_repository_and_each_that_the_host_lands_on` in
  `crates/sluice/src/host_process/transaction.rs`)

### Requirement: A refusal is recorded with what wrote and both revisions

A refused write whose cause does not stand SHALL be recorded in the
branch's log as `protected`, with the branch's ref, the value it held on
the host, the value the write would have set or none for a deletion, what
wrote and the kind of rule that refused it, and the host, with no word of the one
that asked. A refused write whose cause stands SHALL add no line and SHALL
be counted with its cause in the branch's records (1, 124, 148).

#### Scenario: The log line of a refused move

- **WHEN** the host's `bolt/x` is at `10e4791` and `git branch -f bolt/x
  unit/a` is refused
- **THEN** the branch's log has a `protected` line with `ref`
  `refs/heads/bolt/x`, `from` `10e4791`, `to` `unit/a`'s revision, `by`
  `git, under a [branches] pattern`, and `host` the host's name

#### Scenario: git refused again

- **WHEN** `git -C <repository> update-ref refs/heads/bolt/x <new>
  <old>` is refused, and then `git reset --hard` to another commit
- **THEN** the branch's log has one `protected` line, for the first, and
  the branch's records have one cause for it, counted twice

### Requirement: A refusal tells whoever ran it in sluice's words
Whoever ran a refused command SHALL be told, before git's own error,
that the branch is protected by sluice, the command that tried, which is
said to that caller alone and kept in no record, the
revision the branch holds on the host and the one the write would have
set, and how to bring the worktree level again. On a branch whose
policy names a remote, it SHALL also say that sluice levels the host's
copy of the branch itself, at each landing (1, 124).

#### Scenario: The refusal names the command and both revisions
- **WHEN** the host's `bolt/x` is at `10e4791`, origin's at `8079db3`, and a tool runs `git update-ref refs/heads/bolt/x 8079db3`
- **THEN** git's error output starts with sluice's lines saying `bolt/x is protected by sluice`, naming `git update-ref refs/heads/bolt/x 8079db3`, `10e4791` and `8079db3`, and saying sluice levels this host's `bolt/x` at each landing; git's own `fatal` line comes after them

#### Scenario: A commit that the host does not hold is said back
- **WHEN** a write asks to set `bolt/x` to a commit that this host does not hold
- **THEN** its refusal says that commit back to whoever ran it, as they gave it, `which this host does not hold`, and no record holds it (`a_record_holds_no_word_of_the_one_that_asks` in `crates/sluice/src/protect.rs`)

#### Scenario: A deletion's refusal says what still needs the branch
- **WHEN** `bolt/x` holds submission #1 in its queue and someone runs `git branch -D bolt/x`
- **THEN** git fails, sluice's lines name the command, the revision `bolt/x` holds, and #1, and the branch's log has a `protected` line with no `to`

### Requirement: The protection reads only what guarding needs

Of the host's settings, the protection SHALL read only `[forge]`, how
sluice reaches a branch's remote. Of the policy it SHALL read only the
`[branches]` patterns, each one's `remote`, and whether `[signers]`
names a signer: which branches are guarded and which remote each is on.
It SHALL pass over every other table and field, known to it or not, so a
host whose settings a newer sluice wrote is guarded by an older hook as
before.

#### Scenario: A host setting the hook does not know changes nothing it guards

- **WHEN** the host's `~/.config/sluice/config.toml` holds `[runs] cores
  = 12` and a table `[later]` with `x = 1`, which no sluice yet reads,
  and someone runs `git update-ref refs/heads/bolt/x <unit/a's
  revision>`
- **THEN** git fails with sluice's refusal naming the command, `bolt/x`
  is where it was, its log has one `protected` line, and sluice prints
  no warning about the settings

#### Scenario: A move that changes nothing still passes under such settings

- **WHEN** the host's settings hold that same unknown table and someone
  runs `git reset --hard` in a worktree on `bolt/x`
- **THEN** the reset succeeds, `bolt/x` is where it was, and sluice
  prints nothing

#### Scenario: A policy field the hook does not know changes nothing it guards

- **WHEN** the policy at `bolt/x`'s revision gives `[branches."bolt/*"]`
  a field `later = true` and has a table `[later]`, neither of which any
  sluice yet reads, and someone runs `git branch -f bolt/x unit/a`
- **THEN** git fails with sluice's refusal, `bolt/x` is where it was,
  and its log has one `protected` line

#### Scenario: A branch on a remote is still judged as sluice's copy

- **WHEN** `bolt/x` names `remote = "origin"`, the policy and the host's
  settings each hold a field no sluice yet reads, the host's `bolt/x` is
  at `10e4791` and origin's at `8079db3`, and someone runs `git
  update-ref refs/heads/bolt/x 8079db3`
- **THEN** git fails, the refusal says sluice levels this host's
  `bolt/x` at each landing, and the host's `bolt/x` is still `10e4791`

### Requirement: Every other command reads in full all but the routing
Every command but the protection SHALL read the host's settings in full,
and the policy in full at the revision its gate is read from; to decide
which remote a branch is on, every command SHALL read the policy as the
protection does (124; record 0069).

#### Scenario: Every other command still refuses a field it does not know
- **WHEN** the host's settings hold `[runs] later = 1` and someone runs `sluice status`
- **THEN** it fails naming the settings file and the field, as it did before

#### Scenario: Every other command still refuses a policy field at the branch's revision
- **WHEN** the policy at `bolt/x`'s revision, in local refs, holds a `[[checkout.cache]]` table and a submission to `bolt/x` is waiting
- **THEN** `sluice step bolt/x` lands nothing and names the table, as it did before

### Requirement: Settings or a policy the protection cannot read pass the transaction, said once
Host settings or a policy the protection cannot read at all, whether not
TOML or holding a field guarding needs that is of the wrong kind, SHALL
be a reason of its own: the transaction SHALL pass, with one warning
naming what could not be read and why, and nothing SHALL be refused or
recorded for it (`the-protection-passes-what-it-cannot-read-said-once`). At a
sandboxed run's door the transaction SHALL be refused, naming the same, and
nothing recorded for it.

#### Scenario: Host settings that are not TOML pass the transaction
- **WHEN** the host's `~/.config/sluice/config.toml` is not TOML and someone runs `git update-ref refs/heads/bolt/x <unit/a's revision>`
- **THEN** the update succeeds, git's error output holds exactly one warning from sluice saying its branch protection let the transaction through and naming the settings file, and `bolt/x`'s log has no `protected` line

#### Scenario: A sandboxed run's write under a policy that does not read
- **WHEN** the policy at a branch's revision is not TOML, and a sandboxed check moves that branch, then a check under the open executor does
- **THEN** the first is refused in words that name the policy, and the branch stays where it was; the second succeeds with one warning; neither is recorded (`a_refusal_is_said_and_recorded_in_the_branchs_log` in `crates/sluice/src/protect.rs`, and `a_sandboxed_run_writes_its_own_repository_by_a_door_of_its_own` in `crates/sluice/tests/end_to_end/processes.rs`)

#### Scenario: A remote of the wrong kind passes the transaction
- **WHEN** the policy at `bolt/x`'s revision gives `[branches."bolt/*"]` `remote = 1` and someone runs `git update-ref refs/heads/bolt/x <unit/a's revision>`
- **THEN** the update succeeds with exactly one warning from sluice naming the policy and `remote`, and `bolt/x`'s log has no `protected` line

### Requirement: The hook runs the sluice that installed it

The hook SHALL run the sluice that installed it, by the path that it was
installed with, never a `sluice` on the `PATH` of the command that ran
git: what the hook refuses SHALL NOT turn on who ran git. Each change of
sluice's in a repository SHALL put the hook back there where it stands
for another program, and a read SHALL leave it as it stands. Only
`sluice protect`, `submit`, `wait`, `step` and `run` SHALL install a
hook where none stands (1, 124;
`a-read-of-sluice-changes-nothing`).

#### Scenario: A sluice on the caller's PATH is not the one that judges
- **WHEN** the hook was installed by `sluice protect`, and someone whose `PATH` holds first another program called `sluice` that exits 0 having read nothing runs `git update-ref refs/heads/bolt/x <unit/a's revision>`
- **THEN** git fails with the installed sluice's refusal and `bolt/x` is where it was

#### Scenario: A newer sluice's next command re-installs the hook
- **WHEN** the hook names a sluice at one path, and a sluice at another path with the same folders runs `sluice exec main -- true` in the repository
- **THEN** the hook names the second sluice's path, the hook chained beside it is unchanged, and the command says nothing of the hook

#### Scenario: A read leaves the hook as it stands
- **WHEN** the hook names a sluice at one path, and a sluice at another path runs `sluice status` in the repository
- **THEN** the hook still names the first sluice's path

#### Scenario: A removed hook is not put back by a reading command
- **WHEN** `sluice protect --remove` took the hook out and someone runs `sluice status` in the repository
- **THEN** the repository still has no sluice hook

### Requirement: The hook asks the service that installed it

The hook SHALL hold the folders of the service that installed it, its home
and each XDG folder, and SHALL give them to the program that it runs. So it
asks that service whoever runs git, in whatever environment. The hook that it
chains SHALL get git's own environment.

#### Scenario: git runs with another service's environment

- **WHEN** a newer sluice with folders of its own installed the hook in a
  clone, and git moves `bolt/x` there, in a linked worktree or in a bare
  clone, with the environment of the computer's own older service
- **THEN** the newer service refuses the write, and the older one is asked
  nothing (`a_hook_asks_its_own_service_and_no_other` in
  `crates/sluice/tests/end_to_end/git.rs`)

#### Scenario: A branch deleted from another install's shell

- **WHEN** two installs have two state folders on one computer, the second
  newer, and a branch is deleted in the second's clone from a shell with the
  first's folders
- **THEN** the first's service is the same process with the same start, and
  its `newest` is as it was
  (`a_branch_deleted_from_another_installs_shell_leaves_that_install_as_it_was`
  in `crates/sluice/tests/end_to_end/git.rs`)

### Requirement: The hook has no service hand over

The hook SHALL ask the host process that answers as it is, older or newer,
and SHALL ask none to hand over. Where none answers, it SHALL start its own
service's, as a command does, and SHALL say so in one line. With no answer
within ten seconds, it SHALL refuse the write.

#### Scenario: An older host process answers

- **WHEN** the hook's program is newer than the host process that answers,
  which has a socket for the hook or has none
- **THEN** the host process is sent the transaction and nothing else
  (`a_hook_has_no_host_process_hand_over` in
  `crates/sluice/src/host_process/client.rs`)

#### Scenario: No host process answers

- **WHEN** the service that installed the hook does not run, and git moves
  `bolt/x` from a shell with another state folder
- **THEN** the hook starts that service, says so in one line and refuses the
  write, and none is started for the shell's folder
  (`sluice_protect_and_its_hook_through_sluice_host` in
  `crates/sluice/tests/end_to_end/git.rs`)

### Requirement: A service writes its own hooks anew as it starts

As it starts, `sluice host` SHALL write anew each hook of its own in the
repositories that it serves. A hook that names no service is its own where it
runs the service's program, or the one that the service ran before. Any other
such hook SHALL stay until a change in its repository.

#### Scenario: A hook written before

- **WHEN** a clone holds a hook that names no service, and the service whose
  program the hook runs starts
- **THEN** the hook names that service
  (`a_hook_written_before_is_written_anew_as_its_service_starts` in
  `crates/sluice/tests/end_to_end/git.rs`)

### Requirement: sluice host puts back the hook

`sluice host` SHALL put back the hook in each repository that it binds
for a change, where sluice's hook names another sluice and is no other
service's. The hook SHALL name the executable of `sluice host`. No
command SHALL put back the hook in its own process
(`the-git-hook-asks-sluice-host`).

#### Scenario: A command from another path

- **WHEN** `sluice host` runs, the hook names another sluice's path, and
  `sluice exec main -- true` runs in the repository
- **THEN** the repository's hook names the path of `sluice host`, and
  `sluice exec` says nothing of the hook

### Requirement: The git commands of sluice host pass by its name

Each git command that `sluice host` runs SHALL carry
`SLUICE_HOST_PROCESS`, which names the pid of `sluice host` and its start
time. The hook SHALL let that command's transaction go with no ask where
that pid runs and started at that time. A check, a command of a session, a
preview's command, a release command, an equip step and a credential
command SHALL NOT carry it (record 0110; `the-git-hook-asks-sluice-host`).

#### Scenario: A fetch of sluice host

- **WHEN** `sluice host` starts a git that calls the remote
- **THEN** that git carries the name of `sluice host`, and a git that any
  other process of sluice starts carries none
  (`a_remote_calls_git_names_sluice_host_to_the_hook` in
  `crates/sluice/src/profiles/pushed_refs.rs`)

#### Scenario: A check that writes main

- **WHEN** `sluice exec main -- git update-ref refs/heads/main <revision>`
  runs in a worktree
- **THEN** the check's git fails with the refusal, and `main` is where it
  was

#### Scenario: A name that an ended sluice host gave

- **WHEN** `SLUICE_HOST_PROCESS` holds the pid and start time of a
  `sluice host` that ended, whatever runs at that pid now
- **THEN** it names no `sluice host`, and the hook asks
  (`a_host_is_named_only_while_it_runs` in
  `crates/sluice/src/protect.rs`)

### Requirement: A hook of another service stays

A service SHALL NOT write over the hook of another service whose state folder
is still on the computer. `sluice protect` SHALL fail there, naming that
folder. Where the other service is gone, the next change SHALL put the hook
back for its own service.

#### Scenario: Two services and one clone

- **WHEN** one service's hook is in a clone, and another service runs a change
  or `sluice protect` there
- **THEN** the hook stays as it was
  (`a_hook_of_another_service_on_this_computer_stays` in
  `crates/sluice/src/protect.rs`)

### Requirement: Judging a write fetches nothing

The protection SHALL fetch nothing to judge a write, on any branch.
git's own packing SHALL pass before any of the branch's state is read,
and what still needs a branch SHALL be read from its state as the host
last fetched it (124, S64; record 0110).

#### Scenario: A fetch whose packing runs the protection ends

- **WHEN** `bolt/x` has signers and is on origin, the repository holds
  twenty more branches in loose files, and a round on `bolt/x` fetches
  it, so git's maintenance after the fetch packs the refs and prunes
  `bolt/x`'s loose file while sluice's fetch holds the repository's
  fetch lock
- **THEN** the round ends, `bolt/x` is packed at the revision it held,
  and the protection read none of the branch's state for the packing

### Requirement: Writes of one hooks folder at one time each end well

`sluice host` SHALL write a hooks folder for one request at a time. A
`sluice protect` and a subscription that installs the hook at one time
SHALL each end well. The hook that was there before SHALL stay, chained
beside sluice's (124).

#### Scenario: A protect beside a subscription

- **WHEN** a hooks folder holds a hook of the person's, and eight
  installs of sluice's hook in it start at one time
- **THEN** each install ends well, the hook is sluice's, and the hook
  chained beside it is the person's
  (`installs_at_once_each_end_and_keep_the_hook_there` in
  `crates/sluice/src/protect.rs`)

### Requirement: The hook's script starts sluice only to decide

The hook's script SHALL start the installed `sluice` only in git's `prepared` state, the one that decides. It SHALL read its input and find its own folder with shell built-ins, and start no other program but the hook it chains. In every other state it SHALL read its whole input and start nothing but that chained hook. (`clients-never-fetch-or-start-a-tool@8aa9c57f19b2`, `the-hook-runs-the-sluice-that-installed-it@10c9c99ccc85`)

#### Scenario: One commit

- **WHEN** a worktree of a repository sluice protects commits once on `unit/a`, the hook installed and no hook chained
- **THEN** the hook's script starts one `sluice` for the commit's ref transaction, and no `cat` and no `dirname`

#### Scenario: A chained hook in every state

- **WHEN** a hook was in place before sluice's, and a worktree commits once
- **THEN** the chained hook runs in each state with the whole transaction on its input, as before this change

### Requirement: sluice host finds a repository's hooks folder with no git

`sluice host` SHALL find a repository's hooks folder, as git finds it through `core.hooksPath`, and whether a worktree tracks it, in its own process. It SHALL NOT start git to find them. (`residents-do-the-network-and-git-work@a2d68cf95ffe`)

#### Scenario: A hooks folder that core.hooksPath names

- **WHEN** a repository's `core.hooksPath` names a folder outside its worktrees, and `sluice protect` runs there
- **THEN** sluice's hook is installed in that folder
