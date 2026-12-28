# DRIFT SWEEP 2026-12-22: Alpha83 against the original AndroidHarness, full pass

David's order (2026-12-22): check what the original
AndroidHarness had correct, to make sure we are not doing
extra work. He approved this sweep after the 0.36.4 build
found that our Thinking pill had been a placeholder since
0.11.0; that class of surprise is what this sweep exists to
catch before the next build.

Method: eight lanes, one per area, each reading the
original's Kotlin source and our current tree side by side,
each dispositioning against the existing record set
(DRIFT-0.10.1 through DRIFT-0.36.4, docs/drift/01 to 08,
docs/MAPPING-LEDGER.md, STATUS.md, HARNESS-PLAN.md) before
calling anything new. The coordinator then reconciled the
lanes against both sources, spot-checking every headline
claim first hand. Two lane dispositions were corrected in
reconciliation: Telegram remote control is recorded
(MAPPING-LEDGER lines 428 and 775, NOT-YET, Phase 12), so it
is a KNOWN GAP, not new; and our workspace tool family is a
recorded partial (DRIFT-0.36.0), not a placeholder. No code
was changed for this sweep. It is a read-and-report job.

Paths below are shortened: "orig:" is
source/androidharness/app/src/main/java/com/androidharness/app/
in the study clone; "ours:" is this repo. The app stands at
0.36.4, commit 84960b8, for everything below.

## Counts

| Bucket | Count |
|---|---|
| MATCH | 76 |
| KNOWN GAP | 44 |
| NEW GAP | 37 |
| PLACEHOLDER IN OURS | 5 |
| OURS AHEAD | 18 |
| EXTRA WORK IN OURS | 16 |
| UNREAD (not settled from source) | 29 |

MATCH counts the entries in the MATCH section. Every other
count is the number of findings printed in its section.

---

## PLACEHOLDER IN OURS

The Thinking-pill class: surfaces that look functional and
do nothing real underneath. Five found.

1. **Agent-run skills index and memory recall are charged
   but sent empty.** Ours: app-android AgentRunner.java:491
   sends skills_index="" on every agent run, and :692-693
   send memory_recall_tokens=0 and perception_tokens=0; the
   identity is backfilled from settings in core/07-agent-loop
   session.rs, but the skills index and recall stay zero, so
   in Code runs the assembly's skills and memory caps are
   charged against nothing. Orig: agent/AgentEngine.kt:
   2740-2741, 2765-2776 carries the skill catalog and a
   window-sized memory block in the system prompt. So-what:
   DRIFT-0.36.2 fixed identity, environment, and skills as
   sent by begin; the shell still sends skills empty, and no
   record names that remainder. Verified first hand by the
   coordinator.

2. **Settings rows whose phase justifications are now
   false.** Ours: app-android SettingsActivity.java:366
   "Chat settings / Phase 9", :378 "Coding / Phase 5", :423
   "Web search / Phase 6", :414 "Live Mode / Phase 13", :529
   "Background & notifications / Phase 8" are SlotActivity
   rows saying the phase arrives later. The phases shipped:
   the agent loop in 0.15.0, memory in core/14-memory with
   its own MemoryActivity, web search as a real tool in
   core/08-tools-chat, voice in core/05-voice-in with
   VoiceActivity. So-what: a user tapping Coding is told the
   agent loop has not arrived while it runs his Code chats.
   The labels are honest slots; the reasons printed on them
   are stale, and no record names these rows.

3. **ContextSheet Context and Recovery tabs say nothing
   saves yet, beside features that are live.** Ours:
   app-android ContextSheet.java:531-544 (Context tab:
   pinned instructions, saved summary, remove older context,
   all "Phase 9" slots, note "nothing on this tab saves
   yet") and :634-682 (Recovery tab: auto-continue, resume
   prompt, retry limit, all "Phase 5" slots). Underneath,
   auto-continue is implemented (core/07-agent-loop
   session.rs:983 reads approval_auto_continue), the
   compaction card on the same screen reads real run
   records, and Phase 9 memory ships. Pin and summary
   editing genuinely does not exist; that part is an honest
   gap. Orig: agent/AutoCompaction.kt,
   agent/QuestionAutoContinue.kt, data/ConversationConfig.kt
   are real, editable surfaces. So-what: half the sheet is a
   stale placeholder sitting next to real data.

4. **The on-device voice road is a selectable surface with
   a refusal stub behind it.** Ours: core/05-voice-in
   road.rs names the on_device road and gate.rs:45 refuses
   it verbatim: "not built yet... Phase 13 part two, gated
   on the feed decision." Orig: ui/chat/VoiceInput.kt runs
   Android SpeechRecognizer inbuilt, with partial results.
   So-what: ours transcribes only through the server Whisper
   door; the road presents as an option and only the refusal
   keeps it honest. The missing engine is recorded
   (DRIFT-0.25.0, MAPPING-LEDGER 1.12 PARTIAL); the surface
   shape is listed here because it is the placeholder class.

5. **core/17-local-api is an empty crate still sitting in
   the build.** Ours: core/17-local-api/src/lib.rs (6 lines)
   says "Phase 0 scaffold. This crate is an empty shell"; it
   is a workspace member but not a dependency of app-core,
   and it has no setting in 01-config despite its own doc
   claiming a switch there. Orig: no equivalent; its
   llm/ServerContext.kt is context for talking to a server,
   not a localhost server it hosts. So-what: a dead compile
   unit implying a surface that does not exist; Phase 15
   itself is still an open question in Decisions. Verified
   first hand by the coordinator.

---

## NEW GAP

The original has it working, ours lacks it, and no record
names it. Thirty-seven found. Ordered by area.

### Pals and chat home

1. **Knowledge retrieval with citation has no equivalent.**
   Orig: data/ChatAgents.kt (ChatAgentPolicy.prompt,
   AgentKnowledgeSearch) + tools/ChatAgentTools.kt: the
   prompt lists only file names; the model searches
   1,400-char passages with search_agent_knowledge, gets
   top-6 scored hits or a paged passage, and must cite
   filename and passage number. Ours: no equivalent tool or
   prompt section in core/15-pals or the shell. So-what:
   even adding file storage later would not match; the
   original's design is retrieval, not prompt stuffing.
   (The missing files themselves are a KNOWN GAP, ledger
   line 393.)

2. **Per-agent profile fields beyond prompt and brain.**
   Orig: data/ChatAgents.kt ChatAgentProfile + the
   ChatAgentsSheet.kt editor: description (240 chars),
   persona separate from instructions, avatar from 6 keys,
   up to 4 conversation starters, per-agent thinking level,
   capability toggles WEB/IMAGES/GITHUB, memory mode
   PRIVATE/SHARED/OFF, shared-history flag, up to 6
   instruction-only skill snapshots. Ours: core/15-pals
   pal.rs carries id, name, providerId, modelId,
   systemPrompt, toolSet, strictness only (verified first
   hand). So-what: most of what makes an original agent
   distinct has no home in our Pal record.

3. **No per-conversation agent snapshot.** Orig:
   data/ChatAgents.kt saves the full profile as a value
   inside the conversation, so editing or deleting a preset
   cannot rewrite old chats. Ours: ChatStore.java ThreadData
   has no pal id; Pals.java applyActive stamps only
   providerId/modelId and systemPrompt onto a new thread;
   tool set and strictness are not stored on the thread.
   So-what: a chat in ours cannot say which Pal it came
   from, and two of the four Pal properties evaporate at
   creation.

4. **Starting a chat with a chosen agent.** Orig:
   ChatAgentsSheet.kt gives each agent row a Start button,
   plus a Regular chat row; there is no global active agent.
   Ours: PalsActivity.java + Pals.setActive set one global
   activeId, and only the next new chat inherits it.
   So-what: ours forces a mode switch before starting; the
   original picks the agent at the moment of starting.

5. **Duplicate agent.** Orig: ChatAgentsSheet.kt row menu
   has Duplicate (fresh UUID, "(copy)" name, opens in the
   editor). Ours: no duplicate action in PalsActivity.java
   or PalEditActivity.java. So-what: cloning a Pal to vary
   it means retyping it.

6. **Agent library cap and field validation limits.**
   Orig: data/ChatAgents.kt MAX_AGENTS=24 enforced in
   encodeList and the UI, plus per-field caps in
   validated(). Ours: pal.rs validate checks non-empty
   id/name, duplicate id, strictness range only; no library
   cap, no length limits. So-what: minor; ours accepts
   unbounded libraries and prompts the original refuses.

7. **No Chat-mode empty state.** Orig:
   ui/chat/components/ChatEmptyState.kt: Chat mode's empty
   state headlines the selected agent's name, subtitles its
   description, and shows four starters that prefill the
   composer; an agent's own starters replace them and send.
   Ours: HomeSurface.java is one surface: "What do you want
   to build?", the same four Code cards, all sending,
   regardless of mode or active Pal. So-what: ours matches
   the original's Code home but has no Chat home; Pal
   starters would have nowhere to appear even if stored.

