package store

// Run record types and their helpers: the run struct, its
// satellite records, and the stage and status vocabulary.

import (
	"strconv"
	"strings"
	"time"
	"unicode/utf8"
)

// FailureKindTokenBudget is the FailureKind value recorded on
// a run that stopped because it crossed its per-run token cap
// (CRITIC_MAX_RUN_TOKENS). It is the token cap stop's
// machine-readable marker, the counterpart of the blocked
// status for the no-key stop: readers key on the value, never
// on the wording of the plain failure reason.
const FailureKindTokenBudget = "token_budget_exceeded"

// FailureKindQuota is the FailureKind value recorded on a run
// that stopped because the model provider answered that the
// account's quota is spent (a 402, or the Token Plan
// endpoint's 429 "quota exhausted" shape). Like the token cap
// marker, it is machine-readable: the finish-panel path
// refuses to resume a quota-stopped run, because rerunning
// critics against a spent quota only fails the same way.
const FailureKindQuota = "provider_quota_exhausted"

// FailureKindTimeout is the FailureKind value recorded on a
// run whose panel stopped because a judge call or a whole
// panel execution ran past its deadline (the per-call,
// per-unit, or whole-run budget). Like the other markers it
// is machine-readable: a timeout stop is exactly what the
// finish-panel resume exists for, so unlike the token cap
// and quota kinds it never refuses a resume; it names the
// stop so surfaces can say the panel timed out instead of
// folding it into an ordinary failure.
const FailureKindTimeout = "panel_timeout"

// FailureKindFindingStore is the FailureKind value recorded
// on a run that landed through the failure path because a
// finished critic's findings could not be stored (gate fix
// round 3, 2026-12-04). It names the single-mode store-loss
// landing: the panel finished, the findings are missing,
// and the retry machinery is the repair. Like the timeout
// kind it never refuses a resume; it names the stop so
// surfaces can say the findings could not be saved instead
// of folding it into an ordinary failure.
const FailureKindFindingStore = "finding_store_failed"

// FailureKindLocalUnavailable is the FailureKind value
// recorded on a run judged on the local route whose panel
// stopped because the local judge endpoint itself could
// not serve the calls: a deadline the endpoint never
// answered inside, a transport failure (stopped, refused,
// unreachable), or a quota-shaped answer from a route
// that has no account quota (reliability fix, 2026-12-05).
// Before this kind existed, those stops were classified
// as provider quota exhaustion, which stamped the wrong
// kind, showed the owner Token Plan wording for a local
// service, and closed the finish-panel door the way a
// spent quota does. Like the timeout kind it never
// refuses a resume: the local service coming back is
// exactly what a resume, and the harness's own probe-
// gated retry, exist for.
const FailureKindLocalUnavailable = "local_judge_unavailable"

// FailureKindLocalThrash is the FailureKind value recorded
// on a run the local judge speed guard stopped
// (reliability fix, 2026-12-05): a completed local call
// measured generation below the thrash floor, the
// duplicate-model and VRAM spillover shape, and the run
// stopped spending calls on a judge that could not finish
// them inside any budget. It names the stop as its own
// class, never a generic panel error, and like the local
// unavailable kind it never refuses a resume: freeing the
// graphics card is the remedy, and a resume is how the
// owner spends it.
const FailureKindLocalThrash = "local_judge_thrash"

// CriticState is one critic's recorded stage inside a run:
// where that critic has got to, as a share of the sections it
// has finished. It is written by the run pipeline as the panel
// actually moves (a critic starts, a section returns), never
// animated or guessed, so a view rendering it is showing the
// run's real state.
// GapAuditRecord is the stored outcome of one run's
// reverse-audit loop (TODO T-H.26 pattern 9). StopReason
// is one of the gapaudit stop reasons: "converged",
// "round_cap", or "round_error". A capped loop is
// recorded as a cap, never dressed up as convergence.
type GapAuditRecord struct {
	Rounds        int    `json:"rounds"`
	Added         int    `json:"added"`
	StopReason    string `json:"stop_reason"`
	FormatVersion int    `json:"format_version"`
}

// RiskLaneFactor is one recorded contributor to a run's risk score.
type RiskLaneFactor struct {
	Name   string `json:"name"`
	Weight int    `json:"weight"`
	Detail string `json:"detail"`
}

// RiskLaneRecord is the intake risk score, lane routing decision, and
// shadow authority stamp persisted on a Run (TODO T-H.41).
type RiskLaneRecord struct {
	Score             int              `json:"score"`
	Band              string           `json:"band"`
	Lane              string           `json:"lane"`
	EffectiveMode     string           `json:"effective_mode"`
	AdversarialVerify bool             `json:"adversarial_verify"`
	Overridden        bool             `json:"overridden"`
	OverrideReason    string           `json:"override_reason,omitempty"`
	Surfaces          []string         `json:"surfaces,omitempty"`
	Factors           []RiskLaneFactor `json:"factors,omitempty"`
	CohortMatched     bool             `json:"cohort_matched"`
	Shadow            bool             `json:"shadow"`
	Rule              string           `json:"rule"`
	FormatVersion     int              `json:"format_version"`
}

// Pack path labels on a run's pack record (Lane D,
// 2026-12-09): the two run paths a repo run can take once
// the pack pipeline is attached. A run record with no pack
// record at all predates the pipeline or ran on a bare
// engine; a pack record with Path PackPathLegacy is a run
// the pipeline evaluated and routed to the legacy material,
// with the reason named.
const (
	PackPathPack   = "pack"
	PackPathLegacy = "legacy"
)

