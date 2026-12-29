// Package config owns every operational limit and endpoint for the
// Cortex Critic Workbench. Limits are configuration with defaults,
// never magic constants compiled into other modules. No secret value
// is ever logged: MiMoAPIKey and CortexAPIToken appear in String
// output only as set or unset.
package config

// FormatVersion is the version stamped on data formats produced by
// this project: text blocks, chunks, run records and export manifests.
const FormatVersion = 1

// EnvPrefix is the prefix for all workbench environment overrides.
const EnvPrefix = "CRITIC_"

// DefaultRepoBriefPieceBytes is the shipped default for
// RepoBriefPieceBytes, named once so every consumer reads
// the same value: Defaults (internal/config/load.go) seeds
// the field from it, and the brief fallbacks in
// internal/repostate resolve a non-positive cap to it. The
// default must not be restated as a literal anywhere else.
const DefaultRepoBriefPieceBytes = 4096

// BriefSeedSourceCount is the number of standing sources
// a project brief seeds from: internal/repostate's
// BriefSources (the repo's RULES, MAP, relational map
// summary, and STATUS). Validate's brief budget floor
// counts one maximum-size piece per source; a test in
// internal/repostate pins this count against the real
// source list, so the two cannot drift apart silently.
const BriefSeedSourceCount = 4

// BriefSeedFramingBytes is the framing headroom Validate
// allows on top of the seed's excerpts when it floors the
// brief budget: the brief's title and intro, its commit
// lines, the per-source headings, and the cut markers.
// The largest seed measures about 1100 bytes of framing;
// the allowance leaves room for a long repo key in the
// title line.
const BriefSeedFramingBytes = 2048

// GateRunIDStampPath is where the Docker build stamps the
// gate run ID inside the image (Lane 6 item 8; the
// Dockerfile copies the stamp to this exact path). A var,
// not a const, so tests can point it at a fixture file.
var GateRunIDStampPath = "/app/gate-run-id"

