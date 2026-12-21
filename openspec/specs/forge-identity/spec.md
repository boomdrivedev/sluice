# forge-identity Specification

## Purpose

Gives sluice an identity of its own on the forge, a GitHub App, so the
forge's rules can let sluice move a branch and refuse everyone else,
agents included.

## Requirements

### Requirement: The host names sluice's app
The host's config SHALL accept a `[forge]` table with `app_id` and one
of two ways to the app's token: `key`, the path of the app's private key
on the host, or `credential`, a command that gives the token (record
0108). A key file readable by anyone but its owner SHALL be refused with
a message naming the file and the mode it needs.

#### Scenario: A key others can read
- **WHEN** `key` names a file with mode `0644`
- **THEN** sluice refuses to use it, and the message names the file and `0600`

#### Scenario: No forge table
- **WHEN** the host's config has no `[forge]` table, no `host.toml` attaches the host to a drive, and a branch has a `remote`
- **THEN** sluice fetches and pushes with the host's own git credentials, and `sluice status` says the branch has no identity of its own

### Requirement: sluice's git calls carry the app's token
With a `[forge]` table, sluice's fetches and pushes of a branch whose
remote is on GitHub SHALL authenticate with a token for that repository
alone: an installation token minted from the app's key, or the token
the host's credential command gives (record 0108). The token SHALL be
held in memory only, never written to a file, a git config, a log or the
environment of any process but that git call.

#### Scenario: A landing pushed as the app
- **WHEN** a submission lands on a branch with a `remote` on GitHub and the host has a `[forge]` table
- **THEN** the push authenticates as the app, and GitHub records the push by the app

#### Scenario: Nothing left behind
- **WHEN** a round has fetched and pushed with the app's token
- **THEN** no file, git config or environment variable on the host holds the token

### Requirement: Agents never hold the app's token
The app's token SHALL be given only to git calls sluice itself makes.
A git command an agent runs in its worktree SHALL get no credential from
sluice.

#### Scenario: An agent pushes to main
- **WHEN** an agent runs `git push origin HEAD:main` in its worktree on a host where sluice has a `[forge]` table
- **THEN** the push carries no token of sluice's, and a ruleset with the app as its only bypass refuses it

### Requirement: forge check verifies the setup
`sluice forge check [<branch>]` SHALL report, for the branch's remote,
whether every ruleset on the branch lets only the app through, and
SHALL exit non-zero when any check fails, naming which. With a key, it
SHALL also report whether the key reads, a token mints, and the app is
installed on the repository with permission to write contents,
workflows, checks and pull requests.

#### Scenario: A ruleset that lets the operator through
- **WHEN** the ruleset on `main` lists the operator's account as a bypass beside the app
- **THEN** `sluice forge check main` exits non-zero and names the extra bypass

#### Scenario: All set
- **WHEN** the app is installed with the permissions it needs and is the ruleset's only bypass
- **THEN** `sluice forge check main` exits 0

#### Scenario: No permission to post checks
- **WHEN** the app is installed with Contents and Workflows write but only Checks read
- **THEN** `sluice forge check main` exits non-zero and names the Checks permission

### Requirement: A push refused at the ref or left unanswered is not made again
A push the remote refused at the ref, its lease stale, the branch
protected or any ref rejected, SHALL be the move refused and SHALL NOT
be made again, whatever the remote said besides. A push whose answer
git did not read, a connection cut or a server error after the push was
sent, SHALL NOT be made again: what the remote holds decides it (24, 45,
122).

#### Scenario: A protected branch is not pushed twice
- **WHEN** a push to `main` is answered `[remote rejected] (protected branch hook declined)`
- **THEN** one push was made, and the move is reported refused in the remote's words

#### Scenario: A stale lease is not pushed twice
- **WHEN** a landing's push is refused because the remote's branch moved
- **THEN** one push was made, the refusal names the revision the remote holds, and no token is bought afresh

#### Scenario: A server error is not pushed again
- **WHEN** the remote answers a push with `RPC failed; HTTP 500` after the push was sent
- **THEN** one push was made, and what the remote holds of the branch decides whether the move was made

### Requirement: A server error before the push is sent is no answer to it
A server error the remote gave before the push was sent, while git
asked it for its refs, is no answer to the push, and the push SHALL be
tried again under the retry policy (134).