// Pack sandbox outcome words (Lane D): the derived outcome
// of the baseline sandbox gate run bound to a pack-fed run,
// beside the raw stage state on the record. Passed means the
// baseline gates all passed; failed means a gate failed or
// the stage broke; unavailable means no runner could serve
// the stage (the run proceeds; the stage never blocks a
// verdict); bypassed means the sandbox stage's own switch
// opted out.
const (
	PackSandboxPassed      = "passed"
	PackSandboxFailed      = "failed"
	PackSandboxUnavailable = "unavailable"
	PackSandboxBypassed    = "bypassed"
)

// PackRecord is the pack provenance stamp on a run (Lane D,
// pack-fed program, 2026-12-09): which path the run took and,
// on the pack path, everything a reader needs to trace the
// judged material back to its bundle: the bundle id, the
// slice files dispatched, the source commit, the judge fit
// the run dispatched under, the calibration verdict and
// factor applied, the counting label used, and the bound
// sandbox gate run's id, raw state, and derived outcome.
// Legacy records carry only Path and Reason; every provenance
// field stays empty, so legacy and pack-fed runs are
// distinguishable on the record itself.
type PackRecord struct {
	Path               string   `json:"path"`
	Reason             string   `json:"reason,omitempty"`
	Mode               string   `json:"mode,omitempty"`
	BundleID           string   `json:"bundle_id,omitempty"`
	SourceCommit       string   `json:"source_commit,omitempty"`
	SourceStamp        string   `json:"source_stamp,omitempty"`
	SliceIDs           []string `json:"slice_ids,omitempty"`
	SliceBudget        int      `json:"slice_budget,omitempty"`
	JudgeFitID         string   `json:"judge_fit_id,omitempty"`
	CalibrationVerdict string   `json:"calibration_verdict,omitempty"`
	CalibrationFactor  float64  `json:"calibration_factor,omitempty"`
	CountingLabel      string   `json:"counting_label,omitempty"`
	SandboxGateRunID   string   `json:"sandbox_gate_run_id,omitempty"`
	SandboxState       string   `json:"sandbox_state,omitempty"`
	SandboxOutcome     string   `json:"sandbox_outcome,omitempty"`
	// Incremental checking (Wave 2 Lane K, 2026-12-09): the
	// decision the dispatch made for this run, in the
	// packdispatch kind words (first, incremental,
	// empty_diff, fallback_full, opt_out, not_applicable),
	// the watermark commit it diffed from when it diffed,
	// a plain note naming anything a reader must not miss
	// (the fallback and why, the opt-out layer, the empty
	// change set), and the version of the repo's living
	// brief (Lane L) the panel read first. All four stay
	// empty on runs the incremental seam never touched
	// (legacy path, resume replays keep the original
	// stamp).
	IncrementalKind string `json:"incremental_kind,omitempty"`
	IncrementalBase string `json:"incremental_base,omitempty"`
	IncrementalNote string `json:"incremental_note,omitempty"`
	BriefVersion    int    `json:"brief_version,omitempty"`
	FormatVersion   int    `json:"format_version"`
}

type CriticState struct {
	ID      int    `json:"id"` // the panel slot (1 to the run's panel size)
	Status  string `json:"status"`
	Percent int    `json:"percent"` // 0 to 100, finished sections as a share of all sections
	// Unit names the (section, pass) unit the critic is
	// judging while running (progress honesty, Critic 1
	// fix, 2026-12-04), in the plain shape "section 3,
	// pass claims". Empty unless the critic is running.
	Unit string `json:"unit"`
	// StartedAt is when the critic's in-flight call
	// started. Zero unless the critic is running.
	StartedAt time.Time `json:"started_at"`
}

// StageState is one pipeline stage's recorded state on a run
// (the stage board's data): where that stage has got to, a
// short detail line, and when it was last written. It is
// written as the pipeline actually moves, never animated or
// guessed, so a view rendering it is showing the run's real
// state.
type StageState struct {
	ID            string    `json:"id"`
	Status        string    `json:"status"`
	Detail        string    `json:"detail"`
	UpdatedAt     time.Time `json:"updated_at"`
	FormatVersion int       `json:"format_version"`
}

// RouteCount is one row of a RouteInventory: a language or
// kind key and how many of the run's repo files it covers.
type RouteCount struct {
	Key   string `json:"key"`
	Files int    `json:"files"`
}

// RouteInventory is the language/kind router's census of a
// run's repo files: the total file count and the breakdowns
// by language and by kind. It is taken when a repo run is
// routed, so reports can show what the router saw.
type RouteInventory struct {
	TotalFiles    int          `json:"total_files"`
	ByLanguage    []RouteCount `json:"by_language"`
	ByKind        []RouteCount `json:"by_kind"`
	FormatVersion int          `json:"format_version"`
}

// BaselineRecord is one repo commit's clean stamp (TODO
// T-H.22): a panel run over that exact commit reached the
// clean verdict (the SHIP word of export.VerdictFor), so the
// commit stands as the repo's comparison point for later
// diff runs. It is plain data with no behavior: the run that
// earned it carries a copy, and the survey store indexes the
// latest one per repo so a later run can name its baseline
// before its own panel starts.
type BaselineRecord struct {
	CommitSHA     string    `json:"commit_sha"`
	Verdict       string    `json:"verdict"`
	RunID         string    `json:"run_id"`
	StampedAt     time.Time `json:"stamped_at"`
	FormatVersion int       `json:"format_version"`
}

