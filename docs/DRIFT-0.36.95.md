# DRIFT 0.36.95: The generic GitHub door and GitHub search (KG38)

## What shipped

Parity item KG38, "github_api (generic door) and
github_search missing", is CLOSED in this branch. The
ledger count moves 55 to 54 on this branch's base
(recomputed from the ledger rows: the base holds 55
OPEN rows and this tree holds 54, the KG38 row alone
differing).

The original AndroidHarness shape, read from
app/src/main/java/com/androidharness/app/tools/GitHubTools.kt:

- `github_api`: a read-only GET door. One argument,
  `path`: a path beginning with `/` or a full
  https://api.github.com URL. Its normalize step
  rejects non-https, non-api.github.com hosts, and
  userinfo. The reply JSON is pretty printed and
  capped at 24,000 characters with a truncation note;
  the formatted reply names the path, says whether the
  connected account or public access answered, and
  carries the next-page path from the Link header and
  a low rate-remaining note read from reply headers.
- `github_search`: arguments `query` (required),
  `kind` (repositories by default, or code, issues,
  commits, users), and `limit` (1 to 30, default 10).
  It GETs /search/{kind} and shapes the reply into a
  total line plus compact numbered lines per kind.
- Both ride one read client: the stored token goes as
  a Bearer header when present, anonymous public reads
  otherwise, and the token is never copied into a
  result.

Ours, in core/19-connector-github/src/api_door.rs
(new module), riding the existing credential store,
the existing Http seam, and the existing grant
machinery. No second GitHub client, no second auth
path:

- `github_api`: arguments `method` (default GET),
  `path` (required), `body` (optional JSON). The path
  rules are the original's, with the host check derived
  from the named `github_api_base` setting instead of a
  literal host, so a fixture door named in settings can
  stand in for GitHub; dot segments (including
  percent-encoded dots) are refused. The reply is
  shaped the original's way: a header line naming the
  method and path and the connected account, then the
  JSON pretty printed, capped at the
  `github_api_max_output_chars` setting (24,000, the
  original's value) with the original's truncation
  note.
- `github_search`: the original's five kinds and
  per-kind lines, with the kinds, the default result
  count (10), and the maximum (30) carried in the
  `github_search_kinds`, `github_search_default_results`,
  and `github_search_max_results` settings. A limit
  past the maximum is clamped. The query is
  percent-encoded as data, never as URL structure.
- The Http seam gained `request_json` (an explicit
  method verb). Its default dispatches over the
  existing verbs; the app-core UreqHttp transport
  overrides it so PATCH works beside POST and PUT.
- Registry wiring in app-core/src/github_jni.rs: the
  door is built from settings when
  `github_api_door_enabled` is on, its schemas join the
  GitHub family schemas, `github_search` is class
  ReadOnly and `github_api` is class WorldActing in the
  ask ladder, approvals for `github_api` are noted on
  the door at its single stage, and the registry's diag
  line for a door call carries the tool name and the
  outcome proof word only: never the path, the query,
  the body, or the token.

Settings (core/01-config, all named, nothing hard
coded): github_api_door_enabled (default on, the named
opt-out), github_api_allowed_methods (GET, POST, PUT,
PATCH), github_api_max_output_chars (24,000),
github_api_max_body_chars (60,000),
github_search_default_results (10),
github_search_max_results (30), github_search_kinds
(the five kinds).

## The fences, and where they beat the original

The original's door is GET-only, so it needs no fence.
Ours is wider in method and narrower in permission,
on purpose, under the standing law of this tree (the
fenced write tools of 0.19.0 and their successors):

- GET is a read: it rides the stored credential, no
  grant, like the eight read tools.
- POST, PUT, and PATCH are writes. A write runs only
  when `github_write_tools_enabled` is on (it ships
  off) AND an approval grant matches the exact call:
  the pa-approvals payload fingerprint for the full
  argument set, the door's stage, the grant consumed
  by the run so one approval buys exactly one
  execution. This is the same two-stage grant
  machinery the fenced write tools ride; the door is
  not a fence bypass. A write with no grant, or with
  the switch off, makes no HTTP call at all. The fence
  tests pin all three: no grant, switch off, and
  grant-consumed-after-one-run.
- DELETE is refused outright, always, with its own
  refusal text, and the check runs before the allowed
  methods list is consulted: a settings edit that
  lists DELETE cannot widen the door. Agents never
  hard-delete anything, on any door. A test pins this
  with DELETE present in the settings list.
- A method outside the settings list is refused
  before any call. A GET carrying a body is refused.
  A body over `github_api_max_body_chars` is refused
  before any grant is looked up.

## Deliberate differences from the original

- Method width: the original sends GET only; ours
  also sends POST, PUT, and PATCH, fenced as above.
  Recorded here plainly: the door is not a one-for-one
  port on this axis, and the fence precedence is the
  reason.
- Anonymous reads: the original reads public data
  with no account. Ours requires the stored
  credential, like every other GitHub tool in this
  tree, and answers with the family's not-connected
  text when there is none.
- Reply headers: the original reads the Link and
  X-RateLimit-Remaining headers for its next-page and
  rate notes. Our Http seam returns bodies only, so
  those two notes are not carried. A caller pages by
  naming the next path itself, which the door accepts.
- The original's per-status error sentences (its
  githubError table) are not ported: a failed door
  call surfaces the transport's plain error through
  the family's existing plain_http_error mapping, the
  same words the read and write tools already use.

