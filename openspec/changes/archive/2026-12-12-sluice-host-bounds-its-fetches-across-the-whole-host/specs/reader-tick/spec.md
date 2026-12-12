## ADDED Requirements

### Requirement: A refusal of a remote host's sign-in or rate holds back every repository on it

When the remote refuses a fetch's sign-in or its rate, no repository
whose remote is on the same remote host SHALL be fetched until the
refused repository's wait ends. An act's ask of one SHALL then make no
call, and SHALL get its copy as last fetched and a refusal in the
remote's words, naming the remote host and when the hold ends; its own
last fetch and wait SHALL stay as they were
(`sluice-host-alone-fetches-and-only-when-an-act-asks@34b95f7bcec1`).

#### Scenario: GitHub refuses one repository's rate

- **WHEN** `o/a` and `o/b` each have `origin` on `https://github.com/`,
  an act's fetch of `o/a` is refused with `The requested URL returned
  error: 429`, and an act asks `o/b`'s `origin` within `o/a`'s wait
- **THEN** `o/b`'s ask makes no call, and its answer names `github.com`
  held until `o/a`'s wait ends, with the remote's words; the first act
  that asks `o/b` after that makes one call
  (`a_refused_sign_in_or_rate_holds_every_repository_on_its_host` in
  `crates/sluice/src/profiles/fetches.rs`)

#### Scenario: GitHub refuses the sign-in

- **WHEN** an act's fetch of `o/a` on `https://github.com/` is refused
  with `fatal: Authentication failed for 'https://github.com/o/a/'`
- **THEN** `o/b` on `github.com` is held as for a refusal of the rate,
  and an act's ask of a repository on `git.example.org` makes its call

### Requirement: A refusal of the sign-in or the rate is read from git's words

A refused fetch SHALL be a refusal of the sign-in where git says
`Authentication failed`, `could not read Username`, `could not read
Password`, `Invalid username or password`, `Permission denied
(publickey)` or an HTTP 401, and a refusal of the rate where git says an
HTTP 429 or a rate limit, in any case. The remote host SHALL be the host
the remote's address names when the fetch began, its user and port left
out.

#### Scenario: An address over SSH

- **WHEN** `o/a`'s `origin` is `git@github.com:o/a.git`, `o/b`'s is
  `https://github.com/o/b`, and `o/a`'s fetch is refused with
  `Permission denied (publickey).`
- **THEN** `o/b` is held, as on the same remote host `github.com`
  (`a_refusals_remote_host_is_read_from_the_address` in
  `crates/sluice/src/profiles/fetches.rs`)

#### Scenario: A rate limit in the remote's words