// Run is one critic panel inspection.
// AttemptRecord is one failed attempt of a run (run level
// retry, release 1.10.0): the debugging record of why that
// attempt stopped, kept on the run so the exhaustion failure
// email can be composed from it and the history survives a
// restart. A successful attempt leaves no record; the run's
// done state is its own evidence.
type AttemptRecord struct {
	// Number is the attempt that failed, 1 based.
	Number int `json:"number"`
	// Stage is the pipeline stage that failed the attempt
	// (the failRun stage vocabulary: fetch, flatten, panel,
	// gate, reaped, panic).
	Stage string `json:"stage"`
	// Reason is the plain language failure reason the run
	// page showed for this attempt.
	Reason string `json:"reason"`
	// Error is the raw error text of the attempt's failure,
	// the full wrapped chain as one string. It is debugging
	// payload for the failure email and the record, never a
	// run page surface.
	Error string `json:"error"`
	// ErrorTypes names the concrete types along the error's
	// unwrap chain, outermost first, so the typed shape of
	// the failure survives even where the message text is
	// generic.
	ErrorTypes string `json:"error_types"`
	// JudgeRoute and Model are the run's stamps at the
	// moment this attempt failed: the judge route switch
	// position and the panel model that were in force.
	JudgeRoute string `json:"judge_route"`
	Model      string `json:"model"`
	// StartedAt and EndedAt bound the attempt.
	StartedAt time.Time `json:"started_at"`
	EndedAt   time.Time `json:"ended_at"`
	// InputTokens and OutputTokens are THIS attempt's model
	// token spend (the run's cumulative totals at the
	// attempt's end minus the totals the earlier attempts
	// left behind).
	InputTokens  int `json:"input_tokens"`
	OutputTokens int `json:"output_tokens"`
}