8. **Chat search matching semantics.** Orig:
   data/db/ChatSearch.kt is FTS4 word mode: tokens
   deduplicated, every token must match, prefix matching,
   snippet windows and highlight ranges. Ours:
   HomeRows.java matches() is plain substring over title,
   last text, and full message text; no token or prefix
   semantics, no snippets. So-what: multi-word and
   partial-word searches behave differently.

### Providers, picker, router

9. **The built-in free provider's pooled, wire-probing
   shape.** Orig: llm/HarnessProvider.kt:25-134 is one
   provider pooling Kilo, Pollinations, and OpenCode Zen
   models, routing per model, with probeWire() trying
   chat-completions, then Anthropic, then Responses to
   learn a model's wire. Ours: core/16-cloud-brain
   presets.rs has Kilo and Pollinations as two separate
   static presets; no Zen pool, no wire probing. So-what:
   free models that exist only inside the Harness pool, and
   models needing a non-compat wire, are unreachable.

10. **Thinking: graded levels and per-model vocabulary.**
    Orig: agent/ThinkingLevel.kt (8-level ladder with
    budget tokens), agent/ThinkingSpecs.kt (319 lines,
    per-model resolution), llm/ReasoningMapping.kt (user
    defined request mapping), thinking stored per chat in
    data/ChatModelSelection.kt. Ours: DRIFT-0.36.4's binary
    switch; off adds "reasoning":{"exclude":true} to API
    bodies, on sends nothing (RemoteProvider.java:267-278).
    So-what: 0.36.4 fixed the dead pill, but ours cannot
    set low or high effort, a token budget, or Anthropic
    and Gemini thinking at all; no record names the ladder
    as missing.

11. **Add a custom model ID from the picker.** Orig:
    ui/chat/components/ModelPickerSheet.kt:510
    AddCustomModelDialog, backed by
    ProviderRepository.addCustomModel. Ours:
    ModelPickerSheet.java has live rows and catalog search
    but no add-custom-model action. So-what: a model a
    provider serves but does not list cannot be added.

12. **Local models: Hugging Face hub search.** Orig:
    local/HuggingFaceSearch.kt (sort by downloads, trending,
    newest, likes; fit estimate per result), called from
    LocalModelManager.searchHub. Ours: no hub search in
    app-android or core/02-model-store; discovery is the
    bundled catalog plus file or link import. So-what:
    users can only pick from the shipped catalog or import
    what they already have.

### Context and the agent loop

13. **Overflow window learning.** Orig:
    agent/ContextOverflow.kt parses the real limit and the
    server's counted tokens out of a rejection, learns a
    smaller window per provider and model (persisted),
    scales the compaction trigger by counted over estimated
    (max 4.0), allows 2 recoveries per run. Ours:
    core/07-agent-loop classify.rs matches overflow by
    wording or code; session.rs:1595 compacts and retries
    once; nothing parsed, scaled, or persisted; the unknown
    window stays the 8,192 assumption from DRIFT-0.33.0.
    So-what: a gateway whose real window is smaller than
    assumed re-overflows every run forever on our side; the
    original learns it once.

14. **Step-level transient retry with backoff.** Orig:
    agent/RetryPolicy.kt + agent/StreamRetrier.kt retry
    408/429/5xx/IO and transient-message failures up to 3
    times with 1s/2s/4s jittered backoff while no output
    has streamed, and a slower 6-retry path honoring
    Retry-After on free rate limits. Ours: session.rs:
    1579-1588 reroutes a Limit once then fails; any other
    failure class surfaces immediately; backoff exists only
    in the free router (app-core router_jni.rs), not in the
    agent step path. So-what: one transient 500 or dropped
    connection kills a run the original would ride out.

15. **Task-level budgets: cost, wall-clock, cross-resume.**
    Orig: agent/TaskControl.kt TaskBudget is checked at
    every loop head and before every tool call, pausing on
    token, estimated-cost, or minute limits; TaskRecord
    persists limits and used tokens, cost, and elapsed time
    across resume. Ours: 01-config has only
    agent_turn_token_budget per turn; no cost budget, no
    time budget, no cumulative usage in the checkpoint.
    So-what: a resumed or multi-turn job on our side has
    no cumulative spend ceiling.

16. **Compaction input hygiene: chunked summaries.** Orig:
    agent/HistoryCompactor.kt caps the transcript input
    (24,000 chars, divided by 3 for non-English headroom),
    chunks it, merges per-chunk summaries in up to 8
    reduction rounds, caps the summary at 4,096 tokens, and
    forbids tool calls in summaries. Ours: compact.rs sends
    the whole fold set in one call under
    compaction_summary_max_tokens=512; no chunking, no
    merge rounds, no input cap. So-what: on a small local
    window a large fold set can itself overflow the summary
    call; the original's chunk-and-merge survives that.

17. **Pre-request history hygiene.** Orig:
    agent/ContextHygiene.kt shrinkToolResults runs every
    round: tool results older than the newest 6 are
    truncated head and tail to 4,000 chars with a
    read_tool_output recovery note, and images past the
    newest 2 are evicted, in the working copy only. Ours:
    no equivalent in core/07-agent-loop; compaction is the
    only shrinker. So-what: one huge tool result inflates
    every later request until the 0.75 compaction trigger
    fires.

18. **Research and image nudges, hidden mid-turn notes.**
    Orig: agent/AgentEngine.kt:893, 1059-1061 nudges
    research turns until minimum pages are read, reminds
    always-images chats, and appends hidden harness notes
    to the model's copy of the newest tool result only.
    Ours: session.rs has only the empty-reply nudge.
    So-what: minor loop-behavior difference, recorded
    nowhere.

### Tools

Note: the one NEW GAP candidate that did not survive
reconciliation, Telegram remote control, is counted under
KNOWN GAP below (ledger lines 428 and 775). It is named
here so the correction stays on the record.

### Skills and memory

19. **Executable skill scripts and support files
    dropped.** Orig: skills/SkillStore.kt SUPPORT_DIRS
    (references, templates, scripts, assets); view(name,
    filePath) reads a support file; folders() exposes real
    skill folders to the shell sandbox so a skill's bundled
    scripts run from where they are installed; real data in
    assets/skills/android-build (8 files incl. scripts/).
    Ours: core/13-skills catalog.rs scan reads only
    SKILL.md per folder (verified first hand); the Skill
    model has no linked-files field; every bundled playbook
    folder holds exactly one SKILL.md. So-what: a skill
    that ships code, templates, or reference docs cannot
    run or be read in ours; the largest silent loss in
    Phase 10.

20. **Project-scope skills and source precedence
    dropped.** Orig: skills/Skill.kt SkillSource { BUNDLED,
    USER, PROJECT }; SkillStore forWorkspace()/forProject()
    reads the workspace .harness/skills folder; pickWinner
    resolves PROJECT over USER over BUNDLED. Ours:
    core/13-skills model.rs Source { BuiltIn, User } only,
    and catalog.rs refuses a user skill whose name
    duplicates a built-in instead of letting it win.
    So-what: a repo cannot carry its own skills, and a
    user cannot override a bundled playbook.

21. **Third-party skill compatibility layer dropped.**
    Orig: skills/SkillVariables.kt expands CLAUDE_SKILL_DIR,
    CLAUDE_PLUGIN_ROOT, CLAUDE_PROJECT_DIR so an original
    SKILL.md runs unedited; skills/CommandTemplate.kt fills
    $ARGUMENTS and $1..$9, runs inline shell commands,
    inlines @path files, and honors allowed-tools;
    SkillParser.kt keeps every frontmatter field. Ours:
    core/13-skills README: known keys are name, description,
    when, apps, tools, keywords; unknown keys are ignored;
    no variable expansion, no argument or shell templating.
    So-what: an off-the-shelf Claude Code or Gemini skill
    dropped into ours loads as inert prose.

22. **Skill invocation controls dropped.** Orig:
    skills/Skill.kt modelInvocable (disable-model-invocation
    makes a skill user-only) and userInvocable
    (user-invocable: false hides it from the slash list),
    plus category grouping in skills_list. Ours: the Skill
    model has no invocable flags and no category; triggers
    are app, /name, keyword only. So-what: no way to keep
    a sensitive playbook user-only or a background playbook
    out of the user's list.

