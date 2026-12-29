// The S10 tool surface (PLAN S10): whoami, list_runs, get_run,
// get_run_progress, search_cortex, and export_run, built here in the
// mcp package against narrow seams so the whole surface is testable
// in process. Every tool runs under the authenticated Principal's
// owner scope: run reads go through the owner-scoped store seam, and
// the Cortex searcher is handed the principal's owner, never a value
// from the tool arguments.
//
// start_panel_run (also named in S10, "with the panel phase") is
// registered only when ToolDeps.StartRun is set. Run starting
// needs content fetching, the SSRF guard, flattening, and panel
// construction, which live in the workbench binary's own wiring;
// the binary fills the seam with the same validated, quota-checked
// creation path POST /api/runs uses, so both entry points share
// one pipeline and one set of guards.
package mcp

import (
	"context"
	"encoding/json"
	"fmt"
	"strings"

	"criticworkbench/internal/cortexclient"
	"criticworkbench/internal/export"
	"criticworkbench/internal/idempotency"
	"criticworkbench/internal/progress"
	"criticworkbench/internal/rulebook"
	"criticworkbench/internal/store"
)

// RunStore is the owner-scoped run seam the tools read through.
// Every method takes the owner explicitly; a cross-owner lookup by
// ID answers not found rather than leaking that the record exists.
// *store.Memory satisfies this interface.
type RunStore interface {
	ListRuns(owner string) []store.Run
	GetRun(owner, id string) (store.Run, error)
	ListFindings(owner, runID string) []store.Finding
	ListTokenLogs(owner, runID string) []store.TokenLog
	TokenTotals(owner, runID string) (input int, output int)
}

// ProgressSource is the live progress seam for get_run_progress.
// *progress.Hub satisfies this interface.
type ProgressSource interface {
	RunPercent(runID string) float64
	CriticPercent(runID string, critic int) int
	History(runID string) []progress.Event
}

// CortexSearcher is the Cortex search seam. The implementation is
// handed the caller's owner and must scope its results to it.
// *cortexclient.Client satisfies this interface.
type CortexSearcher interface {
	Search(ctx context.Context, owner, query string) ([]cortexclient.Result, error)
}

// ToolDeps wires the S10 tools to the workbench stores. A nil field
// disables only the tools that need it: they answer with an error
// rather than panicking or inventing data (fail closed).
// The start seams below all carry userID beside owner: the
// authenticated account's ID, taken from the Principal the
// transport authenticated, never from tool arguments. The
// creation path needs it to resolve the account's own saved
// provider profile (TODO T-H.25); an earlier shape passed only
// the owner slug, so MCP-started runs silently resolved no
// profile and judged on the server default route.

// StartRunFunc starts a panel run for an owner over a url, repo,
// or text source and returns the created run record. It is the
// seam cmd/workbench fills with the same validated, quota-checked
// creation path the REST handler uses (SSRF guard included, since
// fetching happens inside that path, never in the tool). The path
// argument is a repo run's optional folder scope ("" for the
// whole repo); the creation path validates and applies it.
type StartRunFunc func(ctx context.Context, userID, owner, sourceType, source, path, model, thinking, mode string) (store.Run, error)

// StartPairFunc starts a linked pair run (TODO T-H.16): a
// website and the repo behind it under one panel. The path
// argument scopes whichever side of the pair is the repo.
type StartPairFunc func(ctx context.Context, userID, owner, sourceType, source, companionType, companionSource, path, model, thinking, mode string) (store.Run, error)

// StartDiffFunc starts a diff run (TODO T-H.22 wave 3): a
// repo run that judges one change, named either by its pull
// request number or by a base and head ref pair. cmd/workbench
// fills the seam from the same validated creation path the
// REST handler uses.
type StartDiffFunc func(ctx context.Context, userID, owner, sourceType, source string, prNumber int, baseRef, headRef, model, thinking, mode string) (store.Run, error)