type Run struct {
	ID       string `json:"id"`
	Owner    string `json:"owner"`
	Title    string `json:"title"`
	Status   string `json:"status"`
	Progress int    `json:"progress"` // 0 to 100
	// SourceType and Source record what the run was created
	// from: "url", "repo", or "text", and the source itself.
	// For url and repo runs Source is the normalized address
	// the pipeline fetched (see the runs API), recorded at
	// creation so the run card and detail can show exactly
	// what was inspected. For text runs Source is empty: the
	// pasted text is the run's material, not a label for it,
	// and the title already carries its first line. Runs
	// recorded before this field existed carry empty values,
	// which views render as the absence they are.
	SourceType string `json:"source_type"`
	Source     string `json:"source"`
	// SourcePath scopes a repo run to one folder tree inside
	// the repo (2026-11-08): a clean relative prefix like
	// "server" or "web/src", recorded at creation so a large
	// repo can be judged as several per-folder runs under the
	// per-run token cap instead of one run that cannot finish.
	// It applies to whichever side of the run is the repo (the
	// primary, or the companion of a pair). Empty means the
	// whole repo. The finish-panel resume reads it back from
	// the record, so a resumed run refetches the same tree it
	// started on.
	SourcePath string `json:"source_path"`
	// CompanionType and CompanionSource link a second source
	// to this run (TODO T-H.16): a repo behind a website, or
	// the website in front of a repo. The run is then a pair:
	// the website is the face, the repo is the code behind
	// the face, and the panel judges both together with a
	// cross-check duty. Empty means a single-source run.
	CompanionType   string `json:"companion_type"`
	CompanionSource string `json:"companion_source"`
	// Verification is the pair run's cross-check list (TODO
	// T-H.16), written when the cross-check runs at the end
	// of a pair panel. Nil means the cross-check never ran
	// for this run (a single-source run, or a pair whose
	// cross-check failed and was logged): reports read nil
	// as "no verification list", never as "no claims found".
	// VerificationDrops counts the entries the cross-check
	// evidence gate dropped.
	Verification      []VerificationEntry `json:"verification"`
	VerificationDrops int                 `json:"verification_drops"`
	// Coverage is the run's coverage receipts (TODO T-H.26
	// pattern 3): one entry per (section, pass, critic)
	// unit that judged. Nil means the run predates
	// coverage receipts (or the panel never ran): readers
	// must treat nil as "not recorded", never as "fully
	// covered".
	Coverage []CoverageEntry `json:"coverage"`
	// FallbackRoute names the route that took over when an
	// opted-in account's capacity fallback chain moved the
	// calls mid-run (TODO T-H.26 pattern 4): "local". Empty
	// means the capacity chain never fired for this run.
	FallbackRoute string `json:"fallback_route"`
	// FallbackModel names the local fallback judge's model
	// when the server-route quota failover moved a
	// MiMo-position run's calls to it (release 1.9.0): the
	// CRITIC_FALLBACK_LOCAL_MODEL value, by default
	// gpt-oss-20b; the original judge route stays stamped in
	// JudgeRoute beside it. Empty means the quota failover
	// never fired for this run.
	//
	// The two stamps are separate fields (data integrity
	// lane item 4, Critic 3, 2026-12-06): before the lane a
	// single Fallback field carried both meanings, and
	// whichever chain fired second overwrote the first
	// chain's stamp, so a run both chains served read as
	// served by only one of them.
	FallbackModel string `json:"fallback_model"`
	// Depth is the run's depth tier (TODO T-H.26
	// pattern 8): "quick", "standard", or "full".
	// Empty on records written before tiers existed
	// and reads as full; see internal/depth.
	Depth string `json:"depth"`
	// GapAudit records the reverse-audit loop's run
	// (TODO T-H.26 pattern 9): how many rounds ran, how
	// many findings they added, and why the loop
	// stopped. Nil means the loop never ran for this
	// run (a shallower depth, a partial panel, or a
	// pre-loop record).
	GapAudit *GapAuditRecord `json:"gap_audit"`
	// RiskLane holds the T-H.41 intake risk score and lane routing stamp.
	RiskLane *RiskLaneRecord `json:"risk_lane"`
	// Pack holds the Lane D pack provenance stamp: the path
	// the run took (pack or legacy) and, on the pack path,
	// the bundle, slice, judge fit, calibration, and sandbox
	// facts the findings were produced under. Nil means the
	// pack pipeline never evaluated this run.
	Pack *PackRecord `json:"pack"`
	// FailureReason is the plain-language reason a failed run
	// failed, written when the run lands in the failed state:
	// what was tried and why it did not work, in words a person
	// can act on. The raw error stays on the diag channel only.
	// Empty on any run that did not fail.
	FailureReason string `json:"failure_reason"`
	// FailureKind is the machine-readable kind of a failed
	// run's stop, for the stops a reader must handle
	// differently from an ordinary failure. Today the only
	// kind is FailureKindTokenBudget: the run stopped on its
	// per-run token cap, and the finish-panel path refuses to
	// resume it (rerunning against the same cap spends into
	// the same wall). Empty means an ordinary failure: a
	// transiently failed critic stays resumable exactly as
	// before. Unlike the reason, the kind is persisted, so
	// the refusal survives a restart.
	FailureKind string `json:"failure_kind"`
	// Verdict and VerdictBasis are the run's stored verdict
	// (data integrity lane item 6, Critic 3, 2026-12-06):
	// the completeness-gated verdict word (SHIP, SHIP AFTER
	// FIXES, FIX FIRST, UNVERIFIED, or NO VERDICT) and its
	// basis sentence, computed through the export verdict
	// path at the moment the run completes and stored on the
	// record. Before the lane no verdict was stored at all:
	// every surface re-derived it at read time, so the same
	// run could show different verdicts across a restart when
	// the derivation's inputs (the completeness predicate's
	// view of the record) shifted under it. Empty on runs
	// that have not completed and on runs completed before
	// the lane: those derive at read time exactly as before.
	Verdict      string `json:"verdict"`
	VerdictBasis string `json:"verdict_basis"`
	// Critics is the per-critic stage state of the panel for
	// this run, one entry per critic that has reported. Nil
	// until the panel starts; terminal runs hold the final
	// state (done or failed per critic).
	Critics []CriticState `json:"critics"`
	// Stages is the recorded pipeline stage states for the
	// stage board, written as the pipeline actually moves,
	// nil until seeded.
	Stages []StageState `json:"stages"`
	// Route is the router's file census for repo runs, nil
	// when no inventory was taken.
	Route *RouteInventory `json:"route"`
	// Diagram is the rendered Mermaid relationship diagram and
	// wiring census built during repo precheck.
	Diagram string `json:"diagram"`
	// Baseline is this run's own clean stamp (TODO T-H.22),
	// set only when the run is a repo run with a pinned
	// commit and its verdict is the clean verdict. Nil on
	// every other run: no stamp was earned, which is a
	// different statement from a stamp that failed to save.
	Baseline *BaselineRecord `json:"baseline"`
	// SurveySHA is the pinned commit the run's repo survey
	// (inventory plus relation map) was built or loaded for,
	// stamped when the survey stage resolves. It is also the
	// commit a clean verdict stamps as the baseline. Empty
	// on non-repo runs and on runs whose survey never
	// resolved a commit.
	SurveySHA string `json:"survey_sha"`
	// RulebookHash is the registry hash of the Critic rulebook
	// bundle the panel judged this run against (PLAN S13, TODO
	// T-E.3), stamped when the panel runs. Empty means the panel
	// did not run with a rulebook: a run from before the rulebook
	// wave, a blocked run the panel never judged, or a boot whose
	// bundle failed validation. Reports read the empty value as
	// "not judged against the rulebook", never as a hash.
	RulebookHash string `json:"rulebook_hash"`
	// Profile is the judging profile the panel judged this
	// run under (TODO T-H.16): "site", "repo", "document", or
	// "pair". Stamped when the panel runs, like RulebookHash;
	// empty means the run predates profiles or the panel never
	// ran. Reports name it so findings read in the context of
	// the lenses that were in force.
	Profile string `json:"profile"`
	// Drops counts the findings the panel gates dropped for this
	// run, keyed by drop reason (panel.DropReason strings). It is
	// recorded when the panel finishes; nil means drops were
	// never recorded for this run, which reports read as "not
	// recorded", a different statement from zero drops.
	Drops map[string]int `json:"drops"`
	// DropDetails holds the dropped findings themselves beside
	// the counts (calibration fix pack, 2026-11-11): which
	// critic raised the finding, why it fell, and where it
	// pointed. Counts alone left calibration round 1's only
	// near-miss unrecoverable. Nil means no drop content was
	// recorded (a run from before the fix, or a run whose
	// drops carried no finding, like a coverage gap count).
	DropDetails []DropRecord `json:"drop_details"`
	// ResultEmailedAt stamps the moment the run's results
	// email went to its owner (David's order 2026-11-07: a
	// finished run emails its results). Zero means not sent.
	// The finish path checks the stamp before sending, so a
	// run earns exactly one results email even if the finish
	// is re-entered.
	ResultEmailedAt time.Time `json:"result_emailed_at"`
	// FindingsTotal is the run's stored finding count,
	// maintained on the run record itself (TODO T-H.17c):
	// the finding rows page at 100 per read, so the run
	// record is the only hydration-safe place for the
	// total. AddFinding and DeleteRunFindingsForCritic
	// keep it exact.
	FindingsTotal int `json:"findings_total"`
	// PersistSeq is the persistence sequence number of the
	// last snapshot of this run handed to the Persister
	// (data integrity lane item 7, Critic 3, 2026-12-06):
	// persistRun stamps it on the snapshot copy only, the
	// in-memory record never carries it, and it never rides
	// the wire. The Persister records the highest applied
	// sequence per run and skips a save at or below it, so
	// two saves racing out of order can never land the older
	// snapshot last. Zero means unsequenced (a caller that
	// built the snapshot by hand).
	PersistSeq int64 `json:"-"`
	// Results filing (TODO T-H.14): the results repo the
	// finished report was filed into, the folder path inside
	// it, and the commit that filed it. All three are set
	// together by MarkRunFiled after the commit lands; the
	// empty commit doubles as the not-filed flag the filing
	// path checks before doing any work.
	ResultsRepo   string `json:"results_repo"`
	ResultsPath   string `json:"results_path"`
	ResultsCommit string `json:"results_commit"`
	// Model and Thinking are the panel model settings this
	// run was judged under (thinking switch, 2026-11-08):
	// the MiMo model id (for example mimo-v2.6-pro or
	// mimo-v2.6-flash) and the deep thinking mode
	// ("enabled" or "disabled"). Both are resolved at
	// creation (per-run choice, else the server config) and
	// stamped on the record before the panel starts, so the
	// record always shows which model and which mode
	// produced its findings. Empty on runs recorded before
	// the switch existed.
	Model    string `json:"model"`
	Thinking string `json:"thinking"`
	// Provider names the model provider this run was judged
	// through (provider choice, 2026-11-09): "server" for
	// the server default route, or the account's chosen
	// provider ("mimo", "openai", "anthropic", "local").
	// Resolved with Model and Thinking at panel start and
	// stamped beside them, so the record shows which
	// provider, model, and mode produced its findings.
	// Empty on runs recorded before provider choice existed.
	Provider string `json:"provider"`
	// JudgeRoute is the judge route switch position this
	// run was judged under (judge route switch, 2026-11-14):
	// one of local, mimo_paygo, mimo_plan. It is stamped
	// beside Provider at panel start, and only on runs that
	// rode the server route, because the switch defines the
	// server route alone; a run judged through an account's
	// own provider profile keeps the empty value and its
	// Provider stamp tells its story. Empty also on runs
	// recorded before the switch existed.
	JudgeRoute string `json:"judge_route"`
	// ReplyTokens is the output ceiling the panel's critic
	// calls ran under for this run, in tokens (calibration
	// fix pack, 2026-11-11): the configured local budget for
	// a run judged on the local route, the client default
	// for a run judged on the server route. Zero means not
	// recorded: a run from before the stamp existed, or a
	// route whose client's ceiling this build does not
	// govern. Stamped at panel start beside Provider.
	ReplyTokens int `json:"reply_tokens"`
	// EnginePrecheckMS is how long the deterministic rule
	// engine's precheck took on this run, in milliseconds
	// (TODO T-I.16): the measured cost of the catches that
	// cost zero LLM tokens, stamped by the precheck itself
	// beside the findings it promotes. Zero means not
	// recorded: the engine was off, the precheck never
	// ran, or the run predates the stamp. The ROI
	// aggregation reads zero as "not recorded", never as
	// "took no time".
	EnginePrecheckMS int `json:"engine_precheck_ms"`
	// DiffPR, DiffBase, and DiffHead mark a diff run (TODO
	// T-H.22 wave 3): a repo run that judges one change
	// instead of the whole repo. DiffPR is the pull request
	// number when the run came from a pull request (zero
	// otherwise); DiffBase and DiffHead are the base and
	// head refs (or commit SHAs, once fetched) of a commit
	// range run, and on a pull request run they are stamped
	// with the PR's base and head SHAs when the diff is
	// fetched. All zero or empty means an ordinary run.
	DiffPR   int    `json:"diff_pr"`
	DiffBase string `json:"diff_base"`
	DiffHead string `json:"diff_head"`
	// Mode is the run's critic mode (single-critic mode,
	// release 1.8.0): RunModePanel for an ordinary panel run,
	// RunModeSingle for a run judged by critic 1 alone. It is
	// a property of the run, stamped at creation by the doors
	// that accept it (POST /api/runs and the MCP
	// critic_run_panel tool, both under the name "mode").
	// A single-mode run carries exactly one critic on this
	// record, produces no consensus and no panel verdict, and
	// every reporting surface labels it as a single-critic
	// run; its outcome is the one critic's stance, computed
	// from its surviving findings alone. Empty means the run
	// predates the mode stamp and reads as a panel run.
	Mode string `json:"mode"`
	// PanelSize is the number of critics this run's full
	// panel seated (Wave 2 Lane H, 2026-12-09): the operator
	// setting (config.PanelSize, five or more) in force at
	// creation, stamped beside Mode so every denominator the
	// run is ever read through (completeness, consensus
	// bands, progress, report lines) uses the size the run
	// actually ran with, never today's config. Zero means
	// the record predates the stamp and reads as the
	// historical five (see PanelSeats). Single-mode runs
	// leave it zero: they seat critic 1 alone and no surface
	// reads a panel size for them.
	PanelSize int `json:"panel_size"`
	// Attempts counts the attempts started for this run
	// (run level retry, release 1.10.0): 1 while the first
	// attempt runs and after it ends, rising by one each
	// time a failed attempt is retried automatically.
	// Zero means the record predates attempt counting and
	// reads as attempt 1 (see AttemptNumber).
	Attempts int `json:"attempts"`
	// AttemptStartedAt is when the current attempt began:
	// for the first attempt CreatedAt carries the moment;
	// for later attempts BeginRunAttempt stamps the
	// relaunch here. The watchdog ages a live run from the
	// later of the two, so a retrying run is not reaped for
	// its total age across attempts.
	AttemptStartedAt time.Time `json:"attempt_started_at"`
	// AttemptResume is the shape of the run's current
	// attempt (gate fix round 3, 2026-12-04): true when the
	// attempt was launched as a resume, re-judging only the
	// unfinished critics and preserving the finished
	// critics' findings; false for a from-start attempt.
	// The retry router keeps a failed resume attempt's
	// shape for the next attempt even when the failure
	// records a non-panel stage: a resume attempt whose
	// refetch fails records the fetch stage, and routing on
	// the stage alone converted the next attempt to
	// from-start and deleted the finished critics' findings
	// the resume existed to preserve.
	AttemptResume bool `json:"attempt_resume"`
	// RetryPending is the persisted marker that a failed
	// attempt's retry is owed (gate fix round 2,
	// 2026-12-05): the failure tail stamps it BEFORE the
	// judge health probe's wait begins, and it clears when
	// the retry launches or when exhaustion completes. A
	// workbench restart during the probe park used to
	// abandon the pending retry in memory: the run sat
	// failed with attempts remaining, the boot path only
	// reaped live runs, and nothing relaunched it or sent
	// its failure email. The boot recovery (run_retry.go)
	// reads this stamp on failed runs and finishes the
	// owed processing. False on every other run.
	RetryPending bool `json:"retry_pending"`
	// AttemptHistory is one AttemptRecord per FAILED
	// attempt, in order. Nil means no attempt has failed
	// (or the record predates attempt history).
	AttemptHistory []AttemptRecord `json:"attempt_history"`
	CreatedAt      time.Time       `json:"created_at"`
	CompletedAt    time.Time       `json:"completed_at"`
	DurationSec    int             `json:"duration_sec"`
	FormatVersion  int             `json:"format_version"`
}