23. **skill_manage create and patch dropped; per-skill
    enable toggle dropped.** Orig: tools/SkillTools.kt
    create takes a full SKILL.md; patch does unique
    old/new string replacement and copies a bundled skill
    into user skills on patch; ui/settings/SkillsScreen.kt
    has a per-skill switch, bulk enable and disable,
    search, category groups, and an in-app editor. Ours:
    the ledger records our skill_manage as remove or
    install through PlaybookInstall only; SkillsActivity
    has a master switch only. So-what: the ledger marks the
    three skill tools PRESENT, but the agent cannot author
    or revise a playbook from a proven workflow, which is
    the original's stated purpose for the tool.

24. **Memory organisation dropped.** Orig: data/db
    MemoryEntity fields category (PROFILE / PREFERENCE /
    PROJECT / DECISION / FACT), folder, pinned, enabled,
    keywords, triggerOnly, and data/MemoryOrganization.kt
    (up to 50 custom folders, up to 12 keyword triggers,
    per-folder agent limits). Ours: core/14-memory model.rs
    Memory is kind, text, source chat, source kind,
    timestamps; recall.rs has no pin, folder, keyword, or
    trigger-only concept. So-what: the owner cannot
    organise, pin, mute, or gate a memory by topic.

25. **Memory sections and per-agent private memory
    dropped.** Orig: data/MemoryPolicy.kt MemorySection
    { CHAT, CODE, SHARED } with separate chat-recalls-code
    and code-recalls-chat settings, and agent-owned private
    memory (agentId, AgentMemory.PRIVATE). Ours: one flat
    pool selected for every request. So-what: no separation
    between chat memory, code memory, and one Pal's private
    memory.

26. **Consolidation digests and the memory graph
    dropped.** Orig: data/MemoryRepository.kt consolidate()
    and restoreOriginals() build a reviewed digest while
    originals stay in the database; data/MemoryGraph.kt +
    ui/settings/MemoryMap.kt build a folder-hub map linked
    by shared keywords and topics. Ours: no consolidation
    or graph code in core/14-memory. So-what: a large store
    in ours only grows; there is no digest and no map.

27. **Memory write hygiene dropped.** Orig:
    MemoryRepository.rememberResult(): an exact duplicate
    returns UNCHANGED; a near-duplicate is refused with
    instructions to recall and update by id or set
    allow_similar; updates require memory_id plus exact
    previous_text and refuse a stale copy; MemoryUse.score
    decays unused memories on a 30-day half-life for
    ranking. Ours: store.rs dedupes only on a normalized
    text hash at insert and import; recall.rs ranks by word
    overlap then newest, with no use count or decay.
    So-what: paraphrased duplicates and stale edits are
    not caught.

### Connectors, settings, updates

28. **GitHub workspace import, connect, and publish UI.**
    Orig: github/GitHubWorkspaces.kt (importRepository,
    connect, inspect, listRepositories) with UI in
    ui/github/GitHubImportPicker.kt, GitHubChangePicker.kt,
    PullRequestUi.kt, GitHubDialogs.kt: pick changed files,
    commit, push, open a PR from the workspace. Ours: no
    counterpart; core/25-tools-workspace has the five file
    tools only, and GithubActivity is sign-in and health
    only. So-what: in the original, GitHub is a workspace
    publishing surface, not just an API connector; ours
    cannot import a repo into a workspace or publish local
    changes through a picker.

29. **GitHub token provisioning into the local
    toolchain.** Orig: data/env/GitHubProvision.kt writes
    the token as a 0600 .gh-token file, a gh hosts.yml, and
    a gitconfig insteadOf rewrite, re-materialized on every
    start so toolchain wipes cannot sever the connection.
    Ours: the token stays in the KeyVault and connector
    only; no provisioning found in core or the shell.
    So-what: shell and git work inside our workspace tools
    cannot reuse the GitHub sign-in the way the original's
    can.

30. **GitHub PAT fallback and workflow scope.** Orig:
    github/GitHubAuth.kt connectPat(token) plus a PAT form
    with a create-token link in
    ui/settings/GitHubIntegrationSection.kt; device flow
    requests repo + workflow + offline_access scopes, with
    refresh-token rotation. Ours: no PAT or paste-token
    door in GithubActivity or GithubSignInSheet; scopes in
    01-config are repo and read:user only. So-what: if
    device flow is unavailable, or Actions workflow access
    is needed, ours has no fallback the original has.

31. **User-created custom settings sections.** Orig:
    data/CustomSettingsSections.kt surfaced in
    ui/settings/SettingsHome.kt (add button, custom-sections
    group) and editable by the agent via tools/SectionSteps.
    Ours: no custom-section type or UI; sections are a
    fixed hard-coded list in SettingsActivity.java.
    So-what: users cannot build their own settings pages.

32. **Agent settings tools and the agent settings
    catalog.** Orig: tools/AppSettingsTools.kt
    app_settings_find and app_settings_change over
    ui/settings/AgentSettingsCatalog.kt (every setting
    keyed and typed, sensitive and user-only values
    marked). Ours: no settings find or change tool in
    core/08-tools-chat or core/17-local-api. So-what: our
    agent cannot look up or change a setting on request;
    the user navigates SettingsActivity by hand.

33. **Workspace config documents (harness.json /
    harness.jsonc).** Orig: config/HarnessConfig.kt,
    ConfigDocument.kt, HarnessConfigRepository.kt:
    per-workspace config carrying agents, MCP servers,
    permissions, plugins, language servers, and memory
    paths, with a trust fingerprint and secret redaction.
    Ours: 01-config is one app-wide settings file; a grep
    for harness.json across core, app-core, and the shell
    returns nothing. So-what: no per-project config layer
    at all.

34. **Updates: no SHA-256 and no signing-certificate
    check.** Orig: data/update/UpdateManager.kt verifies
    the asset sha256 digest while streaming, then
    validateApk() compares signing-certificate digests and
    history via UpdateInstallPolicy.compatible() (same
    package, candidate version at least installed, signer
    in history), plus minSdk and ABI checks. Ours:
    app-android Updater.java verifyUpdateFile() checks
    only the byte count against the feed and that
    PackageManager parses the file as this app's package;
    no digest, signer, downgrade, minSdk, or ABI check in
    Updater.java or core/03-downloader (verified first
    hand). So-what: DRIFT-0.32.0 records the parse check
    only; a same-package APK signed by anyone would pass
    our gate and fail the original's. Highest-value new
    finding in this sweep.

35. **No silent install route and no install-method
    choice.** Orig: UpdateManager installs silently via
    pm install -r when Root or Shizuku is authorized,
    falling back to the system installer; the method is a
    user setting (AUTO / ROOT / SHIZUKU / SYSTEM) in
    ui/settings/UpdateInstallationChoice.kt. Ours:
    Updater.install() always ends in the user's Install
    tap; no root or Shizuku path, no method setting.
    So-what: every update needs a manual tap.

36. **Update check cadence and changelog links.** Orig:
    data/update/ForegroundUpdateChecks.kt auto-checks on
    foreground with retries and a 60s success cooldown;
    ui/update/UpdateDialog.kt renders changelog links
    clickable and shows APK size and the release page link.
    Ours: UpdatePrompt.java shows the feed notes as plain
    text in a capped ScrollView; no foreground-check class
    found beside Updater.java. So-what: minor; the notes
    match in substance, the cadence and links do not.

37. **Troubleshooting diagnostic report.** Orig:
    ui/settings/TroubleshootingSection.kt runs live checks
    across provider, storage, workspace, Linux, Shizuku,
    SSH, MCP, and notifications, and renders
    ui/settings/DiagnosticReport.kt (READY / ISSUE / OFF
    per area, shareable report text). Ours: the
    Troubleshooting settings row is a slot; the only real
    diagnostics surfaces are Share debug log and the Auto
    pulse toggle. So-what: a user with a broken connection
    gets a log share, not a diagnosis.

---

## EXTRA WORK IN OURS

Machinery we built that the original solves more simply or
does not need at all. Sixteen found. This is the bucket
David named as his worry; it was swept for honestly,
including in crates nobody had re-read since they landed.

1. **Six 01-config settings nothing reads.** Word-grep of
   each field name across core, app-core, app-android, and
   shared, excluding 01-config itself, returns zero hits
   for: never_offload_classes (a Phase 14 never-offload
   list; no offload code exists), github_poll_interval_
   floor_seconds, github_device_code_lifetime_seconds,
   gitlab_poll_interval_floor_seconds,
   gitlab_device_code_lifetime_seconds (the two device
   flows never read them), and web_search_key_record
   (core/08-tools-chat web_search.rs states the opposite:
   the keyless door ships with no key field at all).
   Verified first hand by the coordinator for three of the
   six. Orig: config/HarnessConfig.kt +
   data/SettingsRepository.kt keep settings in one
   repository that is also the reader; there is no separate
   config crate to drift from its readers. So-what: each is
   a named, dashboard-visible setting a user could change
   with zero effect, the settings-surface version of the
   Thinking pill. Shrink: delete all six, or wire the poll
   floors into the two device-flow loops.