#### Scenario: A server error before the push is tried again
- **WHEN** the remote answers git's request for its refs with `The requested URL returned error: 503`, and accepts the next try
- **THEN** the move is made

### Requirement: A refusal that stands names each refused token
A call the remote refused on sluice's token on every try until the
retry policy's time is spent SHALL fail with the remote's own words,
whole, followed by what each refused token was, in the order tried, and
never the token itself. A minted token SHALL be named by its app, its
repository, the installation it was bought from, the repositories and
permissions GitHub gave it, and its age.

#### Scenario: Refused twice
- **WHEN** GitHub answers a push with `Repository not found.` on the token held and on a fresh one, and the policy's time is spent before another try
- **THEN** two pushes were made, and the failure carries `Repository not found.`, then says the remote refused the first token and then the fresh one, naming each one's app, repository, installation, scope and age

#### Scenario: No fresh token can be bought
- **WHEN** a push is refused on its token and GitHub refuses to issue another
- **THEN** one push was made, and the failure carries the remote's words, what the refused token was, and why none could be bought afresh

### Requirement: A forge credential is a command written as a list
`[forge] credential` SHALL be written as a list of the command's
program and then each argument, and run with no shell. A `credential`
that is a string, an empty list, or a list whose program is a relative
path SHALL be refused, naming the setting. Branch protection's reading
of the host's settings SHALL take `credential` as it takes `key` (124;
records 0059, 0108).

#### Scenario: A command in place of a key
- **WHEN** `[forge]` names `app_id = 42` and `credential = ["/opt/forge/bin/token-helper", "--app", "sluice"]`
- **THEN** sluice reads the table, with the command's program and arguments as written and no key, and branch protection's reading gives the same command

#### Scenario: A command written as a shell line
- **WHEN** `[forge]` names `credential = "token-helper --app sluice"`
- **THEN** sluice refuses the table, saying the command is a list of its program and arguments, run with no shell

### Requirement: A forge table names a key or a command, never both
A `[forge]` table that names both `key` and `credential`, or neither,
SHALL be refused, naming both (record 0108).

#### Scenario: Both a key and a command
- **WHEN** `[forge]` names both `key` and `credential`
- **THEN** sluice refuses the table, naming `key` and `credential` and saying to name one

### Requirement: The credential command is asked as git asks a helper
sluice SHALL ask the host's credential command for a repository's token
as git asks a credential helper: it runs the command with `get` appended
to its arguments and writes `protocol=https`, `host=github.com` and
`path=<owner>/<name>` on its standard input. It then reads `password`
and `password_expiry_utc` from the command's standard output (record
0108).

#### Scenario: The command asked as a credential helper
- **WHEN** the host's `[forge]` names a credential command and sluice needs credentials for `https://github.com/o/r.git`
- **THEN** the command was run once with `get` as its last argument, its standard input held `protocol=https`, `host=github.com` and `path=o/r`, and the credentials carry the `password` it printed

### Requirement: A command's token is named by its command
Where a refusal that stands, or the credentials, say what a token a
credential command gave is, they SHALL name its app, its repository, the
command, what GitHub said it reaches when sluice got it, its age, and
the end the command gave or that it gave none, and never the token's
text (134 as amended 2026-11-09; record 0108).

#### Scenario: A command's token described
- **WHEN** the host's credential command gives a token for `o/r` that ends in an hour, and GitHub answers that it reaches `o/r`
- **THEN** the credentials say they are app 4242's token for `o/r` from the command, naming its program and arguments, reaching `o/r`, with its age and its end, and never hold the token's text in what they say of it

### Requirement: forge check verifies a credential command
With a credential command, `sluice forge check [<branch>]` SHALL also
report whether the command gives a token for the repository, whether
that token is the app's that `app_id` names, and whether the token may
push to the repository. Whether it may push SHALL be read from GitHub's
answer to the receive-pack advertisement that git's push asks for first
(record 0108).

#### Scenario: A command, all set
- **WHEN** the host's credential command gives a token for the repository, GitHub names that token's bot as app 4242's, the receive-pack advertisement answers 200, and the ruleset's only bypass is app 4242
- **THEN** the check says the command gives a token, the token is app 4242's and may push, and the ruleset lets only app 4242 through, and fails nothing