// AttemptNumber is the number of the attempt in flight or
// last run: Attempts, with the zero of a record written
// before attempt counting reading as 1.
func (r Run) AttemptNumber() int {
	if r.Attempts < 1 {
		return 1
	}
	return r.Attempts
}

// IsSingle reports whether the run is a single-critic mode
// run. Anything else, including the empty mode of a run
// recorded before the stamp existed, is a panel run.
func (r Run) IsSingle() bool {
	return r.Mode == RunModeSingle
}

// PanelSeats is the number of critics this run's full panel
// seated: the PanelSize stamped at creation, with the zero
// of a record written before the stamp reading as the
// historical PanelSize (five). Every surface that counts a
// run's critics against its panel (completeness, progress,
// report denominators) reads the size through here, so a
// finished run keeps the meaning it ran with even after the
// operator raises the configured size.
func (r Run) PanelSeats() int {
	if r.PanelSize > 0 {
		return r.PanelSize
	}
	return PanelSize
}

// ModeOrPanel is the run's mode with the panel default
// applied, for surfaces that always name a mode.
func (r Run) ModeOrPanel() string {
	if r.Mode == RunModeSingle {
		return RunModeSingle
	}
	return RunModePanel
}

// cloneRun deep-copies a run's reference fields (Lane 5
// item 7a, Critic 7, 2026-12-07; the T-H.34 race): the
// Memory store used to hand out the stored struct as-is,
// so the returned Critics, Stages, Coverage, and the other
// slices and maps aliased the store's own backing arrays.
// A caller doing read-modify-write on the returned record
// (the panel progress callback merging critic states is
// the proven case) then wrote into the store's arrays
// outside the store lock, racing every concurrent reader.
// Every run that crosses the Memory boundary, in or out,
// is cloned here, so a handed-out record is the caller's
// own copy: mutating it can never touch the stored record,
// and the store's setters are the only way back in. The
// Surreal backend needs no clone: it decodes a fresh
// record from the database on every read.
func cloneRun(r Run) Run {
	out := r
	if r.Verification != nil {
		out.Verification = append([]VerificationEntry(nil), r.Verification...)
	}
	if r.Coverage != nil {
		out.Coverage = append([]CoverageEntry(nil), r.Coverage...)
	}
	if r.Critics != nil {
		out.Critics = append([]CriticState(nil), r.Critics...)
	}
	if r.Stages != nil {
		out.Stages = append([]StageState(nil), r.Stages...)
	}
	if r.DropDetails != nil {
		out.DropDetails = append([]DropRecord(nil), r.DropDetails...)
	}
	if r.AttemptHistory != nil {
		out.AttemptHistory = append([]AttemptRecord(nil), r.AttemptHistory...)
	}
	if r.Drops != nil {
		out.Drops = make(map[string]int, len(r.Drops))
		for k, v := range r.Drops {
			out.Drops[k] = v
		}
	}
	if r.GapAudit != nil {
		g := *r.GapAudit
		out.GapAudit = &g
	}
	if r.RiskLane != nil {
		rl := *r.RiskLane
		if r.RiskLane.Surfaces != nil {
			rl.Surfaces = append([]string(nil), r.RiskLane.Surfaces...)
		}
		if r.RiskLane.Factors != nil {
			rl.Factors = append([]RiskLaneFactor(nil), r.RiskLane.Factors...)
		}
		out.RiskLane = &rl
	}
	if r.Pack != nil {
		p := *r.Pack
		if r.Pack.SliceIDs != nil {
			p.SliceIDs = append([]string(nil), r.Pack.SliceIDs...)
		}
		out.Pack = &p
	}
	if r.Baseline != nil {
		b := *r.Baseline
		out.Baseline = &b
	}
	if r.Route != nil {
		ri := *r.Route
		if r.Route.ByLanguage != nil {
			ri.ByLanguage = append([]RouteCount(nil), r.Route.ByLanguage...)
		}
		if r.Route.ByKind != nil {
			ri.ByKind = append([]RouteCount(nil), r.Route.ByKind...)
		}
		out.Route = &ri
	}
	return out
}