2. **dual_planning_enabled exists twice; the Rust copy is
   dead.** Ours: core/01-config settings.rs:290 carries
   dual_planning_enabled; outside 01-config its only hits
   are test fixtures and a JSON dump copy in app-core
   agent_jni.rs:1143. The feature is actually driven by a
   separate Java switch, UiSettings KEY_DUAL_PLANNING,
   consumed at MainActivity.java:670 and
   AgentDriver.java:165. Orig: one settings store, no
   parallel config crate to duplicate a switch in.
   So-what: flipping the Rust switch does nothing; flipping
   the Java one works. Shrink: one switch total.

3. **Two download engines.** Ours: core/03-downloader
   (625 lines, used through app-core download_jni.rs) and
   app-android DownloadService.java:334 running its own
   HttpURLConnection transfer loop, with hard-coded
   constants at :71-81 (UNKNOWN_MAX_ATTEMPTS=30 and
   friends) whose comment claims they mirror the 01-config
   values; they are literal copies, not reads, so the two
   sides can drift independently. Orig: one worker,
   local/LocalModelDownloadWorker.kt. So-what: the shared
   primitive plus a second trap of the same kind, the
   pattern this repo has been bitten by before. Shrink:
   route the unknown-length path through pa-downloader and
   delete the Java constants.

4. **Per-connector scaffolding repeated six times,
   including five separate base64 codecs.** Ours: crates
   19 to 24 each carry their own http.rs, errors.rs,
   health.rs, and auth or base64 subsets; base64 alone
   exists in core/05-voice-in and in crates 19, 21, 22, 23,
   all different files with the same alphabet table and
   chunk math copied. The http.rs files differ mainly in
   the crate name in the doc comment. Connector crates
   total about 7,400 lines. Orig: shared plumbing
   (llm/ProviderNetwork.kt, llm/NetTls.kt) and one github
   package; it has one forge, so no per-forge scaffold at
   all. So-what: the six-crate split is David's recorded
   multi-forge direction (0.17.0); the duplicated
   primitives inside them are recorded nowhere. Shrink:
   one shared pa-forge-common crate would cut roughly
   5 times 150 lines and kill the drift risk between
   copies.

5. **Pals tool-set machinery heavier than the job.** Ours:
   core/15-pals resolve.rs is a stored-string grammar with
   unknown-id preservation through editor saves and a
   hand-maintained known_families() list whose own header
   comment admits each id was copied by hand from the
   connector crates' constants and must be edited in the
   same cycle as any rename. Orig: data/ChatAgents.kt
   ChatAgentPolicy.tools is three enum capability toggles
   adding or removing fixed named tool groups; that is the
   whole mechanism. So-what: the hand-copied family list is
   a permanent sync liability; a small closed toggle set
   would shrink resolve.rs and the editor's unknown-id
   handling.

6. **Two-stage GitHub write approval against one card.**
   Orig: tools/GitHubPullRequestTool.kt is one
   user-approved tool; FEATURES.md: "Open a pull request
   from the chat (one tool, user-approved)." Ours:
   core/19-connector-github prepared.rs and write_tools.rs
   spend three tools and two approvals (prepare, push after
   stage one, open after stage two), family off by default.
   So-what: recorded as our deliberate fence in
   DRIFT-0.19.0; listed because the sweep's job is to price
   our machinery against the original's shape.

7. **Six forge families against one generic door.** Orig:
   tools/GitHubTools.kt is the only forge family, and its
   github_api is a generic authenticated GET door. Ours:
   crates 19 to 24, 46 read and write tools under per-forge
   names, each with its own auth door. So-what: ours is far
   wider on forges and far narrower everywhere else; the
   generic door is the piece ours deliberately never built.

8. **Router decision trail, pulses, and window-fit
   candidate picker.** Orig: llm/FallbackProvider.kt emits
   ProviderChanged and Retrying stream events only; no
   persistent switch trail, no telemetry pulses. Ours:
   core/18-provider-router session.rs writes trail lines to
   diagnostics, emits named pulses (router_switch_quota,
   router_fallback_local), and skips candidates on catalog
   window fit and slow-door backoff (DRIFT-0.12.0).
   So-what: it serves David's free-shelf design, but it is
   not a port and should not be counted as fallback parity.

9. **Per-class budget table with shed order.** Orig:
   agent/ChatContextPolicy.kt is one limit formula for
   Chat and one for Code; memory is sized by one percentage
   rule. Ours: 01-config settings.rs:1506-1549 carries
   three brain-class rows times eight caps plus reserves,
   and assembly.rs sheds perception, then memory, then
   playbook, then tool family, each shed logged. So-what:
   justified by the 2,048 to 4,096 local window (the plan's
   Context budget section), but every new context part on
   our side must grow a cap row in three classes.

10. **Plan phase with proof states.** Orig:
    agent/AgentEngine.kt PLAN mode is a prompt block plus
    read-only tool exposure; no plan object, no proof
    ticks. Ours: core/07-agent-loop plan.rs plus the
    session planning phase, with claim and prove separated
    (execution can claim, only a named check proves).
    So-what: recorded in DRIFT-0.15.0 as our design; listed
    only because the sweep prices extra machinery.

11. **Gesture actions as structured, verified tools.**
    Orig: data/env/PhoneControlGate.kt +
    AgentDeviceEnvironment.kt:69-70: no gesture tools at
    all; gestures are raw shell (input tap, swipe, text,
    keyevent) via Shizuku, root, or Device Owner, behind a
    per-chat approval gate. Ours: core/10-actions carries
    seven typed executors with a target resolver and
    UI-change verification. So-what: ours reimplements as
    structured tools what the original leaves as free-form
    privileged shell; recorded DRIFT-0.22.0.

12. **The virtual display subsystem.** Orig:
    browser/OffscreenBrowserHost.kt holds the only
    VirtualDisplay in the tree, a private display solely so
    a background WebView can render and screenshot. Ours:
    core/11-virtual-display plus VirtualDisplaySession,
    CapsuleActivity, and a Shizuku shim: a second screen
    for long jobs with a capsule viewer and a takeover
    state machine. So-what: same platform primitive,
    unrelated purpose; a whole subsystem the original does
    not attempt (DRIFT-0.22.0).

13. **Per-app playbooks keyed to the foreground app.**
    Orig: skills/SkillStore.kt catalog plus model and user
    invocation is the whole trigger story; its bundled set
    is general development skills. Ours: core/13-skills
    ships ten playbooks whose job is driving one phone app
    each, triggered by 09-perception's foreground package.
    So-what: extra invention with no counterpart, bought
    at the cost of the original's general-purpose library.

14. **Checkpoint, scratchpad, and todo state inside the
    memory crate.** Orig: data/db/Database.kt keeps its
    own CheckpointEntity (file-content snapshots) and
    SnippetEntity, separate from memories. Ours:
    core/14-memory checkpoint.rs plus lib.rs: session
    checkpoints, scratchpad, and todos live in the memory
    store and join the forget cascade. So-what: ours
    merges three stores into one so forget can scrub them;
    the original's simpler shape keeps them apart, and its
    checkpoints mean file snapshots, not resumable run
    state.

15. **Per-forge mention-gating and token-estimate
    accounting.** Orig: GitHub tools are always registered
    (tools/Tool.kt, tools/WorkspaceToolRouting.kt). Ours:
    DRIFT-0.16.0 and 0.17.0 record each forge family
    loading only when the run message names that forge,
    charged at its family token-estimate setting. So-what:
    extra machinery the original does not need; it is a
    cost control, not a parity item.

16. **Feed byte-count as a hard gate.** Orig: update size
    is a progress total only; integrity comes from SHA-256
    plus the signer check (NEW GAP 34). Ours: Updater.java
    refuses an update outright when the feed gives no byte
    count, and core/03-downloader refuses an unknown
    expected size. So-what: extra strictness that
    substitutes for, but does not equal, the original's
    cryptographic checks.

---

## KNOWN GAP

Missing or different in ours and already recorded. The
record is named on every line. Forty-four found, plus two
closed items noted at the end.

### Pals and chat home

1. Per-agent knowledge files (up to 8 per agent, 32,000
   chars each) not built. Record: MAPPING-LEDGER line 393.
   Their retrieval design is NEW GAP 1.
2. Projects and thread folders: the Projects tab renders
   "No projects yet." with no create path; the original's
   sidebar groups chats under real work projects with
   create, rename, pin, archive, delete. Record:
   MAPPING-LEDGER lines 449 and 787 (NOT-YET, Phase 5).
3. Regenerate a reply, with switchable answer versions and
   retry-with-another-model. Record: MAPPING-LEDGER
   line 400.
4. Edit a sent message and resend. Record: MAPPING-LEDGER
   line 454.