// WalkFactsFunc returns one run's live walk facts (PLAN S13,
// TODO T-E.4) for export_run, owner scoped: found is false when
// the run has no recorded walk or the record is not the caller's.
// cmd/workbench fills the seam from the stored walk records, the
// same read the REST export handler makes, so both exports carry
// the same walk section. An error is not fatal to the tool: the
// export proceeds without the section, again matching REST.
type WalkFactsFunc func(ctx context.Context, owner, runID string) (export.WalkFacts, bool, error)

// FinishPanelFunc finishes an incomplete panel run in
// place (TODO T-H.17d): it reruns only the critics marked
// failed and returns the run plus the rerun critic ids.
// cmd/workbench fills the seam from the same validated
// path the REST finish handler uses.
type FinishPanelFunc func(ctx context.Context, owner, runID string) (store.Run, []int, error)

// StartUploadFunc submits material already ingested through the
// workbench (an upload record the owner staged, which passed the
// same gated ingest as every other path) to the gate panel and
// returns the run the gate created. cmd/workbench fills the seam
// from the uploads submit path; the upload's gate decides Cortex
// promotion exactly as it does for an app submission.
type StartUploadFunc func(ctx context.Context, owner, uploadID string) (store.Run, error)

type ToolDeps struct {
	Runs     RunStore
	Progress ProgressSource
	Cortex   CortexSearcher
	// StartRun is optional: nil leaves start_panel_run
	// unregistered rather than serving a tool that cannot work.
	StartRun StartRunFunc
	// Rulebook is the loaded Critic rulebook (PLAN S13), used to
	// resolve cited checklist items in export_run the same way
	// the REST export path resolves them. Nil is fine: exports
	// then carry the run's stamp without resolutions.
	Rulebook *rulebook.Rulebook
	// WalkFacts is optional: nil leaves export_run without walk
	// sections rather than serving a tool that cannot work.
	WalkFacts WalkFactsFunc
	// StartSingle is optional: nil leaves critic_run_single
	// unregistered (see critic_tools.go).
	StartSingle StartSingleFunc
	// StartUpload is optional: nil makes critic_run_panel refuse
	// upload targets rather than serving one that cannot work.
	StartUpload StartUploadFunc
	// FinishPanel is optional: nil leaves critic_finish_panel
	// unregistered rather than serving a tool that cannot work.
	FinishPanel FinishPanelFunc
	// StartPair is optional: nil makes critic_run_panel refuse
	// companion arguments rather than silently dropping them.
	StartPair StartPairFunc
	// StartDiff is optional: nil makes critic_run_panel refuse
	// diff arguments rather than silently dropping them.
	StartDiff StartDiffFunc
	// Idempotency is the run-creation replay window (API
	// contracts lane item 36, Critic 5, 2026-12-07): the run
	// tools honor a client_request_id argument through it.
	// Optional: nil means replays create fresh runs, exactly
	// as before the window existed.
	Idempotency *idempotency.Store
	// PanelSize is the configured full panel size (Wave 2
	// Lane H): critic_run_single validates the critic number
	// against it. Zero means the historical five, so a deps
	// value built without the field behaves exactly as before.
	PanelSize int
}

// panelSeats returns the effective critic bound for the
// single-critic door: the configured panel size when one was
// wired in, the historical five otherwise.
func (d ToolDeps) panelSeats() int {
	if d.PanelSize > 0 {
		return d.PanelSize
	}
	return progress.PanelSize
}

// Compile time proof that the production implementations fit the
// seams the tools are built against.
var (
	_ RunStore       = (*store.Memory)(nil)
	_ ProgressSource = (*progress.Hub)(nil)
	_ CortexSearcher = (*cortexclient.Client)(nil)
)

