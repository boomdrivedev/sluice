A policy trusts a signer by its name. If the name could point at another key, who the signer is would change with no word to the policy. For a key in a key service, the signer's name is the key's ARN. It is the one name of the key that names nothing else and never moves.

For the machines of a pool, the signer's name is the pool of one pinned trust domain. Each machine's key is in the domain's ledger, under the pool, by an owner's enrolment, and no provider can point the name at a key that the ledger does not hold.

For a CI job's workflow identity, the listing is the identity of one workflow of one repository, `https://github.com/<owner>/<repo>/.github/workflows/<file>`, with no ref. One timber workflow runs on main and on each bolt, and no policy can list each bolt's branch (`every-merge-and-each-deploy-runs-one-timber-workflow`). Each run's certificate names its branch, and timber counts each signature only for the branches that its kind allows (`timber-signs-in-a-ci-job-by-its-workflow-identity`). A listing that ends in `@<ref>` names that workflow on that branch alone.

Breaks the rule:
- a signer listed by a key alias
- a signer named by anything that a provider can point at another key
- a workflow identity listed by a pattern that matches more than one workflow or more than one repository
- a listed workflow's signature counted for a branch that its kind does not allow

Does not break it:
- a signer that names one pool of a pinned trust domain, whose keys the domain's ledger holds
- a workflow identity listed with no ref, which names that workflow on each branch that its runs' certificates name
- one workflow listed on one ref, `@<ref>`, which counts for that branch alone

Sources:
- the claim `the-key-service-signer-takes-a-p-256-key-by-its-arn`
- the claims `timber-signs-in-a-ci-job-by-its-workflow-identity` and `every-merge-and-each-deploy-runs-one-timber-workflow`
