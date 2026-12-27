# DRIFT 0.36.80: The browser tool family (KG20)

## What shipped

Parity item KG20, "Browser family absent entirely: 15
tools over an offscreen WebView host", is CLOSED in
this branch, pending the emulator proof recorded at
the end of this file. The ledger count moves 55 to 54
on this branch, recomputed from the ledger rows.

All fifteen tools from MAPPING-LEDGER Part 3,
Browser, each its own module in the new crate
core/30-tools-browser (package pa-tools-browser):
browser_navigate, browser_click, browser_type,
browser_scroll, browser_get_dom, browser_read,
browser_eval, browser_screenshot, browser_get_logs,
browser_wait_for, browser_back, browser_forward,
browser_refresh, browser_get_url,
browser_open_external.

## Shape

The family follows the house family shape (the
workspace and settings families): contract.rs carries
the fifteen ToolSpec rows with the original's
descriptions and schemas, renamed to this app;
config.rs reads every limit from core/01-config
settings; host.rs is the seam to the phone side;
tools.rs dispatches; test_support.rs is a fake host
the unit tests drive. The pure decisions the original
kept in Kotlin live in the crate as the spec of
record, each with tests: history.rs (the
Landed/Correct/Bounce/Stalled history step decision),
load_tracker.rs (the generation settle decision),
targets.rs (element target resolution, URL and
workspace path rules).

