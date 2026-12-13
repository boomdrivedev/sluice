# Proposal

## Why

sluice host bounds the fetches of each repository alone: its floor and
its wait after a refusal are kept for one repository and one remote, in
the memory of one process. So a remote host that refuses sluice's
sign-in or rate is still asked by every other repository on it, a burst
of acts across many repositories starts as many fetches at once as there
are repositories, and a restart forgets the floor and the wait and asks
the remote at once. On 2026-12-12 sluice host on the Willdan host
started about 70 git processes in 20 seconds. The decision
`sluice-host-alone-fetches-and-only-when-an-act-asks@34b95f7bcec1`,
item 4, bounds the whole host, and
`a-host-fetches-only-for-an-act-even-under-load@19964faff924` has each
landing count it.

## What Changes

- A fetch refused for the remote's sign-in or for its rate holds back
  every repository whose remote is on the same remote host, for the
  refused repository's wait. An act's ask of a held repository gets its
  copy as last fetched and a refusal in the remote's words that names
  the remote host and the end of the hold, and makes no call. A refusal
  that concerns one repository alone, such as `Repository not found`,
  holds that repository alone.
- Where a refused fetch's words name a wait, such as `Retry-After: 300`
  or `try again in 5 minutes`, the remote goes unasked for that wait
  where it is longer than the wait after refusals in a row, past the
  minute that wait reaches. The hold of the remote host lasts as long.
- At most 4 reads of a remote, fetches and listings, run at one time on
  the host, across every repository and every sluice host process of
  the user. A fifth waits for one to end, for as long as a try may take.
- For each repository and remote, sluice host keeps the start and end
  of its last fetch, answered or refused, the refusals in a row and the
  end of a named wait, beside the age of the copy. After a restart, the
  floor and the wait resume from that record, and the hold of a remote
  host resumes from its own file.
- The count of the calls to a remote (`cli:count`) runs the tests of
  the hold, the named wait, the bound of 4 and the restart.

Out of scope:

- The wait after a refused fetch counted from that fetch's end, not its
  start: the change `sluice-host-fetches-only-for-the-acts-it-names` on
  the same bolt carries it. This change keeps both the start and the
  end of the last fetch, so the wait resumes as either counts it.
- The floor as a setting of the host, 5 seconds at least: no change
  carries it yet. The floor stays 10 seconds.
- The overview showing a hold of a remote host or the end of a wait:
  `copies` stays as it is. No change carries it yet.
- A git `429` tried again within its call under the retry policy
  (remote-retry): the hold starts when the call ends. No change carries
  a git `429` as an allowance's pause yet.
- Reads of the forge's API keep their own pause (forge-allowance), as
  item 14 of the decision says.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `reader-tick`: adds the hold of a remote host after a refusal of its
  sign-in or rate, the wait the remote's words name, the bound of 4
  reads of a remote at one time on the host, and the floor and the wait
  resumed after a restart. The count of the calls under load
  (`The gate counts the calls to a remote under load`) takes the tests
  these name.

## Impact

- `crates/sluice/src/profiles/fetches.rs`: the fetcher reads and writes
  the hold of its remote host, keeps the named wait, and keeps and
  resumes its record across a restart; the host's slots and holds.
- `crates/sluice/src/profiles/pushed_refs.rs`: each try of a read of the
  remote takes one of the host's 4 slots beside the repository's fetch
  lock, and a held remote host refuses it with no process; the remote
  host is read from the remote's address at each call.
- `crates/sluice/moon.yml`: `cli:count`'s filter names the new tests.
- State: `<common>/sluice-fetched/<remote>.json` gains the last fetch,
  the refusals in a row and a named wait's end; the user's own
  directory (`/tmp/sluice-<uid>`, or `SLUICE_USER_SCRATCH` in tests)
  gains `fetching/` with the 4 slots and `fetch-holds/` with a file for
  each held remote host.
- No change to a command's output, the overview's document or a
  setting.