## Tests

core/19-connector-github/tests/api_door_tests.rs, 17
tests against a stub Http door (fixture token only):
DELETE refused with zero HTTP calls, DELETE refused
even when the settings list names it, a write without
a grant refused with zero HTTP calls, a granted write
runs once and the second run is refused, a write with
the switch off refused even with a grant, an unlisted
method refused, a read against the stub shaped and
capped, a full URL on the API host accepted, a foreign
host and dot segments refused, a GET with a body
refused, the door switched off refusing both tools, no
token answering not-connected, search repositories and
issues shaped (including the pull request marker), an
unlisted kind refused with the kinds named, the limit
clamped to the settings maximum, an empty search
answering plainly, and the fixture token absent from
every output checked.

## Gates

Server gate run of record, on a tree verified
identical to this branch by a per-file sha256 manifest
(1,077 files, all OK; build tree
/mnt/alphaflux-data/lulu/build-0.36.95-tree, gates
queued behind the serialized gate queue): cargo test
--workspace 1,716 passed, 0 failed, across 111 suites;
cargo clippy --workspace --all-targets exit 0; cargo
fmt --all -- --check exit 0; full-tree javac exit 0
with 394 classes, log read directly.

Local runs: the two touched crates' suites passed in
full (pa-connector-github, including the 17 door
tests, and pa-config), and local clippy, fmt, and
javac (exit 0, 394 classes) are green. The local full
workspace test run did not finish: rustc was OOM
killed compiling an unrelated dependency (oxidize-pdf)
under this VM's memory limit, exit 101 with no test
failure recorded. The server run above is the gate of
record for the full workspace.

Server release build from the same tree: APK
142,145,872 bytes, under the 146,800,640 cap;
sha256 67648d7d8cc772bb583d18061e6f2be9e98bc91548
a1b600d2883ccdadebfc0a; versionCode 138, versionName
0.36.95; signer SHA-256
175b186342955d25f3c7ca77066eec911ab4bc260a2b5b8438
f8bd45ec85cb7d unchanged; readelf sweep clean on all
8 native libraries; strings sweep zero hits for
AndroidHarness and zero for Sanuu7 across classes.dex
and every library.

## Proof

Emulator proof on ubuntu-server, instance harness95
(cloned from an existing harness AVD, lock files
removed), adb port 6214: the server-built APK
installed clean, dumpsys read versionCode 138 and
versionName 0.36.95 before any capture, and the app
launched to its Home surface, which renders the
Assistant home with the 83 emblem and starters
(captures cap95-home.png and cap95-main.png in
app-captures/captures/).

The stub-door tool proof is the fixture integration
suite: the 17 tests in api_door_tests.rs run both
tools against a stub GitHub door through the same
Http seam the app ships, with a fixture token only: a
github_api read returns the stub's shaped, capped
response; a write without the grant is refused with
its reason and zero HTTP calls; a granted write runs
once; DELETE is refused outright; github_search
returns shaped results for repositories and issues,
with the limit clamped and an unlisted kind refused.
Those tests are part of the green server gate run
above.

An in-app agent drive of the two tools was not run:
the emulator clone carries no model, so no agent run
can call a tool there. That leg, and any live GitHub
call with David's real credential, stays PHONE-PROOF
below. Nothing here fakes it.

## PHONE-PROOF remainder: the live end test

David's end test on his phone, after this release is
live:

1. Connect GitHub in Settings if it is not connected.
2. In a Code thread, ask the agent to read a repository
   through the generic door (for example: use
   github_api to GET /repos/<owner>/<repo>). The reply
   should arrive shaped, headed "GitHub API GET
   /repos/<owner>/<repo> (connected account)".
3. Ask for a search (for example: use github_search
   for your own repository name). The reply should
   arrive as a total line plus numbered lines with
   URLs.
4. Ask the agent to write through the door (for
   example: use github_api to POST a comment on an
   issue). With github_write_tools_enabled off, the
   refusal names the switch. Turn the switch on in
   settings, approve the exact call when the approval
   prompt shows it, and the write runs once; asking
   again without a fresh approval is refused.
5. Ask the agent to DELETE anything through the door.
   The refusal is the door's own text, and nothing is
   sent.
