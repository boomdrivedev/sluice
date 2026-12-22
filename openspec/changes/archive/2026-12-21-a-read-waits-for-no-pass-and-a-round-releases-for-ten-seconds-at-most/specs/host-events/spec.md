# Spec Delta

## MODIFIED Requirements

### Requirement: Triggers during a reading join one reading after it

For each repository, the host process SHALL have at most one reading in flight. Triggers that come while a reading is in flight SHALL make one more reading due after it, however many they are. The newest reading SHALL replace the older one in what the host process keeps. A change's own state read is no such reading, and SHALL run beside the one in flight. (`tokio-streams-before-rxrust@0b9fc11cda8b`, `one-read-in-flight@46e5af6765be`)

#### Scenario: Five serves during a reading

- **WHEN** a reading of a repository is in flight, and five commands send `serve` for it before the reading ends
- **THEN** the host process makes one more reading of it after the first, and no third
- **AND** it reads the state that those commands changed while the first reading is in flight