#### Scenario: A command that gives another app's token, one that may not push
- **WHEN** the host's `[forge]` names `app_id = 4242`, its command gives a token GitHub names as app 99's, and the receive-pack advertisement answers 403
- **THEN** the check fails, naming app 99 and app 4242, and saying that the token may not push and that the app needs Contents read and write

### Requirement: A command's token is held until five minutes before its end
sluice SHALL hold a token the credential command gave for a repository
in memory and use it for that repository's calls until five minutes
before the end the command gave in `password_expiry_utc`, and SHALL then
run the command again. A token given with no end SHALL be held until
GitHub refuses it. A token held SHALL be used for its repository alone
(134; record 0108).

#### Scenario: A token got once an hour
- **WHEN** the command gives its n-th token with an end n hours after sluice first needs one, and sluice needs a token for `o/r` each minute for two hours
- **THEN** the command ran three times, at the first minute and at 55 and 115 minutes, five minutes before the end of the token it gave last

#### Scenario: A token with no end
- **WHEN** the command gives a token with no `password_expiry_utc`, and sluice needs a token for `o/r` each minute for two hours with GitHub refusing none
- **THEN** the command ran once

### Requirement: A command's token refused is got afresh from the command
Wherever sluice would buy a fresh token for a call GitHub refused the
held one on, it SHALL run the credential command with `erase`, writing
`protocol`, `host`, `path`, `username` and the refused token as
`password`, then with `get`. It SHALL NOT try again with the refused
token. A `get` that gives the refused token back SHALL be no fresh
token. A token got afresh SHALL be handed over once five seconds have
passed since it was got, as a token bought afresh is (134; rule
core.29).

#### Scenario: Refused, erased and got afresh
- **WHEN** GitHub answers a read with `401 Bad credentials` on the token the command gave first, and takes the second it gives
- **THEN** the command ran with `get`, then `erase` for the first token, then `get`, the read was made twice, the second time with the second token, and sluice holds the second token after

#### Scenario: The command gives the refused token back
- **WHEN** GitHub refuses the token held, and the command, run with `erase` and then `get`, gives the same token again
- **THEN** the read is not made again, and the failure carries GitHub's words and says no token could be got afresh because the command gave the refused one again

### Requirement: A command that gives no token fails the call
A credential command that exits non-zero, prints no `password`, or
gives nothing within thirty seconds SHALL fail the call that needed its
token, as a key that cannot sign fails it. The failure SHALL name the
command and give its own words from its standard error. It SHALL never
hold a token. A command still running at thirty seconds SHALL be
stopped. What the command answers to `erase` SHALL NOT be read, as git
reads none (record 0108).

#### Scenario: The command refuses
- **WHEN** the command exits 1 saying `no drive on this host serves o/r` on its standard error
- **THEN** the call fails, and its failure names the command's program and arguments and carries `no drive on this host serves o/r`

#### Scenario: The command prints no password
- **WHEN** the command exits 0 printing only `username=x-access-token`
- **THEN** the call fails, naming the command and saying it gave no `password`

#### Scenario: The command hangs
- **WHEN** the command gives nothing within its limit
- **THEN** it is stopped, and the call fails, naming the command and its limit

### Requirement: A command's token is asked what it reaches
When the credential command gives a token for a repository, sluice
SHALL ask GitHub once, with that token, which repositories it reaches,
and SHALL refuse a token GitHub says does not reach the repository, as
it refuses a minted one, naming what it reaches. The read SHALL be
counted against the installation's allowance and not made while its
pause stands, and a refusal of it SHALL NOT be a reason to get another
token (134 as amended 2026-11-09; record 0108).

#### Scenario: A token for another repository
- **WHEN** the command gives a token for `o/r` that GitHub says reaches `o/other` alone
- **THEN** no call is made with it for `o/r`, and the failure names the command, `o/r` and `o/other`

### Requirement: The app's bot is read from the token under a command
Under a credential command, the app's bot, the author of every pull
request sluice opens, SHALL be read once in a process from GraphQL's
`viewer` with the repository's token, since GitHub answers the app's
own record to its key alone (C.5 pull request, 120; record 0108).

#### Scenario: The bot under a command
- **WHEN** sluice asks twice who the app's bot is, under a command whose token GraphQL's `viewer` names `sluice-test[bot]`
- **THEN** both answers are `sluice-test[bot]`, GraphQL was asked once, and `GET /app` was never called

