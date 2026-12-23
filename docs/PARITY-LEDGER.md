# Parity ledger

David's order of 2026-12-22: close the gaps to parity with the original AndroidHarness one for one, in sweep order; his changes wait until parity is reached.

This ledger lists only the four gap buckets: KNOWN GAP, NEW GAP, PLACEHOLDER, and UNREAD. MATCH, OURS AHEAD, and EXTRA WORK items are not listed here.

Campaign totals after folding in the UNREAD dispositions: MATCH 82, KNOWN GAP 52, NEW GAP 44, PLACEHOLDER 7, OURS AHEAD 20, EXTRA WORK 17, PHONE-PROOF 3, of 225 compared items.

Open build items at campaign open: 101 (103 gross gap items minus the two closed by 0.36.5). After batch 1 (0.36.7): 94. After batch 2 (0.36.9): 87. After batch 3 (0.36.12): 87 (NG9 and NG11 closed; NG38 and NG39 opened by the onboarding investigation recorded in DRIFT-0.36.12). After the skills cluster (0.36.14): 80 (NG19 to NG23 closed, and U20 and U22 settled with them).

Status values: OPEN, CLOSED (with release), PHONE-PROOF.

## Placeholder in ours

| # | Item | Status | Notes |
| - | - | - | - |
| P1 | Agent-run skills index and memory recall are charged but sent empty | CLOSED (0.36.5) | 0.36.5 sent the skills index, memory recall, and playbook as real content in agent runs |
| P2 | Settings rows whose phase justifications are now false | CLOSED (0.36.9) | The five rows are honest now: Chat settings, Coding, Live Mode, and Background & notifications open pointer pages that say what exists and where it lives (captures 295 to 298), the Web search row opens Chat tools (capture 300), and the Updates row subtitle follows the configured feed door (capture 299) |
| P3 | ContextSheet Context and Recovery tabs say nothing saves yet, beside features that are live | CLOSED (0.36.9) | The Context tab is real per-chat controls (pins as a standing lead part, summary override, remove-older-context cutoff; captures 282 and 283, saved values read back from the thread file), and the Recovery tab wires the real global auto-continue switch and drops the false resume furniture (capture 284). Remainder recorded in DRIFT-0.36.9: the original's per-chat recovery store is not built |
| P4 | The on-device voice road is a selectable surface with a refusal stub behind it | CLOSED (0.36.9) | The on-device pill is removed; the Dictation card shows the server door only and says on-device transcription is not built yet (capture 301). A stored on-device value still meets the honest refusal line, and the gate still refuses it |
| P5 | core/17-local-api is an empty crate still sitting in the build | CLOSED (0.36.9) | The crate's lib.rs and README now state plainly that it is the Phase 15 placeholder: no local API, no routes, nothing on localhost, no config switch (the false claim is also corrected in PLAN.md's module map). Phase 15 itself still waits for David's go |

## New gap

