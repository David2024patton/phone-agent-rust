<!--
INSTRUCTIONS FOR THIS FILE (user and AI: read before editing. Keep this header.)
WHAT THIS FILE IS: the build law for this repo in one page, at docs/RULES.md.
No secrets, passwords, or tokens in this file, ever.
-->
# RULES: Cortex Critic Workbench

- Modularity to the max: the app is a grid, every feature is a module in its own directory with its own interface.
- Build 20 years ahead: interface seams at every change-prone boundary (model provider, store, Cortex, parsers); limits are config with defaults, never compiled constants; data formats carry a version field.
- Every module ships debugging AND linting from birth: structured diag logging, a way to pull bug information out, and tests that assert values. A module without them is not done.
- Nothing lands on red: scripts/check.sh must print ALL GATES GREEN before any commit or push.
- Atomic commits: one module or feature per commit, pushed as soon as it is verified.
- Security by default: auth fails closed, owner scope on every query, no secrets in the browser or the repo, MiMo key server-side only.
- No emojis anywhere. Inline SVG icons only. No em dashes in prose, docs, or code.
- Exact brand casing: AlphaFlux, Cortex, Mimir, iTaK.

## The relational diagram (David's rule, 2026-11-18)
- Every project always carries a relational diagram of the whole system: every page, screen, module, door, table, and wire, each marked LIVE, PLANNED, or ABSENT with its source file. It is how the project stays on track, and it is built from the code, never from memory or invention. Where a plan and the code disagree, the code wins and the disagreement is named on the map.
- The diagram lives IN this repo under docs/relational-map/ (the inventory, the node and wire data, the rendered sheets, and the interactive diagram), and docs/MAP.md points at it. Any agent can read it in the repo without asking anyone.
- The diagram refreshes with EVERY update, not on request: a feature landing that changes a node or a wire updates the map in the same pass. A landing reported done with a stale map is not done.

## The companion branch (David's rule, 2026-12-09; adopted in groups 0 to 7, PRs #3 to #9)
- Main carries only what the product uses: the shipped code, its build files, and the standing documents (docs/RULES.md, docs/MAP.md and the relational map, the critic log, README, STATUS, and the standing keepers CHANGELOG, TODO, DECISIONS, docs/RUNBOOK.md, skills, extensions).
- Tests, test fixtures, and every other file the shipped product does not itself use live on the standing companion branch, named lab, at identical repo-relative paths, in the companion clone (~/workspace/critic-lanes/lab). New tests are written and committed there, never on main. Main never merges into lab.
- Gates assemble before they test: scripts/check.sh and scripts/live-proof.sh build the assembled tree (a main worktree at the head being gated, with the companion checkout's tracked files copied over it, never committed, so the assembled HEAD stays main's head) through scripts/assemble-gate-tree.sh, print the pairing (main head plus companion head) beside the gate run ID, and refuse a testless tree by name. A gate that prints green over zero tests has failed, not passed.
- CI checks out the companion branch beside main and exports CRITIC_COMPANION_DIR on the gate step, so CI assembles the same tree the local gate does.
- The production image build consumes the assembled tree as its build context (docs/RUNBOOK.md carries the build-prep note); the Dockerfile guard fails the build by name when the context carries no Go test files in the internal tree or the cmd tree.
- Moves between the branches happen one group per pull request behind the normal gates. A product change that needs test changes lands its companion commits in the same cycle, and the pull request names both heads it was gated against.

## Project specifics
- Panel law: five identical full-spectrum critics, decorrelated only by lens order and framing. Never role-split the critics themselves.
- Evidence gate: a finding without evidence (source plus quote) is dropped, never reported.

## Versioning (David's rule)
- Every release carries a real SemVer version, major.minor.patch, plus a running build number that rises on every build, released or not.
- Pre-release work lives in 0.x until the product is declared public at 1.0.0.
- One version number everywhere: the web version and build stamps, the MCP server version and build, the Flutter pubspec version, and the served version.json all move together in the release commit. A surface left at an old stamp is a defect.

## Critic gates (David's rules, 2026-12-04, suspended 2026-12-06)
- CURRENT RULE (David's direct order, 2026-12-06): multi-critic panels are SUSPENDED. Every gate runs ONE critic, ONE run, then move on; no re-panels and no repeat rounds chasing zero. A critic already mid-pass may finish that one pass. The suspension lifts only on David's word.
- Judges are Muse sub-agents first; MiMo Flash is the only fallback; MiMo Pro is never used.
- The gate sits on top of the commit gates and CI rules; it does not replace them. A green CI run with unreviewed code is still not a landing.
- SUSPENDED TEXT, kept as a historical note (the 2026-12-04 rule, in force until the 2026-12-06 suspension): after every phase or update, before any commit or push, SIX fresh sub-agent critics go over the change. The change is not pushed, and it is not reported done, until a complete panel returns ZERO findings. Findings get fixed, then a fresh panel re-reads; the loop runs until zero.