5. Fork a turn into a new session. Record: MAPPING-LEDGER
   line 446.

### Providers, picker, router

6. Native Anthropic, Gemini, and OpenAI Responses wire
   protocols: ours speaks one OpenAI-compatible
   chat-completions shape to every door (orig: llm/Llm.kt
   ProviderType with separate provider classes). Record:
   DRIFT-0.11.0 "Still open".
7. ChatGPT subscription provider (orig: chatgpt/
   ChatGptAccounts.kt + ChatGptProvider.kt, OAuth
   accounts). Record: MAPPING-LEDGER chatgpt/ NOT-YET,
   Phase 12.
8. Multiple API keys per provider with rotation (orig:
   llm/ProviderControls.kt ProviderKeyPool, up to 20 keys;
   RotatingKeyProvider rotates on 401/402/403/429/quota).
   Ours holds one key per provider. Record: DRIFT-0.11.0
   "Still open".
9. Custom provider headers and per-provider proxy (orig:
   ProviderControls.kt ProviderProxy, ProviderHeaders.kt).
   Record: DRIFT-0.11.0 "Still open".
10. Model visibility: hiding models from the picker (orig:
    data/ModelVisibility.kt + ModelVisibilitySheet.kt).
    Record: DRIFT-0.11.0.
11. Configurable fallback chains replaced by the
    free-shelf-only auto-router (orig: llm/FallbackPolicy.kt,
    user-built chains of up to 4 targets with per-chat
    mode). Record: MAPPING-LEDGER router row, deliberate
    divergence; a paid-provider user gets no failover in
    ours.
12. 9Router bundled router program (orig:
    router/NineRouterManager.kt installs and manages the
    Node program on-device). Record: MAPPING-LEDGER 9Router
    row, SLOT, deliberate divergence.
13. Global proxy row opens a "Not built yet" slot (orig:
    a working control backed by ProviderRepository
    .saveGlobalProxy). Record: docs/drift/04-providers.md
    entry 2.
14. Safetensors local models and the Performance tab are
    labeled slots in onboarding (orig: LocalModelCatalog
    carries SAFETENSORS with conversion on install, and
    LocalBenchmarkScreen benchmarks installed models).
    Record: docs/drift/05-local-models.md recorded the
    tabs' presence.

### Context and the agent loop

15. Step ceiling, per-turn token budget, and circle
    detection are ours-only hardening; the original's loop
    is while(true) with maxIterations 0 meaning unlimited
    and no circle detector. Record: DRIFT-0.15.0.
16. ToolError feedback: the session-level error class
    fails the run instead of feeding the error back as
    that call's result, as the original does for every
    tool result. Record: DRIFT-0.15.0 "Honest remainder".
17. Cancellation granularity: our local stop lands only
    at a step boundary; the original cancels the coroutine
    and persists the cancelled flag. Record: DRIFT-0.15.0.
18. Stream stall guard absent (orig: agent/StreamRetrier
    .kt stallGuard cuts a silent stream and routes it
    into retry policy). Record: MAPPING-LEDGER "Stream
    stall timeout" NOT-YET.
19. Loop extras absent: steering messages between steps,
    side questions, subagents in the loop, goals with a
    judge and auto-continue (orig: AgentEngine.kt steering
    inbox, SideQuestions, subagent loop; RunManager
    GoalJudge). Record: MAPPING-LEDGER rows, all NOT-YET.

### Tools and approvals

20. Browser family absent entirely: 15 tools in orig
    tools/BrowserTools.kt over an offscreen WebView host.
    Record: MAPPING-LEDGER Part 3, Browser, NOT-YET.
21. MCP client support absent entirely (orig: tools/mcp
    adapts any connected server's tools into the registry,
    with workspace trust). Record: MAPPING-LEDGER Part 2.
22. Local git family (10 tools) and most of the shell
    family (background processes, packages, logcat,
    device-owner shell) absent; ours has foreground Bash
    only. Record: MAPPING-LEDGER Part 3, NOT-YET, Phase 6.
23. File transfer families absent (orig: data/transfer
    FTP/SFTP sync and an FTP server; workspace/SshFs.kt
    remote workspaces). Record: MAPPING-LEDGER Part 1.5
    and Part 3.
24. File history and rewind, and patch tools, absent
    (orig: FileHistoryTools with SHA-256-checked restore;
    PatchTools multi_edit and apply_patch with atomic
    rollback). Ours has single-string Edit only. Record:
    MAPPING-LEDGER Part 3, Files.
25. CodeGraph (6 tools), the language-server tool,
    app-settings tools, plugins tool, doctor, and
    env_status absent. Record: MAPPING-LEDGER Part 3;
    CodeGraph and LSP have no owning phase in our plan.
26. Subagents as tools absent (orig: tools/SubagentTools
    .kt task plus status, wait, stop controls). Record:
    MAPPING-LEDGER Part 3, NOT-YET, Phase 5 step 6.
27. Telegram remote control absent (orig: telegram/
    TelegramAgentBridge.kt + TelegramGateway.kt: a paired
    bot can continue chats, edit files, approve tools, and
    answer agent questions while the app is minimized).
    Record: MAPPING-LEDGER lines 428 and 775, NOT-YET,
    Phase 12. (A lane called this new; reconciliation
    found the record. The capability is still entirely
    unbuilt.)

### Perception, hands, voice

28. Offline OCR absent (orig: data/ImageText.kt, on-device
    ML Kit recognizer, also feeding non-vision models a
    text fallback for screenshots). Record: MAPPING-LEDGER
    1.2, NOT-YET.
29. Live Mode and the floating assistant panel are slots,
    not code (orig: agent/LiveMode.kt + LiveListener.kt
    hands-free conversation; assistant/AssistantPanel.kt a
    real floating panel over other apps). Record:
    MAPPING-LEDGER 1.1 and 1.2 SLOT rows; DRIFT-0.25.0.

### Skills and memory

30. Two memory systems, not one: the original's workspace
    notes (.harness/memory.md plus topic files, read via
    memory_read and memory_search) have no equivalent;
    our ledger claim that memory_list covers them is a
    different job. Record: MAPPING-LEDGER Part 4 row 10,
    NOT-YET.
31. Project-scoped memory absent (orig: MemoryScope
    GLOBAL/PROJECT with a per-project screen). Record:
    MAPPING-LEDGER, PARTIAL.
32. Attach a skill from chat: ours loads a skill on a
    /name mention only; the original's picker sheet and
    slash list are missing. Record: MAPPING-LEDGER,
    PARTIAL; DRIFT-0.24.0.
33. Snippets as their own store (user-saved prompts
    invoked as slash commands) absent. Record:
    MAPPING-LEDGER Part 4 row 7, NOT-YET, Phase 10.
34. Skill and plugin marketplace install flow absent
    (orig: plugins/PluginMarketplaces.kt,
    PluginDownloads.kt, PluginFormats.kt converting
    Claude, Gemini, and Cursor bundles into skills).
    Record: MAPPING-LEDGER Part 2, NOT-YET.
35. Scheduled automations as saved workflows absent
    (orig: automation/ with MANUAL, ONCE, HOURLY, DAILY
    schedules on WorkManager, AI-planned drafts). Record:
    MAPPING-LEDGER 1.4 and Part 2, NOT-YET.
36. Bundled skill count and subject diverge: 24
    development skills in the original's assets against
    our 10 per-phone-app playbooks. Record: MAPPING-LEDGER
    Part 2, deliberate divergence in shape.

### Connectors, settings, updates

37. Forgejo browser OAuth cannot complete out of the box:
    forgejo_client_id ships empty; a per-instance OAuth
    app ID is the user's to supply; the token door works.
    Record: DRIFT-0.17.0.
38. github_api (generic door) and github_search missing
    (orig: tools/GitHubTools.kt:302, 332). Record:
    MAPPING-LEDGER Part 3; DRIFT-0.16.0.
39. GitHub writes are fixture-proven only; the first live
    write is still David's on his phone. Record:
    DRIFT-0.19.0.
40. Settings search depth: ours filters rows by title and
    subtitle; the original's search opens the page,
    expands the section, and highlights the anchor.
    Record: docs/drift/02-settings.md; MAPPING-LEDGER.
41. Settings and chat backup and restore are slots (orig:
    data/SettingsBackup.kt versioned encrypted export with
    provider re-creation and ID remapping; ChatBackup
    family). Record: MAPPING-LEDGER SLOT and NOT-YET rows.
42. First-run flow shape differs: the original's 5 steps
    include a storage step, a restore step, and a PowerUps
    capability checklist (notifications, Shizuku, Linux
    toolchain, battery exemption); ours has none of those
    three and adds provider and privacy steps instead.
    Record: docs/drift/08-first-run.md.