// FallbackStamp returns the run's fallback display stamp:
// the fallback model when the quota failover fired, else the
// route the capacity chain moved the calls to, else empty.
// Reports and labels that historically read the single
// Fallback field read this instead (data integrity lane
// item 4, Critic 3, 2026-12-06); readers that need to know
// WHICH chain fired read FallbackRoute or FallbackModel
// directly.
func (r Run) FallbackStamp() string {
	if r.FallbackModel != "" {
		return r.FallbackModel
	}
	return r.FallbackRoute
}

// IsDiff reports whether the run is a diff run: it judges
// one change (a pull request or a base..head range) rather
// than a whole source.
func (r Run) IsDiff() bool {
	return r.DiffPR > 0 || r.DiffBase != "" || r.DiffHead != ""
}

// VerificationEntry is one row of a pair run's verification
// list (TODO T-H.16): a claim the face makes, its status
// against the code, and the evidence quotes from each side.
// Entries are stored only after the cross-check evidence
// gate verified both quotes against the parts they came
// from (internal/crosscheck). Status is one of "verified",
// "contradicted", or "not_found".
type VerificationEntry struct {
	Claim         string `json:"claim"`
	Status        string `json:"status"`
	FaceQuote     string `json:"face_quote"`
	CodeQuote     string `json:"code_quote"`
	Note          string `json:"note"`
	FormatVersion int    `json:"format_version"`
}

