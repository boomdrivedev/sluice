# Tasks

## 1. The fetcher keeps the age of its copy

- [x] 1.1 In `crates/sluice/src/profiles/fetches.rs`, each call of the repository's fetcher ends by writing `CopyAge`, `remote`, `began`, `ended` and `refused`, to `<common>/sluice-fetched/<remote>.json`: an answered call's wall-clock start and end, in RFC 3339 to the second, and no refusal; a refused call's remote's words, with the last answered call's times kept. `fetches::of` reads it back, so a restart keeps it, and `fetches::copies` reads each remote's with no process, with no times where none is kept (spec: "The overview gives the age of this host's copy of each remote"). Proved by `cargo test -p sluice --lib the_age_of_the_copy_is_kept_across_a_restart` and `an_ask_fetches_every_branch_and_the_records_in_one_call`.

## 2. The overview gives them

- [x] 2.1 `exec::Host::copies` gives the copies of the repository's remotes, `Bound`'s from `fetches::copies`, and the overview's document carries them as `copies`, the document sluice host answers `overview` with on its socket; the text overview says each on a line (spec: "The overview gives the age of this host's copy of each remote", its scenario "The text"). Proved by `cargo test -p sluice --lib a_copys_line_says_when_it_was_fetched_and_a_refusal_that_stands`.
- [x] 2.2 `site/src/content/docs/reference/commands.md` names `copies[]` among the overview's fields. Proved by `vale site/src/content/docs/reference/commands.md`, with no warning.

## 3. The spec

- [x] 3.1 The change's delta spec passes the repository's check of open changes. Proved by `moon run root:changes`.
