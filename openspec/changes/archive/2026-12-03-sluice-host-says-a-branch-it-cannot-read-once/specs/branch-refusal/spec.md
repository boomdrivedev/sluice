## ADDED Requirements

### Requirement: sluice host says a branch it passed by once, and writes nothing to it

`sluice host` SHALL pass by a branch whose policy, revision or state it
cannot read, and go on to every other branch. Its log SHALL say so on
one line naming the repository, `<branch> could not be read, passed
by:` and the words, once while the same words stand, never at each
pass. A pass SHALL write nothing to that branch (26; rule core.14).

#### Scenario: State another release wrote

- **GIVEN** `main`'s state holds a run in a state that sluice 0.93.2
  wrote and this release does not read, and a submission queued on
  `bolt/x`
- **WHEN** `sluice host` passes the repository twenty times
- **THEN** each pass passes `main` by in the words it was refused with,
  its log says `main could not be read, passed by:` with those words
  once, `main`'s state is as it was, and `bolt/x`'s submission lands
  (`a_branch_whose_records_cannot_be_read_is_refused_alone` in
  `crates/sluice/tests/reader_tick.rs`)
