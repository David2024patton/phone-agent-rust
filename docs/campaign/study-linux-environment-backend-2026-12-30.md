# Study: the original's Linux environment backend, and the Alpha83 build plan

Written 2026-12-30, from David's side-by-side run the same night. He gave the
original AndroidHarness and Alpha83 the same job (revise a skill file, produce
a PDF of it). The original searched packages, planned, asked approval,
installed pandoc through its own package tools with live progress, wrote the
file behind a live diff card, and finished. Alpha83 never got moving. David's
verdict: "it's a harness issue." He is right, and the gap is specific: our
package and git tools exist (KG22, closed 0.36.82) but answer
environment-not-ready, because the Linux environment behind them was never
provisioned. This note reads how the original provisions that environment,
from the study clone at `source/androidharness`, and cuts the build.

Primary source: `app/src/main/java/com/androidharness/app/data/env/LinuxEnvironment.kt`
(about 2,000 lines), `PackageMirrors.kt`, `PackageInstallStatus.kt`,
`tools/PkgTools.kt`, `agent/AgentEngine.kt`, `agent/RunManager.kt`,
`AgentService.kt`, `ui/chat/CacheUsage.kt`, `agent/LiveCode.kt`.

## 1. What the backend actually is

There is no proot, no chroot, no bundled bootstrap archive, and no second
app. The backend is a **self-contained Termux userspace that the app
downloads package by package from the public Termux package repository and
extracts itself**:

- The app fetches the Debian `Packages` index from the Termux repo
  (`dists/stable` under `apt/termux-main`), parses it in its own code
  (`PackageIndex`), and resolves the full dependency closure itself.
- Downloads are individual `.deb` files, each verified against the SHA-256
  in the index. The index is always read from Termux's own hosts; mirrors
  (about twenty, ranked by a live latency probe) only serve pool files, and
  a checksum mismatch discards the file and moves to the next host.
- Extraction is the app's own code (ar + tar via commons-compress), not
  dpkg and not apt. Three repairs happen at extraction time, and they are
  the difference between files on disk and a working environment:
  1. **Symlink rewrite.** Termux packages ship absolute symlinks into
     `/data/data/com.termux/files/usr/...`; those dangle in any other app's
     prefix, so links are rewritten relative to the link's own directory.
  2. **Shebang rewrite, and wrapper drops.** Scripts whose first line points
     into the Termux prefix are rewritten to the deployed prefix.
     termux-tools' Android-bridge wrappers (pm, am, cmd, settings, and
     friends) are dropped outright: they shadow the real /system binaries
     and die with exit 126.
  3. **git SHELL_PATH patch.** Termux's git ELF embeds its build shell path
     as a literal; no environment variable can redirect it, so the string
     is patched in place at extraction (same-length replacement,
     `/system/bin/sh`).
- The tree lives at `filesDir/linux` inside the app's private storage. An
  installed-marker file (`.harness-installed`) lists installed package
  names; every package also gets a recorded file list with content stamps,
  which is how the manager later detects "marked installed but files gone"
  and "installed but unpacked nothing" instead of trusting the marker.
- Package sets: the core set is bash, busybox, ca-certificates, termux-exec,
  git. The full set adds gh, python, python-pip, nodejs, npm. Anything else
  (pandoc, typst, ripgrep, clang) is installed on demand by name.
- Execution without root works because of two tiers. On the app-uid tier,
  Android blocks executing files out of private storage, so commands run
  through linker shims, with the termux-exec library preloaded
  (`LD_PRELOAD=lib/libtermux-exec-ld-preload.so`) to intercept exec paths,
  and a fully built environment map (PATH, LD_LIBRARY_PATH, HOME, TMPDIR,
  PREFIX, GIT_EXEC_PATH, GIT_TEMPLATE_DIR, plus a generated global git
  config). On the shell-uid tier (their Shizuku server), a deployed copy of
  the prefix is staged under `/data/local/tmp`, where the interpreter ELF
  is directly executable and shebangs work as written. Alpha83 already has
  its own privilege bridge (0.36.59/60, no-tap raise in 0.36.127), so the
  second tier has a home here; the first tier is the new work.

