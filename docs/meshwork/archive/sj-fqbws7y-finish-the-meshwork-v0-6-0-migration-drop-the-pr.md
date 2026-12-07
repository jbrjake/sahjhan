---
id: sj-fqbws7y
title: "Finish the meshwork v0.6.0 migration: drop the project's own prime hook"
status: done
category: build/meshwork
verify: "all(contains .meshwork-version v0.6.0, lacks .claude/settings.json /SessionStart/)"
docs:
  - CLAUDE.md#worklist
seq: 10
created: 2026-12-07T23:26Z
---

The meshwork plugin is at 0.6.0. Its SessionStart hook fetched the v0.6.0
binary and moved `.meshwork-version` from v0.5.2. Then it printed
"yielding to the hook in .claude/settings.json that runs prime" and gave
no digest of its own.

That project-level SessionStart hook (`docs/meshwork/meshwork prime`) is
the pre-plugin wiring that the plugin's migrate.md step 4 removes. The
plugin's hook primes through the same shim, and while the project hook is
present it yields to it.

Checked and found clean: no vendored `.claude/skills/meshwork`, no root
`./meshwork` shim, no allow-rule pinned to a release tag in either
settings file, and the shim is byte-identical to the plugin's canonical
text.

Done when `.claude/settings.json` carries no SessionStart hook. The
plugin's hook then reports the project current and prints the digest
itself.

## log
- 2026-12-07T23:26Z created
- 2026-12-07T23:26Z open→doing — claimed by claude (96a50a9c-1703-4b47-b39c-7f5aeae017b6)
- 2026-12-07T23:26Z doing→done — verify exit 0 @ a988b12+9

## comments
- 2026-12-07T23:26Z [claude (96a50a9c-1703-4b47-b39c-7f5aeae017b6)] Removed the hooks.SessionStart block from .claude/settings.json and kept enabledPlugins (the project-scope plugin install whose hook replaces it). Proof: the plugin's session-start.sh, re-run with CLAUDE_PLUGIN_ROOT on 0.6.0, printed no change line and primed through the shim itself, with the 0.6.0 digest (queue: line, 75% context line) and no 'yielding' line. settings.local.json carries no meshwork rule. No vendored skill, no root shim.
