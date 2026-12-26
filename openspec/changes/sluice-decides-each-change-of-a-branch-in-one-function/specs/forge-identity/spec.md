## ADDED Requirements

### Requirement: A landing pushed as the app names the app's bot

Each landing commit sluice writes for a branch it pushes to GitHub as
its app SHALL have the app's bot as its author and committer: the bot's
login, the app's slug followed by `[bot]`, at `<bot user
id>+<login>@users.noreply.github.com` (record 0019 as amended
2026-11-18).

#### Scenario: A landing pushed as the app

- **WHEN** a request lands on `main` on GitHub, the host's `[forge]`
  naming the app whose bot GitHub names `sluice[bot]` with user id
  900042
- **THEN** the landing commit on `main` has `sluice[bot]
  <900042+sluice[bot]@users.noreply.github.com>` as its author and
  committer

## MODIFIED Requirements

### Requirement: git sends no header its configuration stores

A fetch or push sluice makes as its app SHALL send the remote no header
git's configuration stores for the remote's address in place of the
app's token, as `actions/checkout` stores its job's token (record 0019
as amended 2026-11-18).

#### Scenario: A job's token the checkout stored

- **WHEN** the repository's config holds
  `http.https://github.com/.extraheader` with the job's own token, and
  sluice pushes a landing with the app's token
- **THEN** the push carries the app's token alone, and GitHub records it
  by the app

## REMOVED Requirements

### Requirement: A commit pushed as the app names the app's bot

**Reason**: "A landing pushed as the app names the app's bot" states it
for a branch's records as they are, without the scenarios that they made
untrue.

**Migration**: Read "A landing pushed as the app names the app's bot" in
this spec.