**Size.** The original publishes no single total; sizes live per package in
the index (`Size` and `Installed-Size`). Their changelog puts the gh .deb at
about 10 MB. Working estimate, to be replaced by measured numbers in the
first release's proof: the core closure (bash, busybox, git, termux-exec,
ca-certificates plus their libraries) is tens of MB downloaded; the full
set with python and node lands in the low hundreds of MB installed. Nothing
rides in the APK: like our model files, the environment downloads after
install, so the feed cap is not threatened by the APK. Device storage is
the real cost, and the plan reports it rather than hiding it.

**What provisions it.** Four doors, all calling the same install routine:
first-run setup screen; a Settings screen (Terminal & environment) with
Install and Update; a chat environment sheet; and, the one that matters for
agent work, an **in-run request**: when a shell command needs the
environment and it is missing or broken, the engine raises an
EnvironmentRequest, the user approves once, the full set installs, and the
run continues from where it stopped. App start also runs a repair pass
(relink dangling symlinks, purge dead shims, re-patch git, reinstall
packages whose binaries vanished), and a failed or network-less repair
never demotes a Ready environment.

## 2. How the package tools call into it

`PkgTools.kt` is a thin seam over the manager, and our 0.36.82 tools already
mirror its surface almost exactly:

- `pkg_search(query)`: read-only. Searches the parsed index by name and
  description, ranks exact, prefix, then substring matches, returns up to
  25 lines with version, size in KB, and an [installed] mark.
- `pkg_list()`: read-only. Names from the installed marker, with a count.
- `pkg_install(packages[], reason)`: resolves the closure against the
  index, drops what is already installed and healthy, downloads a few at a
  time a bounded distance ahead of the installer, and unpacks strictly in
  dependency order, marking each package installed as it lands so a killed
  install resumes instead of restarting. Unknown package names fail before
  any download. After the call, the tool re-checks that every requested
  package is both marked and has its files; a package that unpacked no
  payload is an error, not a success.

Progress is a value, not log scraping: `PackageInstallStatus` carries the
requested list, the resolved package list, the completed list, the current
package, byte counts, and a phase from WAITING, RESOLVING, DOWNLOADING,
VERIFYING, UNPACKING, CONFIGURING. The tool context hands the manager a
progress callback (`ctx.onPackageProgress`), and the run card renders it.
That is exactly the shape in David's screenshots: "Installing pandoc",
"Unpacking pandoc", "2 of 3 packages unpacked", "Recently unpacked ·
lua54, libandroid-utimes" are the phase, the current package, and the
completed list read straight off the status value.

Environment for spawned processes is built in one place (`processEnv()` in
the manager): PATH with the prefix first, LD_LIBRARY_PATH, HOME and TMPDIR
inside the prefix, PREFIX itself, the termux-exec preload variables when
present, LANG and TERM, and the git re-rooting variables (GIT_EXEC_PATH,
GIT_TEMPLATE_DIR, GIT_CONFIG_NOSYSTEM or an explicit readable
GIT_CONFIG_SYSTEM, GIT_ATTR_NOSYSTEM when the attributes file is
unreadable). The system prompt instructs the model to call commands by
plain name and to use pkg_search/pkg_install instead of apt or pkg
directly.

## 3. The install approval, and where it sits on our ladder

In the original, `pkg_install` approval is **mandatory in every permission
mode, including Full auto and Full access**: the engine special-cases it
before the mode checks, with the comment that package installation always
requires explicit user confirmation. The card (AgentEngine's
`computePkgInstallPreview`) is plain:

- Title: "Install Linux package?" over a red warning banner: "Warning: The
  agent is about to download and install packages on your device. Confirm
  before proceeding."
- Body: "Installing pandoc..." then "Packages to install:" with the list,
  "Reason:" carrying the model's own reason argument from the tool call,
  and "Note: Installing packages downloads data and modifies your Linux
  environment."
- Actions: Decline / Allow.

Mapping onto Alpha83: our approvals ladder (core/12-approvals) already has
non-waivable ask classes that fire at every rung (BlockedFloor,
LocationAsk, MemoryConfirm, PlaybookInstall, ScreenshotAsk). **PackageInstall
joins that family as a new non-waivable ask class**, reusing the existing
card plumbing, the existing reason-carrying preview shape, and the existing
grant memory. Per David's standing skills ruling (2026-12-22), a remembered
Always for this tool exists only where David himself granted it; the class
itself never self-grants. Nothing new needs inventing: one ask class, one
preview builder fed by the closure resolution (so the card can name the
dependencies too, one better than the original, which lists only the
requested names).

