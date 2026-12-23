# DRIFT 0.36.15: U1, restrictive Pal tool sets

Shipped 2026-12-23 as versionName 0.36.15, versionCode
59, through a pull request under the PR flow. Branch
release/0.36.15 off phase1-chat-apk at the 0.36.12
STATUS commit, rebased onto the merged 0.36.13 and
0.36.14 lines before landing, per the parallel lane
order David set on 2026-12-23.

## What U1 is

A Pal's tool set used to be enforced per run but
additive only: a run got the union of everything the
tool install sites granted, and a Pal configured with
a small tool set did not actually restrict anything.
U1 makes the named set restrictive. When a Pal names
its tools, the run (the agent loop and the plain-chat
loop) gets exactly that set, intersected with what
exists and is approved, and nothing more. The item
was left open twice on purpose (DRIFT-0.36.7,
DRIFT-0.36.9) because a partial fix that misses one
install site fails open silently. This build started
from a full enumeration of the install sites, with
file evidence, and intersected every one.

## The rule

The Pal editor presents the tool set as checkboxes
over the 12 tool families and writes either the
explicit list of checked families or "none" when no
box is checked. The three built-in Pals (Aide, Coder,
Researcher) ship with tool set "none".

- Stored "none" or empty: the Pal does not speak to
  tools. No restriction. The built-ins behave exactly
  as before; Drive B in the proof section shows the
  default did not shrink.
- Stored "all" (a legacy value the current editor
  never writes): restricts to all 12 known families,
  which changes nothing in practice.
- Stored comma list: restricts to the named families
  that exist. A list naming only unknown ids restricts
  to no families at all.
- The restriction is a ceiling on the existing
  selection (keyword grants, the Pal's own family
  picks, and families reinstated on a resume). It
  never force-installs a family the run did not
  already select, never adds a tool, and never
  unblocks anything. The approvals ladder and the
  BLOCKED floor are untouched: restriction only ever
  removes.

The rule lives in one place in the core,
pa_pals::restriction_for (core/15-pals/src/resolve.rs),
and the two shells mirror it.

No new settings switch was added. The Pal editor's
own checkboxes are the control surface; the editor
already promised this set, so making it hold is a
defect fix, not a new feature, the same reasoning as
the 0.36.5 enforcement fix.

## Every tool install site, enumerated

Agent loop:

1. Selection. AgentRunner.buildBeginJson
   (app-android, AgentRunner.java) assembles the run
   begin: the six forge families switch on by keyword
   match in the task text (github, and gitlab,
   forgejo, bitbucket, azure, sourcehut through
   FamilyState.active), and chat, perception, actions,
   memory, skills, and workspace switch on through
   Wanted checks that OR the keywords with the Pal's
   own picks (the palWants functions, resolving the
   Pal through Pals.resolveToolSet). On a resume,
   reinstateResumeFamilies turns families back on
   from the checkpoint. The begin carries the twelve
   family flags plus a tool_families charge entry per
   active family (addFamily, whose only callers are
   inside buildBeginJson).
2. Install. Core.nativeAgentBegin (its only caller is
   AgentRunner) reaches nativeAgentBegin in
   app-core/src/agent_jni.rs, the only production
   registry install in the tree: the begin preps
   run first (prepare_resume, whose
   activate_resume_families step can set family
   flags from the checkpoint ledger on the core
   side; prepare_recall; prepare_skills), then each
   family flag is ANDed
   with its per-family settings switch, and the
   twelve family registries are installed on the
   session as one MultiRegistry through
   session.set_registry. (The second MultiRegistry
   construction in the same file is inside a test.)
3. Wire offer. AgentDriver.doCallModel sends
   AgentRunner.activeToolsJson() to the model: the
   github, five forge, chat, perception, and
   workspace definitions merged. The actions, memory,
   and skills families have no driver-side offer
   method in this build (Core.nativeActionsToolsJson
   is declared and never called); those families
   matter through the registry install at site 2.
   Downstream conduits (RemoteProvider, LocalProvider,
   ChatEngine.executeStep) make no family choice of
   their own.