### Requirement: A credential command's words carry no token
A credential command's failure SHALL carry its standard error with
every string shaped as a GitHub token replaced by `[redacted]`, the rest
of its words as the command wrote them. The failure, and every report,
log line, kept state and status made from it, SHALL hold no token
(record 0108).

#### Scenario: The command's words hold a token
- **WHEN** the command exits 1 writing `the cached ghs_0123456789abcdefghijABCDEFGHIJ012345 was refused` on its standard error
- **THEN** the call fails, naming the command and `exited 1`, and its failure carries `the cached [redacted] was refused` and none of the token

#### Scenario: A command that prints no password names a token
- **WHEN** the command exits 0 printing only `username=x-access-token`, and writes a `github_pat_` token on its standard error
- **THEN** the call fails, saying the command gave no `password`, and its failure carries `[redacted]` in place of the token

#### Scenario: forge check tells the command's words without its token
- **WHEN** `sluice forge check main` runs a command that exits 1 writing `the cached ghs_0123456789abcdefghijABCDEFGHIJ012345 was refused` on its standard error
- **THEN** the check fails, saying `the cached [redacted] was refused`, and nothing it says holds the token

### Requirement: sluice reads a GitHub token by the module's prefixes
Wherever sluice redacts what reads as a secret, a string SHALL be shaped
as a GitHub token where one of the prefixes the host settings module
refuses in `forge.credential` is followed by sixteen or more letters,
digits, `_` or `-`. Those prefixes are `ghs_`, `ghp_`, `gho_`, `ghu_`,
`ghr_` and `github_pat_`. The gate SHALL fail where the module's list
and sluice's differ (record 0108; rule core.51).

#### Scenario: Each prefix's token redacted
- **WHEN** text holds one of the six prefixes followed by sixteen letters and digits
- **THEN** that string becomes `[redacted]`, and the text around it is left as it is

#### Scenario: A prefix with no token after it
- **WHEN** a credential command's words say `expected a ghs_ token`, or name a prefix followed by fifteen characters
- **THEN** those words are carried as written

#### Scenario: The module's list and sluice's differ
- **WHEN** the module's `prefixes` in `nix/modules/options.nix` names a prefix sluice's list does not, or sluice's names one the module's does not
- **THEN** the crate's tests fail, naming the prefixes each list holds

### Requirement: A credential command's words cut at their limit end at a whole line
Where a credential command writes more than 64 KiB on its standard
error, its failure SHALL carry only the whole lines of the first 64 KiB,
and none of its words where those hold no line's end. A token cut at
the limit SHALL leave none of itself in the failure (record 0108).

#### Scenario: A token across the limit
- **WHEN** the command exits 1 writing 65,520 `x` and a line's end on its standard error, then `ghs_0123456789abcdefghijABCDEFGHIJ012345`
- **THEN** the call fails, naming `exited 1`, and its failure holds neither `ghs_` nor `0123456789a`

### Requirement: forge check reads a pool on GitHub as sluice init actions sets it up
For a pool on GitHub that the policy names, read whole at the branch's
revision as the host holds it, or at main's for a branch not yet made,
`sluice forge check [<branch>]` SHALL also report whether the pool's
workflow is on the signer's branch as `sluice init actions` would write
it, the app may run workflows, and the pool's signer names that
workflow on that branch, exiting non-zero and naming each that fails.
It SHALL ask for no environment and no key of the app's.

#### Scenario: The workflow and the policy disagree
- **WHEN** `[signers.github]` names `.github/workflows/sluice.yml` on `main` and `main` has no such workflow
- **THEN** `sluice forge check main` exits non-zero and names the workflow and `sluice init actions`, beside the pool's other lines
  (`forge_check_names_a_pools_missing_workflow` in
  `crates/sluice/src/profiles/github/tests.rs`)

#### Scenario: A branch not yet made
- **WHEN** `feature/x` is not made and `main`'s policy puts it on its remote and names a pool on GitHub
- **THEN** `sluice forge check feature/x` names the pool's lines as `main`'s policy names the pool
  (`forge_check_reads_the_pool_the_policy_names` in
  `crates/sluice/tests/profiles/forge.rs`)

