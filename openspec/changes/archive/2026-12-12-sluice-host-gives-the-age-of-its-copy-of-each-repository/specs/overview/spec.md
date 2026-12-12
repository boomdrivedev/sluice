## ADDED Requirements

### Requirement: The overview gives the age of this host's copy of each remote

`sluice overview --json`, and its document on sluice host's socket,
SHALL have `copies`: an entry for each of the repository's remotes, with
`remote`, `began` and `ended`, when the last answered fetch began and
ended, `null` where none is kept, and `refused`, the remote's words while
a refusal of a later fetch stands, else `null`. sluice host SHALL keep
them in its own state, so a restart keeps them
(`sluice-host-alone-fetches-and-only-when-an-act-asks@6356e2d574f7`).

#### Scenario: A fetch answered, then one refused

- **WHEN** an act's fetch of `origin` is answered, and a later one is
  refused
- **THEN** `copies` gives `origin` the answered fetch's `began` and
  `ended` and the refusal's words, and gives them again after sluice
  host starts afresh; once a fetch is answered again, `refused` is
  `null`
  (`the_age_of_the_copy_is_kept_across_a_restart` in
  `crates/sluice/src/profiles/fetches.rs`)

#### Scenario: A remote never fetched

- **WHEN** the repository has the remote `upstream`, which no fetch of
  this host's asked
- **THEN** `copies` gives `upstream` with `began`, `ended` and `refused`
  `null`

#### Scenario: The text

- **WHEN** `sluice overview` prints without `--json`
- **THEN** it says each remote's copy on a line, `origin as fetched at
  <began>`, or `upstream never fetched on this host`, with `its last
  fetch was refused:` and the first line of the remote's words while a
  refusal stands
  (`a_copys_line_says_when_it_was_fetched_and_a_refusal_that_stands` in
  `crates/sluice/src/overview.rs`)