43. Version-bound partial downloads were our incident and
    fix; the original's fixed-name .part with a fresh
    stream never had the mixing hole, and ours now exceeds
    it on resume. Record: DRIFT-0.32.0.
44. Usage and stats screen absent (orig: ui/stats
    StatsScreen with ranges, totals, estimated cost, cache
    hit rate, per-model breakdown). Ours has a Usage slot
    row only. Record: MAPPING-LEDGER, NOT-YET.

Closed since recorded, not counted above: the standing
context charged but never sent (fixed 0.36.2, DRIFT-0.36.2
item 4, verified present in current source) and the
reserves eating small windows (fixed 0.33.0, DRIFT-0.33.0,
the clamp is in assembly.rs today).

---

## OURS AHEAD

Deliberate builds past the original, recorded as such.
Eighteen found.

1. **Built-in Pal presets.** Orig: the agent library
   starts empty (SettingsRepository chatAgents defaults to
   an empty list); every agent is user-created. Ours:
   core/15-pals ships Aide, Coder, Researcher, validated on
   every read, not editable or deletable. Record:
   DRIFT-0.14.0, Phase 4 spec.
2. **Per-agent approval rung.** Orig: no strictness field
   on an agent; approvals are the app's global mode. Ours:
   each Pal carries a 0..3 strictness that can only raise
   the ladder floor. 
3. **Catalog cost surfacing in the chat meta row.** Orig:
   ModelsDev carries cost into picker and display facts.
   Ours: provider turns with reported usage append an
   estimated dollar figure to the chat meta row
   (DRIFT-0.13.0; the routed-turn hole is recorded there).
4. **Budget refusal instead of silent truncation.** Orig:
   MemoryNotes truncates memory past 8,000 chars head and
   tail with an inline marker, and workspace docs are
   silently capped. Ours: assembly.rs capped_text writes a
   named refusal line per overrun, and a floor-over-window
   assembly refuses the run in plain words.
5. **Malformed tool-call validation before execution.**
   Orig: ToolFailurePolicy hints fire only after a call
   ran and failed. Ours: core/07-agent-loop validate.rs
   checks JSON validity, shape, required fields, types,
   and enums against the offered schemas before any
   execution, and feeds the refusal back as the tool
   message.
6. **The BLOCKED floor.** Orig: no package floor in the
   approval path; its shell denylist and path containment
   switch OFF at FULL_ACCESS. Ours: core/12-approvals
   floor.rs refuses 23 packages (13 banking and money, 4
   authenticators, 6 crypto) at every rung with no
   override, plus a category catch-net.
7. **Non-waivable asks as one closed named set.** Orig:
   the equivalents are scattered across the card UI and
   GrantPolicy.neverSaved. Ours: core/12-approvals
   nonwaivable.rs is one auditable enum that never offers
   a standing answer at any rung.
8. **Accessibility-based perception.** Orig: no
   AccessibilityService anywhere (full-tree grep, zero
   hits, none in the manifest); screen text comes from the
   Assist API when the user invokes it as digital
   assistant. Ours: PerceptionService extends
   AccessibilityService, and core/09-perception serves any
   app's tree on demand as agent tools.
9. **Screenshot as a general agent tool.** Orig:
   ReadScreenTool screenshots only from the assistant
   session, plus a browser-only screenshot for its own
   WebView. Ours: screen_capture over MediaProjection,
   gated by the non-waivable ScreenshotAsk (DRIFT-0.21.0).
10. **Sensitive-app masking and blocklists.** Orig:
    password nodes are skipped and its own credential
    screens are FLAG_SECURE; no per-app blocklist. Ours:
    mask.rs plus the approvals TierBook render banking,
    authenticator, and crypto windows as one placeholder
    line and refuse capture and actions there.
11. **Emergency stop for hands.** Orig: ordinary run
    cancel only; no hands latch, no hardware-key trigger.
    Ours: core/10-actions guard.rs trip latch fed by the
    notification action, a volume-down long-press, and a
    watchdog, plus battery and heat guards (DRIFT-0.22.0).
12. **Memory encryption at rest.** Orig: harness.db is a
    plain Room database with allowBackup true; the only
    crypto in the memory path guards backup files. Ours:
    memory text is sealed AES-256-GCM under a store key
    wrapped by Android Keystore, and the memory folder is
    excluded from backup and transfer (DRIFT-0.23.0).
    Metadata columns (kind, source chat, source kind) stay
    plain; that limit is ours to know.
13. **Forget cascade.** Orig: remove(id) deletes the row.
    Ours: forget.rs scrubs checkpoints, scratchpad, and
    todos, and the ForgetReport names the exports that
    still contain the memory because the app cannot reach
    into them.
14. **Provenance-gated memory saving.** Orig: the remember
    tool takes text with no source-kind gate. Ours: a
    proposed memory earns user_words only when traced to
    David's typed words; anything derived from tool
    results, pages, connector content, screen summaries,
    playbooks, or subagents parks at the non-waivable
    MemoryConfirm at every rung (DRIFT-0.23.0).
15. **Hash-pinned playbook install.** Orig: SkillStore
    .saveUser writes a user skill directly, and a skill's
    own allowed-tools field can pre-authorise its shell
    commands. Ours: pins.rs installs only through the
    non-waivable PlaybookInstall approval, pins by
    SHA-256, re-asks on any change, and a playbook can
    never widen approvals (DRIFT-0.24.0).
16. **Six forge families.** Orig: GitHub only. Ours:
    crates 19 to 24 (GitHub, GitLab, Forgejo family,
    Bitbucket, Azure DevOps, SourceHut), each with
    contract, health check, read tools, and a named
    settings block (DRIFT-0.17.0). The scaffolding cost is
    priced in EXTRA WORK 4.
17. **Forge auth variety.** Orig: GitHub device flow and
    PAT. Ours: device flow for GitHub and GitLab, auth
    code with PKCE for Forgejo, token doors for the other
    three (DRIFT-0.17.0).
18. **Provider and privacy steps in first run.** Orig:
    SetupScreen has no provider-connect or privacy step.
    Ours: OnboardingActivity showProviderStep and
    showPrivacyStep. A deliberate product difference, not
    a gap to close toward the original.

---

## MATCH

Checked and matching, one line each, both sides cited.
Seventy-six entries. Where a match has a recorded depth
difference, the finding above is pointed to.

### Chat home and Pals

1. Drawer-over-home shape with scrim: orig
   ui/ProjectNavigationSidebar.kt + ui/AppNav.kt; ours
   HomeActivity.java drawer and openDrawer/closeDrawer.
2. Code home surface (headline, subtitle, 2x2 suggestion
   cards, composer): orig ChatEmptyState.kt code branch;
   ours HomeSurface.java.
3. Thread row actions, the same seven in the same order
   (Select, Rename, Pin/Unpin, Details, Archive/Unarchive,
   Delete): orig ProjectNavigationSidebar.kt
   SidebarChatAction; ours HomeRows.java showRowMenu +
   ChatStore.
4. Pinned section on top, archived in a separate toggled
   list: orig SidebarChats.of; ours HomeRows chatList and
   archivedList.
5. Batch thread management with count header and Archive /
   Delete / Done: orig sidebar selection mode; ours
   HomeRows selectionHeader, batchArchive,
   confirmBatchDelete.
6. Search covers message bodies under the same hint text:
   orig sidebar search field; ours HomeActivity
   buildSearch + HomeRows matches. Semantics differ: NEW
   GAP 8.
7. Copy a reply with a brief confirmation: orig
   ChatScreen.kt CopyIconButton; ours ChatLog copy button
   through MainActivity.
8. Speak a reply, toggle with stop while playing: orig
   ChatScreen.kt SpeakIconButton; ours ChatLog speak
   button through TtsSpeaker.
9. Create, edit, delete a custom agent whose brain can
   inherit the global default: orig ChatAgentsSheet.kt;
   ours PalsActivity.java + PalEditActivity.java.
10. A new chat keeps the brain and prompt it started with
    when the preset later changes: orig by the
    in-conversation snapshot; ours by Pals applyActive
    stamping at creation. The snapshot is fuller: NEW
    GAP 3.

### Providers, picker, router

11. Local GGUF on-device provider: orig
    local/LocalModelProvider.kt; ours LocalProvider.java +
    core/04-inference.
12. OpenAI-compatible custom endpoint, editable base URL,
    optional key: orig llm/Llm.kt OPENAI_COMPAT +
    ProviderRepository.add; ours presets.rs custom preset
    + ProviderForm.java.
13. Free shelves Kilo and Pollinations, keyless, same base
    URLs and rate lines: orig HarnessProvider.kt; ours
    presets.rs. Pool shape differs: NEW GAP 9.
14. Add, edit, delete a provider with a test connection:
    orig ProviderRepository; ours the provider sheets and
    ProviderProbe.java (DRIFT-0.11.0).