#### Scenario: An environment any branch may use
- **WHEN** the repository has an environment named `sluice` with no branch rule, or none, and its pool's workflow, the app's permission and the signer are as `sluice init actions` sets them up
- **THEN** `sluice forge check main` passes the pool, naming no environment
  (`forge_check_asks_for_no_environment` in
  `crates/sluice/src/profiles/github/tests.rs`)

### Requirement: A commit pushed as the app names the app's bot
Each landing commit sluice writes for a branch it pushes to GitHub as
its app, and each records commit it writes on a remote it pushes to as
its app, SHALL have the app's bot as its author and committer: the
bot's login, the app's slug followed by `[bot]`, at
`<bot user id>+<login>@users.noreply.github.com` (record 0019 as
amended 2026-11-18).

#### Scenario: A landing and its records pushed as the app
- **WHEN** a request lands on `main` on GitHub, the host's `[forge]` naming the app whose bot GitHub names `sluice[bot]` with user id 900042
- **THEN** the landing commit on `main` and the commit on `refs/sluice/state/main` each have `sluice[bot] <900042+sluice[bot]@users.noreply.github.com>` as their author and committer
  (`a_landing_and_its_records_name_the_apps_bot` in
  `crates/sluice/tests/profiles/pull_requests.rs`)

#### Scenario: A records commit pushed as the identity
- **WHEN** a host that reaches the records' remote as an identity writes a branch's state
- **THEN** the commit on `refs/sluice/state/<branch>` names the identity's author as its author and committer, and a host that reaches the remote with its own credentials names `sluice <sluice@localhost>`
  (`a_records_commit_names_whoever_pushes_it` in
  `crates/sluice/tests/remote_refs.rs`)

### Requirement: A commit sluice does not push as the app names sluice
A commit sluice writes on a branch in the host's own refs, on a branch
or a records remote it pushes to with the host's own credentials, or on
a remote on no forge the app is on, SHALL name
`sluice <sluice@localhost>` as its author and committer (record 0019 as
amended 2026-11-18).

#### Scenario: A landing pushed with the host's credentials
- **WHEN** a submission lands on a branch whose remote sluice pushes to with the host's own credentials
- **THEN** the landing commit's author and committer are `sluice <sluice@localhost>`
  (`a_landing_names_whoever_pushes_it` in
  `crates/sluice/tests/pushed_refs.rs`)

#### Scenario: A landing in the host's own refs
- **WHEN** a submission lands on a branch in the host's own refs
- **THEN** the landing commit's author and committer are `sluice <sluice@localhost>`
  (S1 in `e2e/e2e.sh`)

### Requirement: A combination is one commit on every host
A combination's commit SHALL name `sluice <sluice@localhost>` at the
time 0 whatever identity the host reaches the branch's remote as, so
one combination forms one commit on every host (core.6, core.17,
core.58).

#### Scenario: Two hosts form one combination
- **WHEN** a host that pushes as an identity and a host with none each form the combination of one head on one revision
- **THEN** both form the same revision, whose author and committer are `sluice <sluice@localhost>`
  (`a_combination_is_one_commit_whatever_the_identity` in
  `crates/sluice/tests/pushed_refs.rs`)

### Requirement: The app's bot is read with its own credential
The app's bot SHALL be read from GitHub with the app's own credential.
Under a key, its login SHALL be the slug `GET /app` gives the app's
JWT, followed by `[bot]`. Under a credential command, its login SHALL
be GraphQL's `viewer` read with the repository's token. Its user id
SHALL be `GET /users/<login>` read with the repository's token (record
0019 as amended 2026-11-18).

#### Scenario: The bot under a command
- **WHEN** the host's `[forge]` names a credential command whose token GraphQL's `viewer` names `sluice-test[bot]`
- **THEN** the author is `sluice-test[bot] <900042+sluice-test[bot]@users.noreply.github.com>`, `GET /users/sluice-test%5Bbot%5D` was read with the command's token, and `GET /app` was never called
  (`the_apps_author_under_a_command_is_the_viewers_bot` in
  `crates/sluice/tests/profiles/forge.rs`)

### Requirement: The app's bot is kept on the host
The bot's login and user id SHALL be kept in the host's state for the
app, read there by every process of sluice on the host, and read from
GitHub again once a day has passed since they were read. Where that
read fails, the kept login and id SHALL stand until a read succeeds
(record 0019 as amended 2026-11-18).

