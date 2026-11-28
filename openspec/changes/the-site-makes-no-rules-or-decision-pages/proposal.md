# Proposal

## Why

sluice's rules and decisions live in Boom alone, as claims. The person
chose this on 2026-11-27: "Retire each repository's docs/adr and
docs/architecture rules: the instructions say Boom only, and the folders
go once Boom holds what is live." Boom now holds what is live, so
`docs/adr` and `docs/architecture` go.

The site's build makes a rules page from `docs/architecture/core.md` and
a decision page from each file in `docs/adr`. With the folders gone, the
build has nothing to make them from. On 2026-11-28 the person said yes
to a change that drops the requirement and those pages.

## What Changes

- The requirement "The site's rules page is made at build" goes from the
  `repository-gate` spec.
- The site's build makes no rules page and no decision pages.
  `site/scripts/rules.mjs` and `site/scripts/adrs.mjs` go, and so does
  the sidebar's Decisions section.
- The tree no longer tracks `site/src/content/docs/architecture/rules.md`.
- Each site page's link to a decision page goes.
- `docs/adr`, `docs/architecture` and `adrs.toml` go, with each file that
  reads them: the site build's inputs, the Vale settings and hook, and
  the exclusions of the `prose` script.

Out of scope:

- Code comments that cite a record or a rule by number stay as they are.
  A later chore names the claims instead.

## Capabilities

### Modified Capabilities

- `repository-gate`: the site's build makes no rules page.

## Impact

- `openspec/specs/repository-gate/spec.md`
- `site/package.json`, `site/astro.config.mjs`, `site/moon.yml`,
  `site/README.md`, `site/scripts/`, and the pages under
  `site/src/content/docs/` that link to a decision page
- `docs/adr/`, `docs/architecture/`, `adrs.toml`
- `.vale.ini`, `.claude/hooks/vale.sh`, `devenv.nix`, `moon.yml`,
  `.gitignore`