## 4. One backend closes the git gap too

Yes. The same prefix is what makes the original's git real: git is a core
package, its helpers are re-rooted by the environment map, its embedded
shell path is patched at extraction, and the NG29-shaped provisioning
(token files, hosts.yml, gitconfig) writes into the prefix's home. Our
ledger says the same thing from the other side: KG22's remainder records
that no git binary survives our sandbox yet (the NG28/NG29 finding), so our
ten git tools answer not-available and our package tools answer
environment-not-ready. One provisioning build feeds both families: the git
tools in core/30-tools-git and the package seam in core/31-tools-shell plug
into the same manager, and the workspace Bash tool inherits the same
process environment. There is no second backend to build later.

## 5. Dispositions: the rest of David's screenshots

First batch:

a. **Live file-write card** ("File name arriving...", "Writing line 89", a
   running +N count, the diff rendering as it is written). The original
   builds this from the streaming tool call itself: `LiveCode.kt` parses
   the still-incomplete tool-call JSON (write_file, edit_file, multi_edit,
   apply_patch) and renders a draft diff before the call completes, then
   reconciles with measured counts afterward. **Ours: gap.** Our Write and
   Edit cards render from the finished call. Our agent loop does stream
   argument deltas, so the raw material exists; the card is shell work on
   top of it. Real, worth building, not on the environment's critical path.

b. **Cache line under a finished run** ("Cache hit · 99.83% last
   completed"). The original keeps per-request usage rows (input tokens,
   cached tokens, cache-write tokens) and renders a turn footer from them.
   **Ours: the numbers are half there and the surface is not.** Our
   provider layer prices cache reads (core/16-cloud-brain catalog and
   prices, the cache-read multiplier in settings), but per-request
   cached-token counts are not carried into the thread, there is no
   per-run cache line, and the usage and stats screen is itself an open
   ledger item (KG44). Disposition: David called this surface out by
   name in his third batch (item 8 below), so it is cut as its own
   release, Release E, not folded into the presentation bundle.

Second batch:

1. **Approval as a heads-up notification.** The original's foreground
   service watches pending prompts and posts an answerable notification
   ("Approval needed", session title plus headline, BigText detail) with
   Deny / Approve / Always allow actions wired to a broadcast receiver;
   environment installs get their own kind with Skip / Install, and
   questions get option buttons plus a reply field. **Ours: gap.** Our
   notifications carry downloads and service state; approvals wait inside
   the app (in-thread cards, and Drafts for prepared outward actions).
   Disposition: the package ask should ride this road too once it exists,
   because an install prompt that only exists inside the app stalls a run
   the user has walked away from, which is precisely the run shape David
   uses. Build it as a general pending-approval notification, not a
   package-only one, in the approval release below.

