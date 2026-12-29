# Cortex Critic Workbench

Drop a repo, a URL, or a pile of files. Five identical full-spectrum critics tear it apart at once, every finding carrying its evidence, sorted by consensus. Live at critic.alphaflux.net.

Plan and tracking: [TODO.md](TODO.md) | PLAN.md, IDEA.md, and ENDGOAL.md live on the companion branch (lab) at the same paths since adoption group 6 | [docs/RULES.md](docs/RULES.md) | [STATUS.md](STATUS.md)

## What it is

A gated, self-hosted analysis workbench. You hand it material (a GitHub repo, a URL, pasted text, or uploaded files) and a panel of five identical critics judges it against a 328-item rulebook under judging profiles (single-critic mode seats one). Every finding must carry a verbatim evidence quote and a failure scenario or it is dropped before anyone sees it, and the verdict is computed from the completed panel, never declared by a critic. Before the panel spends anything, a deterministic rule engine (a Rust core compiled to WebAssembly, hosted in Go) prechecks the material at zero model tokens.

Judging rides a server-wide route switch (internal/judgeroute) with three positions: the local model on the server, MiMo pay as you go, and the MiMo Token Plan. The standing position is local; MiMo answers only when an admin switches the route. Runs stream live progress, keep owner-scoped history, and export to TXT, Markdown, PDF, and JSON. Sign-in is by 6-digit email code. API access rides per-account keys (ccw_) and an MCP endpoint, and a GitHub App can post panel reviews on pull requests.

## How it is built and deployed

Nothing lands on red: scripts/check.sh must print ALL GATES GREEN (build, vet, lint, the full Go test suite with skip accounting, the race step, the Rust engine tests, and flutter analyze plus flutter test).

The server is one Go binary; cmd/workbench is only its boot and wiring shell. The client is the Flutter web app in flutter-app/, built with the pinned Flutter 3.24.5; after `flutter build web`, scripts/stage-engine-web.sh places the rule engine's WebAssembly bundle into the build, and the Dockerfile copies the bundle into the image.

Production is the Docker Compose stack in deploy/: the workbench (its runtime layered on the runner tools image from deploy/tools, which carries the check-pack binaries), its own SurrealDB (namespace and database `critic`), the walker sidecar (Chromium screenshots for URL runs), and the local judge services. The operator flow, health gating, and gotchas live in docs/RUNBOOK.md.

## The module map

The app is a grid: every feature is its own package under internal/ (71 packages), each carrying a README that names its job, its public surface, and its neighbors. Grouped the way the relational map groups them:

| Group | Packages |
| :--- | :--- |
| Shell and platform | cmd/workbench (the binary), internal/config, internal/diag, internal/metrics, internal/web, internal/mcp, internal/limit, internal/secrets, internal/idgen |
| Accounts and access | internal/auth, internal/acctdoors, internal/grants |
| Intake | internal/flatten, internal/parse, internal/fetchguard, internal/staging, internal/uploaddoors, internal/surveysvc, internal/inventory, internal/webapi, internal/pagination, internal/idempotency |
| The panel run | internal/runexec, internal/panel, internal/store, internal/progress, internal/queue, internal/runner, internal/riskscore, internal/laneroute, internal/relmap, internal/crosscheck, internal/findingverify, internal/gapaudit, internal/verify, internal/depth, internal/outcomes, internal/prpending, internal/diffparse, internal/tagging |
| Rulebook | internal/rulebook (the 328 checklist items the panel judges against) |
| Judge routing and providers | internal/judgeroute, internal/judgedoors, internal/mimo, internal/provider, internal/anthropic, internal/bedrock, internal/google |
| Data | internal/persist (the one persistence module), internal/surrealdb |
| Outputs and integrations | internal/export, internal/mailer, internal/cortexclient, internal/cortexdoors, internal/ingest, internal/dashdoors, internal/debugdoors, internal/ghapp, internal/ghdoors, internal/ghinstall, internal/ghreview, internal/ghwrite, internal/learnoutdoors, internal/queuedoors, internal/settingsdoors |
| Site walking | internal/walk, internal/walkdoors |
| Rule engine | internal/ruleengine, internal/enginedoors, internal/torchd, internal/learnings, internal/toolcat |

The full relational map (every page, screen, module, door, table, and wire, marked LIVE, PLANNED, or ABSENT with its source file) lives at docs/MAP.md and docs/relational-map/.

## Quickstart

```
export PATH="$HOME/goroot/go/bin:$PATH"
./scripts/check.sh
go run ./cmd/workbench
```

Then open http://localhost:8098 (CRITIC_ADDR overrides).

## Where the rules, map, and log live

- Build law for this repo: docs/RULES.md.
- The relational diagram: docs/MAP.md, with the full inventory in docs/relational-map/.
- The critic log: docs/critic-log/ (one record per panel finding, its prescribed fix, and its outcome; the records double as training data).
- Operations: docs/RUNBOOK.md. The rule engine's design: docs/RULE-ENGINE-SPEC.md (on the companion branch, lab, at the same path since adoption group 6).
