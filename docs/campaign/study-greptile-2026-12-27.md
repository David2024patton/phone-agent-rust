# Study: Greptile Agent page (shared by David 2026-12-27)

What it is: a commercial autonomous code review service. It builds a
graph of the repo (files, functions, dependencies), then reviews each
pull request against that graph. Marketing page only; no pricing shown;
performance claims are testimonials, unverified here.

## What a review contains, per the page

- A 0 to 5 confidence score: how safe the PR is to merge, at a glance.
- A summary of key changes.
- Sequence diagrams and flowcharts generated for the PR.
- Unit tests automatically generated for new and changed code.
- One-click handoff of any comment to a coding agent to fix.
- Chat inside the PR for follow-up questions.

## Rules and tuning

- Custom review rules, a linked style guide, and rules scoped to file
  patterns in a ./greptile/rules folder.
- A minimum severity floor so only high-impact findings surface.
- Controls for when reviews run: every push, on request, or by path
  and label.

## What maps onto David's stack

- The judge seat in the Alpha83 landing flow is this product's job,
  done by our own lanes: verdict posted on the PR before merge. The
  pieces worth mining are presentation and scope, not the service:
  a numeric merge-confidence score on the verdict comment, per-PR
  diagrams (his GitHub skill already demands diagrams for a pack),
  path-scoped rules beside the repo RULES.md his briefs already carry,
  and auto-generated tests for changed code as a gate step.
- The severity floor matches his standing complaint about review noise:
  findings below the floor stay out of the PR entirely.
- His critic system is stopped by his order; nothing here restarts it.
  These are notes for the judge step he already runs, not a new panel.

Status: study material only. No signup, no repo access granted.

## Full sweep, 2026-12-27 02:38 EST (nine more pages David sent)

- TREX (Test Run Execute): the reviewer RUNS the code. Sandbox, installs
  dependencies, starts the touched services, sends real requests, uses
  computer use to click through apps, and leaves logs, screenshots, and
  traces on the PR. Claims about 20 percent more bugs than review alone.
  This is David's verify-on-the-real-surface law as a product.
- Pricing: 1 dollar per credit. Lite review 0.25, Base 1, Plus 3, Apex
  10, Auto about 1.5, TREX run 3, security Guard run 3. Pro is pay as
  you go with 100 free credits; Core is 100 dollars a month for one
  developer with unlimited Lite; Enterprise is custom and adds
  self-hosting. Free for open source; startups get 500 free credits a
  month for six months. Rough math at campaign volume: a Plus review
  plus a TREX run is about 6 dollars a PR before re-reviews, so a
  30-release wave lands near 200 dollars. Our own lanes cost tokens on
  our own terms instead.
- Independence: the validator is agent-agnostic (Claude Code, Cursor,
  Codex, Devin), exposes its comments over MCP, and names the fix loop
  "Greplooping": iterate a PR until it scores 5 of 5 with zero
  unresolved comments. A hard stop condition on the fix loop.
- CLI: `greptile review` reviews a local branch in about 60 seconds,
  and `--agent` prints findings as raw text with suggested fixes, made
  for a coding agent to consume before anything is pushed. That is a
  pre-PR self-check lane, which our builders could run on themselves.
- Security: two specialist agents, Guard for everyday changes and
  Citadel for high-risk ones (auth, encryption), each checking against
  a per-repo threat model: architecture, trust boundaries, sensitive
  paths. Radar scans dependencies daily and flags only vulnerabilities
  the code can actually reach. The public P0 examples lean heavily on
  tenant-boundary crossings, the same class David's tenancy sweep hunts.
- Learning: configuration lives in code (greptile.json, a .greptile
  folder scoped per directory), it auto-indexes existing rule files
  including AGENTS.md and Claude.md, and it learns from reactions,
  tags, and what gets merged. Reviews arrive in about 3 minutes; after
  2 to 3 weeks of feedback it stops raising things the team ignores.
- Partners: when a PR touches a partner API (Stripe, OpenAI, Vercel,
  WorkOS, and others), the review checks against guidance supplied by
  the vendor: their docs, implementation rules, known failure patterns.
  The comment carries the partner mark and a link to their docs.
- Knowledge Base: self-updating documentation for every significant
  module and flow, including each module's risk areas, past reverts,
  rollbacks, and incident fixes, and it is served to coding agents over
  MCP so the writer reads the same memory the reviewer uses. That is
  Cortex's job description, and our DRIFT files plus the dataset
  archive are the hand-built version of the same record.
