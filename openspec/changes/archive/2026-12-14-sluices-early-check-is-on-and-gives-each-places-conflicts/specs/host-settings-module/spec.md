## MODIFIED Requirements

### Requirement: Each clones and conflicts option says its default

Each option under `services.sluice.settings.clones` and
`services.sluice.settings.conflicts` SHALL say in its description what
the key does, its form or its unit and least, and sluice's default where
it is unset: the refresh off, the early check on, and each interval
`"5m"`, one minute at least
(`sluice-host-alone-fetches-and-only-when-an-act-asks@bc314639bc63`).

#### Scenario: The options' descriptions

- **WHEN** the module's options are evaluated
- **THEN** the description of `settings.clones.root` holds `~/` and
  `[host] clones`; that of `settings.clones.refresh` holds `false`;
  those of `settings.clones.refresh_interval` and
  `settings.conflicts.early_check_interval` each hold `"5m"` and `"1m"`;
  and that of `settings.conflicts.early_check` holds `true` and `false`
  ("The clones and conflicts options say their defaults" in
  `nix/tests/file.nix`)
