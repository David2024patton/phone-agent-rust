# DRIFT 0.36.81: MCP client support (KG21)

## What shipped

Parity item KG21, "MCP client support absent
entirely", is CLOSED in this branch, with the part
note below. The ledger count moves 55 to 54 on this
branch's base, recomputed from the ledger rows (55
OPEN rows before, 54 after, the KG21 row alone
differing).

The original's MCP family (tools/mcp in the study
clone: McpModels, McpConfigParser, McpConnection,
McpTransport, McpToolAdapter, McpManager,
McpReconnectPolicy) is ported as a new module
family, core/30-mcp-client (pa-mcp-client), one job
per file:

- models.rs: the server config shape (stdio command
  with args and env, or remote http/sse with URL and
  static headers), the tool record, the status
  record, and the naming rule: exposed names are
  mcp__<server>__<tool>, each component lowercased,
  reduced to [a-z0-9_], capped at 32 and 64 chars.
- parse.rs: the ecosystem-standard config shapes
  (the mcpServers wrapper, a single server object,
  an array) and, for paste, the `claude mcp add`
  command line with the original's tokenizer.
- transport.rs and sse.rs: the three transports.
  Stdio is newline-delimited JSON-RPC over a child
  process. Streamable HTTP is one POST per message,
  replies as JSON or as an SSE stream, the
  Mcp-Session-Id replayed, the MCP-Protocol-Version
  header sent. Legacy HTTP+SSE keeps a persistent
  GET stream and POSTs to the announced endpoint.
- connection.rs: the JSON-RPC client: initialize
  (2025-06-18 remote, 2024-11-05 stdio, like the
  original), notifications/initialized, tools/list,
  tools/call, id correlation, server-initiated
  messages ignored, 15 second handshake and 60
  second call timeouts.
- manager.rs and store.rs: the server list persists
  to mcp-servers.json under the app files dir,
  atomically; statuses are recorded per server; the
  per-server outcome records persist to
  mcp-status.json (the connected-once marker plus
  the last attempt's failed or auth state and its
  error, so a failed Test stays on the record after
  the process that ran it is gone), and the startup
  reconnect policy reconnects exactly the enabled
  servers that connected successfully before. A
  persisted connected state is never re-claimed by
  a later process: that connection died with its
  process, so only failures seed a fresh manager's
  status map.
