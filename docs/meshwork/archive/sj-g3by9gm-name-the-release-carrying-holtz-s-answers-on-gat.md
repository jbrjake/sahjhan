---
id: sj-g3by9gm
title: Name the release carrying holtz's answers on gated completion and render triggers once it is cut
category: release
seq: 40
needs: [sj-s59swp6, sj-mm3twaj, sj-89dz8q3]
docs:
  - CLAUDE.md#release-rule
verify: contains Cargo.toml /^version = "0\.(29\.[1-9]|[3-9]\d\.)/
status: done
created: 2026-12-23T20:18Z
attachments: [attachments/sj-g3by9gm/holtz-after-the-lens.sh, attachments/sj-g3by9gm/holtz-render-repro.sh, attachments/sj-g3by9gm/event-forgery-repro.sh, attachments/sj-g3by9gm/readme_transcripts.py]
---
Both holtz asks wait on a version to pin. Cutting it is the owner's. When it is
cut: comment on both answer tasks with the tag, and rerun the attached
reproductions against the *published* binary. The notes draft is
`RELEASE-NOTES-v0.30.0.md` at the repo root, untracked, for the owner to revise.

## log
- 2026-12-23T20:18Z created
- 2026-12-23T20:39Z handoff by claude (4f353f17-4cce-4675-ac7a-35b900f4da97)
- 2026-12-23T22:45Z handoff by claude (4f353f17-4cce-4675-ac7a-35b900f4da97)
- 2026-12-23T22:55Z handoff by claude (4f353f17-4cce-4675-ac7a-35b900f4da97)
- 2026-12-23T23:04Z handoff by claude (4f353f17-4cce-4675-ac7a-35b900f4da97)
- 2026-12-24T00:56Z open→done — verify exit 0 @ 24680b8+12

## comments
- 2026-12-23T22:45Z [claude (4f353f17-4cce-4675-ac7a-35b900f4da97)] Owner, 2026-12-23, in session, on the version: "i revised the release notes. however, i believe we should call it 0.29.1. there are no new features here i can see." So the release is v0.29.1, a patch, though d6eaf7f and 679a9f4 are typed `feat!`: `set complete` was already documented to run gates, and refusing a config that cannot work is a fix. The body of this task and commit 9cdba55 say v0.30.0; this supersedes them. He also asked for README changes where something is no longer accurate, uncommitted until he reviews. Push permission has not been given.
- 2026-12-24T00:56Z [claude (4f353f17-4cce-4675-ac7a-35b900f4da97)] v0.29.1 is released: https://github.com/jbrjake/sahjhan/releases/tag/v0.29.1 (published 2026-12-24T00:54Z, tag on 24680b8). Owner, 2026-12-23, in session, on the README and the release: "yep looks good to me. commit and release".
  
  Pre-flight on 1.100.1: fmt, clippy, the full suite (744) and the 69 daemon tests. Release run 51464567236 took four attempts. No step failed in any of them: in attempts 1 and 2 the macOS tests, and in attempt 3 the two macOS builds, were never given a runner ("The job was not acquired by Runner of type hosted", with GitHub's notice about macOS arm64 capacity). `macos-latest` is the current label (macOS 26 arm64), checked in actions/runner-images. The failed jobs were rerun on the same tag, and nothing in the workflow changed.
  
  Body set from RELEASE-NOTES-v0.29.1.md, byte-identical (sha256 d8960354…, 3953 bytes). The published aarch64-darwin binary passes SHA256SUMS and `gh attestation verify` (refs/tags/v0.29.1 @ 24680b8). All four reproductions and all 29 README commands were rerun on it, and the README differs by nothing but times, durations and hashes. The version is named on both answers.