4. Execution. core/07-agent-loop (session.rs)
   validates every call against the installed
   registry's schemas; a call to a tool that is not
   installed is refused and recorded, and the
   MultiRegistry falls through to EmptyRegistry for
   families that are not installed. ToolHost.java
   (the chat, perception, and actions intent work) is
   called only by the core through the registered
   host; its other entry points are manual test
   buttons (HandsActivity, PerceptionActivity), not
   model paths. The ToolsActivity per-tool toggles are
   the persisted enable state the core already
   consults at site 2, not a Pal site.
5. Charges. The tool_families entries in the begin
   are read by core/07-agent-loop assembly for token
   charging, so a restricted family must lose its
   charge entry as well as its flag.

Plain chat:

6. Offer and execution. ChatRunner.agentToolsJson
   asks Pals.agentToolsJson for the thread's Pal
   snapshot, which reaches pa_pals::agent_tools_json
   (core/15-pals/src/prompt.rs): it offers
   search_agent_knowledge when the Pal carries
   knowledge files and skill_view when the Pal
   carries skills. Execution runs through
   ChatAgentLoop.appendToolRows to Pals.runAgentTool
   to pa_pals::run_agent_tool. The snapshot is the
   thread's palSnapshot, stamped once at thread
   creation by Pals.applyPal (its only write site),
   from the active Pal or from PalsActivity.startChat.
7. Family mapping. skill_view is a skills-family
   tool (app-core/src/skills_jni.rs serves
   skills_list, skill_view, and skill_manage for the
   family named "skills"), so the skills family
   governs it. The rebase onto 0.36.14 re-checked
   this site: that release reworked skills_jni.rs
   and added a skill_route tool (the capability
   router) to the same skills family's schemas,
   served by the same SkillsRegistry the begin
   installs, so the skills gate covers it too. Its
   slash-command expansion (app-core/src/
   skill_command.rs) only rewrites the owner's
   message text before the model sees it and runs
   nothing itself, so it is not an install site. search_agent_knowledge is the Pal
   reading its own attached knowledge files; it is
   not a member of any tool family, and it stays
   governed by the knowledge files themselves. That
   disposition matches the original's chat policy
   shape, and the proof shows it working under
   restriction.

Family ids, for the record: the Pal tool set names
skills, memory, chat_tools, perception, actions,
github_read, gitlab_read, forgejo_read,
bitbucket_read, azuredevops_read, sourcehut_read,
and workspace. The begin flags spell them
skills_tools, memory_tools, chat_tools,
perception_tools, action_tools, github_tools,
gitlab_tools, forgejo_tools, bitbucket_tools,
azure_tools, sourcehut_tools, and workspace_tools.
The canonical list is pa_pals::known_families
(core/15-pals/src/resolve.rs).

## Where the intersection happens

Three enforcement points, one per layer, all driven
by the same rule:

- The Java mask. AgentRunner.buildBeginJson stamps
  the active Pal's stored tool set on the begin as
  pal_tool_set and, right after the resume
  reinstatement step and before assembly, clears the active
  marks of every selected family the Pal's set does
  not name. Because addFamily and the flag writes
  read those marks, the begin, the wire offer, and
  the charge entries shrink together.
- The core scrub. nativeAgentBegin runs
  apply_pal_tool_set_restriction on the begin after
  the begin preps and before the begin is serialized
  and its flags are read, so families reinstated by
  the resume prep on the core side are intersected
  too. For each disallowed family it removes the
  begin flag, the tool_families charge entry, and
  the family-only keys (tokens, base URLs, the Azure
  org), and writes one diagnostic line per removed
  family. The flag, charge, and key shape of every
  family sits in one table, FAMILY_BEGIN_SHAPES,
  pinned against pa_pals::known_families by a test,
  so a future family added to the known list without
  a begin shape fails the build's tests.
- The plain-chat core. pa_pals::agent_tools_json
  omits skill_view when the Pal's set restricts the
  skills family out; pa_pals::run_agent_tool answers
  a skill_view call with a plain sentence saying the
  tool set does not include the skills tools; and
  prompt_block tells the model the attached skills
  cannot be loaded in that case, instead of promising
  a tool it cannot use.

