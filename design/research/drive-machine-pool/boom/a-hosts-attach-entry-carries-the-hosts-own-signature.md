## Context and problem statement

A host's attach decides which key may sign for the account, so it is a signed entry of the account's ledger (`timbers-ledger-is-one-object-for-each-account`, point 3). The cloud wrote `v1.HostKeyRegistered` on its own word. That entry names the host, its key and the attach code. It names no member and carries no signature, so nothing in it proves that the key's holder asked to attach, or who let the host in. `flume host attach` already signs the attach with the new key, and the seam checked that signature and dropped it. Version 1 of the ledger is stable, so it only grows, and `v1.HostKeyRegistered` gains no required field (`a-released-schema-version-only-grows`, which supersedes `a-released-schema-version-never-changes`).

The design agent ruled on 2026-12-14: "This change signs the attach alone." "The attach entry carries the signature that `flume host attach` already makes." "Every attach entry is signed. A host whose attach the ledger lacks signs its entry at its next signed request, naming the code's member that the Account's table records."

The design agent ruled on 2026-12-15 on the carry's key: "take the statement's key, and take it alone." The carry "reads no key from the host's Account row, for a row old or new, so the carry has one source and no case for which rows hold a key."

## Considered options

1. A new event of version 3, `v3.HostKeyRegistered`, that carries the host's own signature of one call, `attach`, `connect` or `sync`, with the fields that the call signed (chosen).
2. `by` and `signed` added to `v1.HostKeyRegistered`, as fields that no event requires.
3. A new version 4 of the ledger for the event.
4. An `sshsig` in `timber-key` over the event's own fields and the domain's digest, as a member's key events are signed.
5. A carry of a host whose attach the ledger lacks with nothing signed.
6. A carry of the key that the host's row holds where it holds one, and of the statement's key otherwise.

## Decision outcome

1. **A signed registration in version 3.** Each registration of a host's key that the cloud writes is a `v3.HostKeyRegistered`. It names what `v1.HostKeyRegistered` names, and two more fields. `by` is the member who took the attach code, where `attach_codes.member` records one. `signed` is the host's signature with the fields that it was made over. The cloud writes no unsigned registration of a host's key. The `v1.HostKeyRegistered` entries that a ledger holds stay as they are.
2. **The signature of one call.** `signed` is one of four closed objects, told apart by `call`. A `join` holds the pool, the enrolment's entry, the digest of the provider's proof and the machine's instance id, and its `by` is the owner who signed the enrolment (`a-machine-joins-a-pool-unattended-only-on-its-providers-proof`). An `attach` holds the origin and the digest of the code's bytes. A `connect` holds the origin, the time and the nonce. A `sync` holds the origin, the time, the nonce and the store's id. Each holds the host's 64-byte Ed25519 signature. A copy of the ledger rebuilds the signed bytes from the entry's fields and its key, and checks the signature from the entry alone.
3. **The attach's own signature.** For an attach, `signed` is the signature that `flume host attach` already makes. No host tool changes, and no entry holds the code or its secret.
4. **The `Ledger` checks before it writes.** The `Ledger` checks the grant, the key, and its rows of the host's key events, then the signature over the context that it builds from the entry. It refuses a signature that does not verify under the entry's key, records the refusal, and writes nothing. A registration sent again is answered from the rows. A host whose last key event is an unsigned registration gets its signed one after it, which names the unsigned one's leaf as its previous key event.
5. **A host whose signed attach the ledger lacks.** The Account registers such a host's key at the host's next connection or sync token ask. It registers the key that signed the statement, the one that the seam enrolled to the host and its Account. It reads no key from the host's row. The `Ledger` refuses a key whose SHA-256 is not the host's id, and a signature that does not verify under the key. The entry carries that statement's signature, names the code that the host's row names, and names the member that the code's row records. The seam takes the statement's nonce first, so no statement that the ledger publishes is presented again. While the attach's own job waits to register the key with the attach's signature, no connection or sync carries the host.
6. **A host's other calls carry no host.** A forge token's ask and a follow's read bind a repository's name, which the ledger never holds. `machine-key`, `local-ledger` and `join` carry an entry of their own. Where the ledger holds no key event of the host, each is refused 401 `statement`, and the host's next connection or sync carries it.
   - Not taken: `by` and `signed` in `v1.HostKeyRegistered` (option 2). Version 1 is stable, so it gains only a field that no event requires. The schema then lets every copy take an unsigned registration as well formed, and `v3.HostKeyRegistered` requires `signed`.
   - Not taken: a version 4 (option 3). A new event joins the newest version of its store, and version 3 is the newest.
   - Not taken: an `sshsig` over the event's fields (option 4). The host would learn the domain's digest, its previous key event and the code's member before it signs. That is a second call and a change to `flume host attach`.
   - Not taken: a carry with nothing signed (option 5). Every attach entry is signed, by the ruling.
   - Not taken: the row's key where the row holds one (option 6). The carry then has two sources of its key, and a case for each kind of row. The Account keeps no key (`timbers-ledger-is-one-object-for-each-account`), and the statement's key is the one that signed the entry.

## Consequences

- Good: every copy of the ledger checks each registration of a host's key from the entry alone, and reads who let the host in from `by`.
- Good: every standing host comes to hold a signed registration, by its attach or by its next connection or sync, with no person's act.
- Bad: a carried entry's signature binds the key, the cloud and a time, and not the code. Its `call`, `connect` or `sync`, says so.
- Bad: a host whose ledger holds no key event of it is refused its other calls until it connects or syncs.
- Bad: the `Ledger` checks no origin and no time of a signature. The seam checks both, and the entry keeps them for a reader.
