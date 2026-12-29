<!--
INSTRUCTIONS FOR THIS FILE (user and AI: read before editing. Keep this header.)
WHAT THIS FILE IS: the settled-decision log. One entry per decision, newest first: decision, why, what it supersedes, by whom. Settled questions are never re-asked.
No secrets, passwords, or tokens in this file, ever. No em dashes anywhere.
-->
# DECISIONS: Cortex Critic Workbench

## 2026-10-29 (late): The gate is strict clean-pass only
- **Decided:** Promotion requires all three at once: the panel run completed, the consensus band is accept, and zero findings of any severity survive the evidence gate. A surviving medium or low finding blocks, and the decision states the reason in plain words. There is no second gate mode.
- **Why:** David's rule for gated ingest is that the critics pass everything before material enters Cortex. The two-mode reading (strict versus no_blocking, selected by a CRITIC_INGEST_GATE config) would let lone low or medium findings into the brain under no_blocking, which contradicts the rule as stated. The config selector was not built; strict is the shipped rule, enforced in ingest.Decide and pinned by the verdict matrix tests.
- **Supersedes:** The no_blocking option in PLAN S12 as a build target. PLAN keeps the history; this entry is the operative rule until David changes it in words.
- **By:** David (the rule), implemented and recorded by Lulu

## 2026-10-29 (late): Script proofs in the gate are opt-in and run env-scrubbed
- **Decided:** Submitting an upload to the gate never executes its scripts by default. Proof execution is an explicit per-upload opt-in (proofs=true on submit, recorded on the upload), and when proofs do run, verify.RunScriptEnv replaces the child environment wholesale with a minimal set (PATH, HOME set to the scratch directory, LANG) so no server secret can reach staged code.
- **Why:** The re-audit found a new HIGH (N1) in the first wiring: the gate runner executed staged scripts with the full server environment, including the MiMo key and the SurrealDB password, on a networked container, over material that is untrusted by definition. The fix is proven both ways: a sentinel test shows the scrubbed child cannot see a planted secret, and a gate test shows the default path executes nothing at all.
- **Supersedes:** The implicit default that gate promotion would execute staged scripts as a side effect of submitting (T-2.7 era). The verify module's plain RunScript keeps its inheriting behavior for trusted callers.
- **By:** Lulu, under the audit gate (nothing ships with an open HIGH)

## 2026-10-29 (late): Cortex search owner re-check, and trace and nodes dropped at the proxy
- **Decided:** Both search paths (the typed cortexclient and the REST raw proxy) drop any returned chunk whose owner is present and differs from the caller's, and a drop emits a diag count. Chunks with no owner field pass through; that shape tolerance for shared or legacy records is a recorded choice, not a silent gap. The proxy does not forward upstream trace or nodes at all until they carry an owner model (backlog T-B.9).
- **Why:** Audit finding 5: the search path trusted upstream owner filtering while every other read in the codebase filters by owner client-side, and trace and nodes had no owner fields to check against, so forwarding them verbatim kept a leak path open.
- **Supersedes:** none
- **By:** Lulu, under the audit gate

## 2026-10-29 (late): The PDF extractor stays standard library only
- **Decided:** internal/parse extracts PDFs with a hand-built standard library reader (classic xref tables, FlateDecode and ASCII85 streams, Tj and TJ text operators, WinAnsi and UTF-16 strings). github.com/ledongthuc/pdf was tried first and rejected: its go directive (go 1.24.1) forced the whole module from Go 1.23 up to 1.24.1. Encrypted PDFs, object-stream and cross-reference-stream PDFs, and PDFs with no readable text layer return the typed ErrNeedsExtractor with a plain-language reason; extraction is never faked.
- **Why:** One dependency does not get to move the toolchain for the entire repo. The stdlib reader proved out on the real corpus the same night: the 16,425 page Eco Archive PDF extracted 47,884,523 characters in about ten seconds.
- **Supersedes:** none
- **By:** Lulu, under the stdlib-first rule