- **WHEN** `o/a`'s fetch is refused with `remote: API rate limit
  exceeded` and an HTTP 403
- **THEN** every repository on `github.com` is held

### Requirement: A refusal of one repository holds that repository alone

A refused fetch that git's words do not say is of the sign-in or the
rate, `Repository not found`, an HTTP 404 and an HTTP 403 that names no
rate among them, SHALL hold back only the repository it fetched, for its
own wait.

#### Scenario: A repository not found

- **WHEN** `o/a` and `o/b` each have `origin` on `https://github.com/`,
  an act's fetch of `o/a` is refused with `remote: Repository not
  found.`, and an act asks `o/b`'s `origin` within `o/a`'s wait
- **THEN** `o/b`'s ask makes one call
  (`a_refusal_of_one_repository_holds_it_alone` in
  `crates/sluice/src/profiles/fetches.rs`)

### Requirement: Every sluice host of the user honours a hold, and a restart keeps it

A hold of a remote host SHALL be honoured by every sluice host process
of the user on the host until it ends, a process started after the hold
began among them.

#### Scenario: sluice host starts again within a hold

- **WHEN** `github.com` is held after `o/a`'s fetch was refused for its
  rate, and sluice host stops and starts again within the hold
- **THEN** an act's ask of `o/b` on `github.com` makes no call until the
  hold ends, and makes one after it
  (`a_hold_is_kept_across_a_restart` in
  `crates/sluice/src/profiles/fetches.rs`)

### Requirement: A wait the remote's words name is kept where it is longer

Where a refused fetch's words name a wait, as `Retry-After: <seconds>`,
`retry after <n> seconds` and `try again in <n> minutes` do, the remote
SHALL go unasked for that wait where it is longer than the wait after
refusals in a row, past the minute that wait reaches, and a hold of the
remote host SHALL last as long. A named wait that is shorter SHALL
change nothing.

#### Scenario: The remote names five minutes

- **WHEN** `origin` refuses an act's fetch with `remote: rate limit
  exceeded, try again in 5 minutes`, and acts keep asking it
- **THEN** no call is made for five minutes, each ask in them gets the
  refusal, and the first ask after them makes one call
  (`a_wait_the_remote_names_is_kept_where_it_is_longer` in
  `crates/sluice/src/profiles/fetches.rs`)

#### Scenario: The remote names a shorter wait

- **WHEN** `origin` refuses an act's fetch for the first time, with
  `Retry-After: 3`
- **THEN** `origin` goes unasked for one floor, as for a refusal that
  names no wait

### Requirement: At most 4 reads of a remote run at one time on a host

sluice SHALL run at most 4 reads of a remote at one time on a host,
fetches and listings of every repository, across every sluice host
process of the user. A fifth SHALL wait for one to end, for as long as
a try may take, and a wait past that SHALL be a try the remote never
judged, which the retry policy tries again. A push SHALL NOT wait for
one (`sluice-host-alone-fetches-and-only-when-an-act-asks@34b95f7bcec1`).

#### Scenario: Six acts on six repositories at one time

- **WHEN** acts on six repositories ask their remotes at one time, and
  each fetch takes a second
- **THEN** no more than 4 fetches run at any one time, and each of the
  six asks is answered
  (`at_most_four_reads_of_a_remote_run_at_one_time_on_a_host` in
  `crates/sluice/src/profiles/fetches.rs`)

#### Scenario: A landing while four reads run

- **WHEN** four reads of remotes run on the host and a round pushes a
  landing
- **THEN** the push runs at once, and a fetch asked then waits for one
  of the four reads to end
  (`a_push_waits_for_no_read_of_a_remote` in
  `crates/sluice/src/profiles/pushed_refs.rs`)

### Requirement: After a restart the floor and the wait resume from the saved record of each fetch

sluice host SHALL keep, for each repository and remote, when its last
fetch began and ended, answered or refused, the refusals in a row, and
the end of a wait the remote named. After a restart, an ask within the
floor of that fetch SHALL get its answer and one within its wait SHALL
get its refusal, with no call, and the next refusal SHALL double the
wait from the refusals kept.

#### Scenario: A restart within the floor

- **WHEN** an act's fetch of `origin` is answered, sluice host starts
  again, and an act asks `origin` within the floor after that fetch
  began
- **THEN** the ask makes no call, and the act reads the copy
  (`the_floor_and_the_wait_resume_after_a_restart` in
  `crates/sluice/src/profiles/fetches.rs`)

#### Scenario: A restart within the wait

- **WHEN** `origin` refused three fetches in a row, and sluice host
  starts again one floor after the third
- **THEN** asks of `origin` make no call until the third's wait of four
  floors ends, each getting the refusal, and a fourth refusal after it
  waits a minute

## MODIFIED Requirements

### Requirement: The cloud's asks of previews wait out a refusal

sluice host SHALL take none of the cloud's asks of a repository's
previews while a refused ask of the repository's remote holds asks of it
back, within the wait after the refusal, or while a hold of the remote's
remote host holds asks of it back, until the hold ends, and SHALL take
them once the wait or the hold passes, when a preview's own fetch asks
the remote again
(`sluice-host-alone-fetches-and-only-when-an-act-asks@34b95f7bcec1`,
item 4).

#### Scenario: A refusal's wait

- **WHEN** an ask of `origin` is refused, and the cloud has asked for a
  preview of the repository
- **THEN** the repository's remote holds asks back within the wait
  after the refusal, so no ask of the preview is taken, and holds
  nothing back once the wait passes, the refusal still standing until
  an ask is answered
  (`a_refused_ask_holds_asks_back_for_its_wait` in
  `crates/sluice/src/profiles/branches.rs`)

#### Scenario: A hold of the remote host

- **WHEN** `o/a` and `o/b` each have `origin` on `https://github.com/`,
  an act's fetch of `o/a` is refused for its rate, and the cloud has
  asked for a preview of `o/b`
- **THEN** `o/b`'s `origin` holds asks back while `github.com` is held,
  with the hold's refusal naming `github.com`, so no ask of `o/b`'s
  preview is taken; and before `o/a`'s refusal it held nothing back
  (`a_hold_of_the_remote_host_holds_asks_back` in
  `crates/sluice/src/profiles/pushed_refs.rs`)
