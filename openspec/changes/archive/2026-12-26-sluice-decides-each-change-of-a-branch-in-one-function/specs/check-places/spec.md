## MODIFIED Requirements

### Requirement: A pass counts only from a signer its check's places admit

On a branch with signers and a remote, the gate SHALL count a result of
a check only where the check's places admit its signer: `"hosts"` admits
each `ssh` signer, a pool the signer it names, and a check with no entry
every signer. A result of any other signer SHALL be missing, never a
fail, and SHALL prove no replay
(`a-run-counts-only-through-a-signer-the-gate-trusts@0c24660ec0e1`).

#### Scenario: Another host's pass of the same key

- **WHEN** `[runs_on]` keeps `a:test` to the pool `studio`, `main`
  trusts the signers `sessions` and `studio`, and the only recorded pass
  of `a:test`'s key is signed by `sessions` on the same system
- **THEN** `studio`'s replay of that key is unproven, `a:test` runs
  again on `studio` with no replay, and the submission lands on that
  pass

#### Scenario: A run another host reported

- **WHEN** a run of `a:test`, kept to `studio`, ends with a pass that a
  host signed as `sessions`
- **THEN** the check is missing, nobody is blamed, and a follow-up run
  holds it, open to `studio` alone

#### Scenario: A landing reads the results again

- **WHEN** a combination's checks read as passed, and the only signed
  result of `a:test`, kept to `studio`, is by `sessions`
- **THEN** the combination does not land, and `a:test` is named with the
  signer that its places do not admit

#### Scenario: A check with no entry

- **WHEN** no `[runs_on]` key names `b:test`, and `sessions` signed its
  pass
- **THEN** the pass counts, as it did before