#### Scenario: Read once for the host
- **WHEN** two apps on one host's state each ask for the author of app 4242, whose slug GitHub gives as `sluice-test` and whose bot's user id as 900042, and a third asks a day and a minute after the first
- **THEN** the first two answer `sluice-test[bot] <900042+sluice-test[bot]@users.noreply.github.com>` with one `GET /app` and one `GET /users/sluice-test%5Bbot%5D` between them, and the third reads both from GitHub again
  (`the_apps_author_is_its_bot_kept_on_the_host` in
  `crates/sluice/tests/profiles/forge.rs`)

#### Scenario: A kept bot stands while GitHub cannot be read
- **WHEN** a day and a minute after the author of app 4242 was kept, GitHub answers `GET /users/sluice-test%5Bbot%5D` with `500` until the retry policy's time is spent, and then answers it again
- **THEN** the author kept is given while GitHub fails, nothing kept changes, and the next asking after GitHub answers reads it and keeps it with its new time
  (`a_kept_author_stands_while_github_cannot_be_read` in
  `crates/sluice/tests/profiles/forge.rs`)

### Requirement: A bot that cannot be read writes no commit
Where the host keeps no bot for the app and it cannot be read, the
commit that needed it SHALL NOT be written, under the bot's name or
sluice's, and the failure SHALL carry GitHub's words. Nothing SHALL be
kept of a read that failed, and the next commit SHALL ask GitHub again.
A login that does not end in `[bot]` SHALL be no app's bot, and the
failure SHALL name it (record 0019 as amended 2026-11-18).

#### Scenario: GitHub does not give the bot's user
- **WHEN** GitHub answers `GET /users/sluice-test%5Bbot%5D` with `404 Not Found`
- **THEN** asking for the author fails, carrying GitHub's words, the host's state keeps no author for the app, and the next asking reads GitHub again
  (`an_author_github_did_not_give_is_kept_nowhere` in
  `crates/sluice/tests/profiles/forge.rs`)

#### Scenario: A command whose token is a person's
- **WHEN** the host's credential command gives a token GraphQL's `viewer` names `octocat`
- **THEN** asking for the author fails, naming `octocat` as no app's bot, and `GET /users/` is not called
  (`an_author_github_did_not_give_is_kept_nowhere` in
  `crates/sluice/tests/profiles/forge.rs`)

#### Scenario: A landing whose author cannot be read
- **WHEN** a landing on a branch pushed as an identity is written while the identity cannot give its author
- **THEN** the landing commit is not written, the branch stays where it was, and the failure carries the identity's words
  (`a_landing_whose_author_cannot_be_read_is_not_written` in
  `crates/sluice/tests/pushed_refs.rs`)

### Requirement: forge check names a policy it cannot read whole
Where the branch's policy names its remote but cannot be read whole,
`sluice forge check [<branch>]` SHALL name the revision, the policy's
own words and that its pools went unread, and exit non-zero (record
0119 as amended 2026-11-18).

#### Scenario: A policy forge check cannot read whole
- **WHEN** `main`'s policy puts `main` on `origin` and its `[landing] subject` names `{nope}`
- **THEN** `sluice forge check main` exits non-zero, names `main`'s policy as refused with `[landing] subject names {nope}`, and names no line of the pool
  (`forge_check_reads_the_pool_the_policy_names` in
  `crates/sluice/tests/profiles/forge.rs`)

### Requirement: git sends no header its configuration stores
A fetch or push sluice makes as its app SHALL send the remote no header
git's configuration stores for the remote's address in place of the
app's token, as `actions/checkout` stores its job's token (record 0019
as amended 2026-11-18).

#### Scenario: A job's token the checkout stored
- **WHEN** the repository's config holds `http.https://github.com/.extraheader` with the job's own token, and `sluice job record` pushes the run's record as the app
- **THEN** the push carries the app's token alone, and GitHub records it by the app
  (`a_header_gits_configuration_holds_is_never_sent_as_the_identity` in
  `crates/sluice/tests/pushed_refs.rs`)

### Requirement: A refusal of git's own credential names it
A call the remote refused on a credential git sent of its own, never
asking sluice for the app's token, SHALL be the remote's answer, made
once. It SHALL fail with the remote's words, naming where git found what
it sent, and SHALL NOT name the app's token as refused or buy one afresh
(134; record 0019 as amended 2026-11-18).