// Config holds all configuration for the workbench.
type Config struct {
	Version int

	Addr   string
	Domain string

	MiMoBaseURL    string
	MiMoModel      string
	MiMoGruntModel string
	// MiMoAPIKey is read from MIMO_API_KEY only. Never log it.
	MiMoAPIKey string

	// Judge route endpoints and keys (judge route switch,
	// 2026-11-14): the server route a run rides is chosen by
	// the stored judge route setting (internal/judgeroute),
	// and each position resolves its endpoint and key here.
	// MiMoPayGoAPIKey and MiMoPlanAPIKey are the two MiMo
	// billing routes' keys, read from MIMO_API_KEY_PAYGO and
	// MIMO_API_KEY_PLAN. Never log either. Their base URLs
	// default to the routes' known hosts and can be overridden
	// (MIMO_PAYGO_BASE_URL, MIMO_PLAN_BASE_URL) if Xiaomi ever
	// moves them. LocalBaseURL and LocalModel name the local
	// judge (CRITIC_LOCAL_BASE_URL, CRITIC_LOCAL_MODEL): the
	// compose llama service by default. The legacy pair
	// (MiMoAPIKey, MiMoBaseURL) remains the fallback a MiMo
	// position resolves through when its own key is unset.
	MiMoPayGoAPIKey  string
	MiMoPayGoBaseURL string
	MiMoPlanAPIKey   string
	MiMoPlanBaseURL  string
	LocalBaseURL     string
	LocalModel       string

	// MiMoTemperature is the sampling temperature sent on every
	// panel chat call (model parameter lock, 2026-11-08). The
	// panel's diversity comes from lens order and framing, not
	// from sampling noise: a low fixed temperature keeps the
	// five critics from inventing wild readings of the same
	// material. The client sends the configured value exactly,
	// never the provider default. Env override:
	// CRITIC_MIMO_TEMPERATURE. Must be in [0, 2].
	MiMoTemperature float64

	// MiMoThinking is the default deep thinking mode for
	// panel calls (thinking switch, 2026-11-08): "enabled"
	// or "disabled", sent on every panel call as thinking
	// {"type": <value>}. A run may override it per run; the
	// resolved value is stamped on the run record. Env
	// override: CRITIC_MIMO_THINKING. Note the provider
	// fact: with thinking enabled the provider forces
	// temperature 1.0, so MiMoTemperature only truly
	// applies with thinking disabled.
	MiMoThinking string

	// MaxRunTokens caps the total model tokens (prompt plus
	// completion, as the provider reports them) one panel run
	// may spend across all its calls (David's decision,
	// 2026-11-08, closing the unbounded-spend gap). When a run
	// crosses the cap it stops and is marked failed with a
	// plain reason naming the cap; it is never silently
	// truncated. Env override: CRITIC_MAX_RUN_TOKENS. Must be
	// positive; zero or negative is rejected at validation,
	// never treated as unlimited.
	MaxRunTokens int64

	// PanelSize is how many identical full-spectrum critics a
	// full panel run seats (Wave 2 Lane H, 2026-12-09). Five
	// is the floor and the default: a full run seats five or
	// more, and Validate refuses a smaller value by name
	// rather than silently raising it. A run stamps the size
	// it ran with on its record (store.Run.PanelSize), and
	// every denominator downstream (consensus bands,
	// completeness, progress) reads the run's own size, so
	// raising this re-seats future runs without rewriting the
	// meaning of finished ones. Env override: PANEL_SIZE.
	// Single-critic mode never reads it: it seats critic 1
	// alone by definition.
	PanelSize        int
	PanelConcurrency int

	// MaxRunsPerDay caps how many runs one owner may create in a
	// trailing 24 hour window (audit 2026-10-29, finding 8). It is
	// the brake that keeps one owner, or one leaked key, from
	// fanning out unbounded panel runs against the MiMo budget.
	// Env override: CRITIC_MAX_RUNS_PER_DAY. Must be positive;
	// zero or negative is rejected at validation, never treated
	// as unlimited.
	MaxRunsPerDay int

	MaxUploadBytes int64
	// MaxParseBytes is the size cap handed to the parse layer for
	// one uploaded file. It exists because the parse package default
	// (32 MiB) refuses the project's own test corpus: the iTaK Eco
	// Archive PDF is 34,616,278 bytes. The second corpus file, the
	// Critic repo full text at 1,189,240 bytes, in turn exceeds the
	// flatten package default cap of 1 MiB wherever that default is
	// what a caller passes; the runs path passes MaxUploadBytes
	// there instead. Both defaults are therefore 64 MiB, so a
	// default deployment accepts both corpus files whole.
	MaxParseBytes     int64
	ChunkSize         int
	ChunkOverlap      int
	RequestTimeoutSec int

	// PanelTimeoutSec bounds ONE whole panel execution, not one
	// HTTP request. Chunked dispatch runs sections sequentially,
	// and a corpus-scale input (the Eco Archive PDF is about 240
	// sections at the 200k default) cannot finish inside the
	// per-request timeout, so panel execution gets its own
	// generous, config-driven budget. Env override:
	// CRITIC_PANEL_TIMEOUT_SEC. Must be positive.
	PanelTimeoutSec int

	// ProviderMaxRedirects caps the redirect hops one provider
	// dispatch call follows under the transport guard
	// (cmd/workbench/provider_transport_guard.go). It is NOT
	// the material fetcher's cap (CRITIC_MAX_FETCH_REDIRECTS,
	// default 3): fetched material is arbitrary user-supplied
	// URLs, where a tight cap is right, while a provider
	// endpoint is an account's chosen API gateway, and real
	// gateways chain a few legitimate hops (an http to https
	// upgrade, a regional redirect, a trailing-slash fix).
	// The default is 5: room for those chains, and still far
	// too few hops for a redirect loop or a bounce chain to
	// do any work before the cap kills the call. Env
	// override: CRITIC_PROVIDER_MAX_REDIRECTS. Must be
	// positive.
	ProviderMaxRedirects int

	// ProviderDialTimeoutSec bounds one dial through the
	// provider transport guard's guarded DialContext (the
	// validated dial member routes connect through). The
	// default is 30, the same bound the default transport's
	// dialer carries, so guarding a route does not change how
	// long a connect attempt may take. Env override:
	// CRITIC_PROVIDER_DIAL_TIMEOUT_SEC. Must be positive.
	ProviderDialTimeoutSec int
	// PanelCallTimeoutSec bounds ONE judge call: it is the
	// timeout handed to the HTTP client behind a single
	// critic request (and to the verify and cross-check
	// calls). Deadline split (Critic 1 and Critic 4 fix,
	// 2026-12-04): before the split, the whole-run budget
	// above was handed to every HTTP client, so one hung
	// call could burn the entire run's hour and the retry
	// stack replayed the dead judge for hours. A single call
	// gets its own budget now; the whole-run budget stays
	// the outer bound. Env override:
	// CRITIC_PANEL_CALL_TIMEOUT_SEC. Must be positive.
	PanelCallTimeoutSec int

	// PanelUnitTimeoutSec bounds ONE (section, pass) unit of
	// a chunked panel run: all the critic calls for that
	// unit together. On the sequential local route a unit
	// runs its calls one after another, so the unit budget
	// is deliberately generous; it exists so one stuck unit
	// ends as a named partial timeout the finish-panel door
	// can resume, instead of eating the whole run. The
	// default (1800) sits at half the whole-run default:
	// the unit context nests inside the run context, so a
	// unit budget at or above the run budget could never
	// fire (gate fix round, 2026-12-04: at the old 3600
	// default the panel_unit_timeout diag seam was dead
	// code as shipped). Half the run budget still leaves a
	// unit room for several per-call budgets in sequence,
	// and leaves the run room to land partial and be
	// resumed when a unit does die. Env override:
	// CRITIC_PANEL_UNIT_TIMEOUT_SEC. Must be positive.
	PanelUnitTimeoutSec int

	// PanelSectionChars is the maximum size of one panel
	// material section, in characters, for chunked panel
	// dispatch (panel.DefaultMaxSectionChars is the panel
	// package's own default for direct callers). The default
	// fits the local judge's 40,960-token window: a section
	// plus the largest pass prompt plus the reply stays
	// inside it (calibration round 1, 2026-11-11: the old
	// 200,000-character default overflowed the window and
	// every critic call was refused). Env override:
	// CRITIC_PANEL_SECTION_CHARS. Must be positive.
	PanelSectionChars int

	// PanelFileSections selects the chunked panel's per-file
	// split (release 1.13.0): when true, repo-shaped material
	// is judged one file per critic call
	// (panel.SplitSectionsByFile) instead of packing block
	// units into sections up to PanelSectionChars. The model
	// study (2026-11-18) found per-file calls are the single
	// largest recall lever for a local judge: given the whole
	// bundle at once the seated models missed whole files;
	// given one file per call they judged it completely. Env
	// override: CRITIC_PANEL_FILE_SECTIONS.
	PanelFileSections bool

	// CompactRulebook renders checklist items in the critic system
	// prompt as ID and title only (omitting HowToTest prose),
	// cutting the code-security prompt from ~59.5k tokens to ~6k
	// tokens so local judges like Muse-Glimmer-30B fit comfortably
	// and API token burn drops by ~85%. Env override:
	// CRITIC_COMPACT_RULEBOOK (default true).
	CompactRulebook bool

	// VisionEnabled attaches captured walker screenshots to
	// ux-visual pass calls for multimodal judges (e.g. Glimmer
	// with mmproj). Env override: CRITIC_VISION_ENABLED.
	VisionEnabled bool

	// RiskRouting scales critic count per file in full-panel runs
	// (5 critics on high/standard-risk files, 1 critic on low-risk
	// docs/tests/data). Env override: CRITIC_RISK_ROUTING.
	RiskRouting bool

	CortexAPIURL string
	// CortexAPIToken is the bearer token for the Cortex promote
	// door (POST /api/promote). Read from CORTEX_API_TOKEN only,
	// matching the name the Cortex server deploy uses. Never log it.
	CortexAPIToken string

	// WalkerURL is the base URL of the live page walker sidecar
	// (cmd/walker), which captures run screenshots at desktop,
	// tablet, and phone widths (PLAN S13, TODO T-E.4). Empty means
	// no walker is deployed: URL runs proceed without screenshots
	// and their walk status reads unavailable. Env override:
	// CRITIC_WALKER_URL.
	WalkerURL string

	// RunnerToolchainDir is the directory holding the Go
	// toolchain binaries (go, gofmt) the throwaway runner
	// (internal/runner) pins at the head of its scrubbed
	// environment's PATH, so a target repo's own gate can
	// find the toolchain inside the clone even though the
	// clone's HOME is a scratch dir (Lane 5 item 4). Empty
	// means the precheck resolves the directory from the go
	// binary on the server process's own PATH at run time;
	// when that also finds nothing, runner children get the
	// plain system PATH exactly as before the pin existed.
	// Env override: CRITIC_RUNNER_TOOLCHAIN_DIR.
	RunnerToolchainDir string

	// RunnerCargoBinDir is the directory holding the cargo
	// binary the runner pins into its scrubbed environment
	// beside the Go toolchain directory (Lane 5 fix round 1,
	// gate critic finding 1c): a target repo's own gate can
	// run cargo steps (this repo's scripts/check.sh runs the
	// engine's cargo test, and fails loudly when the tree
	// exists but cargo does not), and the scrubbed PATH
	// alone cannot find cargo. Empty means the precheck
	// resolves the directory at run time from the cargo
	// binary on this process's own PATH, or from
	// $HOME/.cargo/bin when cargo lives there; when that
	// also finds nothing, the pin omits cargo, exactly as
	// before this knob existed. Env override:
	// CRITIC_RUNNER_CARGO_BIN_DIR.
	RunnerCargoBinDir string

	// RunnerFlutterBinDir is the directory holding the
	// flutter binary (the pinned SDK's bin directory) the
	// runner pins into its scrubbed environment beside the
	// Go toolchain directory, for the same reason as
	// RunnerCargoBinDir: a target repo's gate can run
	// flutter steps (this repo's scripts/check.sh runs
	// flutter analyze and test), and the scrubbed PATH
	// alone cannot find the SDK. Empty means the precheck
	// resolves the directory at run time from the flutter
	// binary on this process's own PATH; when that finds
	// nothing, the pin omits flutter. Env override:
	// CRITIC_RUNNER_FLUTTER_BIN_DIR.
	RunnerFlutterBinDir string

	// WalkTimeoutSec bounds ONE live walk on the workbench side:
	// the whole request to the walker, all three screenshots
	// included. The walk is evidence gathering inside run ingest,
	// so it gets a budget of its own and a timed out walk degrades
	// the run's screenshots to unavailable, never the run itself.
	// The budget must exceed the walker's own total walk budget
	// (WALKER_TIMEOUT_SEC, default 100) by at least
	// walk.BudgetMargin: when it did not (45 against the walker's
	// 90, production 2026-10-30), this deadline cancelled the
	// request mid-capture and the walker's Chromium was killed.
	// The default is 120, and buildServer's caller checks the
	// invariant against the walker's /healthz at boot and warns
	// when it is violated. Env override: CRITIC_WALK_TIMEOUT_SEC.
	// Must be positive.
	WalkTimeoutSec int

	SurrealURL  string
	SurrealNS   string
	SurrealDB   string
	SurrealUser string
	SurrealPass string

	// SessionTTLHours is the session lifetime (env
	// SESSION_TTL_HOURS). The default is 12 hours: a copied
	// session token is a credential until it expires, and
	// logout (POST /api/logout) revokes server-side, so the
	// TTL is the exposure window for a token nobody revoked
	// (shortened from 24, security fix 2026-12-04).
	SessionTTLHours int

	// SignInCodeTTLSec is how long an email sign-in code (and
	// its one-tap link) stays valid, in seconds (env
	// SIGNIN_CODE_TTL_SEC). The default is 600 (10 minutes).
	// The auth store reads it at boot, and the sign-in email
	// and pages state the same live value, so the lifetime a
	// person is promised is the lifetime the store enforces.
	// Before the CODE-HARD-001 fix (2026-12-09) the lifetime
	// was a compiled constant in internal/auth that no setting
	// could reach while the copy restated it in four places.
	SignInCodeTTLSec int

	// SMTP settings for the email sign-in code delivery
	// (internal/mailer). Host empty means no SMTP is configured
	// and codes fall back to the server diag log. Env overrides:
	// CRITIC_SMTP_HOST, CRITIC_SMTP_PORT (default 587; 465 selects
	// implicit TLS), CRITIC_SMTP_USER, CRITIC_SMTP_PASS,
	// CRITIC_SMTP_FROM (default: the user). SMTPPass is a secret:
	// it is never logged and String renders it as set or unset.
	SMTPHost string
	SMTPPort int
	SMTPUser string
	SMTPPass string
	SMTPFrom string

	// AlphaFlux grant source (TODO T-B.26): the ONE AlphaFlux
	// user database (SurrealDB namespace alphaflux, database
	// main) whose product_grant table will decide workbench
	// access. All three of AFDBURL, AFDBUser and AFDBPass are
	// set together or all empty; empty is the unconfigured state
	// (the local privileged rule decides alone) and a partial
	// set is a validation error. The credential is scoped to
	// that database and its values live server-side only. Env
	// overrides: CRITIC_AFDB_URL, CRITIC_AFDB_USER,
	// CRITIC_AFDB_PASS. AFDBPass is a secret: it is never logged
	// and String renders it as set or unset. AFDBCacheTTLSec
	// bounds how long one grant lookup result is reused before
	// the source is asked again (env CRITIC_AFDB_CACHE_TTL_SEC).
	AFDBURL         string
	AFDBUser        string
	AFDBPass        string
	AFDBCacheTTLSec int

	// The GitHub App (TODO T-H.12, David's order 2026-11-07):
	// the workbench's own GitHub identity for reading the repos
	// the app is installed on. GHAppID and GHAppKeyB64 are set
	// together or both empty; empty is the dormant state (repo
	// targets then answer the not-installed refusal, exactly as
	// before the app existed), and a partial set is a validation
	// error. GHAppKeyB64 is the app's PEM private key, base64
	// encoded so it survives an env file intact. It is a secret
	// of the highest order: it is never logged, String renders it
	// as set or unset, and it lives only in the server deploy
	// env. Env overrides: CRITIC_GHAPP_ID, CRITIC_GHAPP_KEY_B64.
	GHAppID     string
	GHAppKeyB64 string
	// GHAppWebhookSecret is the GitHub App's webhook secret
	// (CRITIC_GHAPP_WEBHOOK_SECRET): the workbench verifies the
	// HMAC signature on every installation lifecycle webhook
	// against it. It is independent of the id and key pair: an
	// empty secret does not block repo fetches, it only leaves
	// the webhook endpoint refusing (fail closed), because an
	// unsigned lifecycle event must never move a tenant's
	// installation record. Same secrecy rules as the key.
	GHAppWebhookSecret string

	// The results GitHub App (TODO T-H.14, David's order
	// 2026-11-07): a SECOND app, separate from the read app
	// above, whose only job is writing finished run reports
	// into a results repo on each user's own GitHub account.
	// Contents read and write on results repos only. Same
	// discipline as the read app: ResultsGHAppID and
	// ResultsGHAppKeyB64 are set together or both empty, empty
	// is the dormant state (filing quietly skips), a partial
	// set is a validation error, and the key is never logged.
	// Env overrides: CRITIC_RESULTS_GHAPP_ID,
	// CRITIC_RESULTS_GHAPP_KEY_B64.
	ResultsGHAppID     string
	ResultsGHAppKeyB64 string

	// WebDir, when set, points at a Flutter web build directory the
	// server serves at / (SPA). Empty means the Go template landing
	// is served instead (fallback and local dev).
	WebDir string

	// QueueStaleDays is the review queue's stale threshold
	// (TODO T-H.23): a queued pull request whose newest
	// activity is older than this many days is flagged stale
	// on its card, with the reason in words. Flagging never
	// closes or reorders anything; it is a flag only. Env
	// override: CRITIC_QUEUE_STALE_DAYS. Must be positive.
	QueueStaleDays int

	// ReviewCommentCap is the most inline comments one
	// posted pull request review carries (TODO T-H.22 wave
	// 5b): a diff run whose surviving findings anchor to
	// more changed lines than this posts the first ones (most
	// serious first) and counts the rest in the review
	// summary, so a huge review stays readable and inside
	// GitHub's practical limits. Env override:
	// CRITIC_REVIEW_COMMENT_CAP. Must be positive.
	ReviewCommentCap int
	// ThinkingBudgetTokens is the thinking budget the
	// reasoning resolver hands to budget-dialect providers
	// (TODO T-H.26 pattern 5) when a run's thinking choice
	// is enabled. It is a ceiling the provider thinks
	// under, in tokens.
	ThinkingBudgetTokens int
	// LocalPanelReplyTokens is the output ceiling on panel
	// critic calls judged on the local provider route
	// (calibration fix pack, 2026-11-11). The shared client
	// default of 8,192 tokens cut full lens pass replies off
	// mid-JSON on the local judge, and the critic then failed
	// on the retry as well; a local pass reply needs roughly
	// double. The budget rides config like every other limit,
	// is applied only to local-route clients, and is stamped
	// on the run record (store.Run.ReplyTokens). Env
	// override: CRITIC_LOCAL_PANEL_REPLY_TOKENS. Must be
	// positive.
	LocalPanelReplyTokens int
	// LocalReasoningEffort is the reasoning_effort tier sent
	// on local judge route calls to a harmony-family model
	// (gpt-oss, Muse Glimmer) (release 1.13.0). The model
	// study (2026-11-18) proved the field is the working
	// reasoning knob on llama.cpp for this family: at low,
	// Glimmer's bundle passes stayed strict and clean at a
	// median 66 seconds, and for gpt-oss low is the
	// difference between finishing a pass and not finishing
	// at all. Default "low". One of "", "none", "low",
	// "medium", "high"; empty sends no field and leaves the
	// server default in force. Env override:
	// CRITIC_LOCAL_REASONING_EFFORT. Sent ONLY on the local
	// judge route (and the local fallback judge, which is a
	// local call when it fires), never on a MiMo position:
	// the wire-shape discipline of applyMiMoWireShapes runs
	// both ways.
	LocalReasoningEffort string
	// LocalThinking is the thinking switch for a Qwen-family
	// model on the local judge route (release 1.13.0),
	// carried as chat_template_kwargs enable_thinking: the
	// study proved reasoning_effort moves nothing on Qwen,
	// while the template switch takes its reasoning to zero,
	// which is what made its per-file passes finish. One of
	// "", "enabled", "disabled"; empty (the default) sends
	// no kwargs and leaves the model's own default in force.
	// Env override: CRITIC_LOCAL_THINKING. Local route only,
	// exactly like LocalReasoningEffort.
	LocalThinking string
	// VerifyFindings turns the findings verification stage
	// on or off (TODO T-H.26 pattern 2): after the panel
	// merges, a cheap-model verifier re-checks the findings
	// in batches before the verdict. Default on; the
	// operator can turn it off for a run profile that
	// cannot afford the extra calls.
	VerifyFindings bool
	// FallbackEnabled turns the judge failover on or off
	// (release 1.9.0): when a server-route run's MiMo
	// position (paygo or plan) reports out of credits, the
	// run's remaining critic calls move to the local
	// fallback judge instead of failing. Default on; the
	// operator can turn it off to see quota failures raw.
	// The older account opt-in capacity chain (TODO T-H.26
	// pattern 4) is governed by the account's own profile
	// flag, not by this knob.
	FallbackEnabled bool
	// RunMaxAttempts is the run level retry budget (release
	// 1.10.0): how many times one run may be attempted in
	// total before it is given up as failed. A failed attempt
	// is retried automatically from the start of the pipeline
	// while attempts remain; the failure email goes out only
	// when the last attempt fails. Default 3 (David's order
	// 2026-11-18); the range is 1 to 5, where 1 restores the
	// old no-retry behavior. Env override:
	// CRITIC_RUN_MAX_ATTEMPTS.
	RunMaxAttempts int
	// RetryProbeEnabled gates the judge health probe and
	// backoff that guard an automatic retry (reliability
	// fix, 2026-12-05): before a retry attempt starts, the
	// run's resolved judge endpoint is probed, and while
	// the probe says the judge is down the retry waits on
	// the backoff below instead of burning one of the
	// run's attempts against a dead endpoint. Default on;
	// the operator can turn it off to restore the
	// immediate relaunch behavior. Env override:
	// CRITIC_RETRY_PROBE_ENABLED.
	RetryProbeEnabled bool
	// RetryProbeTimeoutSec bounds ONE probe call against
	// the judge endpoint: a probe that cannot answer
	// inside it counts as the judge being down. Default
	// 10. Env override: CRITIC_RETRY_PROBE_TIMEOUT_SEC.
	RetryProbeTimeoutSec int
	// RetryBackoffBaseSec is the first wait between two
	// probes of a down judge; each later wait doubles
	// until RetryBackoffCapSec. Default 15, cap default
	// 60. Env overrides: CRITIC_RETRY_BACKOFF_BASE_SEC,
	// CRITIC_RETRY_BACKOFF_CAP_SEC.
	RetryBackoffBaseSec int
	RetryBackoffCapSec  int
	// RetryProbeWaitMaxSec is the total wait budget for
	// one retry: when the probes have kept the retry
	// waiting this long, the retry launches anyway and
	// the attempt itself classifies the still-dead judge.
	// The wait is a courtesy to a restarting judge, never
	// a second failure path. Default 180. Env override:
	// CRITIC_RETRY_PROBE_WAIT_MAX_SEC.
	RetryProbeWaitMaxSec int
	// LocalJudgeThrashMinTokPerSec and
	// LocalJudgeThrashMinTokens are the local judge speed
	// guard's floor (local_gpu_guard.go): a completed
	// local call that produced at least the token count
	// at under the per-second rate marks the judge as
	// thrashing (the duplicate-model and VRAM spillover
	// shape), and the run stops spending calls on it.
	// Defaults 5.0 and 50, the values the guard carried
	// as compiled constants before this lane. Env
	// overrides: CRITIC_LOCAL_JUDGE_THRASH_MIN_TOK_PER_SEC,
	// CRITIC_LOCAL_JUDGE_THRASH_MIN_TOKENS.
	LocalJudgeThrashMinTokPerSec float64
	LocalJudgeThrashMinTokens    int
	// LocalJudgePrefillFloorTokPerSec is the prompt
	// processing rate the local judge speed guard assumes
	// when a local server reports no timings block of its
	// own (local_gpu_guard.go): the guard credits the
	// call's elapsed time with the fresh prompt tokens
	// divided by this rate before judging what is left as
	// generation time. The floor is deliberately slow for
	// the seated model class (healthy prompt processing
	// runs several times faster), so the credit errs
	// toward excusing a call, never toward latching a
	// healthy judge whose only fault is a huge prompt.
	// Default 250. Env override:
	// CRITIC_LOCAL_JUDGE_PREFILL_FLOOR_TOK_PER_SEC.
	LocalJudgePrefillFloorTokPerSec float64
	// FallbackLocalBaseURL and FallbackLocalModel name the
	// local fallback judge: the target of the server-route
	// quota failover above and of an opted-in account's
	// capacity fallback (TODO T-H.26 pattern 4). The
	// defaults name the workbench's own compose gpt-oss
	// service, the same endpoint and model the local judge
	// route position uses since the gpt-oss promotion
	// (2026-11-18); a deployment without one points them
	// at its own local server, and the fallback then fails
	// plainly like any dead route.
	FallbackLocalBaseURL string
	FallbackLocalModel   string
	// GapAudit runs the bounded reverse-audit loop after
	// a full-depth panel (TODO T-H.26 pattern 9).
	// GapAuditMaxRounds is the hard round cap before the
	// material-size shrink; GapAuditShrinkBytes is the
	// material size that removes one round from the cap.
	// The cap defaults to 2 (release 1.13.0; it was 4):
	// the model study's proof run spent four rounds and
	// still stopped at the cap, and the later rounds added
	// the least, so a standard run stops at two and the
	// operator raises the cap back to 4 by configuration
	// when a deep hunt is worth its cost.
	GapAudit            bool
	GapAuditMaxRounds   int
	GapAuditShrinkBytes int

	// Risk Lanes (TODO T-H.41): intake-time deterministic risk scoring,
	// three judging lanes (light, standard_verify, strict), never-light
	// surface overrides, and shadow-only authority boundary in v1.
	RiskLanesEnabled       bool
	RiskLowMax             int
	RiskMediumMax          int
	RiskNeverLightSurfaces string
	RiskCohortRepos        string
	RiskCohortAuthors      string
	RiskVetoDelayHours     int

	// Rule Engine (TODO T-I.5, spec section 6.2): the wazero
	// hosted deterministic engine. Every limit is config,
	// never a compiled constant. EngineWasmSHA256 is the
	// build pin: when set, the host refuses to run a .wasm
	// whose digest differs (fail closed, spec 6.3).
	EngineWasmPath          string
	EngineWasmSHA256        string
	EngineMaxSnapshotBytes  int
	EngineMaxMemoryMB       int
	EngineTimeoutMS         int
	EngineMaxMatchesPerRule int
	EngineRegexSizeLimitKB  int
	// Self-Learning Loop (TODO T-I.10 and T-I.11, spec
	// sections 6 and 6.2): EngineMaxTotalMatches caps the
	// total matches a distilled candidate may produce on
	// its source snapshot at the auto-verify gate.
	// EngineQuarantineMinDisputes and EngineQuarantineRate
	// are the dispute thresholds at which a learned rule
	// auto-quarantines.
	EngineMaxTotalMatches       int
	EngineQuarantineMinDisputes int
	EngineQuarantineRate        float64
	// Threat-feed rule sync and ROI (TODO T-I.16, spec
	// sections 5.3 and 6.1): VulnDBDir is the threat
	// database cache root the nightly sync fills and the
	// runner's KEV escalation reads (the same default as
	// runner.DefaultVulnDBDir; the two packages agree on
	// the path by this comment, not by an import).
	// EngineFeedSyncEnabled turns the workbench-side feed
	// sync on; EngineFeedSyncIntervalMin is how often it
	// re-reads the cache after the boot pass (0 leaves the
	// boot pass and the admin trigger only).
	// EngineTokensSavedPerFinding is the stated estimate
	// constant behind the ROI dashboard's tokens-saved
	// figure: an estimate, labeled as one wherever it is
	// shown, never a measurement.
	VulnDBDir                   string
	EngineFeedSyncEnabled       bool
	EngineFeedSyncIntervalMin   int
	EngineTokensSavedPerFinding int

	// Telemetry (Lane 6 item 2, Critic 9, 2026-12-07): the
	// OpenTelemetry metrics export. TelemetryEnabled is the
	// settings switch and defaults OFF: nothing leaves the
	// process until an operator turns it on. OTLPEndpoint is
	// the OTLP/HTTP collector endpoint, read from the standard
	// OTEL_EXPORTER_OTLP_ENDPOINT environment name (no CRITIC_
	// prefix, the OpenTelemetry convention), and per David's
	// rule it names OUR collector on our own servers, never a
	// vendor cloud endpoint. TelemetryIntervalSec is the
	// export period. Env overrides: CRITIC_TELEMETRY_ENABLED,
	// OTEL_EXPORTER_OTLP_ENDPOINT, CRITIC_TELEMETRY_INTERVAL_SEC.
	TelemetryEnabled     bool
	OTLPEndpoint         string
	TelemetryIntervalSec int

	// RunLogBudgetBytes is the persisted per-run diagnostic
	// log budget in bytes (Lane 6 item 4, Critic 9,
	// 2026-12-07): the per-run log a run leaves behind,
	// trimmed from the middle when it exceeds the budget.
	// The default is ten times the 14 KB the value was
	// compiled in as before this knob existed. Env override:
	// CRITIC_RUN_LOG_BUDGET_BYTES.
	RunLogBudgetBytes int

	// RunLogBackend names the durable backend behind the
	// run log store seam (Wave 2 Lane J, 2026-12-09;
	// internal/logstore): "surreal" (the shipped default:
	// the record store the workbench database backs, the
	// pre-lane behavior byte for byte), "files" (one record
	// file per run under RunLogDir), or "memory" (no durable
	// layer at all, the pre-lane unconfigured posture named
	// as a deliberate choice). The in-memory snapshot layer
	// is always on in front of whichever backend is named.
	// Validate refuses any other value by name at boot.
	// Env override: CRITIC_RUN_LOG_BACKEND.
	RunLogBackend string

	// RunLogDir is the directory the files backend of the
	// run log store writes one record file per run into.
	// It is read only when RunLogBackend is "files". Env
	// override: CRITIC_RUN_LOG_DIR.
	RunLogDir string

	// IdempotencyWindowSec and IdempotencyMaxEntries bound the
	// run-creation replay window (API contracts lane item 36,
	// Critic 5, 2026-12-07): a repeated Idempotency-Key (REST)
	// or client_request_id (MCP) inside the window returns the
	// original run instead of creating a second one. Env
	// overrides: CRITIC_IDEMPOTENCY_WINDOW_SEC,
	// CRITIC_IDEMPOTENCY_MAX_ENTRIES.
	IdempotencyWindowSec  int
	IdempotencyMaxEntries int

	// LogLevel is the diagnostic log output level at boot
	// (Lane 6 item 6, Critic 9, 2026-12-07): one of debug,
	// info, warn, error. It is wired through a slog.LevelVar,
	// so an admin can move it at runtime through
	// PUT /api/admin/log-level without a restart; this knob
	// only sets where it starts. Env override:
	// CRITIC_LOG_LEVEL.
	LogLevel string

	// GateRunID names the gate run that cleared this build
	// (Lane 6 item 8, Critic 9, 2026-12-07): scripts/check.sh
	// mints or receives it, the Docker build stamps it into
	// the image at /app/gate-run-id, and the boot log names
	// it, so a running server can be tied to the exact gate
	// run that passed it. Empty means unstamped. Env
	// override: CRITIC_GATE_RUN_ID (wins over the stamp).
	GateRunID string

	// AllowLogCodes permits the no-SMTP log mailer to write
	// sign-in codes to the diag log (Lane 6 item 10, Critic
	// 9, 2026-12-07). Default false. Validate refuses it on
	// a public deployment (PublicProfile), and every boot
	// with it on logs a Warn naming it. Env override:
	// CRITIC_ALLOW_LOG_CODES.
	AllowLogCodes bool

	// PublicDeployment marks this deployment as the public
	// one for safety refusals like AllowLogCodes (Lane 6
	// item 10). The production domain counts as public on
	// its own (PublicProfile); this flag lets any other
	// public facing deployment say so too. Env override:
	// CRITIC_PUBLIC_DEPLOYMENT.
	PublicDeployment bool

	// AuditPackScriptsDir names the directory holding the
	// canonical repomix audit-pack toolkit scripts
	// (judge_fit.py, verify_pack.py, slice_pack.py, and
	// model_book.json) that the pack-fed stage runs (Lane A,
	// pack-fed program, 2026-12-09). The judge shelf
	// (internal/judgefit) reads it; the later pack lanes read
	// the same directory. Empty is the default and means the
	// pack-fed stage is unconfigured: the shelf doors report
	// that plainly and nothing else in the app changes. The
	// directory is deliberately NOT refused at validation
	// when set but missing: a deployment whose scripts were
	// never copied in must still boot and serve every other
	// door, with the shelf reporting itself unconfigured.
	// Env override: CRITIC_AUDIT_PACK_SCRIPTS_DIR.
	AuditPackScriptsDir string

	// AuditPackFitTimeoutSec bounds one judge_fit.py run (a
	// fit or a drift check). The script probes a model
	// server and enumerates the machine's cards, which is
	// quick, but a wedged server probe must not hold an
	// admin request open forever. Env override:
	// CRITIC_AUDIT_PACK_FIT_TIMEOUT_SEC. Must be positive.
	AuditPackFitTimeoutSec int

	// AuditPackCalibTimeoutSec bounds one verify_pack.py
	// --calibrate run (pack-fed program Lane C, 2026-12-09).
	// The script submits a 50,000 character sample to the
	// judge's server and compares token counts, which is
	// quick, but a wedged judge server must not hold an
	// admin request open forever. Env override:
	// CRITIC_AUDIT_PACK_CALIB_TIMEOUT_SEC. Must be positive.
	AuditPackCalibTimeoutSec int

	// Audit pack build (pack-fed program Lane B, 2026-12-09):
	// the packbuild module turns a fetched checkout into a
	// stored Repomix audit pack bundle for the pack-fed
	// critic path. It reads the same AuditPackScriptsDir
	// above (one scripts directory serves both lanes by
	// design); empty means the pack tools are not configured
	// on this server and the pack doors answer unconfigured.
	// RepomixCmd is the Repomix command line, split on
	// spaces; empty means the module default
	// (npx -y repomix@latest). PackPythonCmd is the
	// interpreter the skill scripts run under. PackBundleDir
	// is the filesystem bundle store root. PackCheckTimeoutSec
	// caps each fast static check the build truth runs (the
	// skill's 30 second cap); PackToolTimeoutSec caps each
	// Repomix, slice_pack, and verify_pack run.
	// PackDiffMaxTokens caps the CHANGE_DIFF text appended to
	// the combined instructions in DIFF mode (the skill's
	// 40,000). The four Pack*BudgetTokens are the skill's
	// per-mode Repomix tokenBudget ceilings for the mode
	// pack: FULL_REPO 600,000, KERNEL 50,000, DIFF 120,000,
	// SLICE 400,000. Env overrides: CRITIC_REPOMIX_CMD,
	// CRITIC_PACK_PYTHON_CMD, CRITIC_PACK_BUNDLE_DIR,
	// CRITIC_PACK_CHECK_TIMEOUT_SEC,
	// CRITIC_PACK_TOOL_TIMEOUT_SEC, CRITIC_PACK_DIFF_MAX_TOKENS,
	// CRITIC_PACK_FULL_REPO_BUDGET_TOKENS,
	// CRITIC_PACK_KERNEL_BUDGET_TOKENS,
	// CRITIC_PACK_DIFF_BUDGET_TOKENS,
	// CRITIC_PACK_SLICE_BUDGET_TOKENS.
	RepomixCmd               string
	PackPythonCmd            string
	PackBundleDir            string
	PackCheckTimeoutSec      int
	PackToolTimeoutSec       int
	PackDiffMaxTokens        int
	PackFullRepoBudgetTokens int
	PackKernelBudgetTokens   int
	PackDiffBudgetTokens     int
	PackSliceBudgetTokens    int

	// Pack pipeline (Lane D, 2026-12-09): the pack-fed run
	// path. Repo runs build an audit pack, drift-check the
	// judge, calibrate, and dispatch the pack's slices to the
	// panel instead of the legacy fetched material. Per
	// David's ruling the pipeline is ON by default: the
	// stored pipeline switch (internal/packroute, ccw_setting
	// key pack_pipeline) ships ON as the named opt-out, and
	// PackPipelineEnabled here is the deployment-level
	// opt-out beneath it. URL and file targets are not
	// repo-shaped and always take the legacy path.
	//
	// PackPipelineEnabled is the deployment opt-out. Default
	// true. Env override: CRITIC_PACK_PIPELINE_ENABLED.
	PackPipelineEnabled bool

	// Training dataset export (Wave 2 Lane H, 2026-12-09):
	// at panel run close, and on demand through the admin
	// door, the workbench sweeps the critic-log records an
	// operator keeps in TrainSourceDir and writes the rows
	// those records mark train_ready into a JSONL dataset
	// file under TrainDatasetDir (internal/traindata). Per
	// David's standing posture the export is ON by default:
	// the stored export switch (internal/traindata,
	// ccw_setting key train_export) ships ON as the named
	// opt-out, and TrainExportEnabled here is the
	// deployment-level opt-out beneath it. The workbench's
	// own findings carry no fix or recheck state, so a sweep
	// writes only what placed records prove ready; Lane K's
	// delta rechecks are the future feeder.
	//
	// TrainExportEnabled is the deployment opt-out. Default
	// true. Env override: CRITIC_TRAIN_EXPORT_ENABLED.
	TrainExportEnabled bool

	// Incremental checking (Wave 2 Lane K, 2026-12-09): the
	// pack dispatch keeps one state record per repo
	// (internal/repostate): the baseline commit and file
	// inventory from the first full run, the watermark (the
	// last closed run's head), and the living project brief
	// (Lane L). A later whole-repo run whose head moved
	// packs in DIFF mode past the watermark instead of the
	// default full mode; a same-head run packs the empty
	// diff and says so; a watermark that fell out of the
	// checkout's history falls back to a full pack and
	// names the fallback. The watermark advances only at a
	// closed run. Per David's standing pack posture the
	// behavior is ON by default: the stored incremental
	// switch (internal/repostate, ccw_setting key
	// incremental_checking) ships ON as the named opt-out,
	// and IncrementalCheckingEnabled here is the
	// deployment-level opt-out beneath it. Opting out
	// returns dispatch to the pre-lane behavior exactly,
	// and the run record says it ran full by opt-out.
	//
	// IncrementalCheckingEnabled is the deployment opt-out.
	// Default true. Env override:
	// CRITIC_INCREMENTAL_CHECKING_ENABLED.
	IncrementalCheckingEnabled bool
	// RepoBriefBudgetBytes caps the living project brief a
	// repo's state record carries. Close entries append
	// until the brief passes the budget, then the oldest
	// middle entries fold into a one-line summary (the
	// Lane 6 trim shape), never silently dropped. Default
	// 65536. Env override: CRITIC_REPO_BRIEF_BUDGET_BYTES.
	RepoBriefBudgetBytes int
	// RepoBriefPieceBytes caps one text piece inside the
	// brief: a standing source's seed excerpt, and the
	// decisions line a close entry carries. Longer pieces
	// are cut at the cap with a truncation marker, never
	// silently. Default DefaultRepoBriefPieceBytes. Env
	// override: CRITIC_REPO_BRIEF_PIECE_BYTES.
	RepoBriefPieceBytes int
	// RepoBriefLinkCap caps the run linkage the state
	// record keeps (the run ids that advanced it, newest
	// last); past the cap the oldest ids drop off the list
	// while RunsAdvanced keeps the true total. Default
	// 100. Env override: CRITIC_REPO_BRIEF_LINK_CAP.
	RepoBriefLinkCap int
	// TrainSourceDir is the directory whose critic-log JSONL
	// files the sweep reads. Default
	// /var/lib/critic-workbench/critic-logs. Env override:
	// CRITIC_TRAIN_SOURCE_DIR.
	TrainSourceDir string
	// TrainDatasetDir is the directory dataset files are
	// written into. Default
	// /var/lib/critic-workbench/training-datasets. Env
	// override: CRITIC_TRAIN_DATASET_DIR.
	TrainDatasetDir string

	// Sandbox stage (Lane F, 2026-12-09): the microVM gate
	// stage that runs a candidate fix's build, lint, and
	// test gates inside a disposable sandbox fork and stores
	// the real output as gate provenance. Per David's
	// corrected ruling the stage is ON by default: the
	// stored stage switch (internal/sandbox, ccw_setting key
	// sandbox_stage) ships ON as the named opt-out, and
	// SandboxEnabled here is the deployment-level opt-out
	// beneath it. Sandbox runs are CPU and reference work
	// only; nothing GPU ever routes into a guest.
	//
	// SandboxEnabled is the deployment opt-out. Default true.
	// Env override: CRITIC_SANDBOX_ENABLED.
	SandboxEnabled bool
	// SandboxEngine names the engine behind the seam:
	// "microsandbox" (built, driven through the msb CLI) or
	// "firecracker" (the named fallback; the seam admits it
	// and the stage refuses it plainly until it is built).
	// Env override: CRITIC_SANDBOX_ENGINE.
	SandboxEngine string
	// SandboxMSBPath is the msb executable the microsandbox
	// engine drives. Default "msb" (PATH lookup); a runner
	// with msb off PATH names the absolute path here. Env
	// override: CRITIC_SANDBOX_MSB_PATH.
	SandboxMSBPath string
	// SandboxToolchainImage is the OCI image carrying the
	// toolchain the stage bakes repo images FROM (the spike
	// image: Go, cargo, Flutter, node, python). Env
	// override: CRITIC_SANDBOX_TOOLCHAIN_IMAGE.
	SandboxToolchainImage string
	// SandboxCPUs and SandboxMemoryMB are the hard guest
	// caps, the spike's proven shape (4 vCPU, 4 GiB). Env
	// overrides: CRITIC_SANDBOX_CPUS,
	// CRITIC_SANDBOX_MEMORY_MB. Both must be positive.
	SandboxCPUs     int
	SandboxMemoryMB int
	// SandboxPIDLimit is the guest nproc rlimit. Env
	// override: CRITIC_SANDBOX_PID_LIMIT. Must be positive.
	SandboxPIDLimit int
	// SandboxGateTimeoutSec bounds ONE gate command inside
	// a fork; SandboxRunTimeoutSec bounds ONE whole
	// candidate run (before gates, patch, after gates).
	// The run budget must not be below the gate budget.
	// Env overrides: CRITIC_SANDBOX_GATE_TIMEOUT_SEC,
	// CRITIC_SANDBOX_RUN_TIMEOUT_SEC.
	SandboxGateTimeoutSec int
	SandboxRunTimeoutSec  int
	// SandboxOutputTailBytes caps the output tail stored
	// per gate on a gate-run record. Env override:
	// CRITIC_SANDBOX_OUTPUT_TAIL_BYTES.
	SandboxOutputTailBytes int
	// SandboxMaxPatchBytes caps a candidate patch the stage
	// will carry into a fork. Env override:
	// CRITIC_SANDBOX_MAX_PATCH_BYTES.
	SandboxMaxPatchBytes int
	// SandboxGuestEnvAllow is the comma-separated list of
	// environment variable NAMES a caller may pass into a
	// guest. Default empty: no host environment enters a
	// guest, ever. Values are never logged. Env override:
	// CRITIC_SANDBOX_GUEST_ENV_ALLOW.
	SandboxGuestEnvAllow string
	// The Go gate command sets (first-class language of the
	// stage): the dependency fetch run inside the networked
	// bake, then build, lint, and test run inside every
	// network-less fork. Empty lint or test means that gate
	// is recorded as skipped for Go repos. Env overrides:
	// CRITIC_SANDBOX_GO_FETCH_CMD, CRITIC_SANDBOX_GO_BUILD_CMD,
	// CRITIC_SANDBOX_GO_LINT_CMD, CRITIC_SANDBOX_GO_TEST_CMD.
	SandboxGoFetchCmd string
	SandboxGoBuildCmd string
	SandboxGoLintCmd  string
	SandboxGoTestCmd  string
}

// PublicDomain is the production domain: a deployment
// answering on it is public by definition (Lane 6 item
// 10).
const PublicDomain = "critic.alphaflux.net"
