package store

// Finding and token log record types.

import (
	"time"
)

// Finding is one evidence backed critic finding inside a run.
type Finding struct {
	ID         string `json:"id"`
	RunID      string `json:"run_id"`
	Owner      string `json:"owner"`
	Critic     int    `json:"critic"` // 1 to 5, the identical full-spectrum panel slot
	Severity   string `json:"severity"`
	Title      string `json:"title"`
	Evidence   string `json:"evidence"`
	File       string `json:"file"`
	Line       int    `json:"line"`
	Confidence int    `json:"confidence"` // 1 to 10
	// Category is the finding's normalized panel lens (PLAN S13,
	// TODO T-E.2): one of the closed AllLenses set, derived by
	// the panel gate from the critic's stated lens. Findings
	// stored before the rulebook wave carry an empty category.
	Category string `json:"category"`
	// ChecklistID is the Critic rulebook item the finding
	// answers, or empty. Validated by the panel gate against the
	// loaded bundle before the finding was stored.
	ChecklistID string `json:"checklist_id"`
	// Scenario is the finding's failure scenario (TODO
	// T-H.26 pattern 1): how the defect triggers and what
	// goes wrong. Empty on findings stored before the
	// scenario requirement landed.
	Scenario string `json:"scenario"`
	// EngineRuleID is the deterministic rule engine rule that
	// produced this finding (TODO T-I.9), or empty for critic
	// and tool findings. Engine findings are promoted onto the
	// run before the panel at zero LLM tokens.
	EngineRuleID  string    `json:"engine_rule_id"`
	CreatedAt     time.Time `json:"created_at"`
	FormatVersion int       `json:"format_version"`
	// JudgeRoute, Model, and Attempt are the finding's
	// provenance (data integrity lane item 3, Critic 3,
	// 2026-12-06): the judge route and resolved model in force
	// when the finding was stored, and the run attempt that
	// produced it. AddFinding stamps them from the run record
	// at insert time and nothing ever rewrites them, so a
	// later attempt judging under a different route or model
	// can never re-attribute an earlier attempt's findings.
	// Empty and zero on findings stored before the lane: their
	// provenance was never recorded.
	JudgeRoute string `json:"judge_route"`
	Model      string `json:"model"`
	Attempt    int    `json:"attempt"`
	// The pack provenance block (Lane D, pack-fed program,
	// 2026-12-09): the audit pack facts the finding's material
	// came from. PackBundleID is the bundle the run dispatched;
	// PackSlices names the slice file or files the finding's
	// material came from (one slice when the finding ties to a
	// single dispatched section, the run's full slice set when
	// it cannot be tied to one, never an invented slice);
	// PackSourceCommit is the judged commit; JudgeFitID is the
	// judgefit record the run dispatched under;
	// CalibrationVerdict and CalibrationFactor are the
	// calibration decision applied; CountingLabel is the token
	// counting label in force. AddFinding fills blanks from
	// the run's pack record at insert time, the JudgeRoute
	// pattern. All empty on findings from legacy runs and on
	// findings stored before this lane.
	PackBundleID       string   `json:"pack_bundle_id"`
	PackSlices         []string `json:"pack_slices"`
	PackSourceCommit   string   `json:"pack_source_commit"`
	JudgeFitID         string   `json:"judge_fit_id"`
	CalibrationVerdict string   `json:"calibration_verdict"`
	CalibrationFactor  float64  `json:"calibration_factor"`
	CountingLabel      string   `json:"counting_label"`
}

// TokenLog is one MiMo API call's token accounting. Owner is stored on
// the log itself so token queries are owner scoped without a join.
type TokenLog struct {
	RunID        string
	Owner        string
	Model        string
	InputTokens  int
	OutputTokens int
	// CachedInputTokens is how many of InputTokens the
	// provider served from its prefix cache on this call
	// (TODO T-H.26 pattern 6). Zero when the provider
	// reported no cache breakdown.
	CachedInputTokens int
	At                time.Time
	FormatVersion     int
}