## 2026-10-29: Every chunk is dated by the server, tagged by owner, and trust-gated
- **Decided:** Ingest dates are stamped by the server clock at ingestion (UTC timestamp plus David's America/New_York date, source date beside it where known). Every chunk carries an owner tag (david, chris, shared), a source kind, its passport, and a trust tag. proven_working is earned only by running the thing and passing (verify module proof); AI-written material is ai_generated_unverified by default; unverified material is never presented as fact.
- **Why:** David's words this chat: "How would it know what day to injest? Also I want a tag on the data going to cortex. A little David or Chris tag so we know where the knoledge came from etc. Maybe proven working scripts.... Docs... Everything needs to be tested to make sure it true knoledge and not AI slop guess work"
- **Supersedes:** none
- **By:** David


## 2026-10-29: Agent access is MCP on the same domain, three proofs of one account
- **Decided:** The workbench hosts MCP at https://critic.alphaflux.net/mcp. An agent authenticates as a site account by (1) email plus password exchanged at /api/login for a bearer session token, (2) a per-user API key (ccw_ prefix, hashed at rest, shown once), or (3) the browser session. All tools are owner-scoped.
- **Why:** David's words this chat: "host an mCP accessable by email and password to the site so agents can use the site and API key etc. What ever we need so AI can use it". The login exchange and the key option both exist because the Dokploy gateway saga proved a connector that holds one credential cannot do a password flow per call, while David explicitly wants email and password to work here.
- **Supersedes:** none. This does not change the Dokploy MCP gateway's key-only decision, which was for that gateway.
- **By:** David


## 2026-10-29: Five identical full-spectrum critics
- **Decided:** The panel is five identical full-spectrum critics, decorrelated by lens order and framing only. The spec's five role headings (Architecture, Security, Code Quality, Business Logic, Performance) are report groupings, not separate critic roles.
- **Why:** David's words this chat: "I want to five identical." Matches his 2026-10-27 Critic redesign: role-split panels share blind spots; identical full passes catch different mistakes.
- **Supersedes:** The role-split panel in the master spec section 5 as a literal build.
- **By:** David

## 2026-10-29: Domain is critic.alphaflux.net
- **Decided:** The workbench lives at critic.alphaflux.net. cortex.itak.live stays the Cortex brain explorer.
- **Why:** David's words this chat.
- **Supersedes:** Any assumption the workbench would live on the Cortex domain.
- **By:** David

## 2026-10-29: Separate app and repo, Cortex reached through its API
- **Decided:** New repo cortex-critic-workbench, own SurrealDB database, talks to Cortex through its query API.
- **Why:** Modularity and failure isolation; Cortex is already live and proven, rebuilding it inside the workbench would risk it.
- **Supersedes:** none
- **By:** Lulu, under David's modularity law

## 2026-10-29: Go-served UI, no SvelteKit build chain
- **Decided:** Go templates plus SSE for the UI, following the proven Cortex explorer pattern.
- **Why:** No JS build chain to break, no CDN, instant load, screenshot-verifiable. The spec itself names SSE.
- **Supersedes:** The SvelteKit option in the master spec section 2.
- **By:** Lulu, under David's proven-pattern rule; David can reverse by naming SvelteKit.

## 2026-10-29: Ingest is gated by the panel, and uploads get their own tab
- **Decided:** Nothing ingests into Cortex until the five critics pass it. Uploads stage first, the panel runs, only a full pass promotes material into Cortex with its tags. Blocked material stays staged with its findings. The workbench gets a dedicated Cortex Upload tab for documents and files, separate from inspection runs.
- **Why:** David's call (2026-10-29 08:02 EDT): "it could be only when the critics pass everything then it ingests stuff we need a tab just for uploading to cortex. Like for documents etc". The brain stays clean by construction, not by cleanup.
- **By:** David.
- **Stats:** would take: staging store plus gate verdict wired into promotion; effort: M; value: Cortex only ever holds panel-cleared knowledge; depends on: Phase 2 extractors and the Cortex write path (T-2.4).

## 2026-10-29: Frontend is Flutter Web, Go templates retire to fallback
- **Decided:** The workbench UI is rebuilt as a Flutter Web app on David's house stack (Flutter frontend, Go backend), served as static files by the Go server. The Phase 0 Go-template landing was a functional placeholder and David called it exactly what it was on sight (2026-10-29 11:05 EDT, with phone screenshots): 1990s AI slop. The stack switch exists precisely to avoid that.
- **Why:** David's rule and taste: Flutter plus Golang plus Rust is his stack; Flutter gives app-grade UI on phone and desktop from one codebase. Everything behind the glass is unchanged: Go API, MCP, panel, gate, tags all carry over untouched.
- **Supersedes:** The 2026-10-29 "Go-served UI, no SvelteKit build chain" decision. Go templates remain only as a no-JS fallback for /healthz-adjacent pages and the first-run /setup form.
- **By:** David, by direct reaction to the live site; recorded by Lulu.
- **Stats:** would take: flutter-app scaffold plus build wiring on ubuntu-server (Flutter SDK at /home/server/toolchain/flutter); effort: M; value: the front door stops embarrassing the product; depends on: nothing backend.

## 2026-10-29 (later): Landing design is Neon HUD, picked by David from 10 concepts
- David asked for about 10 landing concepts with different color schemes and styles, screenshotted for him to pick by looking (standing rule for project landing pages). He picked concept 1, Neon HUD: deep space navy #040814, cyan #22D3EE primary, magenta #E879F9 secondary, grid backdrop, mono style labels.
- The whole app theme converts to that palette, with the critique fixes baked in: every text color measured at 4.5:1 or better on every surface (faint now 5.1:1 minimum, was 4.58:1 and used for real content), bottom nav on a raised surface with a solid cyan indicator and a bright top border, primary buttons cyan with near black text at 9.2:1.
- Landing copy rule from David the same day: no "gated access" or access control language anywhere on the landing; the site is for David and Chris, it does not need to announce that. The Gated access card is deleted and the landing carries exactly one Log in action.

## 2026-10-29 (night): Panel execution gets its own timeout, CRITIC_PANEL_TIMEOUT_SEC
- **Decided:** Chunked panel execution runs under a dedicated config timeout (CRITIC_PANEL_TIMEOUT_SEC, default 3600) at both call sites (runs executeRun, uploads runGate), detached from the per-request RequestTimeout (default 120s), which still bounds the HTTP handlers themselves.
- **Why:** Sections run sequentially; a corpus-scale run (the Eco Archive PDF is about 240 sections at the 200k default) would be killed by the 120 second request budget long before finishing. The timeout is config, never a constant, per the build-20-years rule.
- **By:** Lulu, from the wave 2 panel chunking report.

## 2026-10-29 (night): SurrealDB functions denied outright, SURREAL_CAPS_DENY_FUNC=true
- **Decided:** The database service runs with SURREAL_CAPS_DENY_FUNC=true in place of SURREAL_CAPS_ALLOW_FUNC star.
- **Why:** The app calls zero SurrealDB functions: its only database traffic is REST /key puts, gets, and deletes of JSON records, with no SurrealQL constructed anywhere. The full endpoint and function inventory is in ~/workspace/critic-workbench/surreal-caps-recommendation.md. Verified live at the wave 2 deploy: hydration and persistence work with the deny in place. If the app ever moves to /sql expressions or schema defaults, widen to a named function family list alongside the deny, never back to star.
- **By:** Lulu, under the security-by-default rule.

## 2026-10-29 (night): MCP tools are canonical in internal/mcp, and start_panel_run is live
- **Decided:** The server registers the tool set from internal/mcp (mcp.RegisterTools) instead of closures in package main, and start_panel_run ships through a StartRun seam in ToolDeps. The seam is filled by app.startRun, the single validated, quota-checked creation path extracted from the REST handler, so POST /api/runs and the MCP tool share one pipeline and the SSRF guard inside executeRun covers both.
- **Why:** The wave 2 MCP verification found the tools existed only as untestable closures; the canonical package versions are byte-matched against the REST export path and owner-scope tested. The seam extracted cleanly, so the S10 gap is closed rather than documented.
- **By:** Lulu.

## 2026-10-29 (night): Stranded database volume is preserved, the stack runs on v2
- **Decided:** After the deploy incident (STATUS.md), the original volume deploy_critic-data stays on the host untouched under its own name, and compose pins the data volume to deploy_critic-data-v2 with fresh server-side credentials.
- **Why:** The original root credentials existed only in the deleted deploy/.env and are unrecoverable; the volume's contents cannot be read without them, but deleting data is irreversible and the volume costs nothing to keep. A fresh store plus a fresh /setup is the honest recovery.
- **By:** Lulu, incident recovery; David can order the stranded volume deleted at any time.
