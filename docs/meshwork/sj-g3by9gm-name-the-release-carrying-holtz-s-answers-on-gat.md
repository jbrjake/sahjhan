---
id: sj-g3by9gm
title: Name the release carrying holtz's answers on gated completion and render triggers once it is cut
category: release
seq: 40
needs: [sj-s59swp6, sj-mm3twaj, sj-89dz8q3]
docs:
  - CLAUDE.md#release-rule
verify: contains Cargo.toml /^version = "0\.(29\.[1-9]|[3-9]\d\.)/
status: open
created: 2026-12-23T20:18Z
attachments: [attachments/sj-g3by9gm/holtz-after-the-lens.sh, attachments/sj-g3by9gm/holtz-render-repro.sh, attachments/sj-g3by9gm/event-forgery-repro.sh, attachments/sj-g3by9gm/readme_transcripts.py]
handoff: | # 2026-12-23T23:04Z claude (4f353f17-4cce-4675-ac7a-35b900f4da97)
  v0.29.1 is built and tested on main, and not cut. The owner ruled the
  number on
  2026-12-23 (comment). What is left is the RELEASE RULE in CLAUDE.md,
  from step 1
  on the final commit. Pushing needs the owner's OK in the session that
  pushes; it
  has not been given.
  
  The notes are `RELEASE-NOTES-v0.29.1.md` at the repo root, untracked,
  revised by
  the owner twice on 2026-12-23. Publish them as they stand.
  
  README.md is edited in the tree and waits for the owner's review. It
  lands
  before the bump. Owner, on its claim that every transcript is a real run
  at this
  version: "you can't just slot in a few changed lines of output though,
  the claim
  is that terminal output is all from this release and it needs to be." So
  every
  command was rerun by `readme_transcripts.py` (attached), on a release
  build of
  this source with only the version changed to 0.29.1. The layout is the
  owner's
  and deliberate: the `hook eval` JSON is condensed to be legible, and
  `working_dir` is the placeholder `/Users/you/proj`. The runner keeps
  both and
  compares the JSON by content. If code changes before the tag, run it on
  that
  build and apply the spec it writes with `../scripts/batch_edit.py`.
  
  Proven on 4799b35 (debug build; only docs and the store have changed
  since):
  fmt, clippy on the local 1.99.0 and on 1.100.0, the full suite (744),
  and the 69
  `--ignored` daemon tests. `rustup check` named 1.100.1 as current stable
  on
  2026-12-23 and only 1.100.0 was installed, so step 1 needs
  `rustup toolchain install` first.
  
  After the release: comment the tag on sj-mm3twaj and sj-89dz8q3, with
  the
  attached holtz and event scripts and sj-mm3twaj's `holtz-lens-repro.sh`
  rerun on
  the *published* binary. Each prints its own usage line.
  `holtz-lens-repro.sh`
  takes 0.29.0 as a fourth argument, to seed the state the new binary
  refuses to.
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

## comments
- 2026-12-23T22:45Z [claude (4f353f17-4cce-4675-ac7a-35b900f4da97)] Owner, 2026-12-23, in session, on the version: "i revised the release notes. however, i believe we should call it 0.29.1. there are no new features here i can see." So the release is v0.29.1, a patch, though d6eaf7f and 679a9f4 are typed `feat!`: `set complete` was already documented to run gates, and refusing a config that cannot work is a fix. The body of this task and commit 9cdba55 say v0.30.0; this supersedes them. He also asked for README changes where something is no longer accurate, uncommitted until he reviews. Push permission has not been given.