// CoverageEntry is one stored coverage receipt: a named
// critic judged a named section under a named pass.
type CoverageEntry struct {
	Section       int    `json:"section"`
	Pass          string `json:"pass"`
	Critic        int    `json:"critic"`
	Findings      int    `json:"findings"`
	FormatVersion int    `json:"format_version"`
}

func validStageID(id string) bool {
	switch id {
	case StageIntake, StageFetch, StageFlatten, StageRoute, StageSurvey, StageScripts, StagePanel, StageEvidence, StageVerdict, StageCrosscheck, StageRelation, StageBaseline, StageFileEmail, StagePack:
		return true
	}
	return false
}

func validStageStatus(status string) bool {
	switch status {
	case StageWaiting, StageRunning, StageDone, StageFailed, StageSkipped:
		return true
	}
	return false
}

// truncateStageDetail cuts a stage detail to at most 200 bytes
// without splitting a UTF-8 rune: the cut backs up to the
// nearest rune boundary at or below the limit.
func truncateStageDetail(s string) string {
	const maxStageDetailBytes = 200
	if len(s) <= maxStageDetailBytes {
		return s
	}
	cut := maxStageDetailBytes
	for cut > 0 && cut < len(s) && !utf8.RuneStart(s[cut]) {
		cut--
	}
	return s[:cut]
}

func copyStageStates(in []StageState) []StageState {
	if in == nil {
		return nil
	}
	out := make([]StageState, len(in))
	copy(out, in)
	return out
}

func copyRouteInventory(inv *RouteInventory) *RouteInventory {
	if inv == nil {
		return nil
	}
	out := *inv
	if inv.ByLanguage != nil {
		out.ByLanguage = make([]RouteCount, len(inv.ByLanguage))
		copy(out.ByLanguage, inv.ByLanguage)
	}
	if inv.ByKind != nil {
		out.ByKind = make([]RouteCount, len(inv.ByKind))
		copy(out.ByKind, inv.ByKind)
	}
	return &out
}

func copyBaselineRecord(b *BaselineRecord) *BaselineRecord {
	if b == nil {
		return nil
	}
	out := *b
	return &out
}

// ShareEngine is the share holder for the engine precheck's
// losses inside the finding_store_failed family. It is not
// a critic: the panel discharge never touches it, and only
// an execution whose precheck re-ran and stored clean
// discharges it.
const ShareEngine = -1

// dropFamilyShares reads one accounting family's per-critic
// shares off the record: the share map (critic 0 included
// when a "#0" key stands) and the unattributed remainder,
// the part of the bare total no share key accounts for.
// Records written before per-critic accounting carry only
// the bare total, which reads back entirely as remainder;
// the caller folds the remainder into share 0, after which
// the family is fully attributed.
func (r Run) dropFamilyShares(family string) (map[int]int, int) {
	shares := map[int]int{}
	prefix := family + "#"
	accounted := 0
	for key, n := range r.Drops {
		if n <= 0 || !strings.HasPrefix(key, prefix) {
			continue
		}
		suffix := strings.TrimPrefix(key, prefix)
		if suffix == "engine" {
			shares[ShareEngine] += n
			accounted += n
			continue
		}
		c, err := strconv.Atoi(suffix)
		if err != nil || c < 0 {
			continue
		}
		shares[c] += n
		accounted += n
	}
	unattributed := r.Drops[family] - accounted
	if unattributed < 0 {
		unattributed = 0
	}
	return shares, unattributed
}

// FindingStoreFailedShares is the per-critic split of the
// run's finding_store_failed total; see dropFamilyShares.
func (r Run) FindingStoreFailedShares() (map[int]int, int) {
	return r.dropFamilyShares(dropFamilyFindingStore)
}

// DropRecordFailedShares is the per-critic split of the
// run's drop_record_failed total; see dropFamilyShares.
func (r Run) DropRecordFailedShares() (map[int]int, int) {
	return r.dropFamilyShares(dropFamilyDropRecord)
}