#### Scenario: A token a rewritten address carries
- **WHEN** the host's git config rewrites the remote's address to one carrying a user name and token, git sends them, and GitHub answers `Permission to o/r.git denied to github-actions[bot].`
- **THEN** one push was made, and the failure carries GitHub's words, names the address's user name, and names no token of the app's as refused
  (`a_credential_git_sends_of_its_own_is_named_and_never_blamed_on_the_identity`
  in `crates/sluice/tests/pushed_refs.rs`)

#### Scenario: A header stored for the address a rewrite reaches
- **WHEN** the host's git config rewrites the remote's address to another and stores a header with a token for that other address, and GitHub refuses it
- **THEN** one push was made, and the failure names the header git's configuration stores for the address the rewrite reached, never its token
  (`a_credential_git_sends_of_its_own_is_named_and_never_blamed_on_the_identity`
  in `crates/sluice/tests/pushed_refs.rs`)

#### Scenario: A credential the user's .netrc holds
- **WHEN** git sends the credential the user's `.netrc` holds for `github.com`
- **THEN** the failure names that `.netrc` and `github.com`, never the secret
  (`a_credential_git_sends_of_its_own_is_named_by_where_it_is` in
  `crates/sluice/src/profiles/pushed_refs.rs`)

### Requirement: The host process holds one token for each repository
sluice's host process SHALL hold the app's token for a repository in one
store for its life, which every binding it makes, on any thread, SHALL
hold its tokens in, so no binding of its gets a repository's token while
one it holds lasts. Two bindings that need a repository's token at once
SHALL get it once. A token held SHALL be taken by no app of another id
(134; record 0108 as amended 2026-11-19).

#### Scenario: Bindings on several threads share one token
- **WHEN** apps on eight threads holding one store ask at once for `o/r`'s token, which the credential command gives with an end an hour away
- **THEN** the command ran once, GitHub was asked once what the token reaches, every app took `token-1`, and an app of another id holding the store got its own
  (`apps_holding_one_store_get_a_repositorys_token_once` in
  `crates/sluice/tests/profiles/forge.rs`)

#### Scenario: The host process's looks buy one token
- **WHEN** a host process started afresh is held open with nothing in play, and looks at the idle repository four times, each look fetching the records from GitHub as the app
- **THEN** one token for `o/r` was bought
  (`the_host_process_buys_a_repositorys_token_once_across_its_looks` in
  `crates/sluice/tests/profiles/pull_requests.rs`)

### Requirement: A token got afresh by one binding is the one another refused takes
Where GitHub refused a token and the token held is another, got since by
another call, sluice SHALL take the token held in place of the refused
one, and SHALL neither run the credential command with `erase` nor ask it
for another (134; rule core.29; record 0108 as amended 2026-11-19).

#### Scenario: Two bindings refused one token
- **WHEN** two apps hold one store and `token-1`, GitHub refuses `token-1` to the first, which gets `token-2`, and the second is then renewed in place of `token-1`
- **THEN** the second takes `token-2`, and the command ran with `get`, `erase` for `token-1` and `get`, nothing more
  (`a_token_got_afresh_is_the_one_another_refused_takes` in
  `crates/sluice/tests/profiles/forge.rs`)

### Requirement: forge check runs in sluice host

`sluice forge check [<branch>]` SHALL send its folder, its branch where named, and `GH_TOKEN` or `GITHUB_TOKEN` from its environment where set, to `sluice host`. `sluice host` SHALL read the branch checked out in the folder where none is named, run the check with the app's token that it keeps, and send the findings. The command SHALL start no git, no `gh` and no credential command. (`one-github-client-per-host@786dccccffe1`, `clients-never-fetch-or-start-a-tool@8aa9c57f19b2`)

#### Scenario: The operator's token from the environment

- **WHEN** `GH_TOKEN` is set, and `sluice forge check main` runs
- **THEN** the checks that read the rulesets as the operator read them with that token

#### Scenario: No operator's token

- **WHEN** neither `GH_TOKEN` nor `GITHUB_TOKEN` is set, and `sluice forge check main` runs
- **THEN** each check that needs the operator's token says so and names `GH_TOKEN`, and the other checks run

