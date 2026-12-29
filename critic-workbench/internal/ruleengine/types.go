// Package ruleengine is the Go host side of the Critic's
// deterministic rule engine (spec docs/RULE-ENGINE-SPEC.md,
// TODO T-I.5 and T-I.6). The evaluator itself is a Rust core
// compiled to WebAssembly and hosted in wazero interpreter
// mode with zero host capabilities; this package owns the
// wire types, the TargetSnapshot builder, the ccw_engine_rule
// store, and the bridge that runs a precheck before the
// judging panel so deterministic catches cost zero LLM
// tokens.
package ruleengine

import "encoding/json"

// SchemaVersion is the engine wire contract version. It
// changes only with a breaking change to these shapes.
const SchemaVersion = "1.0"

// Settings carries every engine limit from config (spec
// 6.2). No engine limit is a compiled constant.
type Settings struct {
	WasmPath          string
	WasmSHA256        string
	MaxSnapshotBytes  int
	MaxMemoryMB       int
	TimeoutMS         int
	MaxMatchesPerRule int
	RegexSizeLimitKB  int
	// MaxTotalMatches caps the total matches a distilled
	// candidate rule may produce on its source snapshot at
	// the auto-verify gate (spec 6.2,
	// CRITIC_ENGINE_MAX_TOTAL_MATCHES).
	MaxTotalMatches int
	// QuarantineMinDisputes and QuarantineRate are the
	// dispute thresholds at which a learned rule
	// auto-quarantines (spec 6.2).
	QuarantineMinDisputes int
	QuarantineRate        float64
}

// Snapshot is one normalized target (spec 2.2). HTTP and
// Manifests are the optional spec 2.2 blocks the
// http_header, supply_chain and ci_workflow primitives
// read; both are omitempty so a snapshot without them
// marshals exactly as it did before they existed.
type Snapshot struct {
	SchemaVersion string       `json:"schema_version"`
	RunID         string       `json:"run_id"`
	TargetKind    string       `json:"target_kind"`
	Files         []SnapFile   `json:"files"`
	HTTP          *HTTPCapture `json:"http,omitempty"`
	Manifests     *Manifests   `json:"manifests,omitempty"`
}

// HTTPCapture is a URL target's final response (spec 2.2).
type HTTPCapture struct {
	FinalURL   string              `json:"final_url"`
	StatusCode int                 `json:"status_code"`
	Headers    map[string][]string `json:"headers"`
	SetCookies []string            `json:"set_cookies"`
	// WalkerDiffs carries the dual-viewport diffs the
	// walker's mobile pass recorded (T-I.17): one per money
	// route the crawl compared, which is usually a subpage,
	// not this capture's own page, so the diffs ride as a
	// list on the block rather than a field of the page.
	WalkerDiffs []WalkerDiff `json:"walker_diffs,omitempty"`
}

// WalkerDiff is one money route's dual-viewport divergence
// (T-I.17), the snapshot shape of walk.WalkerDiff.
type WalkerDiff struct {
	URL          string           `json:"url"`
	MobileOnly   []WalkerDiffItem `json:"mobile_only,omitempty"`
	DesktopItems int              `json:"desktop_items"`
	MobileItems  int              `json:"mobile_items"`
}

// WalkerDiffItem is one script-surface item served to one
// presentation only.
type WalkerDiffItem struct {
	Kind  string `json:"kind"`
	Key   string `json:"key"`
	Quote string `json:"quote"`
}

// Manifests is the spec 2.2 manifests block: dependency
// manifests, lockfiles, CI workflows and Dockerfiles
// lifted out of the file list. The engine merges these
// with manifest-shaped snapshot files (the block wins on
// a path collision), so repo runs whose builder only fills
// Files still evaluate supply chain and CI rules.
type Manifests struct {
	PackageJSON *string        `json:"package_json,omitempty"`
	PackageLock *string        `json:"package_lock,omitempty"`
	CargoToml   *string        `json:"cargo_toml,omitempty"`
	CargoLock   *string        `json:"cargo_lock,omitempty"`
	GoMod       *string        `json:"go_mod,omitempty"`
	PubspecYAML *string        `json:"pubspec_yaml,omitempty"`
	Workflows   []ManifestFile `json:"workflows,omitempty"`
	Dockerfiles []ManifestFile `json:"dockerfiles,omitempty"`
}

