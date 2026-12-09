---
name: feature-spec
description: Write or update a 647 feature spec (the sourced, checked list of facts a 2011 feature needs). The specs and their scripts live in the RustCityRS/rs-majula-spec repo, cloned at docs/spec. Use before building or proving any 647 content.
---

# Feature specs (647, May 2011)

The specs moved out of this repo into RustCityRS/rs-majula-spec, so PRs here carry code only.
Never commit spec files to rs-majula: `docs/spec/` is in `.gitignore`.

1. If `docs/spec/feature-spec/SKILL.md` is missing, clone the spec repo there:
   `git clone git@github.com:RustCityRS/rs-majula-spec.git docs/spec`
2. Read `docs/spec/feature-spec/SKILL.md` and follow it. Its scripts run from the rs-majula root,
   e.g. `python3 docs/spec/feature-spec/scripts/spec_check.py docs/spec/647/<category>/<feature>.toml`.
3. Commit and push spec changes in `docs/spec` (the spec repo), not here.