// Tools returns the S10 tool set built from deps, in registration
// order. Register them with RegisterTools or one by one.
func Tools(d ToolDeps) []Tool {
	obj := json.RawMessage(`{"type":"object"}`)
	tools := []Tool{
		{
			Name:        "whoami",
			Description: "Return the site account this agent is authenticated as: owner, email, role.",
			InputSchema: obj,
			Call: func(ctx context.Context, p Principal, args json.RawMessage) (any, error) {
				return p, nil
			},
		},
		{
			Name:        "list_runs",
			Description: "List the authenticated owner's inspection runs.",
			InputSchema: obj,
			Call: func(ctx context.Context, p Principal, args json.RawMessage) (any, error) {
				if d.Runs == nil {
					return nil, fmt.Errorf("list_runs: run store is not configured")
				}
				return d.Runs.ListRuns(p.Owner), nil
			},
		},
		{
			Name:        "get_run",
			Description: "Get one run by id with its findings and token totals. Owner-scoped.",
			InputSchema: json.RawMessage(`{"type":"object","properties":{"id":{"type":"string"}},"required":["id"]}`),
			Call: func(ctx context.Context, p Principal, args json.RawMessage) (any, error) {
				if d.Runs == nil {
					return nil, fmt.Errorf("get_run: run store is not configured")
				}
				var in struct {
					ID string `json:"id"`
				}
				if err := json.Unmarshal(args, &in); err != nil || in.ID == "" {
					return nil, fmt.Errorf("get_run: id is required")
				}
				run, err := d.Runs.GetRun(p.Owner, in.ID)
				if err != nil {
					return nil, err
				}
				inTok, outTok := d.Runs.TokenTotals(p.Owner, in.ID)
				return map[string]any{
					"run": run, "findings": d.Runs.ListFindings(p.Owner, in.ID),
					"input_tokens": inTok, "output_tokens": outTok,
				}, nil
			},
		},
		{
			Name:        "get_run_progress",
			Description: "Progress for a run: stored status, overall percent, per-critic percent, event count.",
			InputSchema: json.RawMessage(`{"type":"object","properties":{"id":{"type":"string"}},"required":["id"]}`),
			Call: func(ctx context.Context, p Principal, args json.RawMessage) (any, error) {
				if d.Runs == nil {
					return nil, fmt.Errorf("get_run_progress: run store is not configured")
				}
				var in struct {
					ID string `json:"id"`
				}
				if err := json.Unmarshal(args, &in); err != nil || in.ID == "" {
					return nil, fmt.Errorf("get_run_progress: id is required")
				}
				run, err := d.Runs.GetRun(p.Owner, in.ID)
				if err != nil {
					return nil, err
				}
				// The stored record is the truth that survives a
				// restart: a terminal run reports its stored
				// progress even when the live hub has forgotten
				// it. While the run is live, the hub percent is
				// fresher than the stored snapshot.
				percent := float64(run.Progress)
				events := 0
				per := map[string]int{}
				// The per-critic map covers the run's own panel
				// size (Wave 2 Lane H), not the constant.
				seats := run.PanelSeats()
				for c := 1; c <= seats; c++ {
					per[fmt.Sprintf("critic_%d", c)] = 0
				}
				if d.Progress != nil {
					events = len(d.Progress.History(in.ID))
					for c := 1; c <= seats; c++ {
						per[fmt.Sprintf("critic_%d", c)] = d.Progress.CriticPercent(in.ID, c)
					}
					if !terminalStatus(run.Status) {
						percent = d.Progress.RunPercent(in.ID)
					}
				}
				return map[string]any{
					"run_id": in.ID, "status": run.Status, "percent": percent,
					"per_critic": per, "events": events,
				}, nil
			},
		},
		{
			Name:        "search_cortex",
			Description: "Search the Cortex brain under the authenticated owner's scope.",
			InputSchema: json.RawMessage(`{"type":"object","properties":{"query":{"type":"string"}},"required":["query"]}`),
			Call: func(ctx context.Context, p Principal, args json.RawMessage) (any, error) {
				if d.Cortex == nil {
					return nil, fmt.Errorf("search_cortex: cortex search is not configured")
				}
				var in struct {
					Query string `json:"query"`
				}
				if err := json.Unmarshal(args, &in); err != nil || in.Query == "" {
					return nil, fmt.Errorf("search_cortex: query is required")
				}
				return d.Cortex.Search(ctx, p.Owner, in.Query)
			},
		},
		{
			Name:        "export_run",
			Description: "Export a run's findings as json, txt, md, or pdf. The json format is the versioned ccw-report document: run, sources, judging profile, verdict, findings, and the pair verification list when the run has one. Returns the document as text (pdf is base64).",
			InputSchema: json.RawMessage(`{"type":"object","properties":{"id":{"type":"string"},"format":{"type":"string","enum":["json","txt","md","pdf"]}},"required":["id","format"]}`),
			Call: func(ctx context.Context, p Principal, args json.RawMessage) (any, error) {
				if d.Runs == nil {
					return nil, fmt.Errorf("export_run: run store is not configured")
				}
				var in struct {
					ID     string `json:"id"`
					Format string `json:"format"`
				}
				if err := json.Unmarshal(args, &in); err != nil || in.ID == "" {
					return nil, fmt.Errorf("export_run: id is required")
				}
				run, err := d.Runs.GetRun(p.Owner, in.ID)
				if err != nil {
					return nil, err
				}
				// Same assembly and rendering path as the REST
				// export handler, so the bytes an agent receives
				// are the bytes a browser download would carry.
				// Like the REST handler, an empty format
				// defaults to txt.
				format := strings.ToLower(strings.TrimSpace(in.Format))
				if format == "" {
					format = export.FormatTXT
				}
				findings := d.Runs.ListFindings(p.Owner, in.ID)
				out := exportFindings(findings)
				// The one shared Meta builder (report_meta.go,
				// Critic 1 fix, 2026-12-04): every field rides
				// every surface, Depth and completeness
				// included. This block previously hand-built
				// its own Meta copy and had drifted from the
				// REST handler and assembleFor more than once.
				meta := metaForRun(run)
				if d.WalkFacts != nil {
					if facts, found, werr := d.WalkFacts(ctx, p.Owner, run.ID); werr == nil && found {
						meta.Walk = &facts
					}
				}
				rep := export.Assemble(meta, out, d.Rulebook)
				data, err := export.Export(rep, format)
				if err != nil {
					return nil, err
				}
				if format == export.FormatPDF {
					return map[string]any{"format": "pdf", "encoding": "base64", "content": data}, nil
				}
				return string(data), nil
			},
		},
	}
	if d.StartRun != nil {
		tools = append(tools, Tool{
			Name:        "start_panel_run",
			Description: "Start a five-critic panel run over a url, repo, or text source. Optional model and thinking arguments choose this run's panel model settings (model: the server's panel or grunt model; thinking: on or off); the run record shows which model and mode judged it. Returns the created run; poll get_run_progress for status. Owner-scoped.",
			InputSchema: json.RawMessage(`{"type":"object","properties":{"source_type":{"type":"string","enum":["url","repo","text"]},"source":{"type":"string"},"model":{"type":"string"},"thinking":{"type":"string","enum":["on","off","enabled","disabled"]}},"required":["source_type","source"]}`),
			Call: func(ctx context.Context, p Principal, args json.RawMessage) (any, error) {
				var in struct {
					SourceType string `json:"source_type"`
					Source     string `json:"source"`
					Model      string `json:"model"`
					Thinking   string `json:"thinking"`
				}
				if err := json.Unmarshal(args, &in); err != nil || in.SourceType == "" || in.Source == "" {
					return nil, fmt.Errorf("start_panel_run: source_type and source are required")
				}
				return d.StartRun(ctx, p.UserID, p.Owner, in.SourceType, in.Source, "", in.Model, in.Thinking, "")
			},
		})
	}
	return tools
}

// RegisterTools registers the full tool set from deps into reg:
// the S10 set plus the critic_* family (critic_tools.go). A
// duplicate registration is refused by the registry and returned.
func RegisterTools(reg *Registry, d ToolDeps) error {
	for _, t := range Tools(d) {
		if err := reg.Register(t); err != nil {
			return err
		}
	}
	for _, t := range CriticTools(d) {
		if err := reg.Register(t); err != nil {
			return err
		}
	}
	return nil
}

// terminalStatus reports whether a stored run status is final, in
// which case its stored progress is the value of record.
func terminalStatus(status string) bool {
	switch status {
	case store.StatusDone, store.StatusFailed, store.StatusBlocked:
		return true
	}
	return false
}
