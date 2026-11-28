# Tasks

The site has no task in the gate: its build is the Pages workflow's. A
check of the site's pages is that workflow's build, whose link validator
fails on a link to a page that does not exist.

## 1. The site makes no rules or decision pages

- [x] 1.1 Remove `site/scripts/rules.mjs` and `site/scripts/adrs.mjs`, and
  their calls in the `prebuild` and `predev` scripts of
  `site/package.json`. Check: `sluice exec main -- moon run root:format`.
- [x] 1.2 Remove the sidebar's Decisions section from
  `site/astro.config.mjs`, and the tracked
  `site/src/content/docs/architecture/rules.md`. Check:
  `sluice exec main -- moon run root:format`.
- [x] 1.3 Remove each site page's link to a decision page or to the rules
  page. Check: the Pages workflow's build, since no gate task builds the
  site.

## 2. The folders go

- [x] 2.1 Remove `docs/adr`, `docs/architecture` and `adrs.toml`. Remove
  their paths from the inputs of `site:build`, the sections of
  `.vale.ini`, the Vale hook, the `prose` script and `root:format`'s
  inputs. Check: `sluice exec main -- moon run root:format`.

## 3. The change

- [x] 3.1 Run `openspec validate the-site-makes-no-rules-or-decision-pages --strict`.
  Check: `sluice exec main -- moon run root:specs root:changes`.
- [x] 3.2 Archive the change with
  `openspec archive the-site-makes-no-rules-or-decision-pages`.