15. API keys encrypted, masked, never logged: orig
    data/KeyStoreManager.kt; ours KeyVault (DRIFT-0.11.0).
16. Provider enable and disable, with picker filtering:
    orig ProviderConfig.enabled + setEnabled; ours
    ProviderStore record + ProvidersActivity.
17. Picker search over provider name, model id, display
    name, case-insensitive: orig ProviderModelSearch.kt;
    ours ModelPickerSheet.java:1308-1356.
18. Picker Recents and Favourites tabs with a star toggle:
    orig data/ModelShortcuts.kt (recents capped at 50);
    ours ModelPickerSheet tabs and star.
19. Picker scope, per-chat against all-chats: orig
    data/ChatModelSelection.kt + ChatModelRepository; ours
    the All chats / This chat chip (DRIFT-0.14.0).
20. Planning and execution model split: orig
    ChatModelSelection ACTIVE/PLANNING/EXECUTION targets;
    ours ModelsProvidersActivity dual-planning card.
21. models.dev catalog: live feed, disk cache, 24-hour
    refresh, bundled fallback: orig llm/ModelsDev.kt;
    ours core/16-cloud-brain catalog.rs + CatalogStore
    (DRIFT-0.13.0).
22. Catalog facts shown in the picker (window, reasoning,
    tools, image input, price): orig ModelsDev Entry +
    ModelPickerSheet.kt:322; ours ModelPickerSheet
    subtitle and capability chips.
23. Live per-provider model list fetched from /models,
    cached, refreshed on picker open: orig
    ProviderRepository catalogs flow; ours
    ModelPickerSheet + DRIFT-0.11.0.
24. Free-shelf quota switches immediately and excludes
    the provider: orig llm/HarnessFreeLimit.kt; ours
    core/18-provider-router outcome.rs + session.rs.
25. Retries on transient and rate-limit failure before
    switching: orig FallbackProvider + RetryPolicy delays;
    ours 2 retries at 3000 ms and a first-token timeout
    (DRIFT-0.12.0). Agent-step retries differ: NEW GAP 14.
26. A partial reply is never switched or resent: orig
    FallbackProvider output rule; ours outcome.rs
    MidStream kind (DRIFT-0.12.0).
27. A content refusal never switches: orig the TERMINAL
    fallback path; ours router session.rs refusal line.
28. A pinned pick is never silently switched: orig
    FallbackRun consent; ours Router.java activePinned
    gate (DRIFT-0.12.0).
29. A switch is visible: the chat names the model that
    actually answered: orig StreamEvent.ProviderChanged;
    ours the chat meta row and the Serving now badge
    (DRIFT-0.12.0).
30. Local catalog with exactly one recommended pick
    grounded in device RAM: orig LocalModelCatalog +
    LocalDeviceProfile.fits; ours catalog.rs + fit.rs
    recommended.
31. Local download resumable, delete, storage accounting:
    orig LocalModelManager + LocalModelStore; ours
    core/03-downloader engine.rs, OnboardingActivity
    delete, ModelCatalog.java.
32. Local import by file and by link: orig
    LocalModelManager.importFromFiles +
    CustomModelResolver; ours OnboardingActivity import +
    UserModels.java.
33. Thinking-only picker filter: orig ProviderModelSearch
    thinkingOnly; ours ModelPickerSheet toggle pill.

### Context and the agent loop

34. Token counting is chars divided by 4 on both sides
    (orig truncates, ours rounds up): orig
    agent/AgentEngine.kt:2519-2522; ours core/07-agent-loop
    estimate.rs.
35. Provider usage preferred over the estimate for spend:
    orig StreamEvent.Usage into TaskBudget; ours
    session.rs:562-568.
36. The identity line names model and provider and
    forbids quoting the system prompt: orig
    agent/HarnessEnvironmentPrompt.kt; ours 01-config
    identity core and armor line, session.rs:371-380.
37. An empty or reasoning-only reply gets one hidden
    nudge, then a plain failure: orig AgentEngine
    MAX_ANSWER_NUDGES + emptyAnswerReason; ours session.rs
    EMPTY_REPLY_NUDGE path.
38. The compaction trigger is a window fraction reserving
    room for the reply: orig ChatContextPolicy compactAt
    and the 80% rule; ours the named 0.75 setting.
39. Compaction keeps the newest messages verbatim and
    never folds the system lead: orig HistoryCompactor
    keepCount; ours compact.rs keep_recent=6.
40. A summary is judged incomplete when empty or
    length-cut: orig HistoryCompactor; ours compact.rs
    judge_summary. The original judges more finish
    reasons; the core rule matches.
41. The fold is marked in the conversation: orig
    COMPACTION_NOTICE_PREFIX; ours the summary message and
    FOLDED_MARKER.
42. An overflow error triggers compact-and-retry, and a
    rate limit is explicitly not an overflow: orig
    ContextOverflow rateLimit guard; ours classify.rs +
    session.rs. Learning depth differs: NEW GAP 13.
43. Tool results feed back in original call order: orig
    AgentEngine commit order; ours advance_tool_calls.
    The classifier path is the exception: KNOWN GAP 16.
44. Cancellation exists on both sides: orig RunManager
    cancel; ours the session stop command. Granularity:
    KNOWN GAP 17.
45. Run state survives process death: orig
    TaskControlStore + RunRecovery; ours
    RunStore.sweepInterrupted plus the Phase 9 checkpoint
    resume path.

### Tools and approvals

46. The four-rung permission ladder, same names and
    labels: orig agent/AgentEngine.kt:42-48 PermissionMode;
    ours core/12-approvals rung.rs.
47. Full access still gated by biometric or device
    credential: orig FEATURES.md; ours the ledger's phone
    control approvals row.
48. Allow-once against always, with always scoped and
    revocable: orig agent/RememberedGrants.kt +
    GrantPersistence.kt (per-workspace, by command
    signature, open-ended first words never saved); ours
    standing.rs + standing_store.rs (per app and action,
    payload fingerprint, named expiry).
49. Schedules never offer Always: orig ActionCards.kt;
    ours the non-waivable family behavior in
    core/12-approvals.
50. Per-agent tool sets that cannot grant themselves
    tools: orig data/ChatAgents.kt:102; ours core/15-pals
    resolve.rs. Machinery weight differs: EXTRA WORK 5.
51. Grouped, folded tool-call cards with the full record
    on tap: orig agent/ToolPresentation.kt +
    CodeActivityGroups.kt; ours RunRender +
    ToolRecordSheet, with a proof word on every event.