// DropRecord is one dropped finding kept beside the run's
// drop counts (calibration fix pack, 2026-11-11): the critic
// that raised it, the reason it fell, the finding's title,
// the file and line it pointed at, the section it was judged
// in, and a short quote of its evidence. The quote is capped
// by the recording caller; the record stores what it is
// given.
type DropRecord struct {
	Critic        int    `json:"critic"`
	Reason        string `json:"reason"`
	Title         string `json:"title"`
	File          string `json:"file"`
	Line          int    `json:"line"`
	Quote         string `json:"quote"`
	Section       int    `json:"section"`
	FormatVersion int    `json:"format_version"`
}

// ElapsedSeconds returns the run's duration in whole seconds. Completed runs
// return the stamped DurationSec (or CompletedAt-CreatedAt, or the latest
// stage/email timestamp for historical runs recorded before CompletedAt existed).
// Active runs return the elapsed time up to now.
func (r Run) ElapsedSeconds(now time.Time) int {
	if r.DurationSec > 0 {
		return r.DurationSec
	}
	if r.CreatedAt.IsZero() {
		return 0
	}
	if !r.CompletedAt.IsZero() && r.CompletedAt.After(r.CreatedAt) {
		sec := int(r.CompletedAt.Sub(r.CreatedAt).Seconds())
		if sec < 1 {
			return 1
		}
		return sec
	}
	if isTerminalStatus(r.Status) {
		var latest time.Time
		for _, st := range r.Stages {
			if st.UpdatedAt.After(latest) {
				latest = st.UpdatedAt
			}
		}
		if r.ResultEmailedAt.After(latest) {
			latest = r.ResultEmailedAt
		}
		if latest.After(r.CreatedAt) {
			sec := int(latest.Sub(r.CreatedAt).Seconds())
			if sec < 1 {
				return 1
			}
			return sec
		}
		return 0
	}
	if now.After(r.CreatedAt) {
		sec := int(now.Sub(r.CreatedAt).Seconds())
		if sec < 1 {
			return 1
		}
		return sec
	}
	return 0
}

// Run status values.
const (
	StatusQueued    = "queued"
	StatusIngesting = "ingesting"
	StatusRunning   = "running"
	StatusDone      = "done"
	StatusFailed    = "failed"
	// StatusBlocked is a terminal state distinct from failure: the
	// pipeline completed but the run was held back deliberately,
	// today because no MiMo key is configured so the panel never
	// ran (the runs API reads it back as blocked_no_key). It is a
	// real persisted status so a blocked run is still blocked after
	// a restart, with no in-process registry to lose.
	StatusBlocked = "blocked"
)

// Critic stage values recorded on a run. A critic is waiting
// before the panel reaches it, running while its call is in
// flight, and done or failed when its result is in. The values
// are the wire vocabulary the run views render.
const (
	CriticWaiting = "waiting"
	CriticRunning = "running"
	CriticDone    = "done"
	CriticFailed  = "failed"
)

// Stage status values recorded on a run. A stage is waiting
// before the pipeline reaches it, running while it is in
// flight, and done, failed, or skipped when its outcome is in.
// The values are the wire vocabulary the stage board renders.
const (
	StageWaiting = "waiting"
	StageRunning = "running"
	StageDone    = "done"
	StageFailed  = "failed"
	StageSkipped = "skipped"
)

// Stage ID values in board order: the pipeline stages a run
// moves through, from intake to filing and emailing results.
// Survey, relation, and baseline joined the board with the
// relation map wave (TODO T-H.22): the survey caches the
// repo's inventory and relation map per commit, the relation
// stage records that map's shape, and the baseline stage
// records the repo's clean stamp when a verdict earns one.
const (
	StageIntake     = "intake"
	StageFetch      = "fetch"
	StageFlatten    = "flatten"
	StageRoute      = "route"
	StageSurvey     = "survey"
	StageScripts    = "scripts"
	StagePanel      = "panel"
	StageEvidence   = "evidence"
	StageVerdict    = "verdict"
	StageCrosscheck = "crosscheck"
	StageRelation   = "relation"
	StageBaseline   = "baseline"
	StageFileEmail  = "file_email"
	// StagePack is the Lane D pack pipeline stage: the run's
	// material was built into an audit pack (or routed to the
	// legacy path with the reason recorded on the pack
	// record). It is marked by the pipeline hook, not seeded.
	StagePack = "pack"
)

// The run modes (single-critic mode, release 1.8.0). The set
// is closed: a creation path that is handed any other value
// refuses before a record exists.
const (
	// RunModePanel is the ordinary five-critic panel run:
	// consensus, bands, and the panel verdict gate apply.
	RunModePanel = "panel"
	// RunModeSingle is a run judged by critic 1 alone: every
	// per-finding gate still applies, but there is no
	// consensus and no panel verdict, only the critic's
	// stance from its surviving findings.
	RunModeSingle = "single"
)

// The two store-loss accountings (gate fix round 4,
// 2026-12-05): finding_store_failed counts panel findings
// that could not be stored, drop_record_failed counts gate
// drop counts that could not be recorded. Both totals are
// read by the completeness predicate and the finish-panel
// door through the bare family key, and both are settled
// per critic so a repair can discharge exactly the share it
// repaired: the per-critic shares ride in the same Drops
// map under "<family>#<critic>" keys, critic 0 holding any
// share no critic can be named for (a total written before
// per-critic accounting existed). The bare key always
// carries the sum of the shares, so every existing reader
// of the total reads the same number the settle wrote.
// The finding family also carries one non-critic holder
// (gate fix round 5, 2026-12-05): ShareEngine, written as
// "<family>#engine", holds the engine precheck's losses,
// which no panel critic can repair; the precheck path
// settles that share itself.
const (
	dropFamilyFindingStore = "finding_store_failed"
	dropFamilyDropRecord   = "drop_record_failed"
)
