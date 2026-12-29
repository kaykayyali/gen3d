---
purpose: Where every file in gen3d goes (enforced by docs-check layout)
owner: kaykayyali
issue: "#1"
last-reviewed: 2026-12-28
---

# Layout

The standard doc set (README.md, AGENTS.md, CLAUDE.md, CODEOWNERS, .gitignore, .gitattributes, .gitea/, docs/layout.md,
docs/contract.md, docs/standing-rules.md, docs/adr/, docs/adr/reasons/, docs/adr/archive/, docs/decisions/,
docs/runbooks/) is always allowed. Declare everything else below. Maintainer approves changes.

| Path | What |
|---|---|
| `Cargo.toml`, `Cargo.lock` | the Rust workspace |
| `crates/` | shape kernel, generators, program |
| `scripts/` | generators in Rhai |
| `examples/` | scenes |
| `review/` | bake and review pictures |
| `docs/slots.md` | design of slots, joins, runs and struts |
| `docs/asset-pack-catalog.md` | 18-pack Humble Bundle Godot 4 asset catalog mapped to gen3d generators and remake waves |
| `packs/` | declarative asset-pack manifests built by `gen3d pack` |
| `docs/briefs/` | what each new generator is for, answered with Kay before it is built (#4) |
| `docs/retro.json` | retro fixes, each with its prediction and check |
| `skills/` | agent skills (`SKILL.md`) for using, authoring, and reviewing with `gen3d` |

```docs-layout
allow:
  - Cargo.toml
  - Cargo.lock
  - crates/**
  - scripts/**
  - examples/**
  - packs/**
  - review/**
  - docs/slots.md
  - docs/asset-pack-catalog.md
  - docs/briefs/**
  - docs/retro.json
  - skills/**
exempt-frontmatter:
legacy-below: 0
```
