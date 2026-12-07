## ADDED Requirements

### Requirement: A preview's drive is the one its asking names

`sluice preview <branch> <revision> --drive <id>` SHALL record `<id>` as the drive of the preview it makes, and the preview's record SHALL keep it. With no `--drive`, the preview SHALL have no drive. sluice SHALL take a preview's drive from no other source. Asking again for a preview that exists SHALL give it back with the drive it was made with.

#### Scenario: A preview that names a drive

- **WHEN** a caller runs `sluice preview main <R2> --drive 7c9e6679-7425-40de-944b-e07fc1f90ae7`
- **THEN** the preview's record names the drive `7c9e6679-7425-40de-944b-e07fc1f90ae7`

#### Scenario: A preview that names no drive

- **WHEN** a caller runs `sluice preview main <R2>`
- **THEN** the preview's record names no drive

#### Scenario: Asked again with another drive

- **WHEN** a caller asks for the preview of `R2` with `--drive d1`, its command starts, and a caller asks for it again with `--drive d2`
- **THEN** the second asking gives back the same preview, whose record still names `d1`

### Requirement: A preview's drive not of a drive's form is refused

`sluice preview` SHALL refuse a `--drive` that is empty or that holds a character other than a letter, a digit, `-` or `_`, as a submit refuses it. It SHALL exit 64 and name the drive given, before it reads the branch or makes anything.

#### Scenario: A drive with a slash

- **WHEN** a caller runs `sluice preview main <R2> --drive a/b`
- **THEN** it exits 64, its words name `a/b`, no checkout is made and no port is taken