2. **Speed pill and segmented step bar.** The original shows a per-turn
   speed pill (tokens per second, from its TurnSpeed record: 169, 286, 401
   tk/s in the shots) and a Work summary bar of one segment per step,
   colored by outcome with the failed step's segment in a different color,
   plus a steps count chip (2/2, 11/11). **Ours: partial.** Our run summary
   (the compact line plus expanded step list from PR #120/#121) shows
   duration and token counts ("Worked for 45s", "~15 tokens") but no
   tokens-per-second figure, no segment bar, and no steps chip. The
   underlying step records exist; this is rendering. Bundled in the
   presentation release.

3. **Cache pill expansion.** In the original the pill opens a card:
   overall percent, "224262 of 234762 input tokens served from cache", the
   last completed request's percent, an estimated cost line, and one bar
   per request showing its cached share. **Ours: same disposition as 5b,
   and cut with it in Release E.** The expansion is a view over the same
   per-request usage rows; build the rows once and both the pill and the
   card follow.

4. **Conversation opening awareness.** The original greeted David with the
   open workspace named ("I see you've got the alphaflux-console workspace
   open"). That is model behavior driven by its live environment section:
   the run prompt names the selected workspace and its access before the
   first turn. **Ours: the model-side half exists.** Our preflight
   (0.36.2) states state the harness already knows before a run starts, and
   our home header shows the workspace selector, but nothing guarantees
   the open workspace is named in the first-turn context the model sees,
   and there is no visible opening acknowledgment. Disposition: verify and
   close inside the environment work, not a separate release: the
   environment's process context and the preflight block are being touched
   anyway, and the workspace name belongs in both.

5. **Tip card.** The original shows dismissible, throttled tip cards in
   the thread (RunTipCard; the shot's tip is "Put project rules in
   AGENTS.md and the agent follows them on every run"). **Ours: no
   equivalent.** Quick disposition: small, pleasant, not load-bearing.
   Candidate filler for the presentation release if it lands light;
   otherwise it waits. It does not get its own release.

6. **Self-healing belongs in the proof, not just the plan.** The original's
   first pandoc run failed honestly ("'typst' not found", exit 47, full
   command and stderr in a red failure box), and the model then installed
   typst through the same package road and retried. Nothing special was
   built for that moment: it is what a working environment plus a plain
   failure surface produces. Our failure text already names causes in
   plain words (0.36.62's line of work); the missing half is the
   environment. The final proof below therefore includes a missing-tool
   moment on purpose.

7. **Where the original is NOT ahead.** Its finished run still shows
   "Verification · Checks not run": the original has no built-in run
   checks. Alpha83 closed that in 0.36.125/126 (seventeen packs, 136
   rules, wired into Code runs). Recorded so the plan does not spend a
   release chasing the original on a surface where we already lead.

Third batch (David, 2026-12-30 23:52 EST, his words: "Ok also that cache
hit. And it shows how many tokens for thinking etc shows if something
failed"):

8. **The cache hit surface, called out by name.** A per-reply pill
   ("Cache hit · 92.32%", "Cache missed" on a miss, "last completed"
   while a run is live) that expands into the detail card of item 3
   above. David named this one himself, so it is not polish: **it gets
   its own release in the cut (Release E below)**, separate from the
   presentation bundle. The dependency is data, not rendering: per-request
   usage rows carrying input, cached, and cache-write token counts,
   recorded where the provider reports them and honestly unavailable
   where it does not.

9. **Thinking token counts.** Every Thoughts row in the original carries
   its own time and token count inline ("0s · ~75 tokens", "2s · 587
   tokens"), per thinking step. **Ours: the shape exists, the numbers are
   weaker.** Our ThoughtsRow (runui/ThoughtsRow.java) renders exactly
   that meta line, seconds and tokens, but RunRender builds it once per
   run record and the token count is estimated from the report text
   (characters divided by four) and flagged estimated, where the
   original's counts are the provider's per-step figures. Disposition:
   carry real per-step reasoning counts from provider usage into the run
   record and render the row per step; the row itself needs no redesign.
   Rides in Release D.

10. **Failure visibility in place.** In the original a failed step is
    marked where it sits: a search row reads "Searched 1... Failed", a
    shell row reads "Command failed", the Work summary carries "1 failed"
    with the failed step's segment colored differently, and the failure
    box shows exit code, stderr, and duration. **Ours: partial.** Our
    plain-cause wording in replies is covered (the 0.36.62 family: a
    failed generation names its cause in the thread, never a bare
    marker), and our tool card carries a proof chip that reads "error"
    on the card where the call sits. What we do not have: a failed mark
    in the step's own title line, a failure count on the Work summary,
    and a structured failure box (exit, stderr, duration) at the step.
    Disposition: the summary count lands with the segment bar in Release
    D; the in-place title mark and the failure box land in the same
    release, fed by the exit and duration data the run record already
    holds for shell calls.

11. **Expanded tool cards: full call, raw result, duration, guidance.**
    The original's expanded card shows the complete tool call as JSON
    (name and arguments) and the raw result under it, each stamped with
    its duration ("[took 0.2s]", "[took 2.0s]"), and a failed result
    carries a plain cause plus guidance ("Regex execution timed out
    after 2s (pathological backtracking). Simplify the pattern or narrow
    the search."). **Ours: mostly present, two pieces missing.** Our
    tool card shows the telling input and a three-line result cut, and
    its tap opens the record sheet (ToolRecordSheet), which already
    renders the full arguments as pretty JSON and the full result under
    "Result", with the proof line. Missing: a per-step duration stamp
    (no duration is shown on the card or the sheet today), and failure
    guidance as a habit: our tool errors name the cause (and KG16 feeds
    structured errors back to the model), but cause-plus-next-step
    guidance in the user's failure view is not a rule. Disposition:
    duration stamps and guidance wording land in Release D; no new
    surface is needed.

## 6. The cut

Five releases, in this order. Numbers assume 0.36.132 (the output budget
setting) lands first; shift by one if it has not.
Correction (2026-12-31): 0.36.133 was taken by the second output-budget raise (matching the original's 32768), so this series runs 0.36.134 to 0.36.138 and the per-release numbers below shift by one.
Correction (2026-12-31): 0.36.134 was taken by the static frame release (the one shell, modules in sockets), so this series now runs 0.36.135 to 0.36.139 and the per-release numbers below shift by one again.
Correction (2026-12-31): 0.36.135 was taken by the rooms-remember release (each room restores its own conversation on return), so this series now runs 0.36.136 to 0.36.140 and the per-release numbers below shift by one again.
Correction (2026-12-31): 0.36.136 was taken by the two-screens-again release (Assistant and Code as separate screens, reversing 0.36.131), so this series now runs 0.36.137 to 0.36.141 and the per-release numbers below shift by one again.
Correction (2026-12-31): 0.36.137 was taken by the Pros and Crews visual rebuild (the two screens remade in the home screens' list language), so this series now runs 0.36.138 to 0.36.142 and the per-release numbers below shift by one again.
Correction (2026-12-31): 0.36.138 was taken by the crew mention rules and the Orchestrator release, so this series now runs 0.36.139 to 0.36.143 and the per-release numbers below shift by one again.
Correction (2026-12-31): 0.36.139 was taken by the content box family release (every kind of content in its own box in chat), so this series now runs 0.36.140 to 0.36.144 and the per-release numbers below shift by one again.
Correction (2026-12-31): part A landed at 0.36.140 as planned, but 0.36.141 was taken by the site box hotfix (a page with no renderable body showed as a white rectangle on every surface), so parts B to E now run 0.36.142 to 0.36.145 and the per-release numbers below shift by one again.

**Release A (0.36.133): the environment core.** New crate in the grid
(core/38-linux-env, name settled in the release) porting the manager's
core: index fetch and parse from the Termux repository (index always from
the official hosts; mirror list and repo base as named settings, never
literals in code), closure resolution, verified .deb download, extraction
with the three repairs (symlink rewrite, shebang rewrite plus wrapper
drops, git shell-path patch), the installed marker plus per-package file
records, broken and empty-payload detection, and the process environment
builder. Provisioning doors: a Settings action and the in-run environment
request (approve installs, the run continues). Core set installs first;
the full set is the install card's payload. pkg_search and pkg_list go
live against the real index and marker in this release (neither needs
execution). env_status reports truth: ready or not, package count, prefix
size on disk. Proof: emulator, fresh install, approve the environment
request from a Code run, search pandoc, list the core set, prefix size
recorded in the DRIFT (the measured size replaces this note's estimate).

**Release B (0.36.134): the execution road.** The app-uid runner: linker
shim execution with the termux-exec preload and the manager's environment
map, wired into the workspace Bash tool and core/30-tools-git's runner, so
git, bash, and coreutils run from the prefix on device. pkg_install plugs
into the core/31-tools-shell seam as the real backend (the template seam
retires), emitting PackageInstallStatus-shaped progress that the run card
renders (phase, current package, completed count and names). Proof:
emulator, `git --version` and a real clone of a local fixture through the
git tools, then pkg_install pandoc behind the approval with the progress
card captured frame by frame.

**Release C (0.36.135): the approval surface.** PackageInstall as a
non-waivable ask class on the ladder with the closure-fed preview card
(warning banner, packages including dependencies, reason, note, Decline /
Allow), plus the general pending-approval heads-up notification with
Deny / Approve / Always allow actions, answering the same pending prompt
the in-app card shows. The shell-tier road (deployed copy through our own
privilege bridge, so scripts execute by shebang directly) lands here if
Release B's proof shows the app-uid tier leaving real work undone;
otherwise it is recorded as a named remainder, not silently dropped.
Proof: emulator, an install approved from the notification with the app
in the background, and a denial that stops the run with the plain reason.

**Release D (0.36.136): the run surface bundle.** The live write card
(streaming draft diff with line counter and +N count), the speed pill
from per-turn token timing, the Work summary segment bar with its steps
chip and its failure count, per-step thinking rows carrying real
provider counts instead of text estimates, in-place failure marks and
the structured failure box (exit, stderr, duration), and per-step
duration stamps plus cause-and-guidance wording on the tool record
sheet. The AGENTS.md tip card rides here only if the release lands
light. Proof: emulator captures of a streamed write, a finished run's
summary bar with a failed step marked, and an expanded tool record with
its duration stamp, set beside the original's screenshots from
2026-12-30.

**Release E (0.36.137): the cache surface.** Its own release, because
David called it out by name. Usage rows gain per-request input, cached,
and cache-write token counts where the provider reports them; providers
that do not report get an honest unavailable, never an invented number.
The thread gains the per-reply pill ("Cache hit · N%", "Cache missed",
"last completed" while live) and its expansion card: overall percent,
cached of input tokens in words, the last completed request's percent,
an estimated cost line, and one cached-share bar per request. This also
feeds the open usage and stats screen item (KG44) its missing data
layer, though the screen itself stays its own ledger item. Proof:
emulator, a multi-request run against a cache-reporting provider door,
captures of the pill on a hit and a miss and of the expanded card,
counts reconciled against the provider's own usage figures in the run
record.

**Final proof of the series** (part of Release E's gate, not a sixth
release): David's exact job, on the emulator, end to end. Ask for a skill
file revision and a PDF of it. The harness searches for pandoc through
pkg_search, asks through the PackageInstall card, installs with live
progress, writes the revision behind the live write card, and produces
the PDF. The run must include the missing-tool moment: the first PDF
attempt is made to fail on a missing backend (typst, as in the original's
run, or the equivalent for the converter path chosen), the failure shows
in plain words with its command and stderr, the model installs the
missing package through the same road, and the retry produces the PDF.
The PDF itself, the captures, and the run record are the deliverables.

## 7. Risks, stated plainly

- **Execution is the hard release, not downloading.** Extraction is
  well-understood; running foreign ELFs under Android's restrictions is
  where the original spent its scar tissue (linker shims, the termux-exec
  preload split, deployed copies, self-heal passes). Release B carries
  the schedule risk, and its proof is deliberately narrow (git and bash
  first) so a slip is visible early.
- **Storage.** The full set is real disk on a phone (low hundreds of MB,
  estimate until Release A measures it). The environment must stay out of
  the APK and download after install, and env_status must report its size
  so the cost is never a surprise.
- **Repository trust.** The index and its checksums come from Termux's
  hosts; mirrors are speed only, checksum-gated. That is the original's
  model and it is sound, but it is a new network dependency for the app
  and the settings must name it.
- **Repair surface.** Broken installs are a when, not an if (killed
  installs, cleaned storage). The marker-plus-file-records design and the
  start-of-app repair pass are not garnish; cutting them to save a
  release re-creates the "marked installed, binary gone" silent failure
  the original already lived through.

## 8. What we should NOT copy

- **Their deployed-copy staging machinery as written.** The idea (a
  directly executable copy for the shell tier) is sound; their
  implementation is welded to their Shizuku manager, its hash staging and
  tarball dance. Our privilege bridge is a different shape. Design ours
  against our bridge in Release C; do not port their deploy code.
- **The hard-coded mirror list.** Twenty URLs as code literals breaks
  David's nothing-hard-coded rule. The list becomes named config with the
  official hosts as the shipped default.
- **Their package-removal protection layer.** The SharedToolStore
  bookkeeping (recorded requirements, cleanup previews, protection
  reasons) is a storage-management product of its own. Version one needs
  the marker, the file records, and honest broken detection. Removal
  previews can come later if storage pressure proves real.
- **Their hook system for approvals.** The Claude Code style
  PermissionRequest hook path is their extensibility story, not ours; our
  ladder and ask classes are the surface.
- **The expressive animation dressing.** The cache pill's springs, squish,
  and cascading bars are Compose Material showcase work. Copy the
  information shape (pill, percent, per-request bars), not the motion
  design; our shell is a different toolkit and David's taste runs plainer.
