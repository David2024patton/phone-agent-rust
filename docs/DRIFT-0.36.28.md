# DRIFT 0.36.28: Hugging Face hub search for local models (NG12)

## What was ordered

Parity ledger NG12: the original searches the Hugging
Face hub for local models, with fit estimates against
the device; ours was the bundled catalog plus import
only. Build the original's hub search one for one: the
hub search surface in the local model library, fit
estimates against the device, and download from search
results through the existing downloader. The prep note
is Gap 12 in parity-prep-2026-12-22.md.

## What was built

### The hub module in the core

New module `hub` in core/02-model-store
(src/hub.rs), a one-for-one port of the original's
HuggingFaceSearch.kt:

- Query building: GET against the named endpoint
  setting; the search text trimmed, capped at the
  named 120 characters, omitted when blank; GGUF
  sends filter=gguf and filter=text-generation;
  safetensors sends filter=safetensors plus
  pipeline_tag=text-generation; sort from the sort
  enum (Popular downloads, Trending trendingScore,
  Newest lastModified, Most liked likes);
  direction=-1; limit clamped to 1..=100; expand[]
  repeated for exactly downloads, likes, gated,
  private, lastModified, safetensors.
- Response handling: a body over the named 2 MiB cap
  is refused with "Hugging Face sent more data than
  expected."; status wording is "Hugging Face is
  busy. Try again in a moment." for 429 and
  "Hugging Face returned HTTP <code>." otherwise.
- Parsing: only ids matching the repository rule
  [A-Za-z0-9_.-]{1,96}/[A-Za-z0-9_.-]{1,96} survive;
  gated repositories (true, or any string such as
  "auto" or "manual") and private repositories are
  dropped silently, because they need a login this
  app never asks for.
- Result fields: repository, downloads, likes,
  parameters (nullable), downloadBytes (nullable,
  safetensors only), updated (lastModified), format;
  derived author, name, and the repository page URL.
  Parameters come from safetensors.total for
  safetensors; for GGUF from that total when present,
  else parsed from the repository name with the
  original's token rule (7B, 1.5B, 135M; B is 1e9,
  M is 1e6). The safetensors download estimate sums
  per-dtype counts times the original dtype table
  (8, 4, 1, and 2 by default); a zero total yields
  no estimate. GGUF results never carry a download
  size; the Q4 estimate stands in.
- Fit estimate, kept visibly separate from fit.rs:
  Q4 bytes are parameters times 0.6, plus 900 MiB of
  runtime overhead, fitting when the device is
  supported (ABI arm64-v8a or x86_64) and the total
  is at most 55 percent of total RAM. An unknown
  parameter count fits on any supported device. The
  existing exact-size classifier in fit.rs is
  untouched and still judges catalog entries.
- compact_count renders 1,234 as "1.2K" and
  3,400,000 as "3.4M", with the original thresholds.

Fourteen unit tests in the module pin the URL shape
for both formats, every sort wire value, the query
cap and limit clamp, the gated, private, and invalid
filtering, both parameter sources, the dtype table,
the download estimate, the oversized refusal, the
status wording, the name token parser, the fit rule,
the supported ABIs, and the compact counts.

### Settings

Thirteen named settings in core/01-config, beside
the existing fit fractions: hub_search_enabled (the
switch for the Hugging Face source), hub_search_base_url
(the endpoint, so a fixture door can stand in),
hub_search_query_max_chars (120), hub_search_page_size
(25), hub_search_limit_max (100),
hub_search_response_max_bytes (2,097,152),
hub_search_connect_timeout_ms (15,000),
hub_search_read_timeout_ms (20,000),
hub_search_call_timeout_ms (30,000),
hub_search_debounce_ms (450),
hub_fit_q4_bytes_per_parameter (0.6),
hub_fit_runtime_overhead_bytes (943,718,400), and
hub_fit_ram_fraction (0.55). The sort list and the
expand field list are protocol constants in hub.rs,
as they are constants in the original.

### The JNI wires

app-core gains hub_jni: nativeHubConfigJson (the hub
settings), nativeHubSearchUrl (the built URL),
nativeHubParse (the result rows as JSON, each with
the fit verdict against the phone's RAM and ABI),
and nativeHubErrorForStatus (the status wording).
Every export is a thin wire; each parse and refusal
is recorded through the app diagnostic log, which
rides the telemetry heartbeat to our own collector
(Beacon). No query text is logged, only the format,
the sort, the limit, and result counts.

### The panel in the shell

New file HubSearchPanel.java renders the Hugging
Face source inside the Local models Explore tab in
OnboardingActivity, which is where our Browse
surface lives. The Explore tab now carries the
original's source chips, Curated and Hugging Face,
on both format tabs, shown only while the hub
switch is on. The panel:

- shows the per-format search hint ("Search GGUF
  models on Hugging Face" or "Search safetensors
  models on Hugging Face") and, on the safetensors
  format, the conversion note verbatim;
- debounces typing by the named 450 ms, and re-runs
  on any change of format, term, sort, or limit;
- shows the four sort chips with Popular selected
  first, and the Fits my phone chip starting on,
  filtering on the core's fit verdict;
- renders each result card as name, "by <author>",
  the facts line (downloads, likes, parameters when
  known, "About <size> to download" for safetensors
  only), the fit badge "Should fit" or "Likely too
  large" only when a Q4 estimate exists, and a View
  files button;
- shows errors as "Could not reach Hugging Face.
  <message>", the empty text "No models found. Try
  another search or turn off Fits my phone.", and a
  Load more button, only when the raw result count
  reaches the current limit, that raises the limit
  by one page.

The HTTP call rides the shell's HttpURLConnection
with the named connect and read timeouts, and the
body is read under the named cap before the core
parses it; the core refuses an oversized body again
on its own side of the seam.

### Selection and download

View files lists the repository's files from the
hub's repository record, filtered to the searched
format. Picking a GGUF file starts the existing
link download flow (DownloadService, unknown
length) against the file's resolve URL, so the
finished file is validated and registered exactly
like a pasted link import and lands in My models.
Search results are never downloaded in one tap
from the card.

## Honest gaps and deliberate differences

- Safetensors file picks stop at a plain popup.
  The original's flow feeds the file into a
  conversion path; ours has no safetensors loader
  or conversion yet (ledger KG14, the labeled slot
  this release leaves in place for the curated
  safetensors tab). The hub search itself, the
  parameter count, and the download estimate for
  safetensors results are all real.
- The original's View files opens its custom model
  dialog prefilled, which auto-runs a file lookup
  through its resolveLink path and then a download
  confirmation dialog naming size, source host, and
  license. Ours has no resolveLink or confirmation
  dialog to prefill: View files lists the files
  directly from the hub record, and a pick goes
  straight into the existing link download, whose
  own flow names the file and validates it as a
  GGUF when it lands. The shape differs; the road
  (search, files, pick, normal download, library)
  is the same.
- The original panel re-renders in place on state
  changes (Compose). Ours rebuilds the Explore tab
  on source and format changes, so an in-progress
  query is re-run on return to the panel; the query
  text, sort, filter, and limit survive in the
  host's kept state.
- Overlap with KG14: this release adds hub search
  to the safetensors format tab and keeps the
  curated safetensors slot wording untouched. KG14
  stays open: safetensors models still cannot load,
  and the Performance tab is still a slot.

## Gates

(To be filled with the final gate results.)

## Proof

(To be filled with the emulator drive and captures.)
