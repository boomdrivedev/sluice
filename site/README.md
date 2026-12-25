# The documentation site

The developer documentation at https://sluice.boomdrive.dev, an
[Astro](https://astro.build) site with [Starlight](https://starlight.astro.build),
built for the root of its own name. It is timber's component `site`
(`.config/timber.toml`): `site:archive` packs the build as
`archive/sluice-site.tar.gz`, main's gate runs it on the pool's `linux-x64`
runner for each landing that changes the site, and timber's workflow
deploys each version that beta takes to the Worker `sluice-site`, which
`wrangler.jsonc` names with its custom domain.

```sh
cd site
bun install            # the pinned dependencies, from bun.lock
bun run dev            # http://localhost:4321/
bun run build          # dist/, with every internal link checked
```

A writer can run [Vale](https://vale.sh) over the prose from the
repository root, with the rules in `styles/Sluice` and the settings in
`.vale.ini`: `devenv shell -- prose`. No task of the gate reads the pages
(record 0127).

## Where the pages live

`src/content/docs/`, one Markdown file per page, with the sidebar built
from the directories in `astro.config.mjs`:

| directory | pages |
|---|---|
| `index.mdx` | the start page: why, the four steps, install, quick start |
| `guides/` | the walkthrough |
| `reference/` | configuration, commands, state, telemetry |
| `architecture/` | how sluice is built |
| `many-hosts/` | the multi-host design, marked as under review and not built |
| `roadmap.md` | what is built and what is designed |

The brand marks are copied from `docs/brand/` into `src/assets/` and
`public/favicon.svg`, and the social card into `public/og.png`.

## The look and the start page

| file | what |
|---|---|
| `src/styles/brand.css` | the brand's colors and type over Starlight's, in both themes |
| `src/components/Hero.astro` | the start page's hero, with the animated diagram; other pages keep Starlight's |
| `src/components/Diagram.astro` | the diagram, inlined from `src/generated/sluice.svg` |
| `src/components/Flow.astro`, `Step.astro` | the start page's four steps; their prose is in `index.mdx` |

`src/generated/sluice.svg` is **generated**, by `scripts/diagram.mjs`
running `docs/diagrams/sluice.py --scoped` before every build and dev, and
is not committed. Change the diagram in `sluice.py`, then regenerate
`docs/diagrams/sluice.svg` for the README.

## Conventions

The pages use the words a user sees: branch, submission, checkout,
combination, blamed, result, test, parallel, batch, state. Nothing
commercial appears here (rule core.13).