// ManifestFile is one named document in the manifests
// block.
type ManifestFile struct {
	Path    string `json:"path"`
	Content string `json:"content"`
}

// SnapFile is one file inside a Snapshot.
type SnapFile struct {
	Path      string `json:"path"`
	Language  string `json:"language"`
	SizeBytes int    `json:"size_bytes"`
	Content   string `json:"content"`
}

// Rule is one declarative rule record (spec 3.1). Spec stays
// raw: each primitive parses its own body.
type Rule struct {
	SchemaVersion string          `json:"schema_version"`
	ID            string          `json:"id"`
	Title         string          `json:"title"`
	Lens          string          `json:"lens"`
	Severity      string          `json:"severity"`
	ChecklistID   string          `json:"checklist_id"`
	Primitive     string          `json:"primitive"`
	Origin        string          `json:"origin"`
	Status        string          `json:"status"`
	Limits        RuleLimits      `json:"limits"`
	Spec          json.RawMessage `json:"spec"`
}

// RuleLimits holds the per rule match caps (spec 3.1).
type RuleLimits struct {
	MaxMatchesPerFile    *int     `json:"max_matches_per_file,omitempty"`
	MaxTotalMatches      *int     `json:"max_total_matches,omitempty"`
	MaxFalsePositiveRate *float64 `json:"max_false_positive_rate,omitempty"`
}

// EngineConfig carries host supplied limits into one eval.
type EngineConfig struct {
	RegexSizeLimitBytes int `json:"regex_size_limit_bytes,omitempty"`
	MaxMatchesPerRule   int `json:"max_matches_per_rule,omitempty"`
	MaxMatchesPerFile   int `json:"max_matches_per_file,omitempty"`
	// MaxASTNodesPerFile is the ast_taint primitive's
	// per file node visit budget (T-I.14). Zero leaves
	// the engine's own default in force.
	MaxASTNodesPerFile int `json:"max_ast_nodes_per_file,omitempty"`
}

// EvalRequest is the full engine input.
type EvalRequest struct {
	SchemaVersion string        `json:"schema_version"`
	Snapshot      Snapshot      `json:"snapshot"`
	Rules         []Rule        `json:"rules"`
	Config        *EngineConfig `json:"config,omitempty"`
}

// Finding is one deterministic engine catch.
type Finding struct {
	RuleID      string `json:"rule_id"`
	ChecklistID string `json:"checklist_id"`
	Lens        string `json:"lens"`
	Severity    string `json:"severity"`
	Title       string `json:"title"`
	Message     string `json:"message"`
	Path        string `json:"path"`
	Line        int    `json:"line"`
	Quote       string `json:"quote"`
}

// Refusal is a rule the engine declined to evaluate, with
// the reason. The bridge logs every refusal through diag.
type Refusal struct {
	RuleID    string `json:"rule_id"`
	Primitive string `json:"primitive"`
	Reason    string `json:"reason"`
}

// Stats mirrors the engine's deterministic run statistics.
type Stats struct {
	RulesEvaluated       int `json:"rules_evaluated"`
	RulesRefused         int `json:"rules_refused"`
	RulesSkippedInactive int `json:"rules_skipped_inactive"`
	FilesScanned         int `json:"files_scanned"`
}

// EvalResult is the engine output.
type EvalResult struct {
	SchemaVersion string    `json:"schema_version"`
	Error         string    `json:"error,omitempty"`
	Findings      []Finding `json:"findings"`
	Refusals      []Refusal `json:"refusals"`
	Stats         Stats     `json:"stats"`
}
