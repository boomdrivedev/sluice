## Context

The registry protocol's sign-in answers a request with no token by a
401 that names a token service and the scope to ask for. timber's
registry client exchanges a refresh token at that service, and asks for
`pull,push` for each write (`the-registry-store-on-githubs-registry-asks-to-pull-and-push`).
timber keeps no credential: it reads one from Docker's configuration
at each use (`timber-keeps-no-credential`). A host is registered to its
account, and serves each drive of its stream
(`hosts-are-registered-per-account-and-a-drive-is-served-by-any-host-of-its-stream`).
A CI job reaches its drive's timber store by its forge identity
(`a-ci-job-reaches-its-drives-timber-store-by-its-forge-identity`).

## Options

1. A host signs in with its own key, and a GitHub Actions job,
   on GitHub's machine or on a CodeBuild machine that runs GitHub's
   jobs, with GitHub's token for its repository.
2. An owner makes an access key on the account page, and puts it into
   each host's Docker login and each CI secret.
3. Both.

## Outcome

Option 1.

```mermaid
sequenceDiagram
  participant T as timber
  participant R as registry.timber.dev
  participant A as app.timber.dev
  participant L as acme's ledger
  T->>R: push acme/shop/acme-inc/checkout
  R-->>T: 401 · realm, service, scope
  T->>A: the host's signature, or GitHub's token
  A->>L: a host of shop? a grant?
  L-->>A: pull, push
  A-->>T: token · one repository · 5 minutes
  T->>R: push, with the token
```

The registry's 401:

```http
WWW-Authenticate: Bearer
  realm="https://app.timber.dev/registry/token",
  service="registry.timber.dev",
  scope="repository:acme/shop/acme-inc/checkout:pull,push"
```

The token that app.timber.dev signs:

```json
{
  "iss": "app.timber.dev",
  "aud": "registry.timber.dev",
  "sub": "host:9c41…",
  "access": [{ "type": "repository",
    "name": "acme/shop/acme-inc/checkout",
    "actions": ["pull", "push"] }],
  "exp": 1765756800
}
```

- app.timber.dev takes a host's signature where the account's ledger
  holds the host's key, and the host serves the drive.
- It takes GitHub's token where the token's repository is the drive's.
- A machine of a pool of hosts signs in as a host, with its own key,
  once its join put the key in the account's ledger
  (`a-machine-joins-a-host-pool-unattended-only-on-its-providers-proof`).
- It signs a token for one repository, the actions that the drive's
  grants allow, and 5 minutes.

## Consequences

- Good: no secret is copied to a host or a job.
- Good: a token reaches one repository for 5 minutes alone.
- Bad: each new provider of machines adds a way to sign in.
