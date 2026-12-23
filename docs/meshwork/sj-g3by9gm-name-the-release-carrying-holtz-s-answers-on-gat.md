---
id: sj-g3by9gm
title: Name the release carrying holtz's answers on gated completion and render triggers once it is cut
category: release
seq: 40
needs: [sj-s59swp6, sj-mm3twaj, sj-89dz8q3]
docs:
  - CLAUDE.md#release-rule
verify: contains Cargo.toml /^version = "0\.[3-9]\d\./
status: open
created: 2026-12-23T20:18Z
---
Both holtz asks wait on a version to pin. Cutting it is the owner's. When it is
cut: comment on both answer tasks with the tag, and rerun the attached
reproductions against the *published* binary. The notes draft is
`RELEASE-NOTES-v0.30.0.md` at the repo root, untracked, for the owner to revise.

## log
- 2026-12-23T20:18Z created
