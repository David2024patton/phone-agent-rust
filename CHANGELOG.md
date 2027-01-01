# CHANGELOG

## 0.36.150 - 2027-01-01
- The Discover surface. Three tabs in the Gemini
  shape: Discover, Connectors, and Skills, with
  doors on the chat details sheet and the Providers
  screen. The catalog is generated from the app's
  real registries, never typed: connector rows are
  the names the provider sheet actually resolves
  (forge sign-ins, managed providers, the free
  Harness pool as one built-in entry, custom
  endpoints, MCP doors), so a row exists only when
  its plus opens a real connect form, and skills
  come from the one marketplace store door and the
  installed registry, with badges only from the
  store's own pin states. The plus does the real
  connect or install; connected rows open the
  existing management screens; installed state
  reads the same stores those screens read. The
  Connectors and Skills tabs use the Installed (N)
  / All (N) page shape with overflow menus, search
  runs across all three tabs, and the Skills tab
  carries a create door (with the assistant, or
  manually in the skill editor). Real logos where
  assets exist, drawn letter tiles otherwise;
  images are never fetched at runtime. Two fixes
  the emulator proof caught: both Discover screens
  use the app's scroll-root chrome shape (a
  weighted scroll root let the header bar swallow
  the screen), and the Use my server preset carries
  its catalog description. Rebased over 0.36.143
  to 0.36.149 at landing: VERSION was the only
  conflict (141 / 0.36.150); the Discover doors
  stand beside the 0.36.149 settings shape and
  the 0.36.145 and 0.36.146 surfaces are
  untouched.

## 0.36.149 - 2027-01-01
- The settings menu in the Gemini shape. The menu
  renders from the same registry it always did, now
  as grouped rounded cards under muted headings: a
  standalone card at the top, then AI & models,
  Your assistant, Integrations, Look & feel,
  Device & privacy, Data & sync, Help & about, and
  the user's own sections under Your sections.
  Inside a card, each row leads with its drawn icon
  in the plain text color (the colored blob tiles
  are gone from the menu), a plain label, hairline
  separators inset past the icon, and at the right
  a real Switch, a chevron, or the current value in
  muted text. The Auto pulse and Reopen last
  conversation rows carry real Switch widgets; the
  Installation method row is a picker row whose
  subtitle says what it does and whose current
  value shows at the right, and the value stays in
  the settings deep-search index ("automatic" finds
  it), a fix the emulator proof caught. Presentation
  only: no setting's storage, key, default, or
  behavior changed, and sub-pages keep their shape.
  Rebased over 0.36.143 to 0.36.146 at landing:
  0.36.146's PercentBar updater row survives inside
  the new menu unchanged.

## 0.36.146 - 2027-01-01
- Updater percent bars and parallel download. The
  percent now rides on the bar itself wherever a
  true percent exists: the update dialog and the
  Settings Updates row, the model download bar and
  its notification, and the environment install bar
  while packages download. One PercentBar widget
  and one pure ProgressPercent math file serve
  every surface; a surface with no true percent
  stays indeterminate, and verifying and installing
  stay indeterminate with no number, because
  Android reports no install percent. The update
  APK now downloads in parallel ranged parts: a
  1-byte range probe decides the road (a 206 answer
  proceeds in parts; a 200 answer or a probe error
  falls back to the untouched single-stream
  engine), each part resumes from its own length,
  an existing partial file is adopted by splitting,
  the parts join at completion, and the feed
  SHA-256 verification runs exactly as before.
  Part count, part size, minimum part size, and
  the progress poll are named settings
  (update_parallel_*). Measured honestly against
  the live feed: the serving path caps the
  aggregate at about 1.8 MB/s, so parallel parts
  gain only about 9 percent there today; the win
  lands where a network shapes per stream. The
  emulator proof ran four full downloads with the
  parallel road engaged on every run; the Pause
  tap could not be driven on the emulator (the
  shipped 0.36.142 build ignored the identical tap
  identically, an emulator-drive miss) and is owed
  to David's phone, and one pre-existing defect
  (the download service publishing the paused
  sentinel as a failure) is flagged in
  DRIFT-0.36.146.md, untouched.

## 0.36.145 - 2027-01-01
- Linux environment part E, the cache surface
  (the last of the five-release series, A to E).
  Every request a run makes now records a usage
  row on the run record: the input count, how
  much of it the door served from its prompt
  cache, how much it wrote into the cache,
  whether the door reported cache figures at all,
  and the priced cost of each half when the price
  source can price the door. The counts are the
  ones part D captured at the wire and stored in
  its shapes; this release renders them. A
  finished run's reply carries a cache pill on
  its stamp row: "Cache hit · N%" when the door
  reported hits, "Cache missed" when it reported
  a zero, "Cache unavailable" when it reported
  usage without the cache split, wording for the
  last completed request while a run is still
  live, and no pill at all when no usage was
  reported. Tapping the pill opens the card: the
  big percent, how many of the input tokens came
  from cache, a straight meter bar, the cache-hit
  cost line, and one row per request with its own
  bar when the run made more than one request.
  Nothing is estimated or invented: a figure the
  door did not report shows as unavailable, never
  dressed as a zero. The branch was built against
  its own wire capture before part D landed; at
  the rebase, part D's stored shape stood whole
  and the duplicate capture was dropped, with the
  rows re-keyed on part D's presence facts (the
  full comparison is in DRIFT-0.36.145.md). The
  emulator proof ran David's PDF job three times
  against a cache-reporting door and every
  recorded row reconciles with the door's own
  usage table (7 rows, input 149,770, cached
  103,216); the pill reads "Cache hit · 68.92%".

## 0.36.144 - 2027-01-01
- Linux environment part D, the run surface
  (the fourth of the five-release series, A to E).
  Token counts stop being estimates wherever the
  door reports them: every wire parser (chat
  completions, Anthropic, Gemini, Responses) now
  captures the usage split each response carries,
  prompt, completion, and total, plus the cached,
  cache-write, and reasoning counts when the door
  reports them (absent means not reported, never
  zero). The agent loop writes one record per
  step (outcome, thought flag, duration, the
  step's usage, reasoning bytes, and the error on
  failure), and tool events carry measured
  durations. On the surface: Thoughts rows show
  each step's real reasoning count (an estimate
  from reasoning bytes, marked estimated, only
  when the door reports usage without a reasoning
  split; seconds alone when it reports neither);
  the work summary gains the segmented step bar
  with failed steps marked red in place, the steps
  chip, and the failure count; a file being
  written streams on a live write card (path,
  writing line, last lines); a speed pill shows
  the current reply's tokens per second from the
  real counts; a failed call carries a structured
  failure box on its card and on the tool record
  sheet (what failed, the cause in plain words,
  what fixes it), and the sheet gains the call's
  measured duration; Reply details shows the
  door's real context window and real counts when
  the door reported them, and keeps its honest
  estimated wording where it did not (the local
  engine). The cached counts are captured and
  stored in this release; the cache pill and the
  per-request cache rows that render them are
  part E. The emulator proof caught three
  defects in this release's own wiring (a failed
  generate inheriting the previous generate's
  usage, the failure box missing exit-code
  failures, and retried steps inflating the
  failure count); all three are fixed in this
  tree and recorded in DRIFT-0.36.144.md.

## 0.36.143 - 2027-01-01
- Linux environment part C, the approval surface
  (the third of the five-release series, A to E).
  PackageInstall is a new non-waivable ask class:
  a package install asks every time, at every
  approval rung including Full access, exactly as
  the original does, and no settings switch can
  waive it. The ask card is fed by the install
  closure: the packages being installed, the
  dependencies coming with them, the download
  size from the index, and where the files land,
  computed by a preview that downloads and writes
  nothing. The pending-approval notification is
  a general surface now: when a run waits on any
  approval ask (tool asks and plan approvals) and
  the user is not looking at the run, a
  notification carries the ask to them, and
  tapping it lands on the waiting card; the
  switch on the Approvals screen governs the
  notification only, never an ask. Part B's
  hand-offs land with it: the deployed-copy
  bridge execution is driven in the production
  flow (app start, after installs, and from the
  environment screen), including the shell-tier
  auth sync that carries the provisioned
  gitconfig into the deployed copy, and the
  environment marker records the provisioning
  device's architecture, so a wrong-architecture
  prefix reads Broken instead of Ready and is
  re-provisioned by install and repair. The
  emulator proof caught two defects in this
  release's own wiring (the composite registries
  not forwarding the new ask-detail hook, and
  the notification's looking test reading the
  last-stood-in conversation record); both are
  fixed in this tree and recorded in
  DRIFT-0.36.143.md.

## 0.36.142 - 2027-01-01
- Linux environment part B, the execution road
  (the second of the five-release series, A to E).
  Shell tool calls, the git tools, and the
  workspace Bash now run inside the provisioned
  environment: the core builds the invocation
  (the dynamic linker launching the prefix bash,
  the generated shim file as a prelude so plain
  command names resolve to the environment's own
  binaries, the termux-exec LD_PRELOAD, and the
  full environment map), and every runner takes
  that road when the environment is ready and
  keeps the legacy shell when it is not. The
  deployed-copy staging for the shell tier is
  built and tested in the core; driving it from
  the bridge is part C's road. pkg_install is the
  real backend now: it runs the core's resolve,
  download, verify, and extract routine and
  streams the install progress (phase, current
  package, completed list, byte counts) to the
  run card; before the environment exists it
  answers in plain words and raises the install
  request card. One shared process-wide
  environment manager sits behind every seam.
  The NG29 prefix reconciliation lands with it:
  provisioning's files move from files/toolchain
  into the files/linux prefix, and the stale
  auth copies in the old folder are swept after
  a successful provision. One fix the road
  exposed: the environment's architecture is the
  device's own ABI, not the architecture the app
  library was compiled for; on a device running
  the ARM build under translation the old pick
  installed packages the device could not run.
  The PackageInstall approval class and the
  pending-approval notification are part C
  (DRIFT-0.36.142.md).

## 0.36.141 - 2026-12-31
- Site box hotfix (David's report on 0.36.139:
  the training-set-builder page showed as a white
  rectangle in the box, and white again in his
  browser: "It's not showing up"). The stored page
  itself was cut off mid-head by the era's token
  cap: a head whose style element never closes and
  no body at all, which no renderer can show as
  anything but blank. The box now says so: a pure
  check (ContentBoxes.hasRenderableBody) spots a
  page with no renderable body, and its preview
  face shows a plain note, "This page arrived cut
  off, so there is nothing to show. What came
  through is in the Code view," instead of the
  white rectangle. The preview, the browser door,
  and the in-app full view now all render the one
  written cache file through the share provider,
  so a page gets a real origin: DOM storage works
  (a battery page that threw SecurityError on
  localStorage before now reports both storages
  working), and the box shows exactly the bytes
  the browser will get. The cache file's freshness
  check compared byte length to character count,
  which never matches for a page with a non-ASCII
  character in it; the file name now carries the
  UTF-8 byte length and the check compares bytes
  to bytes. Named remainder: a fenced page's
  relative references still cannot reach sibling
  files, because the siblings are never delivered
  with it (DRIFT-0.36.141.md).

