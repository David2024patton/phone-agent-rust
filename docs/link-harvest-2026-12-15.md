# Link Harvest, 2026-12-15: eight repos David dropped

All facts read from the repos themselves on 2026-12-15 (GitHub API plus
README). Star counts as of that day.

## The eight

1. **Mintplex-Labs/anythingllm-mobile** (227 stars, TypeScript)
   Source of the app David walked screen by screen. Its own framing:
   "your phone is the agent harness, and the model can live wherever makes
   sense": on-device small model, LAN pairing with LM Studio, AnythingLLM
   Desktop, or llama.cpp, or a cloud provider. Tools, documents, and chats
   stay on the device. Cloned to source/anythingllm-mobile (88 MB) next to
   PocketPal for source study.

2. **AAswordman/Operit** (10,220 stars, Kotlin)
   The heavyweight Android agent. Cloud and local models (MNN, and GGUF via
   llama.cpp). Tool calling with a per-tool permission setting: Allow
   automatically, Ask every time, or Deny; default is Ask. Device
   automation through Accessibility, Shizuku, or root. Built-in browser
   agent. Ubuntu 24.04 user space on the phone. Graph-based long-term
   memory. Character cards with per-character capabilities. Extensions via
   ToolPkg, MCP, and Skills, plus a marketplace.

3. **AAswordman/Operit2** (1,037 stars, Rust core, Flutter clients)
   Operit's cross-platform successor, preview stage, breaking changes
   expected. CoreNodes join a Space; a task can start on one device and
   continue on another, handing off at tool-result boundaries with saved
   context (it does not move an in-flight model request or terminal).
   Pitch: start on the phone, a stronger device continues, approve on the
   desktop, result returns to the phone.

4. **Sanuu7/AndroidHarness** (354 stars, Kotlin/Compose, MIT, v4.1)
   AI coding agent that runs on the phone, no root, no PC. Code section
   (files, shell, git, tests, browser, subagents; every tool call shown as
   an inspectable card) and Chat section (read-only tools, can hand work to
   Code). /goal mode keeps working until a separate checker agrees the task
   is done, with budget and resume. Shell via Shizuku, wireless ADB,
   optional root, or a Termux-based toolchain, with a shell policy and a
   secret redactor on top. Setup is a 5-card capability checklist (see UI
   harvest notes in this repo's history): storage required; notifications,
   Shizuku, Linux environment, battery exemption optional, each explained
   in plain words with live status.

5. **rikkahub/rikkahub** (9,572 stars, Kotlin)
   Native Android LLM chat client, multi-provider switching, on Google
   Play. Cloud-provider centric. README warns that forks may leak privacy.
   Reference value: chat polish and provider plumbing. Not an agent.

6. **X-PLUG/MobileAgent** (9,444 stars, Python, Tongyi Lab / Alibaba)
   GUI agent family: Mobile-Agent v3.5 and GUI-Owl vision models (7B, 32B)
   that see screens and operate them. Research framework with cloud demos
   and a hosted API. The brain is a large vision model; this is the
   "act inside other apps" lane, not an on-phone small-model path.

7. **OrchestratorInc/agent-orchestrator** (15,879 stars, TypeScript)
   Desktop fleet supervisor for coding agents (Claude Code, Codex, 35+
   agents), with iPhone and Android companion apps. Each task gets its own
   agent, branch, and worktree; CI failures, review comments, and merge
   conflicts route back to the worker that owns the branch; a reviewer
   agent can read PRs first. This is Mimir's lane, not the phone app's.

8. **new-silvermoon/awesome-android-agent-skills** (1,028 stars)
   A catalog of Agent Skills (SKILL.md packages) that teach Copilot,
   Claude, Gemini, and Cursor modern Android development: Compose, Hilt,
   Room, 2025 best practices. Fuel for the agents that build Android, not
   an app.

## What pertains to Phone Agent

- Study set, in order: Operit (per-tool permission model is the grown-up
  form of AnythingLLM's toggle sheet; graph memory; characters), 
  anythingllm-mobile source (now local), AndroidHarness (setup checklist,
  tool-call cards, /goal checker pattern).
- Operit2's Space is David's own topology as a product: phone plus his
  always-on server, tasks flowing between them with approval anywhere.
  Long-game shape for Phone Agent plus ubuntu-server.
- MobileAgent marks the far shore: GUI control of other apps needs a big
  vision brain today. Not our on-device path.
- RikkaHub: polish reference only.
- agent-orchestrator and awesome-android-agent-skills belong to the Mimir
  and skills lanes; noted here because they arrived in this pile.