- tools.rs: the family surface for the agent loop.
  Definitions are built from the discovered set
  only. Every MCP tool is world-acting, never
  read-only (the original's adapter rule), so every
  call rides the same approvals ladder as every
  other world-acting tool family.

Wiring: 01-config gains the tools_mcp_enabled
master switch and the mcp_* settings (every value a
named setting; server endpoints and commands are
user configuration, never literals). app-core gains
mcp_jni (settings mapping, the per-run registry,
and the servers/add/remove/enable/test/tools JNI
exports) and the agent_jni family wiring (begin
flag mcp_tools, charge name mcp, the F-1 registry
fence, resume reinstatement). 15-pals learns the
mcp family id, so a Pal's tool set can name it.
The shell gains McpActivity behind the Connected
tools settings row (the row was a slot that said
exactly that MCP was not built; it is a live screen
now), the Core declarations, the manifest entry,
and the AgentRunner family selection (the message
names MCP or a configured server, or the Pal's tool
set names the family).

## The honesty rule

A configured server's tools appear only after a
real discovery round trip: the registry installs at
run start by connecting every enabled server, and
only the servers that answered contribute tools.
The proof set covers it three ways: the crate's
integration test runs a stub MCP server on a real
socket and shows discovery listing its tools, one
call round-tripping, an error result surfacing as
an error, and an unknown name refused; a 401 stub
shows the auth state with zero tools claimed; an
unreachable server shows failed with zero tools.
The emulator proof is recorded below.

## Part note: honest remainders

Two parts of the original's family are not built
in this release, and the ledger row carries the
note:

- The OAuth 2.1 browser flow (McpOAuth.kt:
  discovery, dynamic client registration, PKCE). A
  server that answers 401 flips to the auth state
  with its challenge's resource_metadata recorded
  in the failure value, and the settings screen
  says plainly that this build cannot complete the
  sign-in flow yet. No tools are claimed for such a
  server. Static headers, the original's manual API
  key path, work today.
- Workspace-file servers (.harness/mcp.json) and
  the workspace trust gate around them
  (WorkspaceTrust.kt, security-battery D1 in the
  original). Only the app-side configured servers
  connect in this build. A cloned repo's mcp.json
  therefore spawns nothing, which is the safe side
  of the original's rule; the surface for approving
  workspace servers is future work beside the
  workspace config documents (29-workspace-config).

Also not ported, deliberately: the original's
config HMAC integrity sidecar (it keys on the
Android Keystore, which this stack does not use;
our store is a plain file in the app's private
files dir, and a corrupted file reads as an empty
list rather than spawning anything), and the
CodeGraph built-in server (KG25's row, a separate
item).

## Deliberate differences

- Transport plumbing is blocking threads and
  channels (std + ureq) instead of coroutines and
  OkHttp, matching this stack. Timeouts, versions,
  and wire shapes are the original's numbers.
- One result cap is ours: a tool result longer
  than mcp_result_max_chars (65,536) is cut with a
  plain note saying so. The original passes results
  through whole.
- The crate number 30- is shared in name only with
  the 0.36.73 lane's core/30-global-proxy; the
  folders differ (30-mcp-client) and the landing
  coordinator owns any renumbering.

## Gates and proof

- Crate tests (local, this VM): pa-mcp-client 28
  unit tests and 4 stub integration tests pass,
  including the full discovery and call round trip
  against the stub server, the 401 auth state, and
  the failed-Test persistence case below.
- Full workspace gates (local, this VM, gate of
  record): cargo test --workspace exit 0, 1723
  passed, 0 failed, 113 suites; cargo clippy
  --workspace --all-targets exit 0; cargo fmt
  --check exit 0. A server-side run of the same
  gates was started on ubuntu-server against an
  rsync-identical tree but starved for hours under
  box-wide lane load (load average 300 to 450) and
  was stopped once the local run passed; the three
  defects the gate process caught along the way
  (a missing-field test initializer, a test fixture
  missing the new family's begin flag and charge
  row, and the pals known-ids expectation) were all
  test-side completions for the new family, fixed
  and re-proven locally.
- Full-tree javac (local): exit 0, 390 classes,
  log read directly (scratch/javac-0.36.81.log).
- Server release build (ubuntu-server): APK
  142,371,152 bytes, versionCode 124, versionName
  0.36.81, signer SHA-256 175b1863... (unchanged),
  exactly 8 native libraries, readelf on
  libphoneagent.so clean (NEEDED lists only the
  bundled libraries and the system libdl, libm,
  libc). Under the 146,800,640 feed cap.
- Emulator proof (harness81 AVD on ubuntu-server,
  port 6074, after the feed door was re-verified
  live): dumpsys showed versionCode 124 and
  versionName 0.36.81 before any capture. A stub
  MCP server (Streamable HTTP, tools echo and add)
  ran on the host; from the emulator it is
  10.0.2.2:19781. In Connected tools the stub was
  added by paste, Tested, and the screen reported
  "stub: connected, 2 tools: add, echo" with the
  row reading "Connected, 2 tools." and "Tools:
  add, echo". The stub's log shows the app's real
  round trip: initialize (clientInfo Alpha83
  0.36.81, protocolVersion 2025-06-18),
  notifications/initialized, tools/list. A second
  server at a dead port Tested to "failed. MCP
  endpoint unreachable ... Connection refused" and
  claims no tools. Captures and UI dumps are in
  scratch/proof-0.36.81 (09-mcp-screen,
  18-tested, 20-gone-persisted).
- Defect found by that proof and fixed in this
  release: after the failed Test, the dead server's
  row fell back to "Not connected yet" on the next
  screen read, because Test outcomes lived only in
  memory and the status file held only
  connected-once markers. Outcomes are now
  persisted (see What shipped), proven by the new
  integration test
  failed_test_outcome_survives_a_fresh_manager and
  by re-running the emulator pass on the rebuilt
  APK: after leaving and re-entering Connected
  tools, the dead server's row reads "Not
  connected. MCP endpoint unreachable ..." with
  zero tools, while the stub row shows its live
  reconnected state. Dataset entry DA-2026-12-27-05.

## PHONE-PROOF

One item the emulator pass cannot show: a live
agent run calling an MCP tool, because the
emulator has no configured brain (the home screen
reads "No model"). The call path itself is proven
by the crate's stub integration test (an echo call
round-trips through tools/call and an error result
surfaces as an error). End-test steps for David's
phone: install the release, add a reachable MCP
server under Settings, Integrations, Connected
tools and Test it until it shows its tools; open a
chat, say "use the <server> MCP server to echo
hello", approve the call when the approval card
asks (every MCP tool is world-acting, so it asks
first), and read the echoed result in the reply.
