## REMOVED Requirements

### Requirement: The site's rules page is made at build

**Reason**: sluice's rules and decisions are claims in Boom. The
repository keeps no `docs/architecture` and no `docs/adr`, so the site's
build has nothing to make a rules page or decision pages from.

**Migration**: A reader finds sluice's rules and decisions with
`boom query --repository sluice`.