| # | Item | Status | Notes |
| - | - | - | - |
| NG1 | Knowledge retrieval with citation has no equivalent | CLOSED (0.36.7) | search_agent_knowledge built at the original's fidelity (1,400-char passages, step 1,200, top 6, filename and passage citation); proof capture 264 shows the retrieved passage and its citation in chat, with the wire bodies saved beside it |
| NG2 | Per-agent profile fields beyond prompt and brain | CLOSED (0.36.7) | The Pal record and editor now carry avatar, description, persona, thinking level and custom values, capabilities, memory mode, shared history, starters, knowledge files, and skill snapshots at the original's caps; proof captures 264 to 269 run through the new editor and list |
| NG3 | No per-conversation agent snapshot | CLOSED (0.36.7) | Every thread created from a Pal carries palSnapshot, the full profile JSON; proof capture 265 shows the thread answering from its snapshot after an app restart, and the stored thread record saved beside it carries the snapshot |
| NG4 | Starting a chat with a chosen agent | CLOSED (0.36.7) | Every Pal row carries Start, which creates a thread stamped with that Pal and opens it; proof captures 264 and 265 both began from a row Start |
| NG5 | Duplicate agent | CLOSED (0.36.7) | Row menu Duplicate makes a full copy with a fresh id and the copy name, opened in the editor; proof capture 266 shows the copy in the editor and 267 shows both Pals listed after the copy was renamed, with distinct ids in the store |
| NG6 | Agent library cap and field validation limits | CLOSED (0.36.7) | User library capped at 24 in the shell and again in the core store; field caps validated in the core at the original's limits; proof capture 268 shows the library at 24 of 24 with New Pal disabled and 269 shows Duplicate refused with a plain popup |
| NG7 | No Chat-mode empty state | CLOSED (0.36.9) | Chat home renders the active Pal's name, description, avatar, and starters (which send), or the four defaults (which prefill); the starter block hides while the composer holds text; Code home unchanged. Captures 280 (fresh home), 281 (prefill, cards hidden), 292 (Pal home), 293 (Pal starter sent). Deferred on purpose: entrance animation, keyboard-up chips, wide layout (DRIFT-0.36.9) |
| NG8 | Chat search matching semantics | CLOSED (0.36.9) | Built with U3 as one surface: word-prefix mode and Contains text mode in the Rust thread store (the original's FTS4 semantics reproduced in our database layer), the drawer's Messages section with 180-char highlighted snippets, chat rows matching on title only, hit tap opening the thread at the message. Captures 285 to 291; nine new store tests |
| NG9 | The built-in free provider's pooled, wire-probing shape | CLOSED (0.36.12) | One built-in preset named Harness replaces the Kilo and Pollinations presets: fallback pool kilo-auto/free and openai-fast (Pollinations always last), refresh from the filtered Kilo catalog (free AND tool-capable) cached under a source tag, pooled models routed keyless to the Kilo or Pollinations base, custom models probed per wire (chat, Anthropic, Responses) with the winner pinned, Zen headers and key borrowing, sanitize and the no-longer-available gate. Fixture-server proof captures 356 to 385; DRIFT-0.36.12 |
| NG10 | Thinking: graded levels and per-model vocabulary | OPEN | Original has an 8-level ladder with budgets and per-model resolution; ours is a binary switch from 0.36.4 |
| NG11 | Add a custom model ID from the picker | CLOSED (0.36.12) | "Custom model" entry in each remote provider's picker section header opens the add dialog (model ID field, Reasoning model checkbox, Add & Select); customs are stored per provider, lead the provider's list with the Custom tag, are selected on add, and carry a remove button; a fetched row for the same id keeps the Custom mark and returns plain when the mark is removed. Proof captures 364, 366, 380 to 385; DRIFT-0.36.12 |
| NG12 | Local models: Hugging Face hub search | OPEN | Original searches the hub with fit estimates; ours is bundled catalog plus import only |
| NG13 | Overflow window learning | OPEN | Original parses the real limit, learns a smaller window, and persists it; ours retries once and keeps the assumed window |
| NG14 | Step-level transient retry with backoff | OPEN | Original retries transient failures up to 3 times with jittered backoff, plus a slower rate limit path; ours reroutes a Limit once then fails |
| NG15 | Task-level budgets: cost, wall-clock, cross-resume | OPEN | Original checks token, cost, and minute budgets and persists use across resume; ours has a per-turn token budget only |
| NG16 | Compaction input hygiene: chunked summaries | OPEN | Original caps and chunks the transcript and merges summaries; ours sends the whole fold set in one call |
| NG17 | Pre-request history hygiene | OPEN | Original truncates old tool results and evicts old images every round; ours has compaction only |
| NG18 | Research and image nudges, hidden mid-turn notes | OPEN | Original nudges research and image turns and appends hidden notes; ours has the empty-reply nudge only |
| NG19 | Executable skill scripts and support files dropped | CLOSED (0.36.14) | Support folders references, templates, scripts, and assets are collected at scan time and listed on the detail sheet and in skill_view's Supporting files block; support reads serve the in-memory copy for your own and workspace playbooks and the folder copy for directory-backed ones, with the original's too-large refusal past the named cap; bundled scripts run through the shell tool, and the shell's skill-folder carve-out lets a playbook's own script run while writes into skill folders are refused. Emulator proof: demo-build's notes read back its marker, its script printed its marker, a redirect into the skill folder was refused (captures 406 to 410 and the drive log). DRIFT-0.36.14 |
| NG20 | Project-scope skills and source precedence dropped | CLOSED (0.36.14) | Three sources with the original's precedence: a workspace copy (the .harness/skills folder, behind its own named switch) beats your copy, which beats the built-in; losers vanish; two copies inside one source make the name ambiguous. Pins are keyed by name plus source, so approving one copy never approves another. Emulator proof: after the fixture relabel (DRIFT-0.36.14), the Playbooks screen read Your skills 6 and This workspace 4, and the diag held-back list named the four project copies waiting on their own pins. DRIFT-0.36.14 |
| NG21 | Third-party skill compatibility layer dropped | CLOSED (0.36.14) | The compatibility layer stands behind its named switch: $CLAUDE_SKILL_DIR, $CLAUDE_PROJECT_DIR, and $CLAUDE_PLUGIN_ROOT expand in bodies, support files, and command text; slash commands fill $ARGUMENTS, {{args}}, and $1 to $9, defer inline shell to a (Run ... and use its output.) placeholder (David's allowed-tools ruling: the list is data, never an approval), and inline @path files workspace-first under the named cap; host notes translate subagent talk; the intake road parses leniently. Emulator proof: vars-demo expanded both variables to real paths; the args-demo slash run filled its slots and deferred its shell line. DRIFT-0.36.14 |
| NG22 | Skill invocation controls dropped | CLOSED (0.36.14) | Skills carry category, model_invocable (off only by disable-model-invocation), and user_invocable (off only by user-invocable false), plus every unrecognized frontmatter field kept as data. The model index groups by category in order with descriptions cut at the named 80 characters; skills_list takes a category filter; the slash name set holds the enabled, user-invocable winners. Emulator proof: the demo category group stood in the index, the model-hidden playbook stayed out of it, and the router still found that playbook by situation. DRIFT-0.36.14 |
| NG23 | skill_manage create and patch dropped; per-skill enable toggle dropped | CLOSED (0.36.14) | skill_manage speaks create, patch, and delete with the original's strings: create takes a full SKILL.md, validates it (whole-file cap is a named setting), writes it into your skills folder, and pins it so it is live at once; patch needs exactly one match and writes the result into your folder; delete removes only your copy and drops its pin. The Playbooks screen carries a per-skill switch, bulk enable, disable, and delete with undo, and an editor with live validation. Emulator proof: create, patch, and delete answered with the exact strings in one drive; captures 406 to 410 show the screen. DRIFT-0.36.14 |
| NG24 | Memory organisation dropped | OPEN | Original has category, folder, pinned, enabled, keywords, and trigger-only; ours has none of those concepts |
| NG25 | Memory sections and per-agent private memory dropped | OPEN | Original separates CHAT, CODE, and SHARED and supports agent private memory; ours is one flat pool |
| NG26 | Consolidation digests and the memory graph dropped | OPEN | Original builds reviewed digests and a folder-hub map; ours has neither |
| NG27 | Memory write hygiene dropped | OPEN | Original refuses exact and near duplicates and stale updates and decays unused memories; ours dedupes on a text hash at insert only |
| NG28 | GitHub workspace import, connect, and publish UI | OPEN | Original imports a repo and publishes picked files through commit, push, and PR; ours has file tools and sign-in only |
| NG29 | GitHub token provisioning into the local toolchain | OPEN | Original writes a 0600 token file, a gh hosts file, and a gitconfig rewrite on every start; ours keeps the token in the vault and connector only |
| NG30 | GitHub PAT fallback and workflow scope | OPEN | Original has a PAT form and requests repo, workflow, and offline access with refresh rotation; ours is device flow with repo and read:user only |
| NG31 | User-created custom settings sections | OPEN | Original lets users add custom sections, editable by the agent; ours has a fixed hard-coded section list |
| NG32 | Agent settings tools and the agent settings catalog | OPEN | Original agent can find and change keyed settings; ours has no settings find or change tool |
| NG33 | Workspace config documents (harness.json and harness.jsonc) | OPEN | Original has per-workspace config with trust fingerprint and secret redaction; ours has one app-wide settings file only |
| NG34 | Updates: no SHA-256 and no signing-certificate check | CLOSED (0.36.5) | 0.36.5 added SHA-256 verification against the feed and a signer certificate check that fails closed |
| NG35 | No silent install route and no install-method choice | OPEN | Original can install silently via Root or Shizuku with a method setting; ours always ends in the user Install tap |
| NG36 | Update check cadence and changelog links | OPEN | Original auto-checks on foreground with retries and renders changelog links; ours shows plain text notes with no foreground-check class |
| NG37 | Troubleshooting diagnostic report | OPEN | Original runs live checks and renders a shareable READY, ISSUE, or OFF report per area; ours has a slot row and a log share only |
| NG38 | Skipping onboarding is not remembered | OPEN | From the onboarding investigation in DRIFT-0.36.12: there is no onboarding-complete flag, so a user who skips and never downloads a model or saves a provider is re-offered onboarding on every cold start. Recorded, not fixed, in 0.36.12 |
| NG39 | hasAnyModel compares against the current catalog's byte count | OPEN | From the same investigation: a future catalog byte-count change for a held model would un-mark it on update and re-offer onboarding. Recorded, not fixed, in 0.36.12 |

## Known gap

| # | Item | Status | Notes |
| - | - | - | - |
| KG1 | Per-agent knowledge files (up to 8 per agent, 32,000 chars each) not built | CLOSED (0.36.7) | Knowledge files live on the Pal record (up to 8, 32,000 chars each, 96,000 across the Pal) with editor add by paste or text file pick; retrieval is NG1; proof capture 264. The PDF remainder recorded in DRIFT-0.36.7 closed in 0.36.10: the editor import now routes PDFs and document photos through the documents module at the same caps (proof captures 303 to 308); OCR recognition on real ARM hardware rides as a phone proof in DRIFT-0.36.10 |
| KG2 | Projects and thread folders: the Projects tab renders "No projects yet." with no create path | OPEN | Record: MAPPING-LEDGER lines 449 and 787, NOT-YET, Phase 5 |
| KG3 | Regenerate a reply, with switchable answer versions and retry-with-another-model | OPEN | Record: MAPPING-LEDGER line 400 |
| KG4 | Edit a sent message and resend | OPEN | Record: MAPPING-LEDGER line 454 |
| KG5 | Fork a turn into a new session | OPEN | Record: MAPPING-LEDGER line 446 |
| KG6 | Native Anthropic, Gemini, and OpenAI Responses wire protocols: ours speaks one OpenAI-compatible shape to every door | OPEN | Record: DRIFT-0.11.0, still open |
| KG7 | ChatGPT subscription provider | OPEN | Record: MAPPING-LEDGER chatgpt NOT-YET, Phase 12 |
| KG8 | Multiple API keys per provider with rotation | OPEN | Record: DRIFT-0.11.0, still open; ours holds one key per provider |
| KG9 | Custom provider headers and per-provider proxy | OPEN | Record: DRIFT-0.11.0, still open |
| KG10 | Model visibility: hiding models from the picker | OPEN | Record: DRIFT-0.11.0 |
| KG11 | Configurable fallback chains replaced by the free-shelf-only auto-router | OPEN | Record: MAPPING-LEDGER router row, deliberate divergence |
| KG12 | 9Router bundled router program | OPEN | Record: MAPPING-LEDGER 9Router row, SLOT, deliberate divergence |
| KG13 | Global proxy row opens a "Not built yet" slot | OPEN | Record: docs/drift/04-providers.md entry 2 |
| KG14 | Safetensors local models and the Performance tab are labeled slots in onboarding | OPEN | Record: docs/drift/05-local-models.md |
| KG15 | Step ceiling, per-turn token budget, and circle detection are ours-only hardening; the original loop is unlimited with no circle detector | OPEN | Record: DRIFT-0.15.0 |
| KG16 | ToolError feedback: the session-level error class fails the run instead of feeding the error back as that call's result | OPEN | Record: DRIFT-0.15.0, honest remainder |
| KG17 | Cancellation granularity: our local stop lands only at a step boundary | OPEN | Record: DRIFT-0.15.0 |
| KG18 | Stream stall guard absent | OPEN | Record: MAPPING-LEDGER stream stall timeout NOT-YET |
| KG19 | Loop extras absent: steering messages between steps, side questions, subagents in the loop, goals with a judge and auto-continue | OPEN | Record: MAPPING-LEDGER rows, all NOT-YET |
| KG20 | Browser family absent entirely: 15 tools over an offscreen WebView host | OPEN | Record: MAPPING-LEDGER Part 3, Browser, NOT-YET |
| KG21 | MCP client support absent entirely | OPEN | Record: MAPPING-LEDGER Part 2 |
| KG22 | Local git family (10 tools) and most of the shell family absent; ours has foreground Bash only | OPEN | Record: MAPPING-LEDGER Part 3, NOT-YET, Phase 6 |
| KG23 | File transfer families absent (FTP and SFTP sync, an FTP server, and remote workspaces) | OPEN | Record: MAPPING-LEDGER Part 1.5 and Part 3 |
| KG24 | File history and rewind, and patch tools, absent | OPEN | Record: MAPPING-LEDGER Part 3, Files; ours has single-string Edit only |
| KG25 | CodeGraph (6 tools), the language-server tool, app-settings tools, plugins tool, doctor, and env_status absent | OPEN | Record: MAPPING-LEDGER Part 3 |
| KG26 | Subagents as tools absent | OPEN | Record: MAPPING-LEDGER Part 3, NOT-YET, Phase 5 step 6 |
| KG27 | Telegram remote control absent | OPEN | Record: MAPPING-LEDGER lines 428 and 775, NOT-YET, Phase 12 |
| KG28 | Offline OCR absent | OPEN | Record: MAPPING-LEDGER 1.2, NOT-YET |
| KG29 | Live Mode and the floating assistant panel are slots, not code | OPEN | Record: MAPPING-LEDGER 1.1 and 1.2 SLOT rows; DRIFT-0.25.0 |
| KG30 | Two memory systems, not one: the original's workspace notes have no equivalent in ours | OPEN | Record: MAPPING-LEDGER Part 4 row 10, NOT-YET |
| KG31 | Project-scoped memory absent | OPEN | Record: MAPPING-LEDGER, PARTIAL |
| KG32 | Attach a skill from chat: ours loads a skill on a slash name mention only; the picker sheet and slash list are missing | OPEN | Record: MAPPING-LEDGER, PARTIAL; DRIFT-0.24.0 |
| KG33 | Snippets as their own store (user-saved prompts invoked as slash commands) absent | OPEN | Record: MAPPING-LEDGER Part 4 row 7, NOT-YET, Phase 10 |
| KG34 | Skill and plugin marketplace install flow absent | OPEN | Record: MAPPING-LEDGER Part 2, NOT-YET |
| KG35 | Scheduled automations as saved workflows absent | OPEN | Record: MAPPING-LEDGER 1.4 and Part 2, NOT-YET |
| KG36 | Bundled skill count and subject diverge: 24 development skills in the original against our 10 per-phone-app playbooks | OPEN | Record: MAPPING-LEDGER Part 2, deliberate divergence in shape |
| KG37 | Forgejo browser OAuth cannot complete out of the box: forgejo_client_id ships empty | OPEN | Record: DRIFT-0.17.0; token door works, per-instance OAuth app ID is the user's to supply |
| KG38 | github_api (generic door) and github_search missing | OPEN | Record: MAPPING-LEDGER Part 3; DRIFT-0.16.0 |
| KG39 | GitHub writes are fixture-proven only; the first live write is still David's on his phone | OPEN | Record: DRIFT-0.19.0 |
| KG40 | Settings search depth: ours filters rows by title and subtitle; the original opens the page, expands the section, and highlights the anchor | OPEN | Record: docs/drift/02-settings.md; MAPPING-LEDGER |
| KG41 | Settings and chat backup and restore are slots | OPEN | Record: MAPPING-LEDGER SLOT and NOT-YET rows |
| KG42 | First-run flow shape differs: the original's 5 steps include a storage step, a restore step, and a PowerUps capability checklist; ours has none of those three | OPEN | Record: docs/drift/08-first-run.md |
| KG43 | Version-bound partial downloads were our incident and fix; the original never had the mixing hole, and ours now exceeds it on resume | OPEN | Record: DRIFT-0.32.0 |
| KG44 | Usage and stats screen absent | OPEN | Record: MAPPING-LEDGER, NOT-YET; ours has a Usage slot row only |

## Unread, dispositioned 2026-12-22

| # | Item | Status | Notes |
| - | - | - | - |
| U1 | Whether a Pal's tool set and strictness are enforced per run in ours, and against the Pal active at run time or at thread creation | OPEN | KNOWN GAP, partly closed in 0.36.7: memory and skills are registered families now, so palWantsMemory is live and palWantsSkills was added, and a run's approval rung now takes the run-time Pal's effective strictness as its floor. Still open: a Pal's tool set remains additive; making it restrictive reworks the keyword install behavior across every family and is its own build. Batch 2 (0.36.9) re-read the install sites and confirmed the call: it stays open as its own build (DRIFT-0.36.9) |
| U2 | Whether the original lets a user switch the agent of an open conversation mid-chat | CLOSED (settled by reading, no build) | MATCH. Choosing an agent always creates a new conversation in the original, which is also ours |
| U3 | Whether the original's sidebar search shows the ChatSearch snippet excerpts or just the chat row | CLOSED (0.36.9) | NEW GAP, closed with NG8 as one surface. The original shows a Messages section with highlighted snippets of about 180 chars; ours now does the same (captures 285 to 291 in DRIFT-0.36.9) |
| U4 | Whether the original's Providers list itself reorders | OPEN | NEW GAP. The original reorders the Providers list under one persisted order; ours reorders only the free-router shelf |
| U5 | The original's per-model local limits UI against ours | OPEN | NEW GAP. The original has a full per-model limits record and settings sheet; ours has two hard constants and no per-model settings |
| U6 | The original's subagent model override | OPEN | NEW GAP. The original has a global subagent model override plus a per-task model resolver; ours has neither |
| U7 | Whether ours' Harness built-in provider card is backed by a real serving provider or is display data only | OPEN | PLACEHOLDER. The card is display data only; no serving provider stands behind it |
| U8 | Whether the original's provider Usage counts ever feed back into its context estimate | CLOSED (settled by reading, no build) | MATCH. Usage never feeds the original's context estimate; the estimate is text-length only, and ours estimates the same way |
| U9 | Whether ours' plain-chat path applies any compaction at all | OPEN | NEW GAP. Ours' plain-chat path never compacts: the remote path sends full history unbounded, the local path silently drops everything but the last user message |
| U10 | The original's exact default maxIterations at the RunManager call sites | OPEN | KNOWN GAP. The default that reaches runs is 0, unlimited; this is the already recorded KG15 difference |
| U11 | Our own tool total: the ledger reaches 71 at 0.24.0 and DRIFT-0.36.0 adds 5 (76 implied), but summing the families from source gives 83 | CLOSED (settled by reading, no build) | MATCH. The MAPPING-LEDGER tool-count arithmetic error (github_file row counted as 1 instead of 8; true exposed total 83), corrected in 0.36.7 |
| U12 | Whether the original's doctor tool GitHub half does anything our connector health checks already cover | OPEN | NEW GAP. Doctor-style GitHub diagnostics (plan and account type, granted scopes with missing-scope warnings, rulesets and branch-protection probe) have no counterpart in ours beyond a login ping |
| U13 | Whether the original gates tools per workspace beyond the config and MCP trust mechanisms | OPEN | NEW GAP. The original gates tools per workspace binding (canEdit grants, availability and route enforcement); ours has one fixed writable workspace root and nothing to gate per workspace |
| U14 | Whether the original's shell-mediated input tap and swipe path is ever exercised by its agent in practice | CLOSED (settled by reading, no build) | MATCH. The shell-mediated input path is wired into agent tool execution end to end in the original; it is not prompt text and preview only |
| U15 | Ours' virtual-display session against a real app with real takeover | PHONE-PROOF | STILL UNREAD. Settles only on David's phone with Shizuku installed and paired: launch a real app onto the capsule display, let the agent act, then take over with Bring to my screen |
| U16 | Ours' masking against a real BLOCKED-tier app on device | PHONE-PROOF | STILL UNREAD. Settles only on David's phone with a real banking, authenticator, or crypto app in the foreground, checked by screen summary, capture, and an action attempt |
| U17 | The original Live Mode's exact TTS engine and voice routing per turn | OPEN | KNOWN GAP. Routing does not change per turn: the same saved engine and saved or default voice speak every Live reply; Live Mode in ours is a slot (KG29) |
| U18 | Whether the original's plain database is protected in practice by Android file-based encryption on a locked device | PHONE-PROOF | STILL UNREAD. Settles only on the target device in the locked, before-first-unlock state, by checking encryption state, credential-encrypted storage, and Direct Boot status together |
| U19 | Whether the original's backup_rules and data_extraction_rules exclude the memories database from its allowBackup true backup | CLOSED (settled by reading, no build) | OURS AHEAD. Neither original file excludes the memories database, so it sits inside the backup; ours excludes the memory store and seals it |
| U20 | Whether the original's skill scripts are executed end to end in a live run | CLOSED (0.36.14) | Settled with NG19: the original's scripts execute in a live run through generic shell calls, and ours now runs a playbook's own script the same way (the demo script printed its marker in the proof drive); the shell carve-out is the only fence. DRIFT-0.36.14 |
| U21 | Whether the original's automations can invoke a named skill as a step | OPEN | KNOWN GAP. There is no skill-step feature in the original to port; automations themselves are absent in ours (KG35) |
| U22 | Whether ours has any per-skill disable beyond the master switch outside SkillsActivity.java and core/13-skills | CLOSED (0.36.14) | Settled with NG23: the per-skill disable now lives in the named settings list and is honored by the index, the trigger loader, the slash set, and skill_view itself, which answers with the original's disabled message. DRIFT-0.36.14 |
| U23 | Whether ours rotates GitHub and GitLab refresh tokens on expiry the way the original does | OPEN | KNOWN GAP. Ours captures and stores both refresh tokens but never redeems or rotates them on expiry; the original does rotate |
| U24 | Whether the original's ConnectedAccountsSection covers accounts beyond GitHub and ChatGPT in a way ours should mirror | CLOSED (settled by reading, no build) | MATCH. The section covers ChatGPT accounts only; there is no extra account coverage to mirror |
| U25 | Whether ours performs minSdk, ABI, or signer checks inside the PackageInstaller session path beyond Updater.install re-running verifyUpdateFile | OPEN | KNOWN GAP. Ours performs no minSdk or ABI check in the session path, and no signer check there beyond the one inside verifyUpdateFile |
| U26 | Settings control counts on either side were not taken, so no numeric settings-parity ratio is claimed | CLOSED (settled by reading, no build) | OURS AHEAD. Ours has 232 named settings against the original's 142, a ratio of 1.63, with the caveat that the two counts are not like-for-like in scope |
| U27 | Whether 12-approvals is heavier than the original's full permission surface for the same job | CLOSED (settled by reading, no build) | EXTRA WORK. Ours is about 2.3 to 2.7 times heavier than the original for the same job; the extra weight is new machinery, not a parity gap to close |
| U28 | voice_wer_ceiling_percent and voice_memory_fit_min_free_mb are copied into the voice config JSON but no Java consumer enforcing either value was traced; they may be display-only | OPEN | PLACEHOLDER. The memory-fit floor is enforced in Rust; the WER ceiling is display and carry only, with nothing enforcing it |
| U29 | catalog_snapshot_date is read into the catalog JSON dump; whether any surface displays or acts on it was not settled | CLOSED (settled by reading, no build) | MATCH. The date is displayed as the catalog age line in the model picker catalog section; it is not acted on |