52. web_search and a guarded fetch: orig tools/NetTools
    .kt; ours web_search + read_url (read_url does
    web_fetch's job).
53. The skills trio under the original's exact names
    (skills_list, skill_view, skill_manage): orig
    tools/SkillTools.kt; ours app-core skills_jni.rs.
    Depth differs: NEW GAP 24.
54. The memory verb remember on both sides: orig
    tools/UniversalMemoryTools.kt; ours core/14-memory
    tools.rs.

### Perception, hands, voice

55. Screen text for the model with password fields
    excluded: orig assistant/ScreenContext.kt (isPassword
    skip, 6,000-char compact, dedupe); ours
    core/09-perception tree, filters, summary (token,
    node, and depth caps).
56. System TTS with user voice choice and speed, and
    sentence chunking before speaking: orig
    data/audio/TtsController.kt + TtsTextChunker.kt; ours
    TtsSpeaker.java + core/06-voice-out chunk.rs.
57. Dictation auto-send on silence: orig VoiceInput
    silence jobs + ChatViewModel; ours the Auto-send
    switch honored when a dictation settles
    (DRIFT-0.25.0).
58. Dictation robustness as a prompt-level rule: orig
    agent/LiveMode.kt ("Speech recognition makes
    mistakes... guess from context"); ours the
    dictation_robustness_block, broader: standing context
    on all runs and chat (DRIFT-0.36.3).
59. No wake word on either side: orig full-tree grep for
    wake, hotword, Porcupine, Snowboy returns zero; ours
    has no wake module in core/05-voice-in.
60. Secret-bearing own-app screens are screenshot-blocked
    in principle on both sides: orig
    data/ScreenshotPolicy.kt FLAG_SECURE; ours the
    masked-capture refusal. Scope differs: OURS AHEAD 10.

### Skills and memory

61. A memory store on device, with source chat and dates
    recorded: orig data/MemoryRepository.kt + MemoryEntity;
    ours core/14-memory store.rs + model.rs.
62. Recall as a capped prompt block headed as facts, plus
    recall at begin: orig MemoryPrompt (5,000 / 24,000
    char caps, pinned first, ranked); ours recall.rs
    (word-overlap ranking under the memory_recall cap).
63. An owner screen listing every memory with add, edit,
    delete, and clear all: orig ui/settings/MemorySection
    .kt; ours MemoryActivity.java.
64. Password-encrypted memory export and import that
    dedupes: orig data/BackupEncryption.kt +
    MemoryBackup.kt; ours core/14-memory export.rs
    (DRIFT-0.23.0).
65. The SKILL.md one-folder format with frontmatter: orig
    skills/SkillParser.kt + SkillStore.kt; ours
    core/13-skills frontmatter.rs.
66. A standing catalog index of name plus one line,
    capped, with the full body loaded only on trigger:
    orig SkillStore catalog + skill_view; ours catalog.rs
    + index.rs.
67. A /name mention loads a skill: both sides.
68. User skills live in a folder the owner can drop files
    into, validated on load with a named refusal while the
    rest of the catalog still loads: both sides.
69. The three skill tool names are present: orig
    SkillTools.kt; ours skills_jni.rs. Depth differs: NEW
    GAP 24.
70. A malformed skill is refused with its reason: both
    sides.

### Connectors, settings, updates

71. GitHub device-flow sign-in with user code, polling,
    slow_down handling, and expiry: orig
    github/GitHubAuth.kt; ours core/19-connector-github
    device_flow.rs + GithubSignInSheet.java
    (DRIFT-0.16.0).
72. GitHub is a Settings row on both sides: orig
    ui/settings/GitHubIntegrationSection.kt; ours
    SettingsActivity Integrations row into GithubActivity.
    Depth behind the row differs: NEW GAP 29.
73. The Updates row carries the same intent on both sides
    ("Check GitHub Releases for a newer build"): orig
    docs/drift/02-settings.md row; ours SettingsActivity
    Help & about, with a real check behind it.
74. A settings search field exists on both sides: orig
    SettingsHome search; ours SettingsActivity searchRow.
    Depth: KNOWN GAP 40.
75. A self-update pop-up with release notes: orig
    ui/update/UpdateDialog.kt; ours UpdatePrompt.java.
76. GitHub disconnect is local-only on both sides: orig
    GitHubAuth sign-out clears the device credential; ours
    the DRIFT-0.17.0 pattern (revoke happens in the
    forge's own account settings).

---

## UNREAD

Not settled from source in this sweep. Each item names
what would settle it. Twenty-nine items.

1. Whether a Pal's tool set and strictness are enforced
   per run in ours, and against the Pal active at run time
   or at thread creation. Would settle: reading
   AgentRunner.java, ToolHost.java, RunStore.java.
2. Whether the original lets a user switch the agent of an
   open conversation mid-chat. Would settle:
   ChatViewModel.kt chooseChatAgent.
3. Whether the original's sidebar search shows the
   ChatSearch snippet excerpts or just the chat row.
   Would settle: the sidebar search call site in
   ProjectNavigationSidebar.kt plus Database.kt.
4. Whether the original's Providers list itself reorders
   (ProviderBulkActions.kt, ProviderRepository.move were
   located, not read end to end). Ours reorders only the
   router shelf in RouterActivity.java.
5. The original's per-model local limits UI
   (LocalModelSettingsSheet: context, threads, backend,
   speculative mode, LocalThinkingMode) against ours:
   core/02-model-store selection.rs exists but its Android
   surface was not read.
6. The original's subagent model override
   (SubagentModelSection, SubagentModelResolver): no
   equivalent was looked for in ours.
7. Whether ours' Harness built-in provider card
   (ProviderCatalog HARNESS_NAME, 15 of 15 models,
   "Active") is backed by a real serving provider or is
   display data only. Would settle: tracing the card's tap
   target in ProvidersActivity.java.
8. Whether the original's provider Usage counts ever feed
   back into its context estimate. AgentEngine.kt is
   2,915 lines; the loop, compaction, and prompt sections
   were read, not every helper.
9. Whether ours' plain-chat path applies any compaction
   at all. ChatRunner.java shows history building with
   recall, skills, and dictation; no compaction call was
   seen, and DRIFT-0.36.2 left plain-chat standing context
   unaudited.
10. The original's exact default maxIterations at the
    RunManager call sites (the TaskRecord default is 0,
    unlimited; per-chat settings may set it and were not
    traced).
11. Our own tool total: the ledger's running registry
    reaches 71 at 0.24.0 and DRIFT-0.36.0 adds 5 (76
    implied), but summing the families from source gives
    83 (46 connector, 12 chat, 5 workspace, 3 perception,
    7 actions, 7 memory, 3 skills). The ledger text does
    not show where the 7-tool difference is absorbed.
    Neither number was inflated to match the other. (The
    original's count, for the record: 105 distinct static
    tool names counted from source, against the ledger's
    printed 107; view_image_ocr and tool_search have zero
    hits anywhere in the original's Kotlin source, verified
    first hand by the coordinator.)
12. Whether the original's doctor tool GitHub half does
    anything our connector health checks already cover.
    DoctorTool.kt was not read in full.
13. Whether the original gates tools per workspace beyond
    the config and MCP trust mechanisms (HarnessConfig.kt,
    WorkspaceTrust.kt located, gating logic not fully
    read).
14. Whether the original's shell-mediated input tap and
    swipe path is ever exercised by its agent in practice:
    the prompt text and approval preview exist; no
    call-site proof was found.
15. Ours' virtual-display session against a real app with
    real takeover: DRIFT-0.22.0 itself lists this as not
    proven on device; source settles the policy, not the
    live session.
16. Ours' masking against a real BLOCKED-tier app on
    device: DRIFT-0.21.0 lists it not proven (crate tests
    with a fake host only).
17. The original Live Mode's exact TTS engine and voice
    routing per turn (the speak path runs through the
    shared TtsController and was not re-read turn by turn).
18. Whether the original's plain database is protected in
    practice by Android file-based encryption on a locked
    device. Source settles that no app-level cipher is
    used; it cannot settle device state.
19. Whether the original's backup_rules and
    data_extraction_rules exclude the memories database
    from its allowBackup true backup. The manifest
    references both files; their bodies were not read.
20. Whether the original's skill scripts are executed end
    to end in a live run. SkillStore states the sandbox
    can run them and the scripts exist; no execution call
    site was read.
21. Whether the original's automations can invoke a named
    skill as a step. AutomationManager runs a chat session
    in a workspace; no skill linkage appeared in the
    grepped sources, but the run-setup body was not read
    in full.
22. Whether ours has any per-skill disable beyond the
    master switch outside SkillsActivity.java and
    core/13-skills (those two were searched; skills_jni
    shows catalog, manifest, and install functions only).
23. Whether ours rotates GitHub and GitLab refresh tokens
    on expiry the way orig GitHubAuth.kt does. The records
    name refresh record IDs and the form-vs-JSON fix; the
    rotation path in device_flow.rs was not read closely
    enough to settle it.
24. Whether the original's ConnectedAccountsSection covers
    accounts beyond GitHub and ChatGPT in a way ours
    should mirror. Only its ChatGPT error handling was
    grepped.
25. Whether ours performs minSdk, ABI, or signer checks
    inside the PackageInstaller session path beyond
    Updater.install re-running verifyUpdateFile.
    UpdateReceiver.java was not read in full. (The checks
    absent from verifyUpdateFile itself are settled: NEW
    GAP 34.)
26. Settings control counts on either side were not taken
    (the original's SettingsRepository.kt is 1,603 lines),
    so no numeric settings-parity ratio is claimed.
27. Whether 12-approvals (2,512 lines) is heavier than
    the original's full permission surface for the same
    job. The original spreads permission logic across
    RememberedGrants, GrantPersistence, ShellPolicy, the
    assistant package, and Shizuku status files, not all
    walked. Needs a dedicated pass.
28. voice_wer_ceiling_percent and voice_memory_fit_min
    _free_mb are copied into the voice config JSON
    (app-core voice_config.rs, voice_jni.rs) but no Java
    consumer enforcing either value was traced; they may
    be display-only.
29. catalog_snapshot_date is read into the catalog JSON
    dump (app-core catalog_jni.rs); whether any surface
    displays or acts on it was not settled.

## Stale records found while sweeping

Not findings against the original; our own paperwork
disagreeing with our own code.

- MAPPING-LEDGER line 442 says "No file tools exist";
  0.36.0 shipped them.
- MAPPING-LEDGER line 610 names ThinkingPopup.java;
  0.36.4 deleted it.
- core/15-pals pal.rs carries a header comment saying the
  tool set is "stored data only until Phase 6; every Pal
  carries none in this phase"; core/15-pals resolve.rs
  resolves tool sets today.

## What this sweep did not do

No code was changed. No finding here is a build order.
The NEW GAP and PLACEHOLDER sections are the input to
David's pick for the next build, and the EXTRA WORK
section is the priced list of what could shrink.