The phone side is Java, mirroring the crate's pure
logic line for line: BrowserController.java (the
controller: navigation with a committed-URL baseline,
click/type/scroll, history steps with correction,
refresh, wait_for, get_url, the sandboxed eval with
the staged-promise poll, console log capture,
screenshot with the uniform-frame rejection),
OffscreenBrowserHost.java (a Presentation on a
private VirtualDisplay plus ImageReader, so the
WebView renders and reports visible offscreen),
PageLoadTracker.java and BrowserHistory.java (the
mirrors of the crate's pure modules),
BrowserTools.java (the host entry the ToolHost routes
browser calls to). ToolHost.executeTool routes
browser_* names to BrowserTools on the calling thread
before its main-thread post, because the controller's
waits depend on main-thread WebView callbacks and
would deadlock on the main thread.

Workspace pages are served by intercepting requests
to the named workspace host (setting
browser_workspace_host, default alpha83.workspace)
and answering from the app workspace folder only,
with canonical-path containment. No androidx
WebViewAssetLoader is used; the app carries no
androidx.

The 0.36.63 honesty law binds the whole family: a
navigation or action result is written from a real
check of the page state (the committed document
probe, the history index, the post-action DOM
state), never from the intent. A download or a
navigation that never started is a failure with the
reason, on the original's shape. Every runner outcome
carries one telemetry notice, event name and status
word only, never page content or typed text.

## Settings

Forty new named settings in core/01-config: the
family master switch (on), the family token estimate
(3000), one toggle per tool (the six read-only tools
on, the nine world-acting tools off, the house
default), and every limit the family uses: navigate
timeout 20000 ms, detect 2500 ms, poll 100 ms, eval
and promise timeouts 10000 ms, wait clamp 250 to
30000 ms, log cap 200, track cap 50, DOM caps 120
elements and 2000 chars, state excerpt 1500 chars,
read clamp 1000 to 60000 chars with 8 images, scroll
default 500 px, history attempts 5, pending load
8000 ms, scroll settle 1500 ms, screenshots dir
.alpha83/screenshots, workspace host and prefix,
user agent suffix Alpha83Agent/1.0, viewport 1080 by
1920. The Tools screen gains a Browser tools section
(master switch and one row per tool) on the workspace
section's pattern, saved through
Core.nativeSaveBrowserSettings. AgentRunner installs
the family on the browser talent keywords or a Pal
family pick, charges it in the begin JSON, and the
Pal restriction and resume reinstatement cover it
like every other family.

## Deliberate differences from the original

- Names scrubbed to this app: data-alpha83-id
  element ids, the __alpha83 promise and scroll
  globals, the alpha83.workspace host, the
  .alpha83/screenshots folder, the Alpha83Agent/1.0
  user agent suffix.
- browser_read is composed in the crate (navigate,
  then the read-text script, then the optional image
  scan, then the optional screenshot through the
  host). The original's research budget and page
  cache are not ported; they belong to the research
  family, not this one.
- browser_read with screenshot=full_page is served
  by the viewport capture and says so in its result
  text: the host captures the offscreen viewport
  only, it does not stitch a full-page image.
- The pure history and load-settle decisions live in
  the Rust crate as the spec of record and the Java
  host mirrors them; the original kept them only in
  Kotlin.

## Gates

- cargo clippy --workspace --all-targets on
  ubuntu-server against a hash-verified identical
  tree (1096 files, SHA-256 manifest sets equal):
  exit 0.
- cargo fmt --check: exit 0.
- cargo test for every crate this release touches,
  run locally: pa-config 75 passed, pa-tools-browser
  60 passed, pa-android-core 65 passed, pa-pals 53
  passed, 0 failed. Two agent_jni Pal restriction
  tests failed on the first run because the
  widest_begin fixture did not carry the new family;
  the fixture now carries the browser flag and charge
  entry and the rerun is green.
- cargo test --workspace on ubuntu-server: still
  running when this release was parked. The run
  started 2026-12-27 02:04 EST against the identical
  tree; the server spent the day at load average
  300-530 with some twenty campaign lanes compiling
  at once, and the run was in its final test-binary
  link phase, no failures reported, when the lane
  parked. Its log is the gate of record and lives at
  /mnt/alphaflux-data/lulu/logs-0.36.80/test.log on
  ubuntu-server; the coordinator reads the final
  counts from it before landing.
- Full-tree javac: run as part of the server release
  build, log read directly: no errors, 8 warnings
  (all pre-existing).
- Server release build: APK 142,330,192 bytes (cap
  146,800,640), badging versionCode 123 and
  versionName 0.36.80, signer SHA-256
  175b186342955d25f3c7ca77066eec911ab4bc260a2b5b8438f8bd45ec85cb7d
  unchanged, all 8 native libraries present, readelf
  parses every library clean, no TEXTREL.

## Proof

Proven on the harness80 emulator (fresh AVD,
emulator-6064) with the server-built APK: install
succeeded, dumpsys showed versionCode=123 and
versionName=0.36.80 before any capture, the app
launched to its home screen, the seeded provider
(Stub door, stub/file-model) and the seeded
settings.json browser toggles were verified on disk,
and the app fetched /v1/models from the stub door
twice (the stub's wire log is the receipt).

PHONE-PROOF, exact end-test steps. The scripted
browser drives could not be run: ubuntu-server spent
the proof window at load average 385-533 and the
emulator's system process sat in a persistent
"Process system isn't responding" dialog loop, so
chat UI driving could not proceed. The dialog names
the system process, not this app; it is a host
overload condition. To finish the proof on a phone
or a quiet emulator: install this build, seed a
provider (or sign in), turn on the nine world-acting
browser toggles in Chat tools, serve
scratch/stub_03680.py (it serves the provider API and
the fixture pages on one port), adb reverse that
port, and send the eight DRIVE markers as chat
messages: DRIVE-NAV80 (navigate, get_dom, get_url on
the fixture page), DRIVE-ACT80 (type into the input,
click the button, the result state must show
"Clicked: hello80"), DRIVE-SCROLL80 (scroll, the
state must show the page scrolled), DRIVE-HIST80
(click the page-two link, back, forward, refresh,
each step verified against the page state),
DRIVE-MISC80 (wait_for the page-two heading, eval
document.title, get_logs must carry the page's
console line), DRIVE-SHOT80 (screenshot saved under
.alpha83/screenshots), DRIVE-READ80 (read returns
the fixture text), DRIVE-EXT80 (open_external
reports the dispatch honestly). The stub log records
every tool result in the request bodies, so the
whole proof reads off that one file. Until those
drives are run, the family's on-device behavior is
proven only to the install, launch, and provider
seams above; the tool semantics rest on the crate's
60 unit tests against the fake host and the Java
host's compile in the release build.