### Requirement: An attached host with no forge table pushes as the cloud's app
On a host that a `host.toml` of flume's accounts folder attaches to a
drive, and whose config has no `[forge]` table, sluice SHALL fetch and
push a branch whose remote is on GitHub with a token that the cloud
mints for that repository alone, asked through weir-attach. A host whose
config has a `[forge]` table SHALL push as the app it names, attached or
not. (`an-attached-host-with-no-forge-table-pushes-as-the-clouds-app`,
`a-repositorys-forge-tokens-come-from-the-control-plane-of-its-account`)

#### Scenario: A landing on an attached host
- **WHEN** a host with no `[forge]` is attached to a drive whose `host.toml` registers `o/r`, and a landing on `main` pushes to `o/r` on GitHub
- **THEN** sluice asks the cloud once for `o/r`'s token, signed in the host calls' scheme, and git pushes `main` with that token, which no file of the repository holds (`a_landing_on_an_attached_host_pushes_with_the_clouds_token` in `crates/sluice/tests/end_to_end/remote.rs`)

#### Scenario: A forge table wins
- **WHEN** an attached host's config names `[forge]` with `app_id = 4242`
- **THEN** the branch's identity is `GitHub app 4242`; with no `[forge]` it is `the cloud's GitHub app`; and with no `host.toml` naming a drive it has none (`an_attached_host_with_no_forge_table_pushes_as_the_clouds_app` in `crates/sluice/src/profiles/mod.rs`)

### Requirement: The cloud is asked through the host.toml whose drive holds the repository
sluice SHALL ask the cloud for a repository's token through the first
`host.toml`, in the order of the accounts' ids, whose
`registered_repositories` names the repository, or an earlier name of
it, for a drive the file names. Where none names it, sluice SHALL ask
through the first file that names a drive whose repositories it holds
no word of. That file's host key SHALL sign the ask.

#### Scenario: The attachment whose drive registers the repository
- **WHEN** two attachments are on the host, and only the second's drive registers `o/r`
- **THEN** sluice asks for `o/r`'s token through the second's `host.toml`, signed by its key (`an_attached_host_asks_the_cloud_for_a_repositorys_token_and_holds_it` in `crates/sluice/src/profiles/github/cloud.rs`)

#### Scenario: A drive whose repositories were not sent
- **WHEN** one attachment's drive has no `registered_repositories` entry, and another's names `o/new` with the earlier name `o/moved`
- **THEN** sluice asks for `o/r` through the first, and for `o/moved` through the second (`a_drive_whose_repositories_were_not_sent_asks_the_cloud`)

### Requirement: The cloud's token is held until five minutes before its end
sluice SHALL hold the cloud's token for a repository in memory alone
until five minutes before its end, as it holds a bought one, and SHALL
write it to no file, git config or log. A commit it pushes SHALL name
the app's bot, read from GitHub with the token.
(`the-host-process-keeps-a-repositorys-token-until-five-minutes-before-its-end`)

#### Scenario: The token held until five minutes before its end
- **WHEN** sluice needs `o/r`'s token at once, 54 minutes later and 56 minutes later, the token ending in an hour
- **THEN** sluice asks the cloud at once and again at 56 minutes, and nothing at 54 minutes; a commit it pushes names `sluice[bot]` (`an_attached_host_asks_the_cloud_for_a_repositorys_token_and_holds_it`)

### Requirement: A repository the cloud gives no token for fails naming it
On an attached host with no `[forge]`, a repository that no drive of the
attachments holds SHALL fail the fetch or push that needs its token,
naming the repository and the accounts folder, and SHALL ask the cloud
nothing. A refusal from the cloud SHALL fail it in the cloud's words,
naming the repository and the `host.toml` it was asked through. Each SHALL
be a refusal of the repository's credentials that stands until the host
or the cloud changes.

#### Scenario: A repository no drive registers
- **WHEN** sluice needs the token of `o/elsewhere`, which no drive of the attachments registers
- **THEN** the call fails with `no drive of this host's attachments in <folder> registers o/elsewhere`, and the cloud is asked nothing (`a_repository_no_drive_holds_and_a_removed_host_are_refused_naming_it`)

#### Scenario: A host the cloud removed
- **WHEN** the cloud refuses the ask with `401` and `removed`
- **THEN** the call fails with `asking the cloud for o/r's token through <host.toml>`, followed by weir's words holding `removed` and the cloud's words (`a_repository_no_drive_holds_and_a_removed_host_are_refused_naming_it`)