Unit tests pin the intersection at each point:
restriction_for semantics (none and empty, all, a
list, an unknown-only list), the begin scrub (flags,
charges, and keys removed; allowed families
untouched; the scrub applied after resume
reinstatement), the shapes table coverage test, and
the chat offer and runner under restriction and
under a set that names skills.

## Proof (emulator, stub door)

Scripted stub provider on the server (port 8915, adb
reverse), the app configured with it as a Custom
endpoint, approval rung Full auto, workspace Write
enabled. The stub logs the offered tool names of
every request. Full notes in the lane proof file
(scratch/proof-0.36.15.md); captures 393 to 405.

- Drive A, agent loop, Pal "U1 Restricted" (tool set
  chat_tools), a task naming a file write and a
  calculation: the wire offer was exactly the eight
  chat tools on both requests. The stub still called
  Write; the run record shows the call refused with
  "unknown tool Write: it is not in the active tool
  set", no file was created, the assembly charged
  chat_tools only, and the run settled done with the
  refusal on the card (capture 397).
- Drive B, agent loop, built-in Aide (tool set
  "none"), same task and settings: the offer carried
  the chat family plus Glob, Read, and Write, the
  Write executed ("Wrote 15 bytes to u1-proof.txt."),
  and the file exists with the expected content
  (capture 399). The default did not shrink.
- Drive C, plain chat, Pal "U1 Chat Pal" (tool set
  workspace, one knowledge file, one skill): the
  offer was search_agent_knowledge only. A skill_view
  call came back with the restriction sentence.
  search_agent_knowledge still answered from the
  Pal's own knowledge (capture 403).
- Drive C2, plain chat control, Pal "U1 Chat Skills"
  (tool set skills): the offer was
  search_agent_knowledge plus skill_view, and
  skill_view returned the skill's content
  (capture 405). What the Pal names is granted; what
  it does not name is not.

After the rebase onto the merged 0.36.13 and 0.36.14
lines, the build was redone on the server with a
private cargo target directory and Drives A, B, and
C were run again on the combined tree (installed
build verified as versionCode 59 before and during
the drives; captures 411, 412, 413). Every result
matched the pre-rebase proof: the restricted offer
was exactly the chat family, the Write call was
refused and recorded with no file created, the open
control wrote the file, and the chat Pal lost
skill_view while its knowledge search answered.

## Honest gaps

- 0.36.14's Bash can read and run files inside the
  folders of winning, enabled, approved skills
  (the skill_folders list in the workspace
  config). That is behavior inside the workspace
  family's Bash tool, which installs only with
  the workspace family, so the family gate governs
  it; it is not a separate install site.
- The per-family definition exports in app-core
  (the native *ToolsJson functions) are ungated
  fetch functions: the forge ones check no setting,
  token, or Pal in Rust. The gate is the shell's
  family state (which the mask clears) plus the
  core install (which the scrub intersects), and
  the session refuses any call to a tool that is
  not installed, so a definition fetched out of
  band still cannot execute. Recorded so a future
  shell caller of those exports knows it must go
  through the family state like the current ones.
- The actions, memory, and skills families have no
  wire offer on the agent loop in this build (a
  pre-existing shape, unchanged by U1). On that path
  they are governed by the registry install, which
  the scrub covers; a model cannot be offered them
  on the wire today with or without a Pal set.
- Prompt assembly still loads the skills index text
  into a run's prompt (observed in Drive A's
  assembly record). The index is prompt content, not
  a callable tool: no skill tool was installed or
  offered. Recorded here rather than changed, since
  U1 governs tools.
- If the Java mask's own resolve call into the core
  fails, it can over-restrict (drop families the Pal
  named). It cannot under-restrict: the core scrub
  re-derives the set from the begin itself. Failing
  toward fewer tools is the safe direction.
- The proof ran on the x86_64 emulator. The
  restriction logic lives in the shared core and the
  Java shell, with no per-architecture behavior, and
  rides the same code path as every prior release on
  David's phone.