## 0.36.140 - 2026-12-31
- Linux environment part A, the environment core
  (the first of the five-release series, A to E,
  cut by the study note of 2026-12-30; David moved
  the series to the front of the queue: "main
  functionality first"). The app now provisions a
  real Termux userspace itself: it downloads the
  Termux repository's Debian index (the index
  always from Termux's own hosts), resolves the
  dependency closure in its own code, downloads the
  individual .deb files SHA-256-verified against
  the index (pool files may come from mirrors
  ranked by a live latency probe; the mirror list
  lives in named config, never as literals in
  code), and extracts them itself into
  filesDir/linux. No proot, no bootstrap archive,
  no second app. The three extraction repairs ride
  along: absolute Termux symlinks rewritten
  relative; Termux shebangs rewritten to the
  deployed prefix, with the Android-bridge wrappers
  (pm, am, cmd) dropped so they stop shadowing
  /system; git's embedded SHELL_PATH string patched
  in the ELF in place. State is a marker file plus
  per-package file records: the marker is never
  trusted alone, and a package whose binaries
  vanished reads as broken, not installed. App
  start self-heals (relinks, re-patches, reinstalls
  packages whose files are gone). Named config
  carries the sets: core is bash, busybox,
  ca-certificates, termux-exec, git; the full set
  adds gh, python, python-pip, nodejs, npm.
  Four doors into the one install routine: the
  first-run Power-ups row, a Settings screen
  (Terminal & environment), the chat details sheet,
  and the in-run EnvironmentRequest card raised when
  a shell command needs the environment. Tools:
  pkg_search and pkg_list answer from the real
  index, env_status reports the real prefix state
  including its true size on disk; pkg_install
  stays behind its existing seam until part B
  wires it to this backend. Two defects found by
  the emulator proof were fixed in this release:
  the CA bundle (the live ca-certificates package
  ships cert.pem only, so the install materializes
  etc/tls/cacert.pem from the package's own bundle
  and records the copy) and the install progress
  line showing the word "null" while resolving.
  Proven on the emulator: the core set installed
  through the first-run door, 55 packages,
  90,170,127 bytes in 4,228 files; deleting bin/git
  read Broken and a relaunch healed it.

## 0.36.139 - 2026-12-31
- The content box family for chat (David's order:
  "I don't like raw code put in the chat. It needs
  to get its own box", and "Pics or diagrams, PDFs,
  spreadsheets, etc everything should have its own
  unique box with features etc"). Nothing lands in
  a conversation as a raw dump now. A fenced block
  becomes the box of its kind: code gets the code
  box (language, copy button, expand arrow, its own
  scroll area, long lines scrolling sideways); an
  HTML page gets the site box (a small live rendered
  preview of the page, a Preview/Code toggle whose
  Code face is the code box, and a preview tap that
  opens the page full size in the browser, with a
  full-screen in-app preview when no browser takes
  it); an SVG gets the diagram box (rendered, tap
  to zoom). Files get their boxes too: a picture
  box (thumbnail, tap for the full view), a PDF box
  (page count and a first-page preview, tap to open
  in the system viewer), a spreadsheet box (the
  first rows as a small table for CSV and TSV), and
  a generic file box (name, kind, size), every file
  box with Open and Share doors. The boxes hook the
  roads that carry content today: replies (streaming
  pieces grow their boxes live in the chat, and an
  unclosed fence renders as a box in progress
  instead of flooding the chat as raw text), user
  attachments (boxes in place of the old chips), and
  files a reply names that are really on disk (a
  reference to nothing stays plain text). Mermaid
  stays in the code box until a renderer ships, and
  binary spreadsheets land in the generic file box;
  both calls are recorded in DRIFT-0.36.139.md.

## 0.36.138 - 2026-12-31
- Crew mention rules and the Orchestrator (David's
  order: "You should have to @ the pro to get them to
  talk. They should do the same thing when talking to
  another AI model. We need a orcastea pro as well
  that can converse with everyone"). In a crew
  conversation a Pro now speaks only when a message
  @mentions it by name: David's message with no
  @mention gets no reply from any regular Pro, a
  message @mentioning one or more Pros gives exactly
  those Pros a turn in mention order, and a Pro's
  reply @mentioning other Pros hands them turns the
  same way, the chain ending when a reply mentions
  nobody new and a self-mention never retriggering.
  The old addressing (bare names counting as
  addresses, unaddressed messages going round the
  whole table) is removed whole. The parse and the
  who-speaks decision live in one pure policy
  (core/29-crews mentions.rs, 14 tests): case
  insensitive, members first then the wider library,
  longest name wins, word boundaries both sides so an
  email is not a mention. The chain is guarded by
  the new named setting crew_mention_chain_max_turns
  (default 20) under the 40-turn exchange cap. An
  @mention of a Pro outside the crew goes through
  the existing pull-in road (crew_pull_in_mode, ask
  by default; David himself is now a valid pull-in
  requester), and on a yes the pulled-in Pro takes
  the turn it was mentioned for; CrewChatActivity
  gains the pending pull-in Approve/Refuse bar the
  settle was waiting for. The Orchestrator joins the
  built-ins beside Aide, Coder, and Researcher
  (global default brain, tool set none, Duplicate
  only): it runs the table, converses with everyone,
  routes by @mentioning, summarizes, and brings
  stuck points back to David; in crews it is exempt
  from the mention gate, so David's post with no
  @mention at all is answered by the Orchestrator
  when one sits in the crew. Every crew turn's lead
  now carries the policy's rules block, and the
  crew composer gains an @ button listing the crew's
  members and inserting @Name at the cursor, plus a
  hint that states the rule. Solo Pro chats are
  unchanged.

## 0.36.137 - 2026-12-31
- Pros and Crews remade in the app's own language
  (David's order: "The UI for crews and pros look
  like AI slop"). Visual and structure only. Gone:
  the three stacked full-width buttons on Pros (New
  Pro, Crews, Propose a new Pro), the full-width New
  Crew button, and the oversized cards each carrying
  two or three big buttons. In their place: a screen
  header with the title and a compact add box (inert
  at the Pro library cap, as the old New Pro button
  was disabled), Propose a new Pro as a quiet door
  row, and one list row per Pro or Crew in the home
  chat-row shape: a drawn mark tile (the Pro's avatar
  glyph, the nodes glyph for a crew), the name with
  the Active badge, the description, and a small meta
  line (brain, tools, strictness for a Pro; members
  and count for a crew), with the strictness note
  under it when what is in force differs from the
  Pro's own rung. Tapping a Pro row starts its chat
  (the old Start button); the overflow carries Make
  active (the old card tap, confirmation unchanged),
  Edit, Duplicate, and Delete. Tapping a crew row
  opens it (the old Open button); its overflow
  carries Edit and Delete. The Pros screen's Crews
  button is gone; Crews is its own bottom bar
  destination, and CrewsActivity stays for other
  callers. New ListRows (the drawn half) and
  ListRowText (the pure words half, pinned by
  ListRowsTest, 22 checks); three new named sizes in
  UiTheme. No storage, editor, pull-in, or action
  behavior changed, and no Rust was touched.

## 0.36.136 - 2026-12-31
- Two different screens again (David's order,
  reversing 0.36.131: "I don't like the transition
  for code and assistant. Lets go back to 2
  different screens", and "When you are on pros and
  click code it goes to a new screen"). Assistant
  and Code are separate home screens, each its own
  destination in the static frame: tapping Code
  from Pros swaps the Code screen into the shell's
  socket in place, never a new window, and neither
  screen is rebuilt on a switch, so each keeps its
  own state. The in-conversation mode flip is
  removed whole: MainActivity.switchConversationMode,
  ModeSwitchPolicy, the BottomNav ModeTapHandler,
  and ChatLog's divider rendering are gone, and a
  conversation's mode is fixed at its creation, the
  way it was before 0.36.131. Mode switch dividers
  stored in existing threads by 0.36.131 stay in
  their files untouched and are now skipped by the
  renderer as well as by both history builders, so
  they reach neither the eye nor a model (the role
  word is recognized in ChatStore). Room memory
  (0.36.135) is unchanged and keeps working on the
  new shape: a section-navigation landing on a room
  is still a room entry, and each room restores its
  own conversation. The Pros and Crews look is
  untouched; its rebuild is a separate job.

## 0.36.135 - 2026-12-31
- The rooms remember their conversation (David's
  order: "The rooms need to remember what chat
  conversation we were currently on. Right now once
  you click out and go back it gives you a fresh
  chat"). The reopen mechanism (0.36.114) only ever
  ran at cold start and remembered one conversation
  globally; a room return inside a live process never
  consulted it, and one record could not serve two
  rooms. Each room now keeps its own remembered
  conversation on the same UiSettings road (written
  by the same open paths, classified by the thread's
  own mode; a mode flip moves the record with the
  thread, a delete clears it), the shell names a
  section-navigation landing on a room a room entry,
  and ReopenLast's room road runs the same core
  reopen decision under the same switch
  (reopen_last_conversation_enabled, no new switch).
  When the remembered conversation's screen is still
  alive and is the one last stood in, it is brought
  forward untouched, so unsent composer text and
  scroll survive the round trip (RoomReturnPolicy,
  pinned by RoomReturnPolicyTest); otherwise the
  conversation opens fresh from the store. Back at a
  destination still lands on the room's home surface
  itself and restores nothing. Named remainder: crew
  conversations stay outside this mechanism, on their
  own surface as before (see DRIFT-0.36.135).

## 0.36.134 - 2026-12-31
- The static frame (David's order: the main app
  static like frames, the bottom bar called from
  one module, content modules pulled into the
  sockets). Before this release every primary
  screen was its own activity building its own
  BottomNav; 0.36.131 had made the bars identical
  in size and place, but identical is not the same
  bar, and every tap rebuilt the window, bar
  included. New AppShell is built once by
  HomeActivity and owns the content socket and the
  one BottomNav instance; Assistant and Code are
  the home destination's two modes, and Pros,
  Crews, and Settings are DestinationModules
  (ProsModule, CrewsModule, SettingsModule: the old
  activities' surfaces extracted whole) that the
  shell pulls into the socket and keeps, so a tap
  swaps only visibility and the bar only moves its
  mark. Module views are built once, so scroll
  positions and in-progress state survive switches.
  Back at a swapped-in destination returns home
  inside the frame (ShellPolicy, pinned by
  ShellPolicyTest). The old activities remain as
  thin wrappers hosting the same modules for direct
  callers. Named remainder: the conversation screen
  stays its own activity this release; its bar taps
  now route into the standing frame (see
  DRIFT-0.36.134).

## 0.36.133 - 2026-12-31
- Raised the per-reply output budget again, to match
  the original AndroidHarness (David's order, after
  the original's number was read in its source: its
  `AppSettings.DEFAULT_MAX_OUTPUT` is 32768, a user
  setting validated in the range 1..1,000,000). The
  `max_tokens` shipped default, named once as
  `DEFAULT_MAX_TOKENS` in pa-config, goes from the
  8192 of 0.36.132 to 32768; every road that read
  the constant follows, and no other budget moves
  (the compaction summary budget, the probe budgets,
  and the thinking ladder are untouched). The store
  load upgrade now covers both old untouched
  defaults: a stored 1024 (pre-0.36.132) and a stored
  8192 (0.36.132's own default, written out by any
  phone that ran it) both load as 32768; any other
  stored value stands exactly as set. The clamp
  check found no validation anywhere that caps
  `max_tokens` below the new default, and no
  upper-bound concept for the setting exists in our
  code today, so none was invented (see
  DRIFT-0.36.133).

## 0.36.132 - 2026-12-30
- Raised the per-reply output budget (David's order:
  replies kept getting cut off). The `max_tokens`
  setting in core/01-config, the one value every chat
  request builder sends as the output budget and the
  local engine generates against, shipped at 1024;
  any substantial answer died mid-stream at that
  wall (proven at the front door: traces finishing
  at exactly 1024 with finish_reason length). The
  shipped default is now 8192, named once as
  `DEFAULT_MAX_TOKENS` in pa-config. All four wires
  carry the setting's value under their own field
  names (chat completions and Anthropic
  `max_tokens`, Responses `max_output_tokens`,
  Gemini `maxOutputTokens`), and the local engine
  reads the same value through `Core.nativeMaxTokens`.
  The one sibling literal, the Anthropic builder's
  no-cap fallback of 1024, now aliases the config
  default instead of carrying its own number. A
  settings file written by an earlier build carries
  the old 1024 written out, so the store upgrades a
  stored 1024 to the new default on load, following
  the existing untouched-default pattern (the
  pre-0.36.8 feed address); any other stored value
  stands as set. Deliberately separate budgets are
  untouched: the compaction summary budget, the
  connection probe budgets, and the thinking
  ladder's reasoning budgets are not answer caps.
  Full diagnosis in docs/DRIFT-0.36.132.md.

## 0.36.131 - 2026-12-30
- Seamless mode switching (David's decision: keep
  the Assistant / Code split, make switching
  seamless). Inside an open conversation, the
  bottom bar's Assistant and Code stops now switch
  that conversation's own mode in place, one tap,
  instead of navigating away to the home surface.
  The thread, the scroll position, and any unsent
  composer text stand exactly as they were; the new
  mode governs from the next turn onward, and a
  plain divider line in the thread ("Switched to
  Code mode" / "Switched to Assistant mode") marks
  where the hat changed. The per-thread mode record
  is the existing RunStore code thread flag, now
  writable both ways through setCodeThread; the
  divider is a stored message with its own role,
  rendered as a line and never sent to a model as
  a turn. The switch grants nothing by itself: the
  approvals ladder still governs every Code turn,
  and Assistant turns run the plain chat path with
  no workspace tools. A switch while a reply or a
  run is in flight is refused with a plain status
  line, so a settling turn is never reclassified
  mid-flight. Decisions live in the pure
  ModeSwitchPolicy, pinned by the standalone
  ModeSwitchPolicyTest suite. Full diagnosis and
  shape in docs/DRIFT-0.36.131.md.
- One bottom bar, never moving (David's scope
  addition, 2026-12-30 21:31 EST). The conversation
  screen was the one surface that built the shared
  bar inside its padded content column, so its bar
  rendered inset and floated at different bounds
  from the bar on home, Pros, Crews, and Settings,
  and moving between surfaces visibly swapped the
  bar. MainActivity now uses the shared shell shape
  every other host uses (unpadded shell, content at
  weight 1, the one BottomNav last), so the bar's
  bounds, height, order, icons, and labels are
  identical on all five surfaces, and a tap changes
  only the content above the bar and its active
  mark. The contract is written into BottomNav's
  header so a future host cannot drift again.

## 0.36.130 - 2026-12-30
- The bottom navigation bar, reshaped (David's
  order): the Chats stop is gone, and a Crews stop
  stands immediately left of Settings, right after
  Pros. The bar now reads Assistant, Code, Pros,
  Crews, Settings. Crews opens the existing crews
  list (the Phase 22 surface previously reached only
  from the Pros screen), and the crews list now
  carries the bar as well. The order and the tap
  decisions live in the pure BottomNavPolicy, pinned
  by the standalone BottomNavPolicyTest suite.
- Defect fixed, the dead Assistant and Code stops:
  on the home surface a mode switch rebuilt only the
  (closed) drawer's contents and the bar's highlight,
  never the visible surface itself, so the two stops
  changed nothing on screen. setMode now rebuilds
  the surface, and the bar's opening mark is derived
  from the surface's mode instead of defaulting to
  the removed Chats section. Full diagnosis in
  docs/DRIFT-0.36.130.md.

## 0.36.129 - 2026-12-29
- A watchdog on the splash gate (David's order): the
  privilege bridge's launch raise, which the cold-start
  splash has waited on since 0.36.128, now runs under a
  watchdog with the named bound
  opening_gate_watchdog_ms (shipped at 600 s, derived
  from the raise's own step bounds so a healthy raise
  always lands first). If the bound passes, the raise
  is recorded as watchdog_timeout, its thread is
  interrupted, any child process the app holds is
  destroyed, and the gate releases so the app enters.
  A thread still stuck after that is inside a native
  call in the app process, so the app restarts its own
  process once per boot (named switch
  opening_gate_restart_enabled, on); a second hang in
  the same boot fails the gate open for the rest of
  the boot instead of restarting again. A whole-phone
  reboot is not an app's to force and is not claimed:
  the full ladder and the platform limit are in
  docs/DRIFT-0.36.129.md, pinned by the standalone
  OpeningWatchdogTest suite.

## 0.36.128 - 2026-12-29
- Loading behind the splash (David's order): the
  cold-start splash now dismisses at the later of the
  animated emblem finishing its pass and startup loading
  reporting ready. The step that gates is the privilege
  bridge's launch raise, the one async startup step that
  used to land after the home screen appeared; its
  landed signal is a latch in
  Alpha83PrivilegeAutoStart that every raise exit,
  success or failure, lands exactly once. A raise that
  lands down still counts as ready: the failure surfaces
  inside the app as before. The decision is the pure
  OpeningGate state machine, pinned by a standalone JVM
  suite. The full startup inventory, and which steps do
  not gate and why, is in docs/DRIFT-0.36.128.md.
- The splash emblem doubles: the new named setting
  opening_emblem_scale_percent ships at 240, twice the
  120 percent the splash shipped at in 0.36.39, read by
  OpeningActivity through
  Core.nativeMultimodalConfigJson with the shipped
  default as its fallback. Fit-to-screen still applies
  on smaller screens.

## 0.36.127 - 2026-12-29
- The privilege bridge no longer interrupts a launch
  before setup exists (David's phone test and his
  correction, 2026-12-29: "No I don't want a user to
  have to tap anything"). The launch failure popup is
  gated by the new PrivilegeNoticePolicy, mirroring
  LaunchCheck::launch_notice_warranted in the core:
  NEVER_STARTED (no pairing has ever existed on the
  phone) shows no popup at launch, while NO_BINDER on
  an install that has started before, BINDER_DEAD,
  APP_LEVEL_ONLY, and PERMISSION_DENIED keep the
  plain failure box.
- The raise is attempted automatically whenever the
  bridge is needed, with no tap anywhere: a new
  PrivilegeBootReceiver attempts it at boot from the
  saved pairing, PrivilegedControl's readiness check
  fires it when a hands action finds the bridge down,
  and retries ride a backoff (30 s base, doubling,
  5 min cap) instead of a button.
- On the bridge screen, a successful pairing now
  chains straight into the wireless start on its own
  (no second tap to begin), and a button deep-links
  to the Developer options settings page, the deepest
  page Android lets an app open.
- The full adb-auto-enable take (David's order the
  same evening: "take everything from it and put it
  into our app"; the disposition list for every one
  of its features is in docs/DRIFT-0.36.127.md).
  After the first successful start, Alpha83 grants
  itself WRITE_SECURE_SETTINGS through its own
  bridge; with that permission held, the boot raise
  turns wireless debugging back on by itself, then
  discovers the port (fixed port when its setting is
  on, then mDNS, then a bounded socket sweep) and
  raises the server. Without the permission and with
  debugging off, the raise stops at once with the
  state reported, and if Android turns our enable
  back off the raise waits for the next trigger
  instead of looping. Recovery also rides a network
  change watch and a slow recheck alarm, both running
  the same gated decision. On TCL builds the boot
  policy protection and the AUTO_START app-op are
  applied after each start. The fixed-port switch
  ships as named settings, default off (the recorded
  call: discovery already raises with zero taps, and
  a persistent fixed ADB port widens the phone's
  network surface). Their web interface is not stood
  up; its jobs live on the bridge screen instead:
  status with the secure-settings and last-raise
  lines, a grant retry button, the ADB port card,
  and a forget-pairing control. The ESPHome subsystem
  is the one piece not taken, named in the DRIFT with
  its reason.
## 0.36.126 - 2026-12-29
- The built-in run checks gain eight packs, 76 new rules,
  one per language David named after 0.36.125: HTML (9),
  PHP (13), C (8), Java (12), C++ (10), C# (11), SQL (7),
  and React (6, JSX and TSX idioms riding alongside the
  JavaScript and TypeScript packs). The registry now
  carries seventeen packs and 136 rules. Each pack is
  modeled on the standard checker for its language (the
  Super-Linter picks: HTMLHint, PHP CodeSniffer,
  checkstyle, sqlfluff, cpplint and flawfinder, the .NET
  analyzers, ESLint with the React plugins); PACKS.md
  records the mapping and what stayed left out.
- The new packs are pattern based (plus the html_dom
  primitive for three HTML rules). The Critic Workbench
  engine pins tree-sitter grammars only for the five
  languages 0.36.125 already covers, so no grammar was
  added and the native library grows by zero bytes from
  grammars. PACKS.md records which languages are pattern
  only and which expected checks the engine's primitives
  cannot express honestly; those are listed, not faked.
- No plumbing changes: the packs flow through the
  existing checks settings and the Checks screen, each
  individually toggleable like the packs before them.

## 0.36.125 - 2026-12-28
- The built-in run checks (Phase 16, deterministic layer):
  a rule engine ported from the Critic Workbench now runs
  inside the harness at zero model tokens. New crate
  core/37-run-checks (pa-run-checks) carries the engine,
  its eight primitives, and nine toggleable check packs
  (60 rules: the workbench seed rules converted into
  hygiene, CI, web, and headers packs, plus new pattern
  packs for Rust, Go, Python, JavaScript, and TypeScript).
- When a Code run finishes, the checks run over the files
  the run changed and the result becomes the run's real
  verification text on the summary line, replacing the
  model-supplied string for those runs. The full report
  rides the run record; tapping the verification text
  opens the new Checks screen with the findings (rule,
  severity, file, evidence line) and the check settings.
- New named settings: checks_enabled (on), checks_auto_run
  (on), checks_fail_severity ("high"), and
  checks_disabled_packs (["headers"]). Switches off return
  the old behavior exactly ("Checks not run", no checks
  field on the record). No server, no panel, no network:
  the workbench's critic panel is not wired in.

## 0.36.124 follow-up - 2026-12-28
- Removed the unused KG13 global proxy surface (crate,
  JNI, activity, settings keys). The KG9 per-provider proxy
  and ProviderControlsActivity remain the one proxy path.

## 0.36.124 (rollup) - 2026-12-28
- Front-door docs fix (README, TODO, DECISIONS). This build
  also rolls up releases 0.36.71 to 0.36.122 onto main in one
  integration merge. Every activity is now portrait locked,
  and a local reply stamp keeps its quant while the top bar
  pill stays the clean name plus Local or API.

## 0.36.122 (build 165) - 2026-12-27
- Home header model entry resolution fix (the 0.36.115
  follow-up): the home pill now resolves its entry through
  ModelScope, the one road the chat header's restore path
  uses, so an active remote selection names the home pill
  with the remote model's name and the API word instead of
  falling back to a local model with the Local word.
- The home fallback stands when nothing is selected: the
  first downloaded local model, as before.
- Picking a model in the home picker now writes the stored
  shape the resolver reads, mirroring the chat screen's
  pick: a remote pick leaves the ProviderStore active pair
  the picker sheet stored and writes no empty model_file;
  a local pick clears the active provider and saves the
  local selection.
- Resolution and picks are counted on the Beacon pulse by
  event name only and written to the diag channel in plain
  words. The pill label rule, the picker card, and
  per-reply stamps are untouched. This release closes no
  parity ledger item.

## 0.36.121 (build 164) - 2026-12-27
- Phase 14 connection release (the Antigravity
  release): QR pairing, the Devices sheet, the
  "start a run" framing, and the secure always-open
  line shape, in the new module core/30-device-link.
- QR pairing: the computer side shows a pairing code
  while its own named Remote Control setting is on;
  a payload that does not affirmatively carry that
  setting on is refused with plain words, proven by
  test. Pairing material is credential material: the
  token prints nowhere, is stored nowhere in the
  registry, and rides no diagnostic line or pulse.
- The Devices sheet: All devices / Remote filter
  rows, search, device rows carrying their real
  connection state from the registry, the honest
  "No devices connected" empty state, and one
  Connect a Computer row. Labels and words are named
  settings (device_link_*).
- The line: websocket frame kinds (hello, handoff,
  result, ping, pong, bye) and the reconnect state
  machine. A drop marks the device unreachable and
  fails any in-flight handoff with its reason;
  reconnect pacing is named settings and stops at
  the named attempt cap. No hang, no silent retry
  loop.
- Start a run: a run against a paired computer is
  framed in the run record (device, placement marker
  server, the frame label) only through the placement
  gate seam and only while the device reads
  connected; the frame carries the approvals rung it
  was given unchanged.
- Honest gaps are in docs/DRIFT-0.36.121.md: the
  computer-side counterpart is that side's own
  module, no live websocket transport ships in this
  release, and the seams to 0.36.117 to 0.36.120 are
  pre-gate verification items. The Phase 14 phase
  gate (plan steps 5 and 6, the real tailnet round
  trip and failure proof) is the obligation of this
  release's final landing, stated exactly in the
  DRIFT.
- This release closes no parity ledger item; the
  ledger carries no Phase 14 row.

## 0.36.120 (build 163) - 2026-12-27
- Phase 14 step 4, placement settings: the one placement
  gate for offloading work to the user's own home
  computer, in core/16-cloud-brain (placement module),
  enforced against request metadata only (data class
  names, estimated sizes, the Pro id, and the user's
  manual choice for the job), never payload contents.
  The request type the gate reads carries no payload
  field at all, so a placement decision cannot read
  message text, file contents, or tool inputs by
  construction.
- The never-offload list (the named setting
  never_offload_classes from Phase 1) is enforced first:
  a job carrying a listed class is refused over the
  master switch, the Pro rule, the size rules, and the
  manual choice alike.
- New named settings in core/01-config, all conservative
  by default: offload_enabled (master switch, off),
  offload_allowed_pro_ids (empty: no Pro may offload),
  offload_allow_no_pro_jobs (off: a job with no Pro
  context falls back to the global deny posture),
  offload_min_estimated_tokens (4096) and
  offload_min_estimated_bytes (65536) as the size floor
  (either measure reaching its floor qualifies), and
  offload_max_estimated_bytes (0: no ceiling).
- The gate is exposed through the PlacementGate seam for
  the handoff rule (0.36.118) to consult at its
  pre-gate; nothing calls it yet, so this release changes
  no existing behavior. Diagnostics and the Beacon pulse
  (placement_decided) carry reason names, class names,
  and sizes only.

## 0.36.119 (build 162, placeholder code) - 2026-12-27
- Phase 14 step 3: the return path. Results and artifacts
  produced by a run executing on the user's own computer
  come back to the phone chat that started the job, and
  server turns are marked in diagnostics. Everything
  stays on the user's own machines; no vendor cloud in
  the middle.
- The return package is a new named, versioned structure
  in the new crate core/30-server-return
  (pa-server-return), the companion to step 2's handoff
  context package: run id, originating thread id, the
  server placement marker, the producing model's name,
  the reply text, the run's tool outcomes, and artifact
  references (name, size, SHA-256, and the bytes only
  under the named inline cap). Fixture tests prove the
  round trip field for field.
- Verification refuses a package whole, never truncated:
  unknown version, wrong placement, any cap passed, or
  an inline artifact whose bytes fail their size or hash
  check. Every limit is a named setting in 01-config
  (server_return_enabled, server_return_max_package_bytes,
  server_return_max_inline_artifact_bytes,
  server_return_max_artifacts, server_return_max_reply_chars,
  server_return_show_placement).
- Settlement lands the returned turn in the ORIGINATING
  thread through the same thread store path local turns
  use (app-core return_jni over crate::threads), stamped
  with the producing model and, while the placement
  setting shows it, the server placement mark. A return
  for a thread that no longer exists settles as a
  recorded outcome, appended nowhere. A failed or
  partial return settles with the reason in plain words
  in the thread, and settlement is idempotent per run: a
  re-delivered package is recognized and never appended
  twice, proven by tests at the crate and store levels.
- Diagnostics and the Beacon event (server_return_settled)
  carry the placement marker with counts, sizes, and
  reason names only, never content.
- What this release does not do: no live transport
  carries a package yet (the handoff of step 2,
  0.36.118, and the connection release 0.36.121 own the
  road), and the live round trip on the real tailnet is
  the Phase 14 phase gate at the final Phase 14 landing.

## 0.36.118 (build 161) - 2026-12-27
- Phase 14 step 2: the handoff rule. New module
  core/29-handoff decides, as one pure function over the
  run state, whether work moves from the phone to the
  user's own server, and it may only be considered at a
  tool-result boundary: never mid-tool, never
  mid-generation. The context package that moves is a
  named, versioned structure built from the phone's saved
  state only (stored messages and the run record), never
  from unsaved in-flight buffers.
- Approvals stay on the phone while the server works:
  the approval relay routes each server-side ask back to
  the phone through the same approvals ladder (rungs 0
  to 3, the BLOCKED floor of 23 packages refused at every
  rung, no override), blocks the step until the phone
  answers, and never decides an ask on the computer side
  or by timer.
- The never-offload principle binds now: the decision
  refuses jobs whose metadata carries a never-offload
  class, a BLOCKED floor package, or a package over the
  named size caps, judged from classes, packages, counts,
  and sizes only, never payload contents. Placement
  settings proper are step 4 (0.36.120) and arrive
  through the placement seam this release defines.
- No server is not a failure: with no server provider
  configured, or a refusal from it, the run simply
  continues on the phone. New named settings in
  core/01-config: handoff_enabled,
  handoff_context_max_bytes, handoff_context_max_messages,
  handoff_min_tool_results. Diagnostics and telemetry
  carry event names, counts, sizes, and reason names
  only.

## 0.36.117 (build 160, placeholder code) - 2026-12-27
- Phase 14 step 1: the server provider shape. A new "Use
  my server" provider joins the provider catalog: the
  user's home computer presenting itself to the harness
  as an OpenAI-style API door, so the heavy models on the
  user's own machine can think for the phone and
  everything stays on the user's own machines.
- The provider is shaped from named settings, never from
  shipped addresses: server_provider_enabled,
  server_provider_label, server_provider_base_url (the
  public https door), server_provider_alt_base_url (the
  tailnet door), server_provider_key_policy,
  server_provider_default_model, and
  server_provider_default_window in 01-config. Both doors
  start empty; the user names their own machine. Each
  door passes the same base URL rule as every provider
  door, and a refused door is dropped with a plain-words
  diag line, never handed on.
- The server shelf sizes the models a home door is known
  to serve (the reference seat, AlphaSi, at its real
  131,072 token window) and feeds the one catalog
  surface: catalog lookup falls back to the shelf for the
  server provider, and catalog search lists the shelf
  beside every other provider's models. No price is ever
  quoted for the user's own machine.
- What this release does not do: no handoff rule (step 2,
  0.36.118), no return path marking (step 3, 0.36.119),
  no placement settings (step 4, 0.36.120), and no QR
  pairing or Devices sheet (0.36.121). The phase gate
  (steps 5 and 6, the real tailnet round trip and the
  killed-server fallback) runs at the final Phase 14
  landing.
## 0.36.116 (build 159) - 2026-12-27
- Bottom navigation bar (David feature). A bottom nav
  bar now sits under the chat carrying the app's primary
  sections: Chats, Assistant, Code, Pros, and Settings,
  with the active section marked. It is one shared
  module (BottomNav) attached by the home surface, the
  thread screen, the Pros screen, and the Settings
  screen; it takes its own space at the bottom of each
  layout, above the system navigation, and never covers
  the composer. Every section leads to the app's real
  surface for it: Chats is the home conversation list,
  Assistant and Code are the home surface in that mode,
  Pros is the Pros screen, and Settings is the Settings
  screen. Section switches never finish the screen left
  behind, so unsent composer text and in-flight chat
  state survive a switch away and back. Icons are the
  app's existing drawn set; the top bar and its model
  pill are untouched.

## 0.36.115 (build 158) - 2026-12-27
- The header model pill now shows the clean model name
  plus where the model runs, and nothing else:
  "Qwen3.5-Local" for an on-device model, "Qwen3.5-API"
  for a remote one (David's format, 2026-12-27). The
  quant and the size no longer appear on the pill, on
  either the chat header or the home header; both render
  the one shared rule in ModelEntry.pillLabel, which cuts
  the trailing quant and size segments from the model's
  display name. The size, quant, and full detail still
  show on the model's card in the picker the pill opens;
  the picker card is unchanged, and per-reply model
  stamps are unchanged.

## 0.36.114 (build 157) - 2026-12-27
- Reopen the last conversation. The app now remembers
  the conversation you were last in and, on a cold
  start, opens back onto that conversation instead of
  the home list. A new named setting,
  reopen_last_conversation_enabled, turns this off and
  on; it is ON by default and lives as a switch row,
  "Reopen last conversation", in Settings under Your
  assistant. With the switch off, the app starts on the
  home list exactly as before. If the remembered
  conversation no longer exists, the app falls back to
  the home list with no error. The remembered id rides
  the existing UiSettings prefs road (written whenever
  a conversation is opened, and now also when a chat
  screen pauses with its thread in front of you); the
  start decision itself is made once in the core, with
  diagnostics and telemetry carrying the reason name
  only, never a thread id, title, or content. This is
  a David feature, not a parity ledger item; no ledger
  row flips.

## 0.36.113 (build 156) - 2026-12-27
- Rotation lock (David's phone-test fix, 2026-12-27):
  the app no longer rotates. Every one of the 38
  activities declared in the manifest now carries
  android:screenOrientation="portrait", so no screen
  can turn sideways. This also fixes the download box
  vanishing when the phone was turned sideways in the
  middle of a download: with no rotation there is no
  sideways turn to lose it. No other manifest behavior
  changed. Full activity inventory in DRIFT-0.36.113.

## 0.36.112 (build 155) - 2026-12-27
- Background update download: the self-update download
  now runs in its own foreground service
  (UpdateDownloadService), so it keeps running when you
  switch to another app. The service shows the progress
  notification Android requires, with live byte counts
  from the same download engine, and holds a wake lock
  for the transfer. The download itself is unchanged:
  the same resumable part file, the same byte count and
  SHA-256 verification before anything is called ready.
  When you come back to the app, the update card shows
  the download at its real progress, or ready when it
  finished while you were away. This closes the 0.36.11
  remainder, where a download only survived as a paused
  record after the app was backgrounded. New named
  settings (update_download_*) cover the service
  switch, its notification channel and id, the progress
  cadence, and the wake lock bound; the state hand-off
  seam lives in core/29-update-download with host tests.

## 0.36.111 (build 154 placeholder) - 2026-12-27
- Updater state honesty, David's phone fix: a fresh
  update download now shows the downloading shape from
  its first frame. Before, the card first showed a
  Resume state and then flipped to downloading, because
  "paused" was guessed from a downloading record with
  nothing running at that instant, and a fresh start
  passes through exactly that instant before its worker
  claims the download.
- Paused is now an explicit updater phase, in the Rust
  state machine in core/03-downloader (update_state)
  and in the persisted Java record (PHASE_PAUSED). It
  is entered only by a real user pause: the running
  download's card gains a Pause action that stops the
  native download at the next buffer boundary through
  the new pausable engine seam, part file preserved.
  The Resume label and action appear only in that
  phase, and resuming returns to downloading through
  the same check() road, Range-resuming the part file.
- A downloading record with nothing running and no
  pause on record (the process died mid download) now
  reads as stopped, with a Continue download action,
  on the card and on the Settings Updates row. It is
  never called paused and never shows Resume. This
  also retires the 0.36.21 remainder wording ("Download
  paused at 0 of 0 MB") for states nobody paused.
- Byte count and checksum verification are unchanged.
  State transitions emit diagnostics event names and
  counts only (update_state_fresh_start,
  update_state_pause, update_state_resume). Seam tests
  cover the transitions: a fresh start never yields a
  Resume state, a pause yields Resume, a resume returns
  to downloading, and the pausable engine ends a paused
  download with its part file preserved.
- Defect fix, not a parity ledger item: no
  PARITY-LEDGER row moves. Record: DRIFT-0.36.111.

## 0.36.110 (build 153) - 2026-12-27
- Records only: parity item KG39 (GitHub writes)
  moves from OPEN to PHONE-PROOF. The write path
  itself shipped in 0.19.0 and is unchanged here:
  prepare, push, and open a pull request, plus issue
  comments, all off by default behind the "GitHub
  write tools" toggle on the Approvals screen, every
  write behind its own approval at the rung in force,
  proven end to end against fixtures. What remains is
  the first live write, which is David's on his
  phone: DRIFT-0.36.110.md carries the exact steps,
  what each step should show, and what result closes
  the row. No code, settings, or surface changed in
  this release.

## 0.36.109 (build 152 placeholder) - 2026-12-27
- KG37 Forgejo OAuth, built to the decision point: the
  baked-in Codeberg default instance is removed, so
  forgejo_instance_url ships empty and the Forgejo
  screen asks for the address of your own instance
  before either door can run. A new oauth_setup module
  checks the setup (missing instance, invalid instance,
  missing client ID, or ready) and carries the steps
  for registering an OAuth application on your own
  instance; the exchange, refresh, and health wires run
  the same check before any call. The one open decision,
  public client with PKCE or confidential client with a
  secret, is stated exactly in DRIFT-0.36.109; KG37
  stays open on that decision and the phone proof.
## 0.36.108 (build 151 placeholder) - 2026-12-27
- Records only, no code change: parity ledger KG43
  (version-bound partial downloads) is closed by
  reading, in DRIFT-0.36.108. The original's updater
  never resumes a partial download, so it never had
  the mixing hole that shipped a corrupt update file
  in 0.31.0. Ours, since the 0.32.0 fix, binds each
  partial download to its version code and byte
  count, deletes every other update's leftover part
  before downloading, refuses an update whose size
  is unknown, discards a part that is too long,
  resumes only its own part, and checks the finished
  file's length, SHA-256 fingerprint, package, and
  signing certificate before anything installs. The
  comparison, file by file and behavior by behavior,
  and the engine tests that pin the resume behavior
  are recorded in DRIFT-0.36.108.

## 0.36.107 (placeholder build 150) - 2026-12-27
- WER ceiling enforcement (ledger U28): the word error
  rate ceiling for the voice path is enforced now, not
  just carried. A new grade in core/05-voice-in measures
  a transcript against words that are known to be right
  (a graded clip, a calibration check, the gate a
  transcription road must pass) and compares the rate
  with the named ceiling setting. A grade over the
  ceiling is flagged in plain words on the diag channel
  and in the grade reply, and the transcript is kept:
  a breach never drops the user's words. A transcription
  road whose measured rate breaches the ceiling is
  refused at the WER road gate, in plain words naming
  both numbers. Enforcement has a named opt-out,
  voice_wer_enforcement_enabled; with it off the grade
  still measures and reports. Live dictation has no
  known right words, so it is not graded and nothing
  claims it is. The shell reaches the grade through
  nativeVoiceWerGradeJson and the VoiceWer consumer.
## 0.36.106 (build 149 placeholder) - 2026-12-27
- Installer session checks (U25): the system installer
  leg of a self-update now checks the downloaded file
  itself before any install session is created. The
  file's minimum Android version must not be newer than
  the device's, its built-in code must include a kind
  this device can run, and its signing certificate must
  be this app's own. A file that fails any check is
  refused with the reason in plain words on the pop-up
  and in the diagnostics log, and nothing is installed.
  The checks are a named setting
  (update_session_checks_enabled) with the ABI folder
  prefix beside it (update_session_abi_lib_prefix).
## 0.36.105 (build 148 placeholder) - 2026-12-27
- GitLab refresh token rotation (ledger U23, GitLab
  half; the GitHub half closed in 0.36.46): a stored
  GitLab sign-in now renews itself. Near access token
  expiry the app redeems the stored refresh token at
  the instance token endpoint and replaces the stored
  pair, so a spent refresh token is never used twice.
  The skew and the failure throttle are named settings
  (gitlab_refresh_before_expiry_seconds and
  gitlab_refresh_failure_throttle_seconds, 60 each).
  Device flow replies now carry their lifetimes, and
  the connector screen saves the grant deadlines at
  sign-in and after each refresh. No client secret
  exists or was created. The live GitLab refresh on a
  real account is David's phone test, named in
  DRIFT-0.36.105.

## 0.36.104 (build 147) - 2026-12-27
- Per-workspace tool gating (U13): a trusted workspace
  document can now gate the tools a run in that workspace
  may use, through a tools object in the document: an
  allow list, a deny list (deny wins), and a can_edit
  grant. The gate is parsed in pa-workspace-config from
  the trusted document's extra map, so an unapproved or
  changed document gates nothing.
- Availability and route enforcement share the gate, as
  in the original: the agent begin scrub removes gated
  families (after the Pal restriction, so the two
  intersect and neither restores the other), and the
  workspace registry route checks each workspace tool
  call. While can_edit is false, only the file tools
  stay available: write calls are refused with a read
  only message and command calls with a commands
  unavailable message.
- The gate only narrows. It never widens past the
  approvals ladder and never unblocks a package on the
  BLOCKED floor. The Workspace config screen shows the
  gate state (can edit and the allowed family count).
  All key names, caps, family lists, and messages are
  named workspace_gating_* settings.
## 0.36.103 (build 146 placeholder) - 2026-12-27
- Plain-chat compaction (U9): a plain chat turn now
  compacts like an agent run does. Before the turn runs,
  its history is estimated against the serving model's
  window, and when it crosses the same trigger the agent
  loop uses, the older messages fold into a summary
  through the same chunked compaction plan, the same
  summary judge, and the same limits, all in the Rust
  core. The newest messages are kept word for word, the
  stored thread is never changed by a fold, and a failed
  summary call is retried once, then lands the fallback
  trim whose marker names the drop in plain words. A
  compaction the core rejects fails the turn with the
  core's plain reason, and a history that still does not
  fit after compaction stops the turn with the original's
  too-large line instead of sending an oversized request
  or compacting a second time in the same turn.
- The local provider no longer silently drops history:
  a local plain turn packs the whole history through the
  core, every system entry joined as the system text and
  the conversation as a role-labeled transcript under a
  named character cap, with any cap drop counted and
  marked in the prompt itself. A raw step's system
  entries ride the same path instead of being dropped.
- One new named setting, plain_compaction_local_prompt_
  max_chars, beside the existing compaction settings;
  the plain path reuses the existing compaction switch
  and every existing compaction limit. Media turns and
  Pal agent-loop turns are unchanged: the agent loop
  already compacts, and media tokens are not part of
  the text estimate.
## 0.36.102 (build 145 placeholder) - 2026-12-27
- U7: the built-in Alpha83 provider card on the Providers
  screen is now backed by the real serving provider. Before,
  the card carried its own display constants (15 of 15
  models, always Active) that no serving path read, its
  name area had no tap target, its overflow and Manage
  models opened slot pages, and its Enabled toggle wrote a
  flag nothing served through.
- A new core decision (16-cloud-brain harness_card) computes
  the card from the real pool: the total is the live pool
  size (2 on the fallback pool, the refreshed size after a
  catalog refresh), the enabled count follows both the
  harness config switch and the card toggle, and the card
  counts as serving, and may say Active, only while it is
  enabled, the pool is non-empty, and its record is the
  active selection. The shell reaches it through
  nativeHarnessCardJson.
- Opening Providers now ensures the serving record behind
  the card (preset harness, catalog name, Zen base, default
  model from the named settings), the card name tap selects
  that record as the active provider with the model
  sanitized against the live pool, the overflow and Manage
  models open its real edit form, and Your providers no
  longer duplicates it as a second row.
- The Enabled toggle now governs serving: it syncs the
  record enabled flag, clears the active selection when the
  active serving provider is switched off, and the Harness
  generate road refuses plainly while the provider is off.

## 0.36.101 (build 144) - 2026-12-27
- Per-model local limits (U5): every local model now has
  its own limits record and settings sheet, in the
  original's shape. The record holds total memory, chat
  history, and reply length in tokens, writing and reading
  thread counts, the processor choice, the thinking mode,
  and the speed boost mode, with the original's defaults
  (2048, 1536, 512, 4 threads) and its validation messages.
  Before this release two hard constants in the local
  provider (4096 tokens, 4 threads) governed every model.
- The sheet opens from a downloaded model's card menu, on
  the Local models surface. Memory presets (Short, Medium,
  Long) split 3 to 1 between history and reply, the sheet
  shows the memory estimate and whether it fits, the
  warnings ride along, and the exact numbers sit under
  Fine-tune. The processor choice stays behind the named
  experimental setting, off by default, as in the original.
  A refused save shows the core's reason in a popup and
  opens Fine-tune.
- Records live in the settings file, one per model, beside
  the learned context limits. The local provider reads the
  saved record when it loads its model: the load uses the
  record's context and threads, and each reply is capped
  at the record's reply length. A model the catalog does
  not carry keeps the old fallback values.

## 0.36.100 (build 143) - 2026-12-27
- Providers list reorder (ledger U4): the Providers list
  is now one list under one persisted order, like the
  original. The built-in Alpha83 card and every saved
  provider record render in the stored order, and each
  card carries Move up and Move down actions that swap it
  with its visible neighbor; a direction with no visible
  neighbor that way is shown muted and does nothing. The
  order survives restarts and covers the built-in provider
  and the saved records together.
- The order logic is a one-for-one port of the original's
  ProviderListPreferences in the Rust core
  (core/16-cloud-brain provider_order: decode, encode,
  apply, move), reached through three new Core natives.
  The shell only persists the order string
  (ProviderListOrder). The original's backup caps on the
  order (100 entries, 500 chars per id) are named settings
  (provider_order_max_entries, provider_order_max_id_chars)
  applied at the persistence edges, where ours drops the
  overflow instead of refusing.
- Deliberate shape difference, recorded in
  DRIFT-0.36.100: the original maps each provider's
  enabled flag from a separate disabled id set inside its
  apply step; ours keeps the enabled flag on the record
  itself, so the ported apply orders ids only. The free
  router shelf keeps its own separate order, as before.
## 0.36.99 (build 113) - 2026-12-27
- Usage and stats screen (KG44): the Settings Usage row
  now opens a real usage screen instead of a slot page,
  in the original's shape: a period picker (Today,
  1 week, 1 month, Lifetime) over local-calendar
  windows, a hero card, an activity breakdown, a
  by-model list, and a how-usage-is-counted card.
- Every figure is counted from records the app already
  keeps, through one read path in the new
  core/30-usage-stats crate: sessions, turns, and
  messages from chat records; agent runs, steps, run
  time, tokens, and estimated cost from run records
  (the task budget's spent totals). No second tracking
  store was added. The period lengths and the by-model
  cap are named settings in core/01-config
  (usage_stats_today_days, usage_stats_week_days,
  usage_stats_month_days, usage_stats_max_model_rows).
- Figures our records do not carry are shown as
  unavailable, never as zeroes dressed as data: the
  input and output token split, cached tokens and the
  cache hit rate, provider request counts for plain
  chats, and AI code change line counts. The counting
  card names each gap. An empty period shows an honest
  empty state. DRIFT-0.36.99 carries the per-figure
  source map.
## 0.36.98 (build 141) - 2026-12-27
- First-run flow shape (parity KG42). The flow gains
  the three steps the original has and ours did not,
  in the original's order: a storage step, a restore
  step, and a PowerUps capability checklist, inserted
  around our existing welcome, model, provider, and
  privacy steps and before the closing summary. The
  step list is live: the restore step joins only when
  Restore is picked on the welcome screen, and each
  new step has its own named opt-out in core/01-config
  (first_run_storage_step_enabled,
  first_run_restore_step_enabled,
  first_run_powerups_step_enabled).
- Welcome gains the Restore from a backup card beside
  Start fresh. The storage step offers All files
  access through the system's own settings door and a
  media grant, each on its own card with its own Allow
  button; the pill reads Skip for now until a grant
  lands, and an all-files grant advances the flow on
  its own. The PowerUps rows are built in the new
  core/30-first-run crate from capability facts read
  live off the device (notifications, all files,
  Shizuku by its real state, microphone, battery),
  so a row never claims a capability the build does
  not have; a granted row shows the check and no
  button, an open row carries its own verb.
- The restore step is a door into the backup and
  restore path (KG41): a picked file is recorded by
  RestoreDoor as the pending restore, plainly worded
  as pending, and nothing is restored by this release.
  The wiring task for the 0.36.97 landing finisher is
  named in DRIFT-0.36.98, and KG42 closes with that
  part note.
## 0.36.97 (build 140) - 2026-12-27
- Settings and chat backup and restore (parity KG41).
  The Backups row in Settings (Data & sync) is no
  longer a slot: it opens a real Backups screen that
  writes one backup package holding your settings and
  your chats with their messages, through the system
  file picker, and restores from a picked package.
- A backup never carries credentials: API keys,
  sign-in tokens, pairing codes, and keystore material
  are left out, and the screen says so in plain words
  (after a restore, sign in again where the app asks).
  The file is not encrypted, and the screen says to
  keep it private because it holds your chats.
- Restore is honest and all-or-nothing: the package
  is checked whole (format, version, counts, and a
  checksum) before anything changes, so a damaged or
  foreign file is refused with its reason and nothing
  is applied. Before a restore runs, a preview says
  what would come back; the confirmation says
  settings will be replaced and chats already on the
  phone are kept, never overwritten or duplicated.
  The result report names what was restored, what
  was skipped, and why.
- All values are named settings (backup_enabled and
  its opt-out, the package format and version, the
  file naming, the size and count caps, and the two
  surface wordings). New module core/33-backup with
  debugging, linting, and Beacon telemetry (event
  names and counts only) from birth.
## 0.36.96 (build 139) - 2026-12-27
- Settings search depth (parity KG40). The settings
  search no longer only filters the top-level rows by
  title and subtitle: it searches an index of pages
  plus the controls inside them, built from the same
  data the pages render (the Settings rows as built,
  the three tool settings sheets the core hands over,
  and the Voice page's entries declared beside its
  cards). A result for a control shows its path (page,
  then the sections holding it) and, when chosen, opens
  its page, expands the section holding it, scrolls to
  the control, and highlights it briefly, the
  original's landing shape.
- The landing values are named settings:
  settings_search_enabled (default on; off restores
  the old filter), settings_search_highlight_ms
  (2,600), settings_search_scroll_margin_dp (72),
  settings_search_highlight_alpha_percent (55), and
  settings_search_settle_attempts (8). Search queries
  and anchor labels never ride the diagnostic or
  telemetry channels; events and counts only.

## 0.36.95 (build 138) - 2026-12-27
- The generic GitHub door and GitHub search (parity
  KG38). Two new tools in the GitHub family, in
  core/19-connector-github/src/api_door.rs:
  github_api takes a method, an API path, and an
  optional JSON body, and returns the reply shaped
  and capped; github_search searches repositories,
  code, issues, commits, or users and returns compact
  numbered results with URLs.
- The fences ride with the door: GET reads ride the
  stored credential; POST, PUT, and PATCH are writes
  that run only with the GitHub write tools switch
  on and an approval grant for the exact call, the
  same grant rule as the fenced write tools, consumed
  by the run; DELETE is refused outright, always.
  Method rules, caps, and search kinds and limits are
  named settings (github_api_door_enabled,
  github_api_allowed_methods,
  github_api_max_output_chars,
  github_api_max_body_chars,
  github_search_default_results,
  github_search_max_results, github_search_kinds).
- This release closes parity item KG38. The live
  GitHub leg is David's phone end test, written out
  in docs/DRIFT-0.36.95.md.

## 0.36.94 (build 137) - 2026-12-27
- Bundled skills parity (parity KG36). The bundle now
  carries the original's development skills beside the
  ten per-phone-app playbooks and the capability
  router: 33 bundled skills in the one skill store,
  loaded through the same path as every other skill.
  22 of the original's 24 are ported in our SKILL.md
  format, with tool names renamed to the tools Alpha83
  actually carries, em dashes rewritten, and the old
  product name scrubbed. androidharness-environment
  ships as alpha83-environment, rewritten for Alpha83's
  workspaces, privilege levels, and skill store.
  android-build's support files (Gradle reference,
  release reference, build script, hello-java template)
  and popular-web-designs' brand catalog ride along as
  support files through skill_view.
- Two skills are recorded not applicable in
  DRIFT-0.36.94, not silently skipped: asstest (its
  checks assert the original's own tool implementations
  that Alpha83 does not carry in that shape; the adapted
  doctor covers the self-test job) and browser (no
  browser tool family exists yet, KG20; a port would
  teach tools that are not there).
- New setting skills_bundled_expected_count (33) pins
  the bundle size; the bundle tests pin every bundled
  skill parsing cleanly, names unique across the whole
  bundle, and no em dash or old product name in any
  bundled text. A skill's tool list stays data and
  never authorizes anything by itself.
- This release closes parity ledger item KG36.

## 0.36.93 (build 136) - 2026-12-27
- Scheduled automations as saved workflows (parity
  KG35). New crate core/29-automations: a workflow is a
  name, an ordered list of steps, and one schedule,
  kept in its own store with the run history (every
  run reads back step by step) and an act log. Steps
  are the original's task body pieces made list items:
  a prompt step (an agent prompt run), a check step
  (a verification command with attempts, retrying with
  the failure as feedback, the original's verification
  loop), and a playbook step that invokes a named
  playbook from the skills catalog, which is ours
  alone (the original has no skill step; U21 stays a
  known gap, read and recorded in DRIFT-0.36.93).
  Schedules are the original's four kinds (manual,
  once, hourly, daily) plus weekly; the daily and
  weekly attachments serialize exactly like the
  standing jobs schedule from 0.36.53, and the join
  that wires both stores to one due check at landing
  is written out in DRIFT-0.36.93.
- A workflow run is a sequence of ordinary agent runs,
  one Code thread per step under the active Pro, so
  every step rides the approvals ladder like a live
  run; a workflow holds no approval state of its own.
  A run that cannot start or is refused is recorded
  blocked with its reason in the history, never
  silently. Schedules decide when a run starts, never
  when it is killed.
- The Home tools "Scheduled tasks" row, the slot the
  original's automation editor occupied, now opens the
  Scheduled automations surface: the workflow list
  with schedules and last outcomes, the run history,
  and an editor that builds a workflow by name, steps,
  and schedule. New named settings: automations_enabled
  and the automations caps and check interval in
  core/01-config.
- This release closes parity ledger item KG35
  (open count 55 to 54).
## 0.36.92 (build 135, placeholder code) - 2026-12-27
- Skill and plugin marketplace install flow (parity
  KG34). A new Marketplace surface in Settings,
  beside Playbooks: it reads listings from the
  configured catalog door (the new named setting
  marketplace_catalog_url; no live catalog is baked
  in), searches them, and opens a listing to show its
  name, source, publisher, version, and what it
  contains. Install lands the listing's skill through
  the one skill store (the skill_manage road), pinned
  by name plus source, with an install record beside
  the pins file; the listing then reads as Installed,
  and Remove takes it back out through the same
  store. Installing grants no approvals and widens no
  tool's authority. A plugin listing that carries
  more than its skill (a server, a hook, an agent) is
  refused in plain words until a later build can land
  those parts. Failures state their reason (catalog
  unreachable, listing malformed, install refused)
  and log the same cause on the diag channel.
- This release closes KG34. Ledger open count 55 to
  54.

## 0.36.91 (build 134) - 2026-12-27
- Snippets as their own store (parity KG33). A
  snippet is a saved prompt with a name: make one in
  Settings, Snippets (New snippet, tap a row to edit,
  Delete behind a confirmation), then type its slash
  name in any chat composer and the message that goes
  out is the snippet's text, through the same send
  path as typed text. Words typed after the name
  fill every $ARG in the prompt. A slash word a skill
  owns still loads the skill: skills keep precedence,
  as in the original.
- The store is its own module (core/36-snippets) and
  its own file, not part of the skills store: a
  snippet is the user's own words, carries no tools
  and no approval weight, and its text never rides
  the diag or telemetry channels (event names and
  counts only). Name and body caps are named settings
  (snippets_name_max_chars 200,
  snippets_body_max_chars 100,000, the original's own
  validation numbers), and the composer's snippets
  slash list caps at snippets_slash_cap (12).
- While a slash word is typed, a snippets list docks
  over the composer with the matching snippets, best
  match first; tapping one places its slash word in
  the composer to finish and send by hand. Join note
  for the landing: this list and the KG32 skill slash
  list (0.36.90) are separate panels until the
  finisher joins them into one menu (DRIFT-0.36.91,
  JOIN-KG32-KG33-SLASH-MENU).
- Ledger: KG33 CLOSED, open count 55 to 54.
## 0.36.90 (build 133) - 2026-12-27
- Attach a skill from chat (parity KG32). The chat
  gains the two discoverable surfaces the original
  has: a skill picker sheet and a slash list. The
  picker opens from the composer's plus sheet
  ("Attach a skill"), lists the attachable skills
  grouped by category with a Search skills field,
  each row "/name" with its source word (bundled,
  yours, workspace) and description, and the
  original's empty texts. Typing a slash in the
  composer brings the slash list docked over the
  composer: skills ranked exact, prefix, contains,
  then description, filtered by what was typed, the
  first row highlighted, the "Nothing matches"
  note when none do, and a hint row once a whole
  skill word is followed by text.
- Picking on either surface attaches the skill: a
  chip showing "/name" and its source word stands
  over the composer, the hint reads "Add a note or
  send", and Send composes "/name note" (or "/name"
  alone) through the new module core/35-skill-attach
  and the existing slash loader loads it, the same
  one load path a typed slash name takes. There is
  no second skill engine, and attaching grants
  nothing: a skill's allowed-tools list stays data
  and every tool call still rides the approvals
  ladder. Only skills the loader may load (enabled,
  user-invocable, built in or pinned) appear on
  either surface.
- Caps are named settings: skill_attach_picker_cap
  (100), skill_attach_slash_cap (12),
  skill_attach_token_max_chars (48, the original's
  menu token cap), and
  skill_attach_description_max_chars (120). Beacon
  pulses carry the skill_attach_* event names and
  counts only, never skill text or queries.
- This release closes parity ledger item KG32.

## 0.36.89 (build 132) - 2026-12-27
- Live Mode and the floating assistant panel
  (parity KG29, with U17), in core/34-live-mode
  (pa-live-mode): the hands-free voice conversation
  beside the chat and the panel over other apps are
  code now, not slots.
- Live Mode: the system prompt per access level
  (Talk, Read, Read and start tasks; default Read),
  short plain spoken replies, the start_task tool
  gated to its level and to an explicit go-ahead,
  the session phase machine (starting, listening,
  thinking, speaking, paused) with the failure
  rollback and the partial-reply record, and the
  conversation saved into the chat as one transcript
  message in the original's exact saved form.
  Settings mirror the original: off by default,
  speak replies on, quiet time 1200 ms inside 600
  to 3000, the chat's own model unless a live model
  is saved, transcript cap 60,000 characters, reply
  cap 2,048 tokens.
- The floating panel is a VoiceInteractionSession
  window while this app is the chosen digital
  assistant, never a draw-over-other-apps overlay:
  no overlay permission is requested. Its services
  (assistant, session, and the declining recognizer
  Android requires) are declared, and the
  availability check (active, unsupported, other
  profile, pick, pick on Samsung) with its plain
  report runs on the Live surface.
- Voice routing (U17) is a tested contract: the
  same saved TTS engine and the saved or default
  voice speak every Live reply; nothing changes
  per turn. Transcription follows the saved voice
  engine, the cloud whisper road unless the engine
  is the inbuilt one.
- Honest gaps, in DRIFT-0.36.89: the in-surface
  streaming reply rides the chat door in this
  release (utterances, speaking, and the transcript
  run on the Live surface; Send plan hands the
  conversation to the chat), and the microphone,
  the assistant role grant, and spoken replies on
  a real phone are PHONE-PROOF.

## 0.36.88 (build 131) - 2026-12-27
- Offline OCR, the images-as-text remainder (parity
  KG28). New module core/33-image-text (pa-image-text):
  when the loaded model cannot see images and the new
  Read text in images switch is on (setting
  image_text_enabled, default on, the original's
  default), a picture or screenshot is read on the
  phone and the message goes out carrying the read
  text in the original's exact block wording instead
  of the picture. A picture is read once: its text is
  kept in a cache beside the image (image_text_cache_
  dir_name, "text"), and the decode edge cap is a
  named setting (image_text_max_edge, 2400).
- The view_image_ocr tool reads one named image the
  app holds and returns its block. The recognizer runs
  through the documents module's sceptre engine, wired
  at the app-core seam: one OCR engine in the app, no
  cloud OCR road, nothing leaves the device for a read.
- Chat wiring: ChatEngine's media path substitutes the
  read text through the ordinary text path instead of
  refusing when the loaded model lacks vision and the
  switch is on; audio attachments still refuse as
  before. A new Read text in images surface under
  Settings carries the switch, the OCR models state,
  and the read proof. Diag and telemetry for the
  family carry event names and counts only, never
  recognized text.
## 0.36.87 (build 130) - 2026-12-27
- Telegram remote control (parity KG27), in
  core/32-telegram (pa-telegram): a private bot paired
  with one account drives the agent from a phone chat.
  The paired owner's private chat (chat id equal to
  user id) is the whole allowlist; a message from any
  other chat does nothing and says nothing, proven by
  the crate's allowlist refusal tests.
- The bot token is a secret: it lives in KeyVault only
  under the telegram_connection record as one encrypted
  connection record, is never logged, never in
  telemetry, never in the gateway store or the settings
  file, and never in a backup. Setup validates the
  BotFather token shape, calls getMe, and pairs with a
  16 hex character code that lives ten minutes, sent as
  /pair <code> from the account to pair.
- The gateway store is durable in the original's shape:
  the update offset advances in the same atomic change
  as the requests it carried, text over the named
  12,000 character cap is rejected with a reply, the
  prompt queue caps at 100, terminal rows prune to 200,
  interrupted deliveries recover as PENDING or
  UNCERTAIN, and button actions are one shot with a ten
  minute expiry and a decision fingerprint.
- Commands answer directly (/help, /status, /projects,
  /chats, /model, /new, /mode ACT or PLAN, /stop,
  /retry, /resume, /pause, /pair, /ask, /answer); a
  plain message queues a prompt for the agent path, and
  replies return chunked at 3,000 characters with the
  original's HTML rendering. Telegram can only answer a
  decision a run already raised; a remote sender never
  gains a rung on the approvals ladder.
- Every value is a named telegram_* setting in
  core/01-config, including the Bot API door
  (telegram_base_url), so a stub door can stand in for
  Telegram in tests and in the emulator proof.
- The Telegram screen (Settings, Integrations) connects
  the bot, pairs the owner, switches the runtime, and
  drives one gateway step with Poll once, listing the
  gateway requests on screen.

## 0.36.86 (build 129) - 2026-12-27
- Subagents as tools (parity KG26) plus the subagent
  model override (parity U6). A new tool family,
  subagents, carries four tools in the original's
  shape: task delegates a self-contained job to a
  child agent and returns only its final answer as
  the tool result; subagent_status, subagent_wait,
  and subagent_stop read and control the child runs.
  Every delegate is a child run with its own record
  in the new core/31-subagents crate, and the record
  carries its parent run link; the parent run record
  gains the child id in its children array. A child
  run ends finished, failed, stopped, or detected
  interrupted, never killed by a clock: there is no
  step cap and no run time limit, and the wait tool's
  seconds budget caps only the wait call itself.
- A child acts through the same tool registry and
  approvals ladder as the parent run and never gains
  a tool or a rung the parent does not hold: the
  subagent tools themselves, ask_user, and remember
  are excluded by name, and the offered set is
  filtered by tool class (read-only classes by
  default; action classes only when the subagent
  action tools setting is on, and never for a
  background delegate).
- U6: the subagent settings carry a global model
  override (provider id plus model) that wins for
  every subagent; without it, a per-task model is
  resolved against the door catalog in the original's
  order (exact, then case-insensitive, then a unique
  vendor suffix), and without that the child runs on
  the parent run's own provider and model. The Tools
  screen gains a Subagents section: the family
  switch, the background and action switches, the
  per-tool switches, the override fields, and the
  child runs list. All values are named settings in
  core/01-config; the family charges through the
  subagents_family_token_estimate setting.
- This release closes parity ledger items KG26 and
  U6. The ledger count moves 55 to 53 on this
  branch's base, recomputed from the rows.

## 0.36.85 (build 128) - 2026-12-27
- The CodeGraph, language-server, plugins, doctor, and
  env_status cluster (parity KG25, with U12 settled).
  New crate core/30-tools-envdiag serves nine tools in
  one family: codegraph_explore, codegraph_node,
  codegraph_impact, codegraph_affected, and
  codegraph_sync over a built-in workspace code index
  (declarations and call edges, saved under the named
  index folder); lsp (diagnostics, definition,
  references, hover, symbols) over the same index;
  app_plugins (list, search, inspect, install, enable,
  disable, auto_update, uninstall over a JSON plugin
  store, world-acting on the approvals ladder); doctor
  (the GitHub check list: login, account type, plan,
  granted scopes with missing-scope warnings, the
  token file mode, git transport, and the free-plan
  rulesets probe); and env_status (the live environment
  report). The app-settings half of KG25 was already
  shipped as NG32 in 0.36.48 and is not duplicated.
  The env_status and doctor reports are also on screen
  in the new Environment screen under Settings,
  Integrations. All values are named envdiag_*
  settings. DRIFT-0.36.85.md carries the per-piece
  record, the deliberate differences (built-in indexer
  rather than the external CodeGraph CLI, the index
  language server rather than plugin-shipped servers,
  local plugin catalogs only), and the proof shape.
## 0.36.84 (build 127) - 2026-12-27
- File history, rewind, and the patch tools (parity
  KG24). The workspace family grows from ten tools to
  fourteen: MultiEdit, ApplyPatch, FileHistory, and
  FileRestore, in core/25-tools-workspace.
- Checkpoints: before Write, Edit, MultiEdit, or
  ApplyPatch changes a file, its current content is
  saved in the workspace history store (.harness/file-
  history) as a version with its SHA-256, size, time,
  and reason, deduped by hash, capped at the new
  workspace_history_max_bytes setting (32 MiB, the
  original's cap). FileHistory lists up to
  workspace_history_list_max versions (50).
- Rewind: FileRestore restores a missing file by
  default; overwriting an existing file needs its
  exact current SHA-256, and the current content is
  checkpointed before it is replaced, matching the
  original's WorkspaceFileHistory restore shape.
- Patch tools: MultiEdit applies ordered fuzzy edits
  (exact, line ending, then indentation tolerance;
  ambiguity is an error) atomically. ApplyPatch
  applies a unified diff atomically across hunks and
  files, with create and delete sections and a dry
  run, validated whole before anything is written.
- New settings: workspace_history_enabled (on),
  tool_workspace_multi_edit_enabled (off),
  tool_workspace_apply_patch_enabled (off),
  tool_workspace_file_history_enabled (on),
  tool_workspace_file_restore_enabled (off),
  workspace_history_dir, workspace_history_subdir,
  workspace_history_max_bytes,
  workspace_history_list_max, and
  workspace_patch_search_window (40). The patch tools
  are world acting and ride the approvals ladder and
  the BLOCKED floor like the other workspace tools.


## 0.36.83 (build 126) - 2026-12-27
- File transfer tool families (parity KG23). A new
  family, transfer_tools (core/30-tools-transfer),
  with nine agent tools in the original's shape:
  transfer_sync_preview and transfer_sync_apply (FTP
  and SFTP sync: SHA-256 preview first, replacements
  only with the replace flag, the destination
  rechecked before every publish, nothing ever
  deleted, 512 MB per file and 1 GB or 10,000 entries
  per sync, generated and version control folders
  skipped), transfer_share_start,
  transfer_share_status, and transfer_share_stop (a
  passive-only FTP server over the workspace: login
  required, no active mode, no shell commands, no
  symbolic links, read only unless a writable share
  is asked for, loopback unless the local network is
  asked for), and remote_stat, remote_list,
  remote_read, and remote_write (an SFTP remote
  workspace in the original's SshFs shape: pinned
  SHA256 host key, path containment, 32 MiB read cap,
  staged write published by rename).
- FTP sync and the FTP server are real network code.
  SFTP rides a transport seam: this build bundles no
  SSH library, so SFTP sync and the remote workspace
  tools answer with a plain not-provisioned sentence
  until an SSH backend is provisioned. The seam, the
  containment rules, and the atomic write flow are
  proven with a fake backend. FTP sends passwords and
  files unencrypted, and the Tools screen says so.
- Every limit, port, and toggle is a named setting
  (tools_transfer_enabled, the per-tool switches, and
  the transfer_* caps in core/01-config). The world
  acting tools ride the existing approvals ladder
  through their class; no second gate was built. The
  Tools screen gains a Transfer tools section with
  the master switch and one switch per tool.

## 0.36.82 (build 125) - 2026-12-27
- Local git tools (parity KG22). The original's ten
  git tools now exist as core/30-tools-git, one module
  per tool: git_status, git_diff, git_log, git_show,
  and git_branch read on their own; git_commit,
  git_branch_manage, git_checkout, git_push, and
  git_pull act on the world and ride the approvals
  ladder. Command shapes are the original's: the
  safe.directory and no-auto-maintenance arguments on
  every segment, commits excluding the app's .harness
  runtime folder at any depth, the identity
  auto-configure flow, the index lock retry, the
  dubious ownership self-heal, and the push upstream
  self-heal. Honest remainder: no git binary runs
  under the app on device yet (the NG28 and NG29
  finding), so on a phone the tools answer with the
  original's git-not-available sentence until a
  working binary is provisioned; the family is proven
  against the real git on the host.
- Shell tools remainder (parity KG22). The eleven
  shell family tools beyond foreground Bash now exist
  as core/31-tools-shell, one module per tool:
  shell_background, bg_list, and bg_kill over a file
  store in the workspace .harness folder; pkg_install,
  pkg_search, and pkg_list on a package backend seam
  (no backend is provisioned in this build, so they
  answer with the original's environment-not-ready
  sentence); read_logcat; device_owner_shell, which
  refuses plainly because no device owner route is
  enrolled; android_sdk_install, which plans the
  original's package set and rides the same seam;
  env_status; and doctor.
- Both families are named settings end to end: master
  switches, per-tool switches (read tools on, acting
  tools off, until allowed), caps, and labels in the
  app settings file, with Git tools and Shell tools
  sections in Chat tools, and Pal families git_tools
  and shell_tools.

## 0.36.81 (build 124 placeholder) - 2026-12-27
- MCP client support (parity KG21). Settings,
  Connected tools is now a live MCP servers screen:
  add a server by pasting the standard mcpServers
  JSON, one server object, or a claude mcp add line;
  each server shows the state its last connection
  reached and how many tools it offers.
- Servers connect over stdio (a command on the
  device), Streamable HTTP, or the legacy HTTP+SSE
  transport. A run connects the enabled servers and
  discovers their tools first (initialize, then
  tools/list); only the tools a server actually
  answered with are offered to the model, under
  mcp__<server>__<tool> names, and every MCP tool
  call asks first, like every other tool that acts
  on the world.
- A server that does not answer, is turned off, or
  dies claims no tools and never blocks a run. A
  server that answers 401 shows a Needs
  authorization state and offers no tools; the
  sign-in flow itself is not built yet.
- New settings: tools_mcp_enabled (on),
  mcp_family_token_estimate (1500),
  mcp_handshake_timeout_ms (15000),
  mcp_call_timeout_ms (60000),
  mcp_http_connect_timeout_ms (15000),
  mcp_http_read_timeout_ms (300000),
  mcp_remote_protocol_version (2025-06-18),
  mcp_stdio_protocol_version (2024-11-05),
  mcp_server_name_max_chars (32),
  mcp_tool_name_max_chars (64), mcp_max_servers
  (32), and mcp_result_max_chars (65536), plus the
  store file and client identity settings.
## 0.36.80 (build 123) - 2026-12-27
- The browser tool family (parity KG20). Fifteen
  tools over an offscreen WebView host: navigate,
  click, type, scroll, get_dom, read, eval,
  screenshot, get_logs, wait_for, back, forward,
  refresh, get_url, and open_external. Pages render
  in a browser window nobody has to watch, workspace
  files are served from the app workspace folder, and
  every navigation or action result is checked
  against the real page state before it is reported.
- The read-only browser tools are on by default; the
  nine world-acting tools are off until you turn them
  on. The Tools screen gains a Browser tools section
  with the family switch and one row per tool.
- New settings: the browser family switches and
  limits (timeouts, log and DOM caps, read sizes,
  screenshots folder, workspace host, viewport).

## 0.36.79 (build 122) - 2026-12-27
- Loop extras (parity KG19), the whole bundle in one
  release, one module per extra in core/07-agent-loop,
  all driven through the agent session's command
  channel and the new Loop extras screen (Settings).
- Steering messages between steps: a message sent
  while a run works queues and joins the next step in
  auto mode, wrapped so the model knows it arrived
  mid-task; after-task mode holds messages for the
  next turn. steering ids carry the steer- prefix.
- Side questions (/btw): a question is built on the
  run's live context, answered on the side, and never
  enters the chat or touches the main task. Only
  read-only tools may run in one; the named exclusion
  list (task, subagent controls, network writes,
  prompts) stays out. Threads keep their newest
  exchanges under the live prefix.
- Subagents in the loop: the task family. Spawn,
  status, report, and stop, bound to the session,
  capped by the named parallelism setting; a subagent
  cannot spawn subagents. Every delegate runs under
  the same approvals ladder and BLOCKED floor as the
  parent; nothing here widens a permission.
- Goals with a judge and auto-continue: set a goal and
  a separate judge model call checks each finished
  turn (met, continue, blocked, improve), splitting
  the goal into parts. A continue verdict starts the
  next turn on its own with the saved continuation
  message. The judge is a model verdict, never a
  timer; the only bound is the goal's turn count, a
  named setting the user can extend. Blocked goals
  wait for the user.
- New settings: the loop_steering, loop_side,
  loop_subagent, and loop_goal families in
  core/01-config (switches, modes, caps, and labels).
## 0.36.78 (build 121) - 2026-12-27
- Stream stall guard (parity KG18). A streaming reply
  whose door goes silent is now cut by a guard instead
  of hanging forever: the guard watches for proof of
  life, and every byte that arrives, a keep-alive line
  included, resets its window, so a slow but living
  stream never fires it. Only a stream that stops
  arriving at all fires it, and the turn then settles
  with the plain-words cause in the thread: the model
  sent nothing for the window mid-reply, so the
  connection looked dead, with a note that running
  tools never counts toward the window. The same cause
  lands on the diag channel at the same moment.
- The windows are the original's: 15 minutes by
  default, 10 minutes for a door on this device or the
  local network, 5 minutes before a reasoning request's
  first output, and 10 minutes before a self-hosted
  door's first output. Every value is a named setting
  (provider_stream_stall_*), including the master
  switch and the watchdog check interval; a timeout of
  zero means Never, matching the original's picker.
## 0.36.77 (build 120) - 2026-12-27
- Mid-step cancellation (parity KG17). The Stop button
  now lands inside a running step instead of waiting
  for the step to finish on its own, on every path:
  a local generate is cut mid stream through a cancel
  token the inference session checks once per token,
  a remote step's in-flight request is aborted and
  settles as cancelled (never as a success with partial
  text), and a running Bash command is killed with its
  whole process group, settling the step as stopped
  with "[stopped by the user]" in the result. The run
  record settles as stopped in every case. This also
  closes the DRIFT-0.36.11 remainder (a stop did not
  cut an in-flight Bash command; a sleep 45 ran its
  full 45 seconds).
- New setting: workspace_bash_poll_ms (default 10),
  the Bash poll interval the stop lands within.
- Diagnostics and telemetry: generate_cancel_requested
  and generate_cancelled pulses (event names only),
  plus plain diag lines at each cancel and settle.
## 0.36.76 (build 119) - 2026-12-27
- ToolError feedback (parity KG16). A tool call that
  fails with the session-level ToolError class no
  longer fails the whole run: the error, in plain
  words naming the real cause, goes back to the model
  as that call's result, and the run continues so the
  model can react and recover. This matches the
  original, where every tool failure lands as that
  call's error result.
- A failed step that carried no call to attach the
  result to feeds the error back as a harness note in
  the history instead, and the run still continues.
- New setting: agent_tool_error_feedback_limit (3).
  The identical tool error fed back that many times
  in a row stops the run with the cause named, so a
  recovery loop cannot spin forever. A step that
  lands resets the count.
- Other failure classes are unchanged: a plain
  failure still settles the run as failed, limits
  still reroute, and overflow still compacts. A call
  the approvals policy blocks still never runs.
- Door classify fix found by this release's proof:
  the provider door classifier sorted failures by
  HTTP status alone and dropped the door's own error
  code, so a tool error from a real door could never
  reach the ToolError class. A tool-worded door code
  now keeps the stable tool_error code, with the
  door's own words still shown as the message.
## 0.36.75 (build 118) - 2026-12-27
- Loop limits now match the original by default
  (parity KG15 and U10). The original's default
  maxIterations is 0, unlimited, at every call site,
  and its loop has no step ceiling, per-turn token
  budget, or circle detector. Our three hardening
  settings now default the same way: agent_max_steps
  0 (unlimited), agent_turn_token_budget 0
  (unlimited), agent_circle_threshold 0 (off). A run
  with no limits set is no longer stopped by any of
  them, which also matches the standing
  no-time-limits rule.
- The hardening is still there when you want it:
  set any of the three settings to a positive value
  in the settings file and that guard turns on at
  that value, with the same plain-words stop reports
  as before.
- NG15 per-task budgets are unchanged: they are
  limits you set on a task, not loop defaults.
## 0.36.74 (build 117) - 2026-12-27
- Safetensors local models (parity KG14). The Explore
  Safetensors sub-tab is real: pick a model folder and
  its weights are converted to GGUF on this phone, then
  run by the same local engine as every other model.
  The converter (pa-model-store) takes dense Qwen 2/2.5,
  Qwen 3, and Llama BPE models with config.json and
  tokenizer.json beside the weights, and refuses
  anything else in plain words with the preconverted
  GGUF as the way in. Converted files stay F16 GGUF:
  this build does not shrink them to Q4, so a converted
  model takes about twice the space a Q4 GGUF would.
- The Performance tab is real: a live device dashboard
  in the original's card shape (device header, Memory
  with the available-history line, Storage, CPU with
  per-core clocks, GPU, Thermal, Local engine, and a
  More specs expander), sampled every 2 seconds while
  the tab is open. Counters Android hides read
  Unavailable, never an invented number. The Benchmark
  button follows the original's rule (a downloaded
  model first) and is a labeled slot beyond that.
- New settings: safetensors_enabled (on),
  safetensors_supported_architectures,
  safetensors_header_max_bytes,
  safetensors_max_vocab,
  safetensors_output_bytes_per_parameter,
  safetensors_storage_multiple, perf_sample_interval_ms,
  perf_history_samples, perf_history_gap_reset_ms.
## 0.36.73 (build 116) - 2026-12-27
- Global proxy for provider traffic (parity KG13).
  The Providers screen's Global proxy row now opens a
  real editor instead of a "Not built yet" slot: System
  default, Direct, or one Custom HTTP or SOCKS5 proxy
  for every provider connection, with optional HTTP
  credentials. The password is kept in the encrypted
  key vault, never in preferences or logs.
- Provider traffic honors the setting: chat requests,
  connection probes, and provider model lists all open
  through the one GlobalProxy door. A proxy that fails
  validation refuses the connection in plain words;
  traffic never falls back to direct behind your back.
- Precedence: a provider with its own proxy set
  (per-provider proxy, KG9) keeps its own; the global
  proxy covers the rest. Validation is the core's rule
  (pa-global-proxy), asked through
  nativeGlobalProxyError, so the editor and the core
  refuse the same drafts.
- New settings: global_proxy_enabled (on),
  global_proxy_default_port (8080),
  global_proxy_host_max_chars (253),
  global_proxy_username_max_chars (1024), and
  global_proxy_password_max_chars (4096).
## 0.36.72 (build 115) - 2026-12-27
- Your own fallback chain (parity KG11). The Fallbacks
  screen gains a Your fallback chain card: turn it on,
  add doors in the order you want them tried, and a
  failure walks your chain in your order. Any saved
  provider door can join the chain, paid and keyed
  doors included, because you named them yourself.
- Off by default, and nothing changes while it is off:
  the free model router keeps walking the free shelf
  only, in shelf order, exactly as before. While the
  chain is on, the router never tries a door outside
  your chain, every hop is written down in the
  diagnostics with its reason, and the reply still
  names the model that actually answered.
- The chain follows the original's rules: at most 4
  targets, no repeats, 3 same-door retries on an
  ordinary rate limit before moving on (0 to 5 allowed),
  and an optional same-provider-only rule. A chain that
  breaks the rules is refused at save time, and the
  router says so in the diagnostics and stays on the
  free shelf road.
- Every chain value is a named setting: the switch,
  the targets, the retry count, the caps, and the card
  wording all live in the settings as router_fallback_chain
  values.

## 0.36.71 (build 114) - 2026-12-27
- Model visibility (parity KG10). You can now hide
  models from the model picker, per provider: the
  picker's Edit list opens the new Manage models sheet,
  where each provider's list (the on-device models and
  every connected provider) carries a checkbox per
  model, a search, a selected count, and select or
  clear over the search results. Save commits the lists
  you edited. The same sheet opens from Models and
  providers, under Manage models.
- A hidden model has no row anywhere in the picker:
  not in the full list, not in a provider's section,
  not in Recent or Favourites, and not in the catalog
  search results. Until you customize a provider's
  list it shows everything; after that, new models a
  provider gains stay hidden until you show them, and
  a model that is temporarily missing is not forgotten.
- Hiding never changes a saved selection. A chat whose
  model you hide keeps that model and keeps working;
  the global pick, per chat picks, Pal picks, and
  planning picks are all left exactly as stored, and
  unhiding brings the row back with the selection
  untouched.
- New settings: model_visibility_enabled (on), the
  per provider visible sets in model_visibility_selected,
  and the sheet's labels, all named in the settings file.
## 0.36.70 (build 114) - 2026-12-27
- Custom provider headers and per-provider proxy
  (parity KG9). Each provider can carry up to 20
  custom headers (name, value, on or off) that ride
  every request through that provider: chat, the Test
  connection probe, and the model list fetch. Header
  values can be credentials, so the list lives in the
  KeyVault (Keystore-wrapped, like the API key), is
  never shown beyond a bullet mask, never logged, and
  is never forwarded through a redirect.
- Each provider can also name its own proxy: inherit
  the global proxy, go direct, or use a custom HTTP or
  SOCKS5 proxy with optional HTTP credentials. The
  global proxy is set on the same controls screen. A
  saved proxy that no longer validates fails the
  request in plain words instead of silently going
  direct.
- Connection controls live on the Providers screen:
  the Global proxy link and a Connection controls link
  on each saved provider card. Deleting a provider
  removes its headers and proxy with its key.
- New settings: provider_headers_max (20),
  provider_header_name_max_chars (256),
  provider_header_value_max_chars (8192),
  provider_proxy_host_max_chars (253),
  provider_proxy_default_port (8080),
  provider_proxy_username_max_chars (1024),
  provider_proxy_password_max_chars (4096).
## 0.36.69 (build 113) - 2026-12-27
- Multiple API keys per provider with rotation (parity
  KG8). A provider can now hold up to 20 named keys, each
  with its own switch, in a pool whose values live only
  in the KeyVault. Requests rotate through the enabled
  keys, starting one key later per request when rotation
  is on, and a key the door refuses (401, 402, 403, 429)
  or reports spent (rate limit or quota) moves the
  request to the next key before any reply text exists.
  The provider form gains an API keys section: add,
  name, enable, and remove keys, and turn rotation off.
  A provider saved with a single key keeps working
  exactly as before; that key is the pool's default.
- New settings: provider_key_pool_max_keys (20),
  provider_key_pool_max_id_chars (100),
  provider_key_pool_max_label_chars (80), and
  provider_key_pool_max_value_chars (8192).
## 0.36.68 (build 112) - 2026-12-27
- ChatGPT subscription provider (parity KG7). Settings
  Connected accounts now opens a real ChatGPT panel:
  add an account through OpenAI's own sign-in (dynamic
  registration, PKCE, loopback return, OIDC identity
  verification), and the account runs as a managed
  Responses provider against your ChatGPT plan instead
  of an API key. Refresh models, check newer models
  (verified by a tiny inference request), reconnect,
  select, and sign out (with token revocation) all
  work from the account rows.
- Credentials rotate as one encrypted store record in
  the KeyVault only, refresh shortly before expiry,
  and are wiped on an invalid grant; the KeyVault
  preferences file is now excluded from Android
  backup and device transfer.
- New settings: the chatgpt_ family in core/01-config
  (master switch, issuer, resource, scopes, plan
  scope, usage page, sign-in timeout, refresh skew,
  token lifetime bound, revocation attempts, and the
  rest), all named, nothing hard coded.
## 0.36.67 (build 111) - 2026-12-27
- Fork a turn into a new session (parity KG5). Every
  assistant reply's action row now carries a fork
  action: tapping it branches the chat into a new
  session carrying the history up to and including
  that turn, under the title "Fork of <chat title>".
  The original chat is never modified, and a fork of
  a fork keeps a single prefix.
- The first fork shows a one-time explanation dialog;
  later forks run directly.
- The new session records where it came from (parent
  thread and turn index), starts unarchived and
  unpinned, and keeps the parent's model and provider
  picks.
- New settings: thread_fork_enabled (on),
  thread_fork_title_prefix, thread_fork_action_label,
  thread_fork_promo_title, thread_fork_promo_body, and
  thread_fork_promo_confirm_label.
## 0.36.66 (build 110) - 2026-12-27
- Edit a sent message and resend (parity KG4). Long
  press one of your own messages in a plain chat to
  open the editor, change the text, and confirm: the
  message and everything after it are deleted, the
  chat's saved summary is cleared, and the edited
  message is resent as a fresh turn. Its attachments
  and attached file content ride the resend unchanged.
- The confirm step names the deletion before anything
  is removed, and an empty edit is refused in the
  editor instead of sending a blank message.
- New settings: message_edit_enabled (on) and the
  message_edit_* labels and wordings.
## 0.36.65 (build 109) - 2026-12-27
- Regenerate a reply, with switchable answer versions
  and retry-with-another-model (parity KG3). The latest
  reply's meta row gains a version row: Regenerate
  answers the latest question again, and the answer it
  replaces is archived instead of lost. A switcher
  (previous and next around a Version n of N label)
  browses the turn's versions and swaps the picked one
  back into the thread; switching is lossless both ways.
- Retry with another model runs that one turn on the
  picked model, pinned against routing so the answer
  really comes from that model, and restores the chat's
  own model when the turn settles. The thread's recorded
  model is never written, and the global selection is
  restored to what it was before the pick.
- Every version carries the stamp of the model that
  actually produced it, captured when the version was
  produced (the 0.36.61 stamp law): versions produced
  by different models show their own stamps in the
  switcher and after a restart.
- New settings: answer_versions_enabled (on),
  answer_versions_max_per_turn (10), and the row labels
  answer_versions_regenerate_label,
  answer_versions_retry_model_label,
  answer_versions_count_format,
  answer_versions_previous_label, and
  answer_versions_next_label.
## 0.36.64 (build 108) - 2026-12-27
- Projects and thread folders (parity KG2). The Code
  mode Projects tab now lists real projects instead of
  the bare "No projects yet." stub: a New project
  button creates a project, folders can be created
  inside a project, and chats can be assigned to a
  project or one of its folders from the Add chat
  picker. Assigned chats list under their project and
  folder and open on tap; unassigned chats stay listed
  in their own section.
- Deleting a project clears its chats assignments
  first; chats are never deleted with a project.
- New module core/30-projects holds the project and
  folder store; thread records carry projectId and
  folderId. New settings: projects_enabled (on),
  projects_name_max_chars (80),
  projects_folder_name_max_chars (80),
  projects_max_projects (200), and
  projects_max_folders_per_project (50).
## 0.36.63 (build 107) - 2026-12-26
- Verify before claiming (David's phone test item 4):
  open_app and launch_app now check the real
  foreground after a launch and only claim success
  when the target app is actually in front. A launch
  that does not land, a missing app, or an unreadable
  foreground gets a plain not open sentence, and the
  agent takes the web fallback itself (the maps web
  door for Maps) instead of asking the user to look
  or asking permission. Draft, reminder, and link
  results now say what was requested, not what
  supposedly happened. New named settings for the
  verify timeout, poll gap, fallback switch, and
  fallback doors.
- Truthful capability self-description: the line the
  model answers "what can you do" from is now built
  at run begin from the tools actually installed for
  that run and the live availability of the screen
  reading, hands, and second screen surfaces. An app
  or ability with no tool behind it in the run is
  not claimed.

## 0.36.62 (build 106) - 2026-12-26
- A failed generation can no longer reach the thread
  as the bare "[generation failed]" marker. Every
  failure seam (chat runner, agent loop, router,
  local provider, remote provider, core router, agent
  runner) now words the actual cause in plain words:
  door unreachable with the transport detail, the
  HTTP status with the provider's own message, the
  native engine's last step, an empty reply, or the
  no-reason sentence when a door reports nothing.
- The same cause goes out on the diag channel at the
  same moment, and the run record keeps the structured
  error as before.
- One shared formatter (FailureText) shapes every
  failure text so the seams word causes the same way.
  The old suffix survives only to strip it from legacy
  stored messages in history.

## 0.36.61 (build 105) - 2026-12-26
- The line under each reply now names the model that
  actually produced that reply. Before this release the
  stamp was never recorded: the live view read the
  screen's current selection and a reopened thread read
  the thread's recorded model, so replies served by an
  API model could render under the on-device tier title
  "Lightweight", and two replies in one thread could
  carry different stamps while only one model had
  answered. The engine now captures the stamp from the
  provider that served each turn (the router's served
  line when the router switched doors mid-turn), the
  runner stores it on the message record, and every
  render, live or restored, reads the message's own
  stamp.
- Local replies stamp the real model name from its file
  identity (for example "Qwen3.5-0.8B Q4_K_M · Local"),
  never the tier nickname "Lightweight".
- Messages stored before stamps existed carry no stamp
  and render no model line, instead of borrowing the
  thread's or the screen's current model.

## 0.36.60 (build 104) - 2026-12-26
- The built-in privilege bridge, part 2: the in-app
  start flow for Alpha83's own privileged server
  (0.36.59), usable with no computer and no separate
  app. This closes NG35.
- Auto-start is the normal path (David's order,
  2026-12-26, overruling the one-tap design): when
  Alpha83 starts, the privileged server is raised on
  its own from the persisted wireless debugging
  pairing, and a tiny check verifies it is on and
  reports the level it reached (ADB shell or root).
  Alpha83PrivilegeAutoStart.onAppLaunch is the
  launch entry, called from App.onCreate, and its
  checkJson is the verification the surfaces read.
- When the auto-start check fails, a plain popup
  says the hands server did not start, with the
  reason, and gives one button that runs the
  manual start (David's refinement, 2026-12-26:
  "It needs to notify the user it didn't start and
  give them a button. I would rather it all be
  auto though."). When the check passes, no prompt
  or button appears at all.
- The manual flow is the recovery path only, and
  the new Privilege bridge settings screen says so
  in those words: pair inside Alpha83 (turn on
  wireless debugging, open its pair screen, type
  the pairing code into Alpha83), connect, run the
  starter, or start with root where root exists.
  The pairing code is a credential: it is wiped
  after every attempt and never logged, pulsed, or
  stored.
- After a reboot the server is stopped, but the
  next Alpha83 start raises it again from the saved
  pairing; a new pairing is needed only when the
  pairing itself is gone or refused. The settings
  surface carries those honest limits and the
  server's measured level, never a stronger claim.
- New core module 29-privilege-bridge: the flow
  policy and its one-job flow files (pairing,
  connect, starter, restart), with ports, timeouts,
  the server entry, and the server process name as
  named settings in 01-config, and Beacon telemetry
  as event names only.
- U15 stays PHONE-PROOF with rewritten steps: no
  separate Shizuku install anywhere; the pairing
  happens inside Alpha83, and the end test names
  the reported privilege level.
## 0.36.59 (build 103) - 2026-12-26
- Alpha83 has its own privilege bridge, part 1: a
  privileged server built into Alpha83 itself, under
  Alpha83's own names throughout. The server
  (Alpha83PrivilegeServer) starts with shell identity
  through app_process and hands the app a binder
  (Alpha83PrivilegeBinder, interface
  IAlpha83Privilege) through Alpha83's own provider,
  so system calls can run at ADB privilege level
  without the separate external app.
- Level honesty: the bridge measures the server uid
  and the permission (the getUid and checkPermission
  shape) and reports the level it actually has, in
  the Hands settings surface and in diag. App level
  is reported as app level, never as privilege.
- The privileged control path is retargeted:
  PrivilegedControl is the one road for agent input
  and exec, Alpha83's own server is the first
  transport, and the external route remains as a
  fallback transport inside the same privilege
  module (core/29-privilege-bridge), chosen by the
  named privilege_transport setting.
- Launch seam for the auto-start (David's rule,
  2026-12-26: the start is auto triggered when
  Alpha83 starts, with a tiny check to verify it is
  on; no tap): Alpha83PrivilegeAutoStart.onAppLaunch
  runs at app launch from App.onCreate, using the
  persisted pairing, and checkJson returns up or
  down with the actual level and a plain down
  reason, in the shape the next release reads.
- Honest limits, stated in the settings surface: the
  server stops when the phone restarts and has to be
  started again; the guided in-app start flow is the
  next release (0.36.60). ADB level is limited and
  can change with Android versions, and the bridge
  reports its actual level.
- This release closes no parity ledger item. NG35
  flips closed when 0.36.60 lands; the join points
  for the NG35 code on release/0.36.37 are recorded
  in DRIFT-0.36.59.

## 0.36.57 (build 102) - 2026-12-26
- The Pro creation skill (Phase 22 addenda two and three).
  Pros can now be made by a skill, the way skills have been
  made by a skill since 0.36.14: the new pro-creation skill
  sits in the library, and a Propose a new Pro button on the
  Pros list opens its front door in the shell.
- Research first. The skill researches the specialty before
  drafting, distills the findings into the draft's
  instructions, persona, thinking habits, and examples, and
  shows a short research basis with the proposal. A creator
  without the Web capability cannot research, and its
  proposal is marked unresearched in plain words.
- Examples are required on the skill's road. A proposal
  with an empty Examples section is refused with that
  wording and nothing is written. Editor-made Pros may
  still leave Examples empty.
- The pro_creation_mode setting governs Pro-initiated
  proposals: ask (the default) holds the proposal as a
  prefilled editor draft for review and edit; auto creates
  at once with the basis in the creation note. David's own
  word creates in either mode. Creation writes only
  through the Pro store, never edits or overwrites an
  existing Pro, grants nothing against the approvals
  ladder, starts the new Pro at its proposal's strictness,
  and seats nobody in a crew.
## 0.36.56 (build 101) - 2026-12-26
 (0.36.57 records: VERSION 0.36.57 code 101, CHANGELOG, DRIFT-0.36.57)
- The master Pro list (Phase 22 addendum two, part 1).
  Every Pro can now see the roster of all the Pros on
  the phone: name, avatar, and description only. A Pro's
  instructions, persona, knowledge, and memory are never
  on the roster; the roster entry carries no field that
  could hold them. The roster is the same records the
  Pro list shows, and it now rides a Pro's prompt context
  in solo chats, built fresh from the Pro store on every
  turn, so a Pro knows who exists and can ask for help
  by name.
- Crew pull-ins. A Pro in a crew may request that a
  named outside Pro be pulled into the crew, with a
  reason. The new named setting crew_pull_in_mode
  governs the settle: ask (the default) writes the
  request into the crew thread and waits for your tap;
  approval seats the Pro and a join note is written into
  the thread, and a refusal is written into the thread
  too, so the crew sees the answer. Auto seats the named
  Pro at once, with the join noted the same way. A
  pulled-in Pro's memory of the crew reaches from its
  join note onward; joining never backfills the crew's
  earlier talk. New named settings beside the mode: the
  roster switch (crew_roster_enabled), the reason cap,
  and the pending request cap.
- The landing join is in: the pull-in machinery runs
  against the crews core that shipped in 0.36.55, behind
  the same small crew seam. Crew records ride the real
  crew store, a seated Pro gains its pull-in join record
  there, and requests, refusals, and joins are recorded
  as note messages in the real crew thread. The seam's
  branch file store retired at this landing. No parity
  ledger item closes.
## 0.36.55 (build 100) - 2026-12-26
- Crews, the core (Phase 22 Steps 2, 3, and 4). A crew
  is a named group of two or more Pros. The crews list
  and crew editor create a crew from the Pro list, add
  and remove Pros, and reorder them; the listed order
  is the table order. A Pro can sit in several crews at
  once, and deleting a crew removes the crew record and
  its crew threads only.
- Crew conversations are their own thread kind. Every
  message in a crew thread stores its speaker: David,
  or the speaking Pro's id, and the thread reads back
  exactly after a relaunch. One exchange driver beside
  ChatRunner runs the exchange: each Pro speaks from
  its own brain, system prompt, knowledge, tool set,
  and memory mode, stamped per turn through the same
  seams a solo chat uses, and each reply renders under
  its Pro's name.
- Crew talk is full mesh inside the crew and isolated
  at the crew door: a Pro addresses another by name and
  the addressed Pro speaks next, unaddressed turns go
  round in listed order, and a name outside the crew
  never resolves. David can address the whole crew or
  one Pro, by name in the message or by the composer
  pick, and can interject at any point. An exchange
  stops when David stops it, at a natural close, or at
  the named turn cap (crew_exchange_max_turns, default
  40), which writes a plain note into the thread.
- Per-Pro skill access (Phase 22 addendum one): a Pro
  carries a skill access field, the whole live library
  or a chosen set named by name plus source. The
  default is an empty chosen set, which is snapshots
  only, so no existing Pro gains reach. A disabled
  skill, and a changed skill whose new text is
  unapproved, cannot be loaded either way, and the
  tool set ceiling still rules. The Pro editor carries
  the new section.
- Crew memory scoping (Step 4): memories saved from a
  crew exchange record the speaking Pro's id and the
  crew thread, and the recall rule reaches them only
  for the speaker or a member seated at the time.
- Every crew value is a named setting in core/01-config:
  the switch, member caps, the turn cap and its note,
  the labels, and the pull-in and Pro creation modes
  (both defaulting to ask) that the next two releases
  ride. Not in this release: pull-ins and the master
  Pro list (0.36.56) and the Pro creation skill
  (0.36.57).
## 0.36.54 (build 99) - 2026-12-26
- Drafts held for a tap (Phase 21 step 4). When the
  Assistant prepares an outward action and its
  approval ask is refused, expires, or is deferred,
  the finished work is now held as a draft instead of
  dying at the ask: the content, its target, the Pro
  that prepared it, and the run it came from.
- The Drafts list lives in the Assistant home beside
  the brief, with a count of what is waiting. Each
  draft opens to its full content; you can edit it,
  approve it, or discard it. Discarding is final and
  is recorded as discarded, by you, with the time.
- Approving a draft runs through the approvals path
  only: the same ladder decision at the same rung
  under the same BLOCKED floor, the decision lands in
  the approval log, and the send or write runs through
  the same tool or connector call that prepared it.
  There is no path from the Drafts list to a send
  that skips the approvals ladder.
- Drafts carry no expiry. If a target has gone stale
  when a draft is approved, the failure is reported
  in plain words and the draft is kept, marked with
  what failed.
- Every drafts value is a named setting: the switch,
  the open cap, the content cap, the list preview
  size, the list label, and the empty text.

## 0.36.53 (build 98) - 2026-12-27
- Standing jobs (Phase 21 step 3): the Assistant can now
  do a named thing on a schedule, in the MyCo shape. Say
  it in plain words, "every Monday at 8, check my week
  and tell me what is waiting," and the task becomes a
  playbook, written through the existing playbook save
  path, with a job pointing at it. A job can also be
  built on an existing playbook picked from the catalog,
  with its days and time picked in dialogs. A job's body
  is always a playbook; there is no second job format.
- The one new store this phase allows holds each job:
  its name, its playbook reference, its schedule (daily
  or weekly, a time, and days where weekly), its enabled
  flag, and its last-run pointer. The check interval is
  a named setting (standing_jobs_check_interval_ms),
  with the master switch, the job cap, and the name and
  task caps beside it in the settings file.
- When a job comes due and the app next runs, it starts
  as an ordinary agent run under the active Pal and
  produces an ordinary run record. A job that came due
  while the app was closed runs on the next opening and
  says so in its record. No background execution is
  promised or claimed.
- The Standing jobs surface (the Jobs door on the home
  drawer) lists each job with its schedule in plain
  words, its last outcome, and its next due time. Pause,
  resume, and delete live there; they are the user's own
  acts, need no approval, and are recorded in the job
  store.
- Every job carries the approvals ladder: a job run is
  a live run, so a fenced step stops at exactly the rung
  a live run would stop at, and a job never holds a
  standing approval the user did not grant through the
  ladder's own path. The morning brief reads standing
  jobs through the new brief wire (nativeJobsBriefJson);
  this store is the real fill for that line when the
  two releases combine at landing. At this landing the
  brief itself reads the store through the interface it
  shipped with in 0.36.52: app-core's jobs_jni carries
  a store-backed StandingJobs source, and the brief
  assembly uses it whenever the store can be loaded,
  with the playbook-only source kept as the fallback
  from before setup.
## 0.36.52 (build 97) - 2026-12-26
- Phase 21 step 2: the morning brief. Once a day, after
  the time in the new assistant_brief_time setting
  (default 07:30, with the assistant_brief_enabled
  switch default on), the Assistant home shows a brief
  card as its first card, assembled on device from the
  stores the app already keeps: finished and
  interrupted runs since the last brief from the run
  records (interrupted runs named with their last
  step), waiting approvals counted and named by kind,
  a standing jobs line that reads the playbook list
  and reports none scheduled until the step 3 schedule
  store exists, and the active Pro's starters under
  the brief.
- The card speaks in the active Pro's name and is
  marked with its date. It is assembled once per day;
  "Rebuild brief" is the named reassembly action, and
  "Read it to me" speaks the brief through the voice
  out path. On an empty store the brief says so
  plainly instead of padding. Caps for the run lines
  and the approval kinds are named settings
  (assistant_brief_max_runs,
  assistant_brief_max_approval_kinds).
- This release closes no parity ledger item.

## 0.36.51 (build 96) - 2026-12-26
- Project-scoped memory (parity KG31). A memory can
  carry a project scope: saved under a project, it is
  recalled only in that project's context, alongside
  the shared pool; no context ever recalls another
  project's memories. Memories saved without a
  project, and every memory saved before this release,
  are shared.
- The Memory screen shows each memory's scope (Shared
  or Project: name), saves new memories under an
  optional project, and filters the list by project
  with the All, Shared, and per-project pills.
- The remember tool takes an optional project, and
  memory_list can filter by project and names each
  memory's scope.
- New settings: memory_project_scope_enabled (on),
  memory_scope_shared_label, memory_scope_project_label,
  and memory_project_name_max_chars (80).

## 0.36.49 (build 94) - 2026-12-26
- Workspace config documents (NG33). A workspace can
  carry a harness.json or harness.jsonc document that
  layers over the app settings: values it names win
  for that workspace, values it leaves out keep the
  app value. The .jsonc form allows comments and
  trailing commas, matching the original; harness.json
  takes precedence when both exist.
- Trust fingerprint: a document takes no effect until
  you approve its fingerprint on the new Workspace
  config screen (Settings, then Workspace config).
  Any change to the file changes the fingerprint and
  asks again before the new text applies.
- Secret redaction: values that look like secrets
  (API keys, tokens, passwords, and anything under a
  credential-shaped name) show as [redacted] on the
  config screen and in logs, never raw.
- Every bound is a named setting: the file names, the
  256 KiB size cap, the depth and array caps, the
  layer labels, and the master switch all live in the
  settings file as workspace_config values.

## 0.36.48 (build 93) - 2026-12-26
- The agent can now find and change settings by key.
  A new settings catalog is generated from the real
  settings registry: every named setting with its
  key, its kind, and its current value. The
  app_settings_find tool searches the catalog by
  words; the app_settings_change tool sets a keyed
  setting with type checking, and answers unknown
  keys and bad values with the original's refusal
  wordings.
- The change tool is world-acting and rides the
  approvals ladder like the other world-acting
  tools: it ships off in the tool defaults, and
  every change is written to the run record with
  its before and after values. A Settings tools
  section in Tools settings carries the master
  switch, the per-tool switches, and the agent
  settings access choice (off, ask first, allowed)
  from the original.
- Catalog caps and labels are named settings:
  the find result cap, the value display cap, the
  per-call change cap, the text value cap, and the
  page label. Credential-shaped values are never
  shown to the agent and can only be changed by
  the user. Structured settings (lists, maps, and
  nested values) are listed in the catalog and
  read-only for the agent by design.
- Custom sections (NG31) join the same catalog by
  registration: every keyed value in a section you
  made is findable and changeable through the same
  tools. See docs/DRIFT-0.36.48.md.

## 0.36.47 (build 92) - 2026-12-26
- Your own settings sections. The New section button
  in Settings now creates a real section with your
  name for it; it appears in a Your sections group
  beside the built in sections and holds keyed values
  you add, edit, and delete on its own screen. Delete
  the section from the same screen when it is done.
- Sections live in the settings file, so they survive
  restarts, and every limit is a named setting: 24
  sections, 40 character names, 60 keys per section.
- The sections are exposed through the same keyed
  access (section plus key) the built in settings use,
  ready for the agent settings tools in the next
  parity release (NG32). No agent tool ships yet.

## 0.36.46 (build 91) - 2026-12-26
- GitHub sign-in gains the original's second road: a
  personal access token form on the connector screen.
  The pasted token is checked with GitHub before
  anything is stored, a token GitHub cannot name an
  owner for is refused in plain words, and a good
  token is stored only in the phone's key vault.
- The device flow now asks for the original's scope
  set: repo, workflow, and offline access, each
  explained in plain words on the connector screen.
  Offline access is GitHub's refresh road: GitHub
  hands back a refresh token only when the app's
  registration allows expiring tokens, and the
  request now carries the word in the original's
  shape.
- Stored refresh tokens are redeemed now. When a
  GitHub OAuth sign-in nears its expiry, the app
  trades the stored refresh token for a fresh pair
  and stores the new refresh token in place of the
  spent one, so the sign-in renews without asking
  you to sign in again. A failed renewal waits a
  minute before trying again, and never signs you
  out by itself.
- The new roads are named settings: the token form
  can be switched off, and the refresh timing (how
  close to expiry to renew, and the wait after a
  failed renewal) can be changed in the settings
  file.

## 0.36.45 (build 90) - 2026-12-26
- GitHub sign-in now reaches the local toolchain
  (NG29). On every app start and every sign-in state
  change, the signed-in GitHub token is materialized
  into the toolchain files, the same shape the
  original wrote: a token file and a gh CLI hosts
  file, both private to the owner (0600), and a
  global gitconfig carrying a safe.directory entry,
  a default commit identity, main as the default
  branch, and a rewrite that injects the token into
  GitHub HTTPS URLs, so workspace git flows use the
  signed-in account without an interactive prompt.
- Signing out removes the token file and the gh
  hosts file and rewrites the gitconfig without the
  credential rewrite, so public clones keep working.
- The workspace Bash tool now points git and the gh
  CLI at the provisioned files through their standard
  environment settings. The token itself is never
  logged, never sent in telemetry, and never shown;
  diagnostics carry counts and event names only.
- Every provisioning value is a named setting: the
  switch, the toolchain folder, the three file
  paths, the host, the commit identity, and the file
  mode can all be changed in the settings file.

## 0.36.44 (build 89) - 2026-12-26
- A GitHub workspace screen, reached from the GitHub
  connector screen. It imports a GitHub repository
  into its own workspace folder, connects the current
  workspace to a repository, and shows the repository
  state: remote, branch, head, and every change.
- Publishing from that screen: pick the changed files,
  write a commit message, approve the exact change in
  the approval step, and the app commits the picked
  files, pushes the branch, and verifies the push.
  A pull request is a second, separate approval: the
  screen shows the branch comparison first, then opens
  the pull request as a draft unless you say otherwise.
- Publishing ships off. The named setting
  github_workspace_publish_enabled turns it on, and
  every publish and every pull request still needs
  its own approval for that exact call, consumed on
  use, the same two-stage rule as the GitHub write
  tools. Import, connect, and inspect need no approval:
  they are local or read-only.
- Every workspace limit is a named setting: the git
  program and its helper folder, the clone base, the
  workspace API base, the git output cap, the pull
  request comparison caps, and the commit identity
  the publish commit carries when one is configured.

## 0.36.43 (build 88) - 2026-12-26
- Memory writes now refuse what the original
  refused. Saving a fact that is already saved
  answers "Already saved; no duplicate was
  created." and stores nothing new. A near
  duplicate is refused with the saved memory's
  id and the choice to update it instead, unless
  the two really are distinct facts.
- Correcting a memory now needs the exact text
  that is stored. An update based on old wording
  is refused with "Memory changed or
  previous_text is missing. Recall it again
  before updating.", so a stale correction can
  never overwrite a newer one.
- Unused memories decay. Recall prefers memories
  that get used; when the saved count passes the
  cap (400 by the named setting), the lowest
  scoring memories are switched off, never
  deleted, and the Memory screen marks them
  "decayed, not recalled". Recalling a memory
  counts as using it again.
- Every hygiene number is a named setting: the
  switch, the near-duplicate overlap, the shared
  word minimum, the size ratio, the decay
  half-life in days, and the enabled cap.

## 0.36.42 (build 87) - 2026-12-26
- Memory consolidation digests (NG26). Related
  memories now fold into one reviewed digest: the
  Memory screen builds a plan over each cluster of
  linked memories, shows the built digest in a
  review dialog where you can edit it, and only
  your approval replaces the originals with the
  digest. If a memory changed after the plan was
  built, approval refuses and folds nothing. The
  originals stay saved under the digest and can be
  restored from the same screen; forgetting a
  digest removes its originals with it.
- The memory map (NG26). The Memory screen shows
  the folder-hub graph of your memories: one hub
  per folder with its count, and the links between
  memories that talk about the same things, with
  strengths. The agent gets the same data through
  the memory_graph tool, plus consolidation_plans,
  consolidate_memories, and restore_originals
  tools under the approvals ladder.
- Every consolidation value is a named setting:
  the master switch, the 24 hour review period,
  the smallest cluster (3), the digest size cap
  (20,000 characters), the digest headings, and
  the graph's link cap and strength floor.


## 0.36.41 (build 86) - 2026-12-26
- Memory now has sections, the way the original does.
  A memory belongs to Chat, Code, or Shared. Recall in
  Chat reaches Chat and Shared memories; recall in Code
  reaches Code and Shared. Two named switches can open
  cross recall each way, and each section has its own
  switch beside the master memory switch.
- A memory can be private to one Pro. Only that Pro
  recalls it; other Pros and the owner level view see
  the shared pool only. The Memory screen shows each
  memory's section and, for a private memory, which
  Pro it belongs to, and its Move action changes both.
- Memories saved before sections existed load as
  Shared with no owner, so everything already saved
  keeps working exactly as before. Exports carry the
  section and owner, and older export files still
  import into the shared pool.
- The Memory screen gains a Recall preview card: pick
  a section and an optional Pro id, type a topic, and
  see the exact block that viewer would recall.
- Every section name, label, switch, and the Pro id
  length cap is a named setting.

## 0.36.40 (build 85) - 2026-12-26
- Task cost budgets are enforced now (NG15 part 2,
  closing NG15). The original's ModelPrices is
  ported into the cloud brain core: a model's price
  is found on the local road first (on-device models
  cost nothing), then the model catalog's published
  prices, then the ported static rate table, then
  name heuristics, with the heuristic rates and the
  cache price multipliers as named settings. Each
  step's reported usage is priced as it lands
  (cached and cache-write tokens at their own
  rates, DeepSeek doors at half price off-peak),
  the running cost rides in the task budget record
  beside the token and time totals, and the run
  pauses with the plain reason "Estimated cost
  limit reached" when the cost limit is reached,
  exactly like the token and time limits. The
  resumed run pre-checks the persisted cost before
  sending anything.
- Compaction calls are priced and counted toward
  the task budget too, matching the original.
- Fixed: agent steps against a remote provider
  never carried the door's reported usage into the
  step report (the step path in ChatEngine did not
  take the usage snapshot the chat path takes), so
  token spend fell back to an estimate and cost
  stayed at zero. The step path now snapshots the
  provider's reported counts the same way, and
  clears them at step start.
## 0.36.39 (build 84) - 2026-12-25
- The cold start shows one logo now. Before this
  release the phone first showed the still launcher
  icon on the system splash screen, then the animated
  emblem, then the app. The opening activity now
  carries a theme whose splash is plain black with no
  icon, so the first thing on screen is the animated
  emblem fading in from black, and then the app.
- The opening animation is shorter. The emblem clip
  runs 4.50 seconds, down from 7.00, keeping the
  fade-in and the full edge glow sweep.
- The animated emblem shows a fifth larger on the
  opening, at 120 percent of its natural size.

## 0.36.38 (build 83) - 2026-12-25
- The update check runs on a foreground cadence
  now, the way the original does. Every time the
  app comes to the front, a check is scheduled
  two seconds after the resume. A failed check
  retries inside the same foreground session,
  after ten seconds and then after thirty, and
  stays silent: nothing pops up, the failure is
  written to the diagnostics log only. Only a
  successful check earns the sixty second
  cooldown, so backgrounding and returning inside
  a minute costs no network call, and a failure
  never earns a cooldown. A download or verify
  already in flight, or a ready or refused update
  already on record, counts as a successful check
  and is not refetched.
- The update pop-up renders the changelog the way
  the original does. The offered version carries
  its size in megabytes with one decimal when the
  feed gives a byte count. A "What's new" heading
  stands over the notes, and empty notes read "No
  release notes provided." Links inside the notes,
  written as markdown links or as plain web
  addresses, are tappable and open in the browser,
  and relative links resolve against the releases
  base. A Release page link opens the release the
  feed names, and the failed shape offers the same
  link when a release is attached. Download
  progress reads in the same one decimal format.
- The feed carries one new field, releaseUrl, the
  release page for the pop-up's link; the publish
  script writes it from this release on.
## 0.36.37 (build 82) - 2026-12-25
- Updates gain an installation method choice, the
  way the original offers it. Settings shows an
  "Installation method" dropdown with four values:
  Automatic, Root, Shizuku, and Android installer.
  Automatic tries an already-authorized silent route
  first and opens the Android installer when none is
  available. Android installer is the route the app
  has always used. Picking Root or Shizuku when that
  route is not connected answers in plain words that
  the selected method is unavailable, and never
  silently falls back. The system installer route
  now checks first whether installs from this source
  are allowed, and when they are not it says so and
  opens the setting to grant it. A silent install
  through Root or Shizuku is built and dispatches
  when the route is authorized, but it is not proven
  on a real phone yet: it is marked PHONE-PROOF in
  the parity ledger until it is exercised on a phone
  with Shizuku installed and paired.

## 0.36.36 (build 81) - 2026-12-25
- Memories have organisation now, the way the
  original keeps them. Every memory carries a
  category (Profile, Preference, Project, Decision,
  or Fact, which is also its built-in folder), a
  custom folder when you put it in one, a pin, an
  on or off state, trigger words, and an Only when
  triggered flag. Custom folders can be created,
  renamed, and deleted from the Memory screen;
  deleting one moves its memories back to their
  category folders and deletes nothing. A disabled
  memory is never loaded into a chat. A trigger-only
  memory loads only when one of its trigger words
  comes up, and pinned memories load first. Memories
  saved before this release keep their text and gain
  the plain defaults: Fact, no custom folder,
  unpinned, on, no trigger words.

## 0.36.58 (build 79) - 2026-12-26
- The built-in provider is now named Alpha83 everywhere
  it shows: the provider list card, the preset catalog,
  and the anonymous attribution title sent to the free
  doors. Stored provider records that still carry the
  old default name are renamed on load, in the same
  migration shape as the 0.36.8 feed move. Plumbing ids
  and stored keys are unchanged.
- The user agent the app sends on the built-in
  provider's wire requests now reads Alpha83.
- The anonymous referer sent to the free doors no
  longer names a third-party project page. It is the
  new harness_anonymous_referer named setting, default
  https://pulse.itak.live/feed/, read by the core and
  the shell from the one config surface.
- Live code comments that named the original project
  now say "the original design" instead. Historical
  docs keep the old name; they are the project's own
  record and do not ship in the APK.
## 0.36.35 (build 80) - 2026-12-25
- Part 2 of the research and image parity item
  (NG18), which closes it: the hidden mid-turn
  notes and the post-answer nudges, standing on
  the 0.36.34 substrates.
- Hidden notes: after a tool batch in a Chat turn,
  when the turn still owes reading for its depth,
  or an Always-images chat has found no picture
  yet, a short bracketed harness note rides the
  next request on the newest tool result, in the
  copy sent to the model only. The stored thread
  and the on-screen tool card keep the executed
  result byte for byte.
- Research nudge: an answer written before the
  turn's depth minimum is read does not commit.
  The draft is pulled back off the screen, kept
  in the history, and a note in the history asks
  for the remaining pages to be read first, with
  inline citations. Up to two nudges per turn
  (a named setting); the next answer commits.
- Image nudge: in an Always-images chat, a first
  answer, or any answer of 400 or more
  characters, with no picture does the same:
  pulled back, and the history asks for a picture
  to be found and the full answer given again.
  Once per turn (a named setting). Shorter later
  answers commit as they are.
- Answer nudge: a reply that ends with thinking
  but no visible answer now gets the nudge as a
  plain message in the history and the turn
  continues, the original's carriage, replacing
  the hidden system note retry for that case.
  Empty replies with no thinking keep the older
  retry shape.

## 0.36.34 (build 78) - 2026-12-25
- Part 1 of the research and image parity item
  (NG18): the substrates the nudges stand on. A
  chat turn now carries a search depth: Instant,
  Deep, Deep research, or Max research. Each
  research depth names how many pages a turn must
  read before answering (2, 5, and 8, each a named
  setting that can be changed). Web search and
  page reads now count against one per-turn source
  budget: distinct result addresses claimed and
  distinct pages read, counted once each, and the
  counters are written to the diagnostics line
  after every web tool runs.
- Chats gained an image frequency pick: Never,
  Sometimes, or Always, with App default inheriting
  the app-wide image setting. The pick lives on
  the chat itself, next to its thinking pick, and
  the chat details sheet shows both new picks and
  cycles them on tap. A run's begin now carries
  the chat's depth and its resolved image
  frequency, so the core and the loop read the
  same values the sheet shows.
- Nothing changes what a chat does with these
  values yet: the hidden mid-turn notes and the
  post-answer nudges that read the budget and the
  frequency land in 0.36.35, the second half of
  NG18.
## 0.36.50 (build 95) - 2026-12-26
- Workspace notes: the workspace now has its own
  memory system, separate from your saved memories,
  closing parity item KG30. Notes live as plain
  files you can see in the workspace: a core notes
  file at .harness/memory.md and one file per topic
  under .harness/memory/.
- Four new workspace tools ride the workspace tool
  family: NoteWrite writes the core notes or a
  topic note (append or replace), and NoteRead,
  NoteList, and NoteSearch read them back. Writing
  a note is a world-acting action, so it follows
  the same approval rungs as writing a file, and
  its switch ships off like the other writing
  tools; the three reading tools ship on.
- When a run works in the workspace, the core
  notes ride into its context automatically, with
  the topic names listed; a topic's full text
  loads only when the run reads or searches for
  it. Chats outside the workspace never see the
  notes, and one workspace's notes never appear
  in another.
- The core notes are capped at 8,000 characters
  and 120 lines, topic notes at 40,000 characters,
  and every cap, folder name, and switch is a
  named setting, including the new
  workspace_notes context cap.
## 0.36.33 (build 77) - 2026-12-25
- History hygiene before every model request. The
  copy of the conversation sent to the model is
  shrunk each round: the newest 6 tool results stay
  word for word, and an older tool result longer
  than 4,000 characters is cut to its head and tail
  with a marker that says how much was omitted and
  how to get it back. The conversation on screen
  and in storage always keeps the full output.
- A new read_tool_output tool reads an earlier tool
  result back from this chat in pages, so text the
  marker omitted is one call away, with the page
  footer saying where the next page starts.
- Old images are kept to a budget of 2 per request,
  counted newest first. The photos in the newest
  user message and the images from the freshest
  tool batch always go in full and count against
  the budget; older images past it are left out of
  that request only, with a note in their place.
  Saved image files are never deleted.
- Every hygiene limit is a named setting: the
  switch, the verbatim count, the truncation size,
  the image budget, and the read_tool_output page
  caps can all be changed in the settings file.

## 0.36.32 (build 76) - 2026-12-25
- Compaction now works the way the original does.
  When older messages fold, the conversation is
  flattened to a plain transcript and cut into
  capped chunks; each chunk is summarized by its
  own bounded call, and the chunk summaries are
  merged round by round until one summary remains
  to carry forward. No single call ever sees the
  whole fold set at once.
- Every summary call is bounded by the model's
  window: the input cap and the reply budget are
  derived from the window under named settings,
  and a window too small to compact refuses in
  plain words instead of guessing.
- A summary that comes back empty, too large, cut
  off, filtered, or as tool calls instead of text
  now fails the compaction with a plain reason
  naming the way out, instead of silently dropping
  the oldest messages. A summary call that fails
  outright is still retried once, and the marked
  fallback trim still covers repeated call
  failures.
- While a fold runs, the run shows its progress:
  "Summarizing chat · part N" while chunks are
  summarized and "Combining summaries · part N"
  while they merge.

## 0.36.31 (build 75) - 2026-12-25
- A task can carry its own budgets now, set per chat
  in Context & limits, on the Limits tab: a total
  token limit and an active time limit in minutes.
  Leave a field blank for unlimited; budgets are off
  until you set one. When a run reaches a limit it
  pauses before the next request or action and the
  run record says why in plain words, "Token limit
  reached" or "Time limit reached", with the spent
  totals beside it. What a task has used is saved
  with the run as it goes, so killing the app and
  resuming keeps the spent tokens and time; resuming
  a task whose limit is already reached pauses again
  at once, and raising the limit first is the way
  back in. The Limits tab also takes an estimated
  cost limit and saves it with the task; cost
  enforcement arrives with the pricing work in the
  next budgets release. The per-turn token budget is
  unchanged and stays its own setting.

## 0.36.30 (build 74) - 2026-12-25
- A run now retries a step that fails for a passing
  reason instead of giving up on the first failure
  (NG14). A server error, a timeout, a dropped
  connection, or words like "overloaded" or "try
  again" earns up to three more tries of the same
  step, waiting about 1, 2, then 4 seconds with a
  little random spread. A failure that already
  produced words, thinking, or a tool call is never
  retried, so nothing is ever shown or done twice.
  Real refusals, a bad key, and a bad request still
  fail at once.
- The free models' temporary rate limit takes a
  slower road: up to six tries on a 2, 4, 8, 12, 15,
  20 second ladder, and when the door names a wait
  in its answer the wait is at least that long, up
  to 30 seconds. A used-up free allowance is not
  retried at all. Every retry is written into the
  run record with its step, its number, its wait,
  and its reason, and a failure that only ran out
  of retries says it could have been retried.
- Local models and router-managed fallback runs
  keep the old behavior: no step retries. A stall
  on a self-hosted door is final too, because
  resending would only restart the work.

## 0.36.29 (build 73) - 2026-12-25
- The agent loop learns a model's real context
  window from the door that serves it. When a door
  rejects a request as too long and names a smaller
  window ("maximum context length is 32768 tokens"),
  the loop parses that limit, compacts, and sends
  again under the learned window, and the window is
  saved per provider and model, so later runs budget
  against it from the first request. A door's own
  token count for a rejected request also moves the
  compaction trigger earlier when it runs ahead of
  the loop's estimate. Recovery is capped at two per
  run, a named limit under 4,096 tokens is treated
  as noise and never learned, and "too many tokens
  per minute" is a rate limit, never an overflow:
  it takes the limit path and learns nothing.

## 0.36.28 (build 72) - 2026-12-25
- Local models can now search Hugging Face. The
  Explore tab carries Curated and Hugging Face
  source chips for both the GGUF and Safetensors
  formats. The Hugging Face source searches the
  hub as you type, with Popular, Trending, Newest,
  and Most liked sorts, a Fits my phone filter that
  starts on, and a Load more button that pages by
  25. Each result shows its name, its author, its
  downloads and likes, its parameter count when the
  hub or the name carries one, an About size for
  safetensors weights, and a Should fit or Likely
  too large badge from the hub fit estimate against
  this phone. Gated and private repositories never
  appear, because they need a login this app never
  asks for. View files lists the repository files;
  picking a GGUF file downloads it through the
  normal link download flow and lands it in My
  models. Safetensors files are listed but stop at
  a plain note, because conversion on the phone is
  not built yet.
## 0.36.27 (build 71) - 2026-12-25
- A Pro carries two new sections. Examples holds
  worked examples that show the Pro what good work
  in its specialty looks like, up to 16,000
  characters. Thinking habits holds how the Pro
  reasons, what it checks first and when it asks
  instead of guessing, up to 2,000 characters. Both
  ride into the Pro's instructions when it answers,
  habits first, then the examples. Pros saved
  before this release load with both sections
  empty and work exactly as before.
- The Pro editor's long text sections are easier
  to fill. Description, Instructions, Examples,
  Persona, Thinking habits, and Starters each have
  a Paste button, an Upload file button that reads
  a text file in, and a live count of characters
  against the section's limit with the estimated
  token count beside it. A paste or a file that
  would pass the limit is refused in a plain box
  naming the limit, and the section keeps what it
  held.
## 0.36.26 (build 70) - 2026-12-25
- The two modes have their real names now. The
  home screen's two halves read Code and
  Assistant, and the plain conversation side is
  called Assistant everywhere it is named as a
  mode: the run environment line, the settings
  rows, and the attach refusals. A single
  conversation is still a chat, and chat tools
  keep their name; only the mode was renamed.
- Pals are Pros now. The list, the editor, the
  picker wording, and every helper text and
  popup that named the feature say Pro: New Pro,
  Built-in Pros, Your Pros, Save Pro. A Pro saved
  before this release is the same record after
  it; nothing about the stored data changed,
  only the words on the screen.
## 0.36.25 (build 69) - 2026-12-25
- Custom thinking levels are yours to shape now. The
  Thinking menu on the current model's card gains
  "Customize thinking" and "Add thinking level": the
  editor lets you name your own reasoning levels for a
  model (lowest to highest), reorder or remove them,
  and, under Advanced request mapping, write a CEL
  mapping that decides exactly which request fields
  each level sends, with a live preview of the fields
  per level. A mapping that does not work is refused
  in a plain box saying why, in the evaluator's own
  words. "Use defaults" removes your config and the
  model's own ladder returns. Your levels apply on
  the wire with the next message, and a config belongs
  to the exact provider address and model it was made
  for: the same model on another provider keeps its
  own.
## 0.36.24 (build 68) - 2026-12-25
- Thinking on this device is real now. The
  thinking level you pick for a model that runs
  on the phone itself used to change only what
  the picker showed; the engine never heard it.
  Now the pick reaches the model's own template
  when the template supports it: Off renders the
  prompt with thinking turned off, and High
  renders it with thinking on, exactly the way
  the model's maker wrote the template to
  behave. A model whose template has no
  thinking switch behaves just as it did
  before, and the picker says thinking on this
  device follows the model's own template.
  When thinking is on, the model's reasoning
  stays in its Thought section instead of
  spilling into the answer, the same as it
  already did when the model opened its own
  thinking.
## 0.36.23 (build 67) - 2026-12-25
- Gemini models get their own wire. A provider can
  now be typed with the request format it speaks:
  chat completions, Anthropic messages, OpenAI
  responses, or Gemini. The Add provider list's
  Anthropic and Gemini rows now connect for real
  with the right address, format, and first model,
  and the provider form has a Request format picker
  for any provider you add or edit. A Gemini
  provider lists its models, sends in Gemini's own
  shape, and streams the reply back, key in the
  header Gemini expects.
- Thinking levels now reach Gemini in its own
  shape. Gemini 2.5 models take a thinking budget
  (Pro asks for at least 128 tokens of thought at
  the lowest level and up to 32,768 at Max, and
  offers no Off, exactly as Gemini's own rules run;
  the flash models offer Off as a budget of zero),
  and Gemini 3 models take a thinking level word.
  The level picker shows the same ladder on a
  Gemini provider as anywhere else.
- A wrong "no reasoning control" verdict is fixed.
  For some models the picker could say the model
  has no reasoning control when it does: the app
  borrowed a capability verdict from a different
  provider's catalog entry for the same model name.
  Capability facts now come only from the model's
  own provider entry, the way the catalog is meant
  to be read.

## 0.36.22 (build 66) - 2026-12-24
- Attaching a file in chat is real now. The "Any
  file" row in the attach sheet used to open a
  stale page saying the feature arrives later; it
  opens the file picker instead. Pick a text file
  and its words ride with your message so the
  model can read them; pick a PDF and its text is
  pulled out the same way documents are read
  elsewhere in the app. A file too large to read
  in chat, or a kind chat cannot read, is refused
  in a plain box saying why. The sent message
  shows a chip with the file's name, and the
  folded text stays folded.

## 0.36.21 (build 65) - 2026-12-24
- The update download box stands its ground. While
  an update downloads, the box now appears in the
  middle of the screen as a clear card framed in
  the logo's green-to-blue gradient, with the
  progress bar filled in the same colors. Tapping
  outside it or pressing back no longer slips it
  into the background: it stays until the download
  finishes, when it hands over to the usual install
  prompt. Its one button, Cancel, closes the box;
  the download itself keeps running and the box
  comes back from the Updates row in Settings.
- The model name at the top of the page is slim
  now. The wide bar-wide pill is gone: the pill
  fits its words, and the words are the model name
  and its quant, plus where the model runs, for
  example "Qwen3.5-0.8B Q4_K_M · Local" on this
  phone or the model's name and "API" for a
  provider model.

## 0.36.20 (build 64) - 2026-12-24
- Thinking levels now reach Claude and OpenAI
  Responses models in their own native shape. On a
  Claude model served on the Anthropic wire, your
  picked level arrives as the thinking setting that
  wire expects: adaptive thinking with the effort
  level for current Claude models, a thinking token
  budget for the 3.7 line, and a clean off that sends
  the disabled setting and nothing else. On a model
  served on the Responses wire, your level arrives
  as the reasoning effort that wire expects, with
  the reasoning summary turned on and encrypted
  reasoning content requested, except at Off, which
  sends the plain none effort. A model whose family
  manages its own reasoning on those wires sends no
  fields, exactly as its provider expects.

## 0.36.19 (build 63) - 2026-12-23
- Your emblem opens the app. On a cold start, the
  animated emblem plays once on black, then the app
  lands where it always landed, home screen or the
  first-run setup offer on a new phone. A tap skips
  the rest of the opening, and returning to the app
  from something else never replays it.

## 0.36.18 (build 62) - 2026-12-23
- No visible change. A new internal module lands:
  the reasoning mapping evaluator, the engine a
  later release's custom thinking editor will use
  to turn a model's own reasoning level names into
  request fields. It reads a short expression
  against one chosen level and produces the fields
  to merge into the request, under hard structural
  limits on what an expression may do (length,
  nesting, size), with every refusal in plain
  words. Nothing in the app calls it yet; it is
  proven by its own test corpus, including every
  request shape the built-in reasoning rules
  produce. Detail in docs/DRIFT-0.36.18.md.
## 0.36.17 (build 61) - 2026-12-23
- Thinking is a ladder now, not a switch. The
  Thinking control on the current model's card in
  the model picker shows the level your pick
  resolves to for the model you have selected, with
  plain detail lines under it. Tapping the row opens
  the levels that model actually offers: Off,
  Minimal, Low, Medium, High, X-High, and Max. Your
  pick is stored as a level and is never rewritten;
  when you change models, the same pick is resolved
  against the new model's own levels, stepping down
  to the nearest level it offers, and the row says
  so ("Requested X-High, Using High") instead of
  silently changing your setting.
- Every model speaks for itself. Levels come from
  the model catalog and from what each provider
  reports about its own models, so a model with no
  reasoning control says exactly that, a model that
  only turns thinking on or off offers just that,
  and budget models show their thinking token
  budget. Router doors (OpenRouter, Kilo) receive
  the structured reasoning object; other chat doors
  receive the fields their model family documents.
  The old on/off shape the app used to send is gone.
- Your current setting carries over: if thinking
  was on, your level is now High; if it was off, it
  stays Off, per chat and overall, exactly as you
  left it.
- A Pal's thinking level now applies to agent runs
  as well as chats (runs used to ignore it), and a
  Pal can carry any ladder level. Summary calls the
  app makes for itself never reason.
- On-device models show the same ladder display
  (On/Off), and the row still says the on-device
  engine manages its own thinking: the engine
  cannot take a thinking instruction yet, so the
  local pick is display and resolution only for
  now. That binding is a named follow-up release,
  not a silent gap.
## 0.36.16 (build 60) - 2026-12-23
- Onboarding stays done. Finishing the first-run
  setup, or leaving it partway, is now remembered:
  a user who skipped setup and never downloaded a
  model or connected a provider is no longer
  offered the welcome flow again on every cold
  start. The app also remembers that a model on
  the phone has matched its catalog once, so a
  future update that changes a catalog entry's
  size cannot mistake a model you already have
  for a missing one and send you back to setup.
## 0.36.15 (build 59) - 2026-12-23
- A Pal's tool set now restricts. Before, a Pal
  with a small tool set still got every tool the
  app would normally hand a run. Now, when a Pal
  names its tools, a run (coding runs and plain
  chats alike) gets exactly the named tool
  families and nothing more: a tool outside the
  set is not offered, and if a model asks for it
  anyway, the run refuses it and says so on the
  card. Pals that do not name a tool set,
  including the built-in Aide, Coder, and
  Researcher, are unchanged.

## 0.36.14 (build 58) - 2026-12-23
- Playbooks grow their missing half. A playbook
  can now carry extra files (references,
  templates, scripts, and assets folders), and
  the model can open them by name, run a
  playbook's own script through the shell tool,
  and read a playbook in full, frontmatter and
  all.
- Playbooks can live in the workspace too, in
  its .harness/skills folder, and a workspace
  copy wins over your own copy of the same
  name, which wins over the built-in one.
- Foreign playbooks fit in: skill files written
  for other harnesses keep their extra fields,
  their $VARIABLES are filled in, slash
  commands take arguments, and @file mentions
  inline the file's text. A playbook's
  allowed-tools list is kept as information;
  it never approves a tool by itself. Only
  your own Always answers do that.
- Each playbook has its own on/off switch on
  the Playbooks screen, with categories,
  search, and filters. A playbook can say the
  model may not start it on its own, or that
  it is not a slash command.
- The agent can write playbooks now: create a
  new one from a full SKILL.md, patch one with
  an exact find-and-replace, or delete one of
  yours. New playbooks you ask it to write are
  live right away.
- New built-in playbook: the capability
  router. Ask which skill, tool family, or
  connected account fits a job and it answers
  from the real lists, reading the full
  definition before it describes anything, and
  names the points where a person has to
  decide. It recommends; it never runs
  anything itself.
- All eleven built-in playbooks are rewritten
  in the shared skill format: the description
  says what the skill does and when to use it,
  and requirements are declared up front.

## 0.36.13 (build 57) - 2026-12-23
- The Thinking switch now sits on the current
  model's card in the model picker, under a
  divider, instead of in a section of its own at
  the foot of the sheet. It works exactly as
  before: the same This chat and All chats scopes,
  the same state line, and the same note when the
  on-device engine manages its own thinking. Other
  models' cards do not carry a switch.
- The picker's bottom section is gone: the "For
  all chats" summary line, the current model's
  name and provider row with its details button,
  and the "Current model" button row are removed,
  and nothing replaces them. The sheet now ends
  with the options row.
- The top bars are smaller. The home top bar and
  the chat header are 40 dp tall with 36 dp
  buttons, and the model name sits in the same
  compact pill on both screens. Buttons elsewhere,
  the composer's included, keep their size.

## 0.36.12 (build 56) - 2026-12-23
- One free provider, named Harness. The separate
  Kilo and Pollinations entries are gone. Harness
  pools the free models: it starts with
  kilo-auto/free and openai-fast, refreshes its
  list from Kilo's free models that support tools,
  and always keeps the Pollinations model last.
  Pooled models answer with no key and no account.
  A model you add yourself is checked once to find
  which wire shape it speaks (chat, Anthropic, or
  Responses), and the app remembers the answer, so
  later chats go straight there. If a model you
  had picked is no longer offered, the app quietly
  moves you to the first pooled model instead of
  failing, and says plainly when a model is no
  longer available.
- Add your own model IDs. Every provider's section
  in the model picker now has a "Custom model"
  entry: type any model ID the provider serves,
  tick "Reasoning model" if it thinks, and it is
  added at the top of that provider's list and
  selected at once. Custom models carry a Custom
  tag and a remove button, and they survive
  restarts.
- The free shelf now routes through the Harness
  pool in pool order.

## 0.36.11 (build 55) - 2026-12-23
- Runs survive. Every run now writes a heartbeat
  into its own record as it goes: the step it is on
  and when that step started, refreshed on a timer
  while it works. If the app dies mid-run, the next
  start marks the run interrupted in the open, with
  the last step named, and the chat shows an
  interrupted card for it. Resume picks up from the
  last checkpoint with the run's tool ledger and
  plan marks intact, so a finished step is not run
  twice. A run can no longer end as done without a
  report written into its own record, and a run
  with child runs cannot be called finished while
  a child is unaccounted for.
- No clock kills work any more. The Bash command
  deadline, the tool host deadline, the provider
  first-token watchdog, the transcription deadline,
  and the total deadlines on web and forge requests
  are gone: a call runs until it finishes or you
  stop it. The old deadlines survive only as notice
  thresholds that note in the diagnostics that work
  is still running. The run bar shows the step you
  are on and how long it has been there.
- The update pop-up tells the truth now. It shows
  the real state of an update at all times, and
  turning the phone during a download shows the
  download still in flight instead of offering the
  same update again. A real progress bar, with
  percent and megabytes, sits on the pop-up and on
  the Settings Updates row, through downloading and
  checking, up to the install prompt.
- Compaction cannot loop in silence. Folding old
  messages only counts as progress when new tool
  results or new writes landed since the last
  fold. After 3 folds in a row with no progress
  (the named setting compaction_no_progress_limit;
  0 turns the guard off), the run stops as failed
  with the reason written into its own record.

## 0.36.10 (build 54) - 2026-12-23
- Documents are built in. A Pal's knowledge can now
  come from a PDF or a photo of a document, not
  just pasted or picked text: the editor's file
  picker takes text files, PDFs, and images, and
  the words land in the Pal's knowledge with the
  same limits and the same citations as text.
- Scanned pages are read by OCR. The two OCR model
  files download themselves in the background after
  install (about 98 MB, each checked against its
  recorded hash) and are never part of the app
  download. A page is sent to OCR only when it has
  no text layer of its own. A password-protected
  PDF, and a page that needs OCR but holds no
  readable image, are refused in plain words with
  nothing added.
- The agent can make PDFs. Make PDF joins the
  workspace tools (off until you turn it on in
  Chat tools, and it asks first like Write): the
  agent gives a title, headings, paragraphs,
  bullet lists, and simple tables, and a real PDF
  lands in the workspace.
- The feed size cap is 140 MB now, raised from
  100 MB at David's call on 2026-12-23 so the
  documents build ships whole. This build is
  133,797,866 bytes.

## 0.36.9 (build 53) - 2026-12-22
- Parity batch 2 (docs/PARITY-LEDGER.md tracks the
  campaign): the remaining placeholders, the
  Chat-mode empty state, and chat search at the
  original's fidelity.
- Settings labels are honest now. The Chat
  settings, Coding, Live Mode, and Background &
  notifications rows no longer cite phases that
  shipped; each says in plain words what exists
  and where it lives. The Web search row opens
  Chat tools, where its switch and endpoint live.
  The Updates row names the feed door your
  settings point at, not GitHub.
- The Context & limits sheet saves for real.
  Each chat can carry pinned instructions and a
  saved summary, plus a Remove older context
  switch; all three are stored with the chat and
  stand over its next turn. The Recovery tab
  shows the real auto-continue switch (the same
  one as on the Approvals screen), the real
  approval expiry time, and plain words about
  how resume works. The slots that promised
  settings nothing saved are gone.
- The Voice & speech screen no longer offers
  on-device transcription as a choice: it is not
  built yet, and the screen says so. Dictation
  uses the server door.
- Chat home has its own empty state: the active
  Pal's name, description, and starters, or four
  built-in starters that fill the message box
  instead of sending. The Code home is unchanged.
- Chat search matches like the original: word
  mode, where every search word must match the
  start of a word in the message; a Contains
  text mode for plain substring matching; and a
  Messages section under the chat list with
  highlighted snippets of about 180 characters.
  Tapping a result opens the chat at that
  message.
- core/17-local-api now says plainly in its own
  docs that it is the Phase 15 placeholder: no
  local API exists yet, and nothing listens on
  localhost.

## 0.36.8 (build 52) - 2026-12-22
- The update feed moves home. Alpha83 now checks
  for updates on David's own server
  (pulse.itak.live) instead of GitHub Releases.
- Installs that never changed the feed setting
  are switched over on their own the first time
  this build loads their settings. An address
  you set yourself is left alone.
- This build shipped from both doors: the GitHub
  feed carries it so builds still looking there
  find it, and the server door carries it as its
  first release. From here on, releases publish
  to the server door, and the GitHub feed stays
  frozen at this build as the bridge.
- One stale label rides along: the Settings
  Updates row still says "Check GitHub Releases"
  in its small print. The check itself goes to
  the server; the words are fixed in a later
  build.

## 0.36.7 (build 51) - 2026-12-22
- Parity batch 1, the Pal cluster (the parity
  campaign's first release; docs/PARITY-LEDGER.md
  tracks it). Pals become full agents like the
  original's: the record and editor now carry
  avatar, description, persona, thinking level,
  capability toggles, memory mode, shared
  history, starters, knowledge files, and skill
  snapshots, all capped at the original's limits,
  and the library is capped at 24 of your own.
- Knowledge retrieval with citation: a Pal with
  knowledge files can be asked in chat, and it
  looks the answer up in its files and cites the
  file and passage it came from.
- Every Pal row gains Start: a chat started with
  that Pal, carrying a snapshot of the Pal's full
  setup, so later edits to the Pal never change
  a chat that already started. Duplicate joins
  the row menu: a full copy under a fresh id,
  opened in the editor.
- Two quiet fixes from the sweep's unread pile:
  a run's approval rung now takes the active
  Pal's strictness as its floor, and the memory
  and skills tool families a Pal can name are
  registered, so a Pal asking for them gets them.

## 0.36.6 (build 50) - 2026-12-22
- Phase 17: output rules, enforced by the
  harness. The no em dash rule stops being
  advice to the model and becomes a filter
  the app runs itself. A new module
  (core/26-output-rules) cleans em dashes
  and double hyphens out of completed reply
  prose before it is stored and shown:
  clause dashes become commas, a dash
  ending a paragraph becomes a period, and
  code blocks, inline code, links, and
  file paths are never touched. Chat
  replies and run summaries are filtered;
  speech reads the same filtered text, so
  what is spoken matches what is on
  screen. Two switches on the Voice &
  speech screen, both on by default:
  Output rules (output_rules_enabled) and
  No em dashes in replies
  (output_rule_no_em_dash). Off returns
  the old behavior byte for byte.
- The signing keystore password moved out
  of the tracked files (it was a literal
  in build.sh and SIGNING.md, the law
  audit's security finding). It now lives
  in a 600-permission file outside the
  repo; build.sh and release.sh read it
  from there and stop with a plain message
  when it is missing. No rotation, at
  David's decision; the value remains in
  git history and DRIFT-0.36.6 says so.
  Detail in docs/DRIFT-0.36.6.md.

## 0.36.5 (build 49) - 2026-12-22
- Two fixes from the drift sweep against
  the original harness, both in the
  trust-what-you-are-told department.
- Code runs now really carry what they
  are charged for. The memory recall and
  the loaded playbook used to reach a run
  by a side door, counted twice and able
  to slip away without the record
  noticing. Now the run's own opening
  message carries every standing part it
  is charged for (identity, the run's
  facts, the skills list, recalled
  memories, a loaded playbook), the
  charge is figured from the words
  themselves, and if the budget trims a
  part, the words that ride are trimmed
  to match, with the trim written in the
  run's record.
- The updater now checks what it
  downloads. Every update file is matched
  against the fingerprint (SHA-256) the
  update feed publishes for it, and its
  signing key is compared against this
  app's own key, read from the phone at
  the moment of the check. A file that
  fails either check is refused, deleted,
  and the refusal pops up in plain words
  naming what failed. A feed that does
  not publish a fingerprint is refused
  too: no fingerprint, no update.

## 0.36.4 (build 48) - 2026-12-22
- The chat and home top bars are simpler:
  the GitHub shortcut button and the
  folder button are gone, and so is the
  Thinking pill. Sign-in still lives in
  the quick menu (the three dots) and in
  Settings; the workspace lives in the
  Tools screen.
- Thinking now lives in the model picker.
  Open the picker and the Thinking switch
  sits at the bottom, over the current
  model line. It applies the way the
  picker already scopes: for all chats,
  or for this chat only.
- With Thinking off, an API model's
  requests now carry the thinking-off
  signal, so doors that speak it stop
  spending on hidden thinking. The
  on-device engine still manages its own
  thinking, as it always has.

## 0.36.3 (build 47) - 2026-12-22
- The app now knows your words often come
  from dictation. Every run and every chat
  carries a standing note telling the model
  your words are a voice transcript, not
  exact words: read a jumbled word by the
  conversation and the job in flight, never
  let a garbled word change the task, ask
  one short question only when two readings
  would lead to different work (above all
  before a write, a send, or a delete), and
  act on a clear reading without making a
  fuss about the correction.
- The note is a named setting
  (dictation robustness) and you can turn
  it off on the Voice and speech screen.

## 0.36.2 (build 46) - 2026-12-22
- The app now says what it already knows.
  If you tap the explore card before
  anything has been built in your
  workspace, it tells you the workspace is
  empty and how to put something in it,
  instead of starting a run to find that
  out. The stop is only for the card:
  typing the same words yourself still
  runs as usual.
- Every Code run now starts by telling
  the model what is in the workspace (how
  many files, and their names), so it does
  not have to go looking first.
- One under-the-hood fix that matters:
  the standing instructions the app
  prepares for a run (who the app is, the
  run's facts, and the list of skills)
  were counted in the run's budget but
  never actually sent. They are sent now,
  as the first message of every run.

## 0.36.1 (build 45) - 2026-12-22
- Three fixes in the work cards. File paths
  in tool results print the short workspace
  form again (alpha.txt, not a long doubled
  folder path). A tool call you approve is
  now recorded exactly once in the run
  record, not twice. And a folded group of
  calls opens the records it folds, instead
  of saying no records were kept.

## 0.36.0 (build 44) - 2026-12-22
- The app has a workspace now. In Code mode the
  model can list files in the app's own
  workspace folder and read them. When you turn
  them on in the Tools screen, it can also
  write a file, change part of a file, and run
  shell commands in that folder, and each of
  those still asks for your OK first at the
  usual setting. Nothing outside the folder can
  be touched: a path that tries to climb out is
  refused, with the reason written on the card.
- One honesty fix: if a model only pretends to
  call a tool by writing the call out as text
  in its reply, the run no longer closes as if
  the work ran. It says plainly that the model
  asked for tools this app does not have, so
  that work did not run.
- Under the hood, the app package got smaller
  (about 0.9 MB), which keeps your updates
  flowing the usual way. Nothing about speed
  changed on purpose.

## 0.35.0 (build 43) - 2026-12-21
- The hero on the workspace home is your actual
  logo image now, the shaded emblem with the 83,
  not the flat vector redrawing. It moves as one
  piece the way it did before the vector version:
  it pulses on its own, steps quicker while it is
  working, rises and grows with the voice level so
  it looks like it is talking, and compresses when
  you tap it. The vector version is parked in the
  app, unused. The launcher icon is unchanged, and
  nothing else changed.

## 0.34.0 (build 42) - 2026-12-21
- Your new logo is in. The launcher icon is your
  new emblem with the silver 83, cut out of the
  black the same way as the last one and sitting
  on transparency, so the drawer shows the emblem
  itself with the 83 readable in the middle. The
  hero emblem on the workspace home carries the
  83 too: the digits are drawn as their own
  pieces, traced from your artwork's pixels, and
  they ride with the center of the emblem when it
  moves and talks. One honest note: at the
  smallest old-style icon size (48 px, a fallback
  current phones do not use) the 83 blurs into the
  plate; at every size your phone actually shows,
  it reads clearly. Nothing else changed.

## 0.33.0 (build 41) - 2026-12-21
- Code mode works against your AlphaSi door now.
  Every agent run was dying before it started with
  a token count error: the app does not know
  AlphaSi's context window (it is not in the model
  catalog), so it assumed a small 8,192, but it was
  also holding back a fixed 24,192 tokens for the
  conversation and the answer, more than the whole
  assumed window. The hold-backs now scale to the
  window the run actually has, so a first message
  in Code mode starts the run. Chat mode was never
  affected. If a model's window is ever truly too
  small for an agent run, the message now says to
  pick a model with a bigger context window
  instead of only reciting token counts.

## 0.32.0 (build 40) - 2026-12-21
- The update installer failure is fixed. Your
  0.31.0 download was declared ready even though
  the file on disk was a mix of two different
  updates: an earlier download had stopped partway,
  and the new update quietly resumed from those
  leftover bytes, so the finished file matched the
  expected size but was corrupt inside, and Android
  refused it. Now each update downloads into its own
  part file named for that update, leftover parts
  from other updates are thrown away first, the
  finished file only counts when its size matches
  the feed exactly, and before the install prompt
  the app checks the file really is this app's
  package. A file that fails any check is deleted
  and you get a plain message instead of a raw
  installer error.
- Suggestion cards send now. Tapping a card on the
  workspace home ("Create a Python hello world and
  run it" and the other three) starts the new chat
  with the card's text sent as the first message,
  the same as typing it and hitting send. Typing in
  the home composer and sending works the same way;
  before, the first message sat in the new room
  unsent until you sent something else.
- The emblem on the workspace home is bigger,
  about double its old size. Its size is a named
  setting (hero_emblem_size_dp, shipped at 192),
  so it can be tuned without a code change. The
  twin's motion is unchanged.

## 0.31.0 (build 39) - 2026-12-21
- The app is called Alpha83 now. The name is your
  own coinage: Alpha plus 83, your birth year. You
  picked it on 2026-12-21 after the name hunt.
- The new name shows everywhere a person sees it:
  the launcher label, the speaker label over
  replies, settings and About, the guide, the
  sign-in and connector screens, notifications,
  and the standing identity the model is given.
- What did not change, on purpose: the Android
  package name, the signing key (same key, so
  updates install over the top), the update feed
  address, your saved sign-ins and keys, and the
  alphaaide://oauth sign-in return address. Nothing
  you have set up breaks.

## 0.30.0 (build 38) - 2026-12-21
- The workspace hero is a vector twin of your emblem
  now. Your logo used to sit there as one flat
  picture, so it could only move as a whole. The
  hero redraws it as 21 named vector pieces: the
  armor plates, the silver chevrons, and the teal
  and blue edge runs, each its own shape in the code.
- The pieces move on their own, in the same stepped
  mechanical language as before: plates shift and
  lock in small steps at idle, quicker steps while a
  job is running, the edges and seams ride your
  voice level at different rates while you dictate
  or a reply is spoken so it looks like it is
  talking, and a tap compresses the emblem.
- The drawing was measured off your artwork pixel by
  pixel, so the outline and proportions match: wide
  triangle, teal on the left shading to blue on the
  right. It is a flat drawing, so it does not carry
  the shaded metal depth of the original; the
  side-by-side in the build notes shows both.
- Your launcher icon and every other use of your
  original artwork are unchanged. The twin is the
  hero only.

## 0.29.0 (build 37) - 2026-12-21
- Your own messages are blue now. In a chat, your
  words sit in a blue bubble with white text on the
  right, and the replies stay plain text under the
  AlphaAide label, so you can tell who is talking at
  a glance. The blue is the named user bubble color
  in the app palette.
- The standing instructions the app gives the model
  now carry your punctuation rule: never use em
  dashes or double hyphens; use commas, periods, or
  colons instead. It is a prompt rule, not a filter
  on the reply text, so code and quoted text are
  never mangled. Replies written before this build
  keep the marks they already have.

## 0.28.0 (build 36) - 2026-12-21
- The circle around the logo is gone. The workspace
  hero is now just your emblem, the artwork itself,
  with nothing drawn around it: no segmented ring, no
  armor plates, no seam scan. The ring was our
  addition; your logo never had it.
- The emblem itself is what moves now. It rests
  still, gives one small stepped pulse now and then
  while idle, steps quicker while a job is running,
  grows and lifts in steps with your voice while you
  dictate or a reply is spoken (a loud peak fires one
  bigger snap), and compresses briefly when tapped.
  The motion stays mechanical, in discrete steps.
  The hero motion switch and the system reduced
  motion setting still stop all of it.

## 0.27.0 (build 35) - 2026-12-21
- The right-hand task menu now shows who you are
  signed in as. The plain GitHub row is replaced by
  one row per signed-in forge, with that forge's own
  logo and your account name on it, read from the
  sign-in already stored on the phone. Tapping a row
  opens that forge's screen. When nothing is signed
  in, the row reads Sign in and opens the sign-in
  list. The menu never waits on the network to tell
  you this; it reads what the sign-in saved.

## 0.26.0 (build 34) - 2026-12-21
- The sign-in list now shows the real logos. GitHub,
  GitLab, Forgejo, Bitbucket, Azure DevOps, and
  SourceHut each carry their own brand mark in the
  row chip, drawn as a vector glyph in the app's
  icon style, instead of the placeholder shapes
  (a branch, a code sign, stacked layers, a globe)
  they shipped with. The same marks appear in the
  Settings Integrations rows, and the GitHub mark
  now also sits on the chat header button and the
  QuickMenu GitHub row. Sources are recorded in
  docs/forge-logos.md.
- The right-hand task menu scrolls now. Its content
  ran past the bottom of the screen with no way to
  reach the lower rows; the menu card is capped at
  the screen height and its content scrolls inside
  it, so every row down to Undo file changes can be
  reached. The same cap and scroll treatment covers
  the other floating cards and sheets built on the
  shared sheet shapes, so none of them can push
  their lower rows off screen either.

## 0.25.0 (build 33) - 2026-12-21
- You can talk to it now. Tap the microphone in the
  message box, speak, tap again to stop. Your words are
  recorded on the phone, cut into spoken pieces by the
  app itself, and sent as sound to your own transcription
  door on your server, which sends text back. The text
  lands in the message box as each piece finishes, so a
  long dictation fills in as you go, and it stays as the
  chat record like anything you typed. If you have Auto
  send on, a finished dictation sends itself.
- It can talk back. Every reply carries a speak button,
  and a Speak replies switch in the new Voice & speech
  settings reads answers aloud on its own. The voice is
  the phone's own speech engine, checked first to be one
  that works without the internet; if the only voice on
  a phone needed the network, the app would say so and
  keep quiet instead. The app's thinking is stripped out
  before anything is spoken, so it never reads its own
  reasoning aloud.
- The emblem on the workspace home moves with the
  sound: while you dictate it follows your voice, and
  while the app speaks it follows the speech, in the
  same stepped, mechanical way it already moved.
- A short voice exchange keeps working with the screen
  off. An approval the app needs from you while the
  screen is off waits for the screen instead: spoken
  approval does not count as approval.
- Voice & speech settings: the master voice switch, the
  transcription road (your server door, with the public
  door as an alternative you can sign into; on-device
  transcription is honestly marked as arriving in part
  two), a button that checks the door answers, the
  speech voice and speed, and the speak-replies switch.
  One thing stated plainly on that screen: when the
  brain answering you is a cloud or free model, your
  words leave the phone as text, like any typed chat.
  The audio itself goes only to your own door.

## 0.24.0 (build 32) - 2026-12-21
- Playbooks arrive. A playbook is a short guide for one
  app or one kind of job. Ten ship with the app, one each
  for Settings, Files, Calendar, Photos, Chrome, Gmail,
  Messages, YouTube, Maps, and WhatsApp. When a chat is
  about one of those apps, or you are standing in it, its
  guide loads on its own; the rest of the time only a
  one-line list rides along, inside a fixed budget, so
  the list can grow without crowding out your words.
- You can add your own. Drop a folder holding a SKILL.md
  file into the playbooks folder on your phone (the new
  Playbooks screen in Settings shows the address), or
  import the file from that screen. A playbook you add
  never just starts working: the screen first shows where
  it came from, the tools and apps it names, and its
  size, and it installs only when you approve that exact
  text. Change one word later and it asks again before it
  loads. A playbook can never widen your permission
  rules, grant a standing answer, or lower an app's
  safety tier, whatever its text says, and one that is
  too large or written wrong is refused with the reason
  named, while the rest of the list still loads.
- The Playbooks screen also carries the master switch,
  every playbook with its source and state, and a test
  box: type a job, say which app to pretend you are in,
  and see exactly which playbook would load.

## 0.23.0 (build 31) - 2026-12-21
- Your assistant has a memory now. Facts it saves live in
  an encrypted store on your phone only, each one with
  the chat it came from and the date. A new Memory screen
  in Settings shows every saved memory: read them, edit
  them, forget one, or clear them all. Two switches sit
  at the top: Memory turns the whole thing off, and Use
  my memories turns recall off while keeping what is
  saved (chats then load a short notice saying so,
  instead of your memories).
- The assistant can save a memory during a chat with the
  remember tool, and forget one from the same card the
  save appeared on. A memory that comes from something
  you typed can save under your normal permission rules.
  A memory the assistant worked out from a tool result,
  a web page, or anything else you did not type always
  asks you first, whatever your rules say, so text from
  outside cannot plant a standing fact. Forgetting
  reaches everywhere: saved checkpoints, the run's notes
  and todo list, and later chats all lose it, and the
  forget confirmation names any exports that still hold
  a copy, because the app cannot reach into a file you
  already took.
- Long jobs survive the app being killed. Runs keep a
  checkpoint plus their todo list and scratchpad, and
  reopening a chat with an unfinished job offers to
  resume it where it stopped or throw the saved state
  away.
- You can take your memories with you. Export writes one
  file encrypted under a password you set for the export
  (never the phone's own key), so it opens on a new
  phone with that password. Import reads it back and
  skips anything already saved.
- Three fixes from the last build: a restored chat now
  names the model that actually answered, even after the
  chat was re-pinned to a different model (it said
  Unknown model before); the Emergency stop switch on
  the Hands screen says plainly what it does; and the
  hands notification carries a proper stop icon drawn in
  the app's own style instead of a borrowed system glyph.

## 0.22.0 (build 30) - 2026-12-21
- Your assistant can act on the screen now, one verified
  gesture at a time. A new Hands and acting screen lives
  in Settings: turn acting on or off as a whole, or one
  gesture at a time (tap, long press, scroll, swipe,
  typing, opening apps, and the system buttons). Every
  action asks under your permission rules first, and a
  blocked app (banking, authenticators, crypto) is never
  acted on, ever. After each action the assistant checks
  what the screen did and reports it in plain words: what
  appeared, what is gone. A tap that lands on a moved
  target is reported, not retried blindly.
- There is a test row on the same screen: a target button
  the assistant taps through the exact path its tap tool
  uses, so you can watch the hands work before an agent
  run does.
- Stopping is always within reach. While the hands are
  working, a notification stays up with a stop action;
  holding volume down stops them too; and a watchdog
  stops them on its own if actions keep failing their
  checks, the battery hits your floor, or a run loops.
  The hands also pause on their own at your battery
  floor (20 percent to start) or when the battery gets
  hot (45 degrees to start). Both numbers are settings.
- A second screen is ready for Shizuku. With the Shizuku
  helper installed and paired, the assistant can work on
  a screen of its own in the capsule viewer while you
  keep yours, and you can take over at any point. If
  Shizuku is missing, stopped, or lost in a reboot, the
  Hands screen and the capsule say so in plain words and
  ask for what they need; nothing stops silently.
  Background work on the second screen has its own
  switch, off until you turn it on.
- Screenshots taken during a run now show inside the
  run's own cards as small pictures, so the proof sits
  with the step it proves, under the same masking rules
  as every other capture.

## 0.21.0 (build 29) - 2026-12-21
- Your assistant can look at the screen now, read-only.
  A new Eyes and screen reading screen lives in Settings:
  turn on AlphaAide's eyes in the phone's accessibility
  settings, and the assistant can name the app in front
  and read what is on the screen as a short written
  summary. Blocked apps (banking, authenticators, crypto)
  are always masked: their text never reaches the model,
  on any surface, including screenshots.
- Screenshots always ask first. Taking a screenshot so
  the model can look at the screen needs a real answer
  from you at every permission level, and a blocked app
  is never captured. The app can screenshot its own
  screens without any grant; seeing another app's screen
  needs the screen grant Android asks for, each session.
  A protected screen is reported as unseen, in plain
  words. No tapping or typing on your screen yet: looking
  only. The hands that act arrive in the next release.
- Replies render bold text now: **words** the model
  marks come out bold instead of showing the asterisks.
- A chat restored from the drawer now tells the truth
  about its own model: the chat's saved pick wins over
  the global pick when the chat reopens.
- The Photos and audio setting has its switch: Models
  and providers carries a toggle for letting multimodal
  models take photo and audio attachments.
- The emblem on the workspace home now works during
  agent runs too, at the run level: busy while a run is
  going, idle when it settles.

## 0.20.0 (build 28) - 2026-12-21
- Your assistant can see photos and hear audio now. A new
  on-device model, LFM3-Omni, joins the model library as a
  pair of files (the model plus its vision and audio file,
  downloaded together and counted together). In a chat with
  it, the plus button attaches a photo or an audio clip;
  the model answers about what it sees and hears, entirely
  on your phone. Photos up to 12 MB and clips up to 5
  minutes; anything bigger gets a plain popup saying so.
  The Context sheet shows how many tokens the photo or
  clip cost. Speech replies are not in this build: the
  engine has no working speech driver yet, and that is
  recorded honestly in the release notes in the repo.
- The sign-in button now opens the sign-in list itself:
  one screen listing GitHub, GitLab, Forgejo, Bitbucket,
  Azure DevOps, and SourceHut, each opening its own
  sign-in as before. In 0.19.0 it opened Settings with a
  changed title; this is the correction.
- The app icon is transparent now, at your call: the
  emblem artwork with no white or black surround. Some
  launchers may still put their own backing behind it;
  the icon itself carries none.
- The emblem on the workspace home is alive, and it
  moves like machinery, not liquid: a segmented ring that
  turns in small steps, armor plates that shift and lock,
  and a light that travels the seams segment by segment.
  It idles slowly, works faster while the model thinks,
  and answers a tap with a quick plate press. It can be
  stilled in settings (hero motion), and it respects your
  phone's reduced-motion setting. When voice arrives, the
  emblem will move with the voice; the hook for that is
  already built in.
- A fence fix under the hood: a tool call the registry
  cannot classify is now refused outright as a registry
  error, at two layers, instead of slipping past the
  approval ladder. Covered by the fence proof tests.

## 0.19.0 (build 27) - 2026-12-20
- Approvals are here (Phase 7). Every tool the assistant
  uses now passes one permission ladder, in Settings
  under Approvals and blocked apps: Confirm everything,
  Confirm risky actions, Full auto, or Full access (the
  last one asks for your phone PIN or fingerprint first,
  and shows in warning color). Banking, authenticator,
  and crypto apps sit on a blocked floor that no setting
  and no rung can soften; the app says so in a popup if
  you try. Apps the app does not know always ask first.
  When the assistant asks, the prompt says what it wants
  to do, in which app, and what will change; you can
  answer once, or always for that exact app, action, and
  recipient, and review or undo those standing answers
  one by one on the Approvals screen. Some things always
  ask, at every rung: blocked apps, your location,
  memory confirms, and playbook installs.
- GitHub can now write, carefully (Phase 11). Four new
  tools let the assistant prepare a change, push it, open
  the pull request, and comment, in that order, and each
  step after preparing needs its own approval from you:
  you approve the prepared change and its diff first,
  then approve opening the pull request, which opens as
  a draft unless your approval says otherwise. The write
  tools are OFF until you turn them on in Approvals, and
  no write can happen without its approval record. This
  build was proven against test fixtures only: the first
  real write to GitHub is yours, on your phone, with your
  approval.
- Sign-in fix. The first full GitHub sign-in on a real
  phone failed at the finish in 0.16.0 to 0.18.0: GitHub
  had completed its side, but its answer arrived in a
  shape the app could not read. The app now reads both
  answer shapes, a single bad answer no longer ends a
  sign-in (it keeps waiting until the code itself
  expires), and when something does fail the app records
  what kind of failure it was, never the answer itself.
  Signing in again is the closing proof.
- One door for sign-ins. The GitHub button in the chat
  header and on the workspace home now opens one list of
  everything you can sign in to, instead of jumping
  straight to GitHub.
- Your logo, everywhere it belongs. The launcher icon
  now sits on white instead of black, and the workspace
  home shows your emblem in place of the plain letter A.
- The model picker's Switch provider row works: it opens
  the real provider screens (it pointed at a placeholder
  in 0.18.0).

## 0.18.0 (build 26) - 2026-12-20
- Tools are here (Phase 6). In a code run, the assistant
  can now use twelve tools, each with its own switch in
  Settings, under Chat tools: calculate, the date and
  time, reading a web page, showing a small piece of HTML
  safely, web search, drafting an email, drafting a text
  message, the phone's time, setting an alarm, setting a
  reminder, opening an app or link, and approximate
  location. Plain chat still carries no tools at all; the
  tools ride agent runs only.
- Draft, never send. The email and text tools open the
  phone's own apps with the words filled in; nothing is
  sent until you send it. Alarms and reminders open the
  clock and calendar apps for you to check and save. The
  tools that change something on the phone (alarm,
  reminder, open app) and the location tool ship OFF.
  Until the approvals stage (Phase 7) lands, turning one
  on means the app asks you first, every time, through
  one standard prompt: Allow once, or Not now.
- Web reading is guarded. The page reader checks where a
  link really goes before fetching: private addresses,
  your home network range, the tailnet range, and
  localhost are refused, and every redirect is checked
  again the same way. Search runs through a free door
  that needs no key. If the assistant builds a search or
  a link out of something it remembers instead of words
  you just typed, it asks first, because the fetch itself
  would give the words away.
- Every tool call shows its card in the chat: what went
  in, what came back, and its proof state (Executed,
  Draft opened not sent, Refused, You said no, Error).
  Tap a card for the full record. That record is also the
  ledger of everything the tools have done.
- On the phone's own brain, tool calls are constrained
  by a grammar, so a small model answers with either a
  well-formed call or plain words. A broken call is
  refused with its reason in diagnostics and never runs.
- Pals can now really use tool sets. A Pal's tool set
  picks from the families that exist (chat tools and the
  six connectors); the editor shows them as checkboxes,
  and a Pal naming a family that does not exist yet says
  so instead of pretending.
- GitLab sign-in works now. The AlphaAide app is
  registered at GitLab and its public client ID ships in
  the app, so the sign-in sheet shows its code like
  GitHub's does. One fix rode along: the address the app
  asks GitLab for a code was wrong in 0.17.0 (GitLab's
  real door is shaped differently), and GitLab answered
  the old one with a plain not-found. The corrected flow
  is proven live against gitlab.com: a real code came
  back and was left to expire unused. The GitLab screen
  also stops explaining its two read scopes twice.
- New logo: the app icon is now David's own artwork, the
  triangular armored A, on the launcher and everywhere
  the app shows its own icon.
- The chat screen loses its top title bar (the system bar
  that repeated the app name). The toolbar under it, with
  the model name, Thinking, workspace, GitHub, and the
  menu, is unchanged.
- Still owed, in plain words: the supervised on-phone
  proof with David present (ask for a drafted email, an
  alarm, and a web search in one conversation and watch
  the cards) has not happened yet. It is step 7 of the
  tools stage and it needs his phone and his eyes.

## 0.17.0 (build 25) - 2026-12-20
- Connect to all the other forges (David's order on the
  GitHub alternatives list he shared). Settings, under
  Integrations, gains a connector screen for each of GitLab,
  Forgejo, Bitbucket, Azure DevOps, and SourceHut, all in
  the same shape as the GitHub screen: what connecting does,
  the sign-in door, the connected account, a health check,
  and disconnect. Every token lives only in the Android
  Keystore vault. There are no write tools in any family;
  writing stays locked until the approvals stage.
- GitLab signs in with the device code flow, like GitHub:
  the app shows a code, you approve it on GitLab's page, and
  the app picks the sign-in up. Scopes are read_api and
  read_user, both read-only at GitLab's side. The base
  address is editable, so a self-hosted GitLab works by
  changing one value. One honest limit: this build ships
  without a GitLab client ID because the AlphaAide app
  registration at GitLab is still being finished, so the
  sign-in sheet says exactly that instead of showing a
  code. The flow is built and tested; the ID lands as a
  setting when the registration completes.
- Forgejo is one connector for Forgejo, Gitea, and Codeberg
  (the instance address is a setting, Codeberg by default).
  It has two doors: browser sign-in by authorization code
  with PKCE (no client secret; it needs an OAuth app ID for
  the instance, which the screen explains), and a
  paste-a-token door that works on every instance today.
  The screen states plainly that this family has no OAuth
  scopes, so a token carries everything the account can do,
  and that this app builds no writing tools.
- Bitbucket is a token door only, on purpose: its OAuth
  needs a secret inside the app, and this app will not ship
  a service secret. The screen walks you to the Atlassian
  API token page in plain words; you paste the token with
  your account email.
- Azure DevOps is a personal access token door (the
  organization name is a setting). Microsoft's device flow
  exists but tenant policies often block it, so it is named
  in the connector's case page and not built. Azure calls
  issues work items, and the app says so.
- SourceHut is a token door with a deliberately small
  family: it reads your profile and your git repositories,
  and nothing else is claimed.
- Radicle is not here, on purpose: it has no accounts and
  no sign-in (identity is a key on a peer-to-peer network),
  so there is nothing for a connect button to connect to.
  The exception is recorded in docs/connectors/radicle.md.
- Read tools: 34 new ones join the agent loop beside the
  GitHub family (eight each for GitLab, Forgejo, Bitbucket,
  and Azure DevOps; two for SourceHut), loaded only when a
  run mentions that forge. Signed out, they answer with the
  plain not-connected fact.
- Proof, stated plainly: the token forges are proven from
  recorded API shapes (fixture tests) and from the
  emulator's signed-out screens; their first signed-in
  proof is you pasting a token on your phone. GitLab's live
  device-code proof waits on the client ID above. Nothing
  in this build is device-verified yet.

## 0.16.0 (build 24) - 2026-12-20
- GitHub sign-in, pulled to the front of the line by David's
  order ("login with GitHub, that's the whole point"). The
  GitHub button (chat header, home header, quick menu, and
  Settings under Integrations) now opens a real connector
  screen instead of a labeled slot.
- Sign-in is GitHub's device code flow, the same one the
  GitHub CLI uses: the app shows a short code, you enter it
  at github.com/login/device and approve, and the app picks
  up the sign-in on its own. No secret lives in the app,
  only the public client ID of the registered AlphaAide
  OAuth app (owned by the AlphaFlux-llc org, Device Flow
  enabled), carried as the named editable setting
  github_client_id. The token is stored only in the Android
  Keystore vault.
- Scopes are repo and read:user. The sign-in screen says
  plainly that GitHub grants one repo scope covering reading
  and writing, that this app builds no writing tools, and
  that writing stays locked until the approvals stage. The
  fence is our code, never a claim about the token.
- The connector screen shows the connected account, the
  scopes granted, and a health check (GitHub's /user) with
  its time. Disconnect deletes the copy on the phone and
  says plainly that the authorization itself is removed at
  github.com/settings/applications.
- Eight read tools are registered in the agent loop as the
  GitHub family (list repos, list and read files, list and
  read issues, list and read pull requests, workflow runs).
  Their schemas load only when a job mentions GitHub; when
  GitHub is not connected they answer with that plain fact,
  fed back to the model. There are no write tools of any
  kind in this build.
- Not yet device-verified: the first full sign-in on
  David's phone, completed with his own GitHub approval, is
  the remaining proof. The code request and the polling
  states are proven live (from this build machine and from
  the emulator running this build); the approval step needs
  a human and was not attempted by the build.

## 0.15.0 (build 23) - 2026-12-20
- Phase 5: the agent loop. A Code chat is now an agent run:
  the model can take several steps in one turn, and the run
  has real states (running, waiting on approval, paused,
  done, failed, stopped) with Pause, Resume, and Stop that
  work mid-run from the bar above the composer; the composer
  send button becomes the red Stop button while a run is
  active.
- The loop ships with the tool registry honestly empty: a
  model that asks for a tool gets the plain "no tools are
  connected yet" result fed back and must answer without it,
  and the run renders that truthfully. Tool calls render as
  grouped rows (consecutive calls of the same tool fold into
  one box, the CHAT_TOOL_CALL_GROUPING setting), with the
  work summary and verification cards in the chat flow.
- Plan mode and dual planning are real: the quick menu's
  Plan mode switch makes Code runs present a plan for
  approval first (approval rides the stored approvals rung),
  and dual planning lets the planning steps and the
  execution steps run on different models, picked on the
  Models & providers screen.
- Context assembly follows the plan's budget law per brain
  class (local, free, cloud caps in the core settings), and
  the Context tab shows the real breakdown from the same
  numbers the assembly used. The Recovery tab is the real
  compaction surface.
- Compaction follows David's standing order: the summary
  call gets its own token budget, never shared with the
  answer; an incomplete summary is retried once, then the
  run says plainly that compaction failed and continues with
  the oldest messages dropped, never silently and never the
  newest work.
- The Code side of the home is the run's home: Code chats
  are their own list, run state shows on the rows, and an
  interrupted run (app closed mid-run) is marked as such
  instead of pretending to still run.
- Layout fault fixed at the shared root: a bare spacer view
  in three sheet and page rows (model picker, Add provider,
  onboarding) claimed the whole row height under Android's
  measure rules and starved the list beside it to zero
  height, so those lists rendered blank. One shared spacer
  in SheetUi replaces all three; the picker, preset list,
  and onboarding pages render in full again (proof captures
  60 to 62 in the app-captures set).
- The launch update prompt now uses the app's dark sheet
  family instead of the stock light-grey alert dialog.
- Proven live from the build machine against the Kilo free
  door: a two-step run whose first step called a tool, got
  the honest no-tools answer, and finished with a plain
  reply (run trail in docs/DRIFT-0.15.0.md). Not yet
  device-verified: runs on the phone itself are David's
  first tap.

## 0.14.0 (build 22) - 2026-12-20
- Phase 4 close-out: the chat home's working depth.
- Per-chat models: the picker opened from a chat gains a
  real All chats / This chat scope. A pick for this chat is
  stored on the thread (providerId / modelId in the Rust
  thread store), the header names the chat's own model, the
  chat row shows it, and the router treats a per-chat pick
  as that chat's pinned pick, never silently switched. A
  "Use the global model" row clears the override. One
  resolver (ModelScope) serves the picker, the header, and
  the engine.
- Chat row actions: Pin (pinned chats group at the top
  under a Pinned label, the reference's shape), Rename
  (empty titles refused in plain words), Chat details
  (created, message count, model scope, pinned, archived),
  and multi-select with Archive and Delete acting on the
  selection after one confirmation naming the count.
- Saved answers: the meta row's Save toggle files an answer
  into the new Rust saved-answers store; the drawer's Saved
  chip (visible while anything is saved) opens the Saved
  surface with search, open-in-chat, and remove. Saved
  answers carry a title snapshot and survive the chat's
  deletion.
- Pals (Phase 4 step 6): a Pal is a brain choice, a system
  prompt, a tool set, and an approval strictness, saved as
  named config in the new pa-pals crate; built-ins (Aide,
  Coder, Researcher) ship as data. Switching the active Pal
  lands its brain and prompt on new chats, and the prompt
  reaches the model on every path (remote system message,
  routed turns, and the local session's system slot through
  a per-thread override in the bridge). Strictness is a
  floor: the effective rung is computed in the core and
  shown; a Pal's Full access takes effect only when the
  ladder itself is at Full access. Tool sets are stored
  data only until Phase 6; every Pal carries "none" and
  the editor says so. The pals_enabled switch (default on)
  gates the feature.
- Icons: the drawn set gains ic_compose, ic_widgets, and
  ic_phone; the New chat button, the Tools tile, and the
  workspace tile drop their stand-in glyphs.

## 0.13.0 (build 21) - 2026-12-20
- Phase 3: the models.dev live catalog is wired. A Rust
  catalog client in core/16-cloud-brain parses the feed
  (windows, max reply, reasoning / tool / vision flags,
  list prices) with the plan's sanity rule: a window above
  the named ceiling is refused to unknown, never handed to
  the router. Named settings: catalog_url,
  catalog_refresh_interval_hours (24),
  catalog_fetch_timeout_ms (15000),
  catalog_window_sanity_max (10000000),
  catalog_snapshot_date (2026-12-20).
- The catalog is cached on the device and refreshed in the
  background when stale; a bundled snapshot (843 models,
  the kilo and openrouter providers) ships in the app so a
  first run offline still has real windows for the free
  shelf. Surfaces show the catalog's age; stale never
  serves silently. Pollinations is not in models.dev, so
  openai-fast stays window-unknown.
- Windows everywhere they are owed: router candidates
  resolve preset default first, then the catalog, then
  unknown; Context & limits shows the serving model's real
  window for provider turns; the picker subtitle, the
  per-reply details, and the plus sheet's summary line use
  the same resolved window.
- The picker shows catalog facts on provider rows (window,
  max reply, Thinking / Tools / Images chips only where
  the catalog asserts them), the Thinking-only filter is
  honest now and persists, and search gains a "From the
  catalog" section across all providers with prices or
  Free labels; a tap selects the model when its provider
  is configured and says so plainly when it is not.
- Cost honesty: a provider answer's meta row can carry
  "est. $X.XXXX" from list prices when the service
  reported usage. Free, unpriced, local, and routed turns
  show nothing. The Explore tab gains a read-only Free
  shelf section from the catalog.
- Proof: the router's window skip is tested against a
  catalog window Phase 2 could not have known
  (liquid/lfm-3-1.7b:free at 262144) in
  core/18-provider-router/tests/catalog_window_skip.rs.
  Not yet device-verified; the first on-phone check is
  David's.

## 0.12.0 (build 20) - 2026-12-20
- Phase 2: the provider router (core/18-provider-router).
  Free-shelf turns switch seamlessly on quota, failure, or
  a slow first token, with bounded retries on ordinary
  rate limits, partial replies never resent, window fit
  checked before handover, and the fallback ladder shelf,
  then the on-device model, then a plain-words message.
  Pinned models are never silently switched. Every switch
  is logged in diagnostics; the Fallbacks card in Models
  & providers is the router's real surface. (Entry written
  in the 0.13.0 cycle from docs/DRIFT-0.12.0.md; the
  release itself shipped without one.)

## 0.11.0 (build 19) - 2026-12-20
- Phase 1: the provider system is real. Chat runs over any
  configured provider with streaming, the full conversation
  history, think filtering, and the provider name in the
  meta row. The wire work lives in a new Rust crate,
  core/16-cloud-brain (preset catalog, chat-completions
  request builder, incremental SSE parser, stream session,
  HTTP error classifier, secret redactor, plaintext URL
  rule, /models parser; 47 unit tests plus 4 fixture tests
  against real captured Kilo door output).
- Presets shipped: the AlphaFlux server door (public door
  https://ai.itak.live/v1, tailnet alternate, key
  required), Custom endpoint, Ollama, LM Studio, Kilo free
  and Pollinations free (both keyless), plus OpenRouter,
  OpenAI, Groq, DeepSeek, Together and Mistral as
  custom-style presets with required keys. OpenAI
  (Responses) stays a slot; A2Agent stays unbuilt.
- Add provider sheet works end to end: picker, form (name,
  base URL, masked key field, model field, plaintext
  warning before save, URL refusal with its reason, Test
  connection), confirmation. Test connection asks /models
  first and falls back to a one-word completion; models it
  finds are tappable into the Model field. Edit and Delete
  are real. Keys are Keystore-wrapped in app-private
  storage and masked everywhere.
- The model picker lists live-fetched models per provider
  with favourites and recents across sources. Providers
  screen and Current configuration read the real active
  provider and model. A failed remote turn is stated
  plainly in the chat and a pop-up offers the on-device
  model; there is no silent swap (the router is Phase 2).
- Onboarding gained the external-provider step (skippable;
  a saved provider alone finishes it, and the home gate
  counts a saved provider), and its privacy step now says
  plainly that a connected provider receives what you
  send it.
- Plaintext doors are reachable at the socket level
  (manifest cleartext flag) while the Rust URL rule keeps
  enforcement: https required, http only for localhost or
  tailnet 100.64/10, with a warning in the form.
- Known caveat: Pollinations answers /models, but its
  completion alias is currently refused upstream with a
  400 (their alias fault). Nothing in this release is
  device-verified yet; the first on-device check is
  David's phone. Full record: docs/DRIFT-0.11.0.md.

## 0.6.0 (build 9) - 2026-12-15
- The model menu reads the phone first (David's ask): the
  chooser names the device and its memory, marks the biggest
  model that fits well as Recommended for THIS phone, labels
  tight fits as "may run slow", and disables models the phone
  cannot run. Fit rules are named settings in AppConfig
  (FIT_COMFORT 0.55, FIT_TIGHT 0.75 of total memory).

## 0.5.0 (build 8) - 2026-12-15
- Thinking is an animation now, not text: while the model is in
  its think block the status line cycles "Thinking." dots, the
  think content never reaches the transcript, and the answer
  streams in live when it starts. (ThinkFilter)
- Emoji-safe text path: model pieces and user text cross the JNI
  bridge as raw UTF-8 bytes. NewStringUTF speaks modified UTF-8
  and mangles emoji; the Qwen chat template was never the issue.
  System prompt now invites expressive replies.
- Automatic debug pulses (Telemetry): app start, load, generate,
  and a 60 second heartbeat send a thin JSON pulse (event, app
  version, device, step marker, diag tail; never chat content)
  to our own collector, https://pulse.itak.live/pulse, a small Go
  service in a container on ubuntu-server. Store-and-forward
  queue on the phone when the collector is unreachable. In-app
  "Auto pulse" switch, default on. Settings live in AppConfig.
- Answer budget 512 -> 1024 tokens (the 512 cap cut a reply off
  mid-think on the first live test).

## 0.4.0 (build 7) - 2026-12-15
- First-run flow in the AnythingLLM shape David sent over:
  three plain tier cards (Lightweight 0.8B 0.53 GB, Balanced
  2B 1.28 GB, Powerful 4B SOMPOA 2.71 GB, marked Recommended),
  a confirm box that states the size before anything downloads,
  and a skip door at the bottom ("use the app without one").
- Model catalog (ModelCatalog) with per-model download targets;
  the downloader now takes the chosen model as intent extras.
  A model already on the phone is found and loaded directly,
  so existing installs never see the chooser.

## 0.3.2 (build 6) - 2026-12-15
- Fix: model load moved one step further on the phone and died
  on libc++_shared.so, needed by the JNI bridge (not the engine
  this time). The bridge now links the C++ runtime statically
  (-static-libstdc++ in build.sh).
- Verification lesson applied: readelf sweep of EVERY library
  inside the published APK. All NEEDED entries are now sibling
  libraries or Android system libraries (libc, libm, libdl).

## 0.3.1 (build 5) - 2026-12-15
- Fix: model load died on David's phone with "libomp.so not
  found". ggml was built with OpenMP and Android carries no
  libomp. Rebuilt llama.cpp with GGML_OPENMP=OFF and verified
  with readelf: every shipped library now needs only sibling
  libraries and Android system libraries.
- Published through the new feed (release.sh), first live use of
  self-update. David's log also proved the background resumable
  download: the full 2.7 GB model completed across standby and
  three app restarts.

## 0.3.0 (build 4) - 2026-12-15
- Self-update: the app checks the public feed in
  David2024patton/phone-agent-releases (version.json), downloads
  newer builds in the background with resume, and offers a one-tap
  install (Android still asks the user to confirm). No credential
  inside the app; the source repo stays private.
- Real version numbers now: versionCode 4, versionName 0.3.0,
  stamped by build.sh from app-android/VERSION.
- app-android/release.sh publishes a build to the feed in one run.

## 0.2.1 (build 3) - 2026-12-15
- Download moved to a foreground service with a wake lock: it
  keeps downloading with the screen off (David's first run died on
  standby).
- Resumable downloads: HTTP Range requests against the .part file,
  automatic retries, resume on next launch. Bytes already on the
  phone are never fetched twice.

## 0.2.0 (build 2) - 2026-12-15
- Phase 1 quick build: Android chat APK in app-android (Java shell,
  JNI bridge to llama.cpp, in-app GGUF download, streaming chat).
- Diagnostics: step log, native crash last-words marker, Share
  debug log button.
- Host smoke test proved the bridge call sequence against the real
  SOMPOA Q4_K_M model file.
- Galaxy S23 Ultra page: Chris's unit confirmed as the 8 GB model.

## 0.1.0 (build 1) - 2026-12-15
- Phase 0 scaffold: Cargo workspace, 17 core modules and 2 shared
  modules named and placed in flow order.
- Hardware and model fit reference under docs/hardware and
  docs/models, checked 2026-12-15.
- Device rules as data in core/02-model-store/devices.toml.
- Rebuild plan filed as PLAN.md.
