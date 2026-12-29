// The critic_* tool family (David's MCP front door, 2026-11-07):
// the surface an agent drives the panel through, named exactly as
// the companion critic_panel skill names it. The family sits beside
// the S10 set in tools.go and shares its seams and its owner
// scoping: every read goes through the principal's owner, never an
// owner from the tool arguments, and run starting goes through the
// same validated, quota-checked creation path POST /api/runs uses,
// so gated ingest stays law on this surface too.
//
// Verdict discipline is the family's hard rule: critic_get_verdict
// never derives a verdict until all five critics on the run record
// are in a terminal state (done or failed). A partial panel's
// findings are a progress report, never a verdict, and the tool
// says so instead of guessing.
package mcp

import (
	"context"
	"encoding/json"
	"fmt"
	"strings"

	"criticworkbench/internal/export"
	"criticworkbench/internal/idempotency"
	"criticworkbench/internal/rulebook"
	"criticworkbench/internal/store"
)

// StartSingleFunc starts a one-critic run for an owner: the critic
// named by criticID (1 to 5) judges the material alone, for
// re-checking a fixed defect without paying for a full panel.
// cmd/workbench fills the seam from the same creation path as a
// panel run; the record it returns carries exactly one critic.
// userID is the authenticated account's ID from the Principal,
// carried for the same profile resolution as StartRunFunc.
type StartSingleFunc func(ctx context.Context, userID, owner, sourceType, source string, criticID int) (store.Run, error)

// CriticTools returns the critic_* family built from deps, in the
// order the companion skill teaches them. A tool whose seam is
// missing is left unregistered rather than served broken, the
// same discipline as start_panel_run in the S10 set.
// startPanel is critic_run_panel's creation dispatch (upload,
// diff, pair, or plain), extracted from the tool's Call so the
// Call can wrap every branch with the idempotency replay
// window (API contracts lane item 36, Critic 5, 2026-12-07).
func (d ToolDeps) startPanel(ctx context.Context, p Principal, sourceType, source, ref, path, companionType, companionSource, model, thinking, mode string, prNumber int, baseRef, headRef string) (store.Run, error) {
	if strings.EqualFold(strings.TrimSpace(sourceType), "upload") {
		// A ref cannot ride an upload: applyRef refuses it by
		// name, where the plain path below would have asked.
		// Before the gate fix round (Lane 7, 2026-12-07) this
		// branch returned through StartUpload first, so a ref
		// on an upload was silently dropped.
		if strings.TrimSpace(ref) != "" {
			if _, rerr := applyRef(sourceType, source, ref); rerr != nil {
				return store.Run{}, fmt.Errorf("critic_run_panel: %w", rerr)
			}
		}
		if d.StartUpload == nil {
			return store.Run{}, fmt.Errorf("critic_run_panel: upload targets are not configured on this server")
		}
		return d.StartUpload(ctx, p.Owner, strings.TrimSpace(source))
	}
	src := source
	if r := strings.TrimSpace(ref); r != "" {
		var rerr error
		src, rerr = applyRef(sourceType, src, r)
		if rerr != nil {
			return store.Run{}, fmt.Errorf("critic_run_panel: %w", rerr)
		}
	}
	if prNumber != 0 || strings.TrimSpace(baseRef) != "" || strings.TrimSpace(headRef) != "" {
		if d.StartDiff == nil {
			return store.Run{}, fmt.Errorf("critic_run_panel: diff runs are not configured on this server")
		}
		return d.StartDiff(ctx, p.UserID, p.Owner, sourceType, src, prNumber, baseRef, headRef, model, thinking, mode)
	}
	if strings.TrimSpace(companionType) != "" || strings.TrimSpace(companionSource) != "" {
		if d.StartPair == nil {
			return store.Run{}, fmt.Errorf("critic_run_panel: linked pair runs are not configured on this server")
		}
		return d.StartPair(ctx, p.UserID, p.Owner, sourceType, src, companionType, companionSource, path, model, thinking, mode)
	}
	return d.StartRun(ctx, p.UserID, p.Owner, sourceType, src, path, model, thinking, mode)
}

func CriticTools(d ToolDeps) []Tool {
	var tools []Tool

	if d.StartRun != nil {
		tools = append(tools, Tool{
			Name:        "critic_run_panel",
			Description: "Start a full five-critic panel on a target and return its run id. Targets: a url, a repo (GitHub address or owner/repo slug, with an optional ref), raw text, or an upload id for material already ingested through the workbench. A repo run can be scoped to one folder tree with the optional path argument (a clean relative prefix like server or web/src): the panel then judges only that tree, so a large repo can be covered as several per-folder runs under the per-run token cap. The path applies to whichever side of a pair is the repo and is ignored on targets with no repo side, like ref. A website and its repo can be linked in one pair run: pass companion_source_type and companion_source with the other kind (the website is the face, the repo is the code behind it) and the panel judges both together with a cross-check. Async: panels take minutes, so poll critic_run_status, then read critic_get_findings and critic_get_verdict. Optional model and thinking arguments choose the panel's model settings for this run: model is the server's panel model or grunt model (default the panel model), thinking is on or off (default on); the run record shows which model and mode judged it. A repo run can instead judge one change: pass pr_number for a pull request, or base_ref and head_ref together for a commit range (the two shapes are mutually exclusive); the panel then reviews the diff plus the changed files and their relation-widened neighbours. Optional mode argument: \"single\" runs exactly ONE critic (critic 1) under the same judging profile instead of the five-critic panel; the run is stamped single-critic, carries no consensus and no panel verdict, and critic_get_verdict reports that critic's stance, labeled as a single-critic run. Omit mode (or pass \"panel\") for the ordinary panel. Optional client_request_id: name the creation with your own id and a retry with the same id inside the replay window returns the original run instead of starting a second panel. Owner-scoped: the run belongs to the authenticated owner.",
			InputSchema: json.RawMessage(`{"type":"object","properties":{"source_type":{"type":"string","enum":["url","repo","text","upload"]},"source":{"type":"string"},"ref":{"type":"string"},"path":{"type":"string"},"companion_source_type":{"type":"string","enum":["url","repo"]},"companion_source":{"type":"string"},"model":{"type":"string"},"thinking":{"type":"string","enum":["on","off","enabled","disabled"]},"mode":{"type":"string","enum":["panel","single"]},"pr_number":{"type":"integer"},"base_ref":{"type":"string"},"head_ref":{"type":"string"},"client_request_id":{"type":"string"}},"required":["source_type","source"]}`),
			Call: func(ctx context.Context, p Principal, args json.RawMessage) (any, error) {
				var in struct {
					SourceType      string `json:"source_type"`
					Source          string `json:"source"`
					Ref             string `json:"ref"`
					Path            string `json:"path"`
					CompanionType   string `json:"companion_source_type"`
					CompanionSource string `json:"companion_source"`
					Model           string `json:"model"`
					Thinking        string `json:"thinking"`
					Mode            string `json:"mode"`
					PRNumber        int    `json:"pr_number"`
					BaseRef         string `json:"base_ref"`
					HeadRef         string `json:"head_ref"`
					ClientRequestID string `json:"client_request_id"`
				}
				if err := json.Unmarshal(args, &in); err != nil || in.SourceType == "" || in.Source == "" {
					return nil, fmt.Errorf("critic_run_panel: source_type and source are required")
				}
				// Idempotency (API contracts lane item 36,
				// Critic 5, 2026-12-07): a client_request_id
				// names this creation; a replay inside the
				// window returns the original run instead of
				// starting a second panel.
				reqID := strings.TrimSpace(in.ClientRequestID)
				if len(reqID) > idempotency.MaxKeyLength {
					return nil, fmt.Errorf("critic_run_panel: client_request_id is too long")
				}
				if reqID != "" && d.Idempotency != nil && d.Runs != nil {
					if priorID, ok := d.Idempotency.Lookup("mcp:critic_run_panel", p.Owner, reqID); ok {
						if prior, gerr := d.Runs.GetRun(p.Owner, priorID); gerr == nil {
							return prior, nil
						}
					}
				}
				run, err := d.startPanel(ctx, p, in.SourceType, in.Source, in.Ref, in.Path, in.CompanionType, in.CompanionSource, in.Model, in.Thinking, in.Mode, in.PRNumber, in.BaseRef, in.HeadRef)
				if err != nil {
					return nil, err
				}
				if reqID != "" && d.Idempotency != nil {
					d.Idempotency.Record("mcp:critic_run_panel", p.Owner, reqID, run.ID)
				}
				return run, nil
			},
		})
	}

	if d.FinishPanel != nil {
		tools = append(tools, Tool{
			Name:        "critic_finish_panel",
			Description: "Finish an incomplete panel run in place: reruns ONLY the critics marked failed (their old findings are replaced), keeping the passing critics' findings and states. Use when critic_get_verdict answers no verdict because a critic failed. Refuses runs that are still running, already complete, fully failed, or not full panel runs, and refuses a run that stopped on its per-run token limit (raise CRITIC_MAX_RUN_TOKENS first, then start a new run). The call itself can BLOCK before it returns: while an automatic retry of the same run is parked waiting for the judge, this call waits it out, bounded by the retry wait budget plus at most one judge probe timeout, and then either takes over the run or refuses because the retry claimed it first. Once the call returns, the finish runs in the background: poll critic_run_status, then read the verdict.",
			InputSchema: json.RawMessage(`{"type":"object","properties":{"id":{"type":"string"}},"required":["id"]}`),
			Call: func(ctx context.Context, p Principal, args json.RawMessage) (any, error) {
				var in struct {
					ID string `json:"id"`
				}
				if err := json.Unmarshal(args, &in); err != nil || in.ID == "" {
					return nil, fmt.Errorf("critic_finish_panel: id is required")
				}
				run, rerun, err := d.FinishPanel(ctx, p.Owner, in.ID)
				if err != nil {
					return nil, err
				}
				return map[string]any{"run": run, "rerun_critics": rerun}, nil
			},
		})
	}

	if d.Runs != nil {
		tools = append(tools,
			Tool{
				Name:        "critic_run_status",
				Description: "Per-critic and overall progress for one run, read from the run record: each critic's state (waiting, running, done, failed) and percent, plus the run status. Owner-scoped.",
				InputSchema: json.RawMessage(`{"type":"object","properties":{"id":{"type":"string"}},"required":["id"]}`),
				Call: func(ctx context.Context, p Principal, args json.RawMessage) (any, error) {
					var in struct {
						ID string `json:"id"`
					}
					if err := json.Unmarshal(args, &in); err != nil || in.ID == "" {
						return nil, fmt.Errorf("critic_run_status: id is required")
					}
					run, err := d.Runs.GetRun(p.Owner, in.ID)
					if err != nil {
						return nil, err
					}
					per := make([]map[string]any, 0, len(run.Critics))
					reported := 0
					for _, c := range run.Critics {
						per = append(per, map[string]any{
							"critic": c.ID, "status": c.Status, "percent": c.Percent,
						})
						if c.Status == store.CriticDone || c.Status == store.CriticFailed {
							reported++
						}
					}
					total := len(run.Critics)
					if total == 0 {
						// Legacy runs (pre T-H.15) carry no
						// states; derive the counts the same
						// way the verdict gate does.
						reported, total, _ = d.criticReport(run)
					}
					return withFallbackLabel(map[string]any{
						"run_id": run.ID, "status": run.Status, "percent": run.Progress,
						"mode":    run.ModeOrPanel(),
						"critics": per, "critics_reported": reported, "critics_total": total,
					}, run), nil
				},
			},
			Tool{
				Name:        "critic_get_findings",
				Description: "The merged findings for a run: panel findings grouped the way the exported report groups them, one entry per distinct defect with its critic count, band (unanimous, majority, lone-wolf), severity, category, and the rulebook item id it cites. Optional severity and category filters match the merged entries. Owner-scoped.",
				InputSchema: json.RawMessage(`{"type":"object","properties":{"id":{"type":"string"},"severity":{"type":"string"},"category":{"type":"string"}},"required":["id"]}`),
				Call: func(ctx context.Context, p Principal, args json.RawMessage) (any, error) {
					var in struct {
						ID       string `json:"id"`
						Severity string `json:"severity"`
						Category string `json:"category"`
					}
					if err := json.Unmarshal(args, &in); err != nil || in.ID == "" {
						return nil, fmt.Errorf("critic_get_findings: id is required")
					}
					run, err := d.Runs.GetRun(p.Owner, in.ID)
					if err != nil {
						return nil, err
					}
					rep := assembleFor(d, run)
					sev := strings.ToLower(strings.TrimSpace(in.Severity))
					cat := strings.ToLower(strings.TrimSpace(in.Category))
					groups := make([]map[string]any, 0, len(rep.Groups))
					for _, g := range rep.Groups {
						if sev != "" && strings.ToLower(g.Severity) != sev {
							continue
						}
						if cat != "" && strings.ToLower(g.Category) != cat {
							continue
						}
						groups = append(groups, map[string]any{
							"title": g.Title, "severity": g.Severity, "category": g.Category,
							"rulebook_item": g.ChecklistID, "critics": g.Critics,
							"critic_ids": g.CriticIDs, "band": string(g.Band),
							"instances": g.Instances, "evidence": g.Evidence,
							"file": g.File, "line": g.Line, "confidence": g.Confidence,
							"engine_rule_id": g.EngineRuleID,
						})
					}
					return withFallbackLabel(map[string]any{
						"run_id": run.ID, "status": run.Status, "mode": run.ModeOrPanel(),
						"surviving_findings": rep.Surviving, "groups": groups,
						"dropped_by_gates": rep.Dropped, "dropped_total": rep.DroppedTotal,
					}, run), nil
				},
			},
			Tool{
				Name:        "critic_get_verdict",
				Description: "The panel verdict for a run: SHIP, SHIP AFTER FIXES, or FIX FIRST, with merged defect counts by severity. Hard gate: no verdict exists until all five critics have reported; calling earlier returns the run's progress instead of a verdict, and a run with a failed critic reports that honestly rather than a clean call. A single-critic run (mode single) never has a panel verdict: this tool returns its stance instead, computed from the one critic's surviving findings and labeled as a single-critic run.",
				InputSchema: json.RawMessage(`{"type":"object","properties":{"id":{"type":"string"}},"required":["id"]}`),
				Call: func(ctx context.Context, p Principal, args json.RawMessage) (any, error) {
					var in struct {
						ID string `json:"id"`
					}
					if err := json.Unmarshal(args, &in); err != nil || in.ID == "" {
						return nil, fmt.Errorf("critic_get_verdict: id is required")
					}
					run, err := d.Runs.GetRun(p.Owner, in.ID)
					if err != nil {
						return nil, err
					}
					reported, total, failed := d.criticReport(run)
					// The gate is the one completeness
					// predicate every surface shares
					// (Critic 1 fix, 2026-12-04). The
					// hand counts below it used to decide
					// alone, and they could not see two
					// incomplete shapes: a panel-mode run
					// that seated fewer than five critics
					// (every seated critic done reads
					// reported == total here), and a full
					// panel with a recorded coverage gap.
					// The predicate sees both; the counts
					// now only choose which honest reason
					// the no-verdict answer carries.
					if !run.PanelComplete() {
						gaps := strings.Join(run.PanelGaps(), "; ")
						reason := "the panel is incomplete: " + gaps + "; no verdict is honest until the panel completes"
						switch {
						case failed > 0:
							reason = "a critic failed, so this panel is incomplete and no verdict is honest; run the panel again"
							if run.IsSingle() {
								reason = "the single critic failed, so this run has no stance; run it again"
							}
						case total == 0 || reported < total:
							reason = "the panel has not finished: a verdict exists only when every critic has reported"
							if run.IsSingle() {
								reason = "the single critic has not finished: a stance exists only when the critic has reported"
							}
							if run.Status == store.StatusFailed {
								reason = "the run failed before the panel finished, so no verdict exists; the run record carries the failure reason"
								if run.IsSingle() {
									reason = "the run failed before the single critic finished, so no stance exists; the run record carries the failure reason"
								}
							} else if run.Status == store.StatusDone {
								reason = "the run finished but its critic states were not recorded, so no verdict can be certified; run the panel again"
							}
						}
						out := map[string]any{
							"run_id": run.ID, "verdict": nil, "status": run.Status, "mode": run.ModeOrPanel(),
							"critics_reported": reported, "critics_total": total,
							"panel_gap": gaps,
							"reason":    reason,
						}
						if failed > 0 {
							out["critics_failed"] = failed
						}
						return out, nil
					}
					rep := assembleFor(d, run)
					bySeverity := map[string]int{}
					for _, g := range rep.Groups {
						bySeverity[strings.ToLower(g.Severity)]++
					}
					inTok, outTok := d.Runs.TokenTotals(p.Owner, in.ID)
					if run.IsSingle() {
						// Single-critic mode (release 1.8.0): the
						// outcome is the one critic's stance, never
						// a panel verdict. The verdict key stays
						// null so no caller can read consensus into
						// it, and the stance carries its own label.
						stance, sentence := export.SingleCriticStance(rep)
						return withFallbackLabel(map[string]any{
							"run_id": run.ID, "verdict": nil, "mode": store.RunModeSingle, "single_critic": true,
							"stance": string(stance), "basis": sentence,
							"status": run.Status, "critics_reported": reported, "critics_total": total,
							"defects": len(rep.Groups), "by_severity": bySeverity,
							"surviving_findings": rep.Surviving,
							"dropped_by_gates":   rep.DroppedTotal,
							"input_tokens":       inTok, "output_tokens": outTok,
							"reason": "single-critic run: one critic judged this run, so there is no panel verdict and no consensus; the stance is that critic's outcome from its surviving findings alone",
						}, run), nil
					}
					verdict, sentence := export.VerdictFor(rep)
					return withFallbackLabel(map[string]any{
						"run_id": run.ID, "verdict": string(verdict), "basis": sentence, "mode": run.ModeOrPanel(),
						"status": run.Status, "critics_reported": reported, "critics_total": total,
						"defects": len(rep.Groups), "by_severity": bySeverity,
						"surviving_findings": rep.Surviving,
						"dropped_by_gates":   rep.DroppedTotal,
						"input_tokens":       inTok, "output_tokens": outTok,
					}, run), nil
				},
			},
			Tool{
				Name:        "critic_list_runs",
				Description: "The authenticated owner's most recent runs, newest first: id, title, status, source, and creation time. Never includes another owner's runs. Paging: pass limit for a page size and cursor with the id of the last run of the previous page to continue after it; a cursor that names none of your runs is an error, never silently ignored.",
				InputSchema: json.RawMessage(`{"type":"object","properties":{"limit":{"type":"integer"},"cursor":{"type":"string"}}}`),
				Call: func(ctx context.Context, p Principal, args json.RawMessage) (any, error) {
					var in struct {
						Limit  int    `json:"limit"`
						Cursor string `json:"cursor"`
					}
					if len(args) > 0 {
						if err := json.Unmarshal(args, &in); err != nil {
							return nil, fmt.Errorf("critic_list_runs: limit must be an integer")
						}
					}
					runs := d.Runs.ListRuns(p.Owner)
					if in.Cursor != "" {
						idx := -1
						for i, r := range runs {
							if r.ID == in.Cursor {
								idx = i
								break
							}
						}
						if idx < 0 {
							return nil, fmt.Errorf("critic_list_runs: cursor does not name one of your runs")
						}
						runs = runs[idx+1:]
					}
					if in.Limit > 0 && len(runs) > in.Limit {
						runs = runs[:in.Limit]
					}
					out := make([]map[string]any, 0, len(runs))
					for _, r := range runs {
						out = append(out, map[string]any{
							"id": r.ID, "title": r.Title, "status": r.Status,
							"mode":        r.ModeOrPanel(),
							"source_type": r.SourceType, "source": r.Source,
							"created_at": r.CreatedAt,
						})
					}
					return out, nil
				},
			},
		)
	}

	if d.StartSingle != nil {
		tools = append(tools, Tool{
			Name:        "critic_run_single",
			Description: "Run ONE critic alone on a target, for re-checking a fixed defect without a full panel. The critic number runs from 1 to the configured panel size. Same target shapes as critic_run_panel. The result is that critic's findings only: it carries no verdict and never counts as a panel. Optional client_request_id: name the creation with your own id and a retry with the same id inside the replay window returns the original run instead of starting a second one. Owner-scoped.",
			InputSchema: json.RawMessage(`{"type":"object","properties":{"source_type":{"type":"string","enum":["url","repo","text"]},"source":{"type":"string"},"critic":{"type":"integer"},"ref":{"type":"string"},"client_request_id":{"type":"string"}},"required":["source_type","source","critic"]}`),
			Call: func(ctx context.Context, p Principal, args json.RawMessage) (any, error) {
				var in struct {
					SourceType      string `json:"source_type"`
					Source          string `json:"source"`
					Critic          int    `json:"critic"`
					Ref             string `json:"ref"`
					ClientRequestID string `json:"client_request_id"`
				}
				if err := json.Unmarshal(args, &in); err != nil || in.SourceType == "" || in.Source == "" {
					return nil, fmt.Errorf("critic_run_single: source_type and source are required")
				}
				if seats := d.panelSeats(); in.Critic < 1 || in.Critic > seats {
					return nil, fmt.Errorf("critic_run_single: critic must be between 1 and %d", seats)
				}
				// Idempotency, same window as critic_run_panel
				// (API contracts lane item 36, Critic 5,
				// 2026-12-07). The scope names the tool
				// (mcp:critic_run_single, and the panel tool
				// records under mcp:critic_run_panel): the
				// two tools shared one "mcp" scope until the
				// Lane 7 gate fix round (2026-12-07), so a
				// request id recorded by one tool replayed
				// in the other and handed back a run of the
				// wrong mode.
				reqID := strings.TrimSpace(in.ClientRequestID)
				if len(reqID) > idempotency.MaxKeyLength {
					return nil, fmt.Errorf("critic_run_single: client_request_id is too long")
				}
				if reqID != "" && d.Idempotency != nil && d.Runs != nil {
					if priorID, ok := d.Idempotency.Lookup("mcp:critic_run_single", p.Owner, reqID); ok {
						if prior, gerr := d.Runs.GetRun(p.Owner, priorID); gerr == nil {
							return prior, nil
						}
					}
				}
				source := in.Source
				if ref := strings.TrimSpace(in.Ref); ref != "" {
					var rerr error
					source, rerr = applyRef(in.SourceType, source, ref)
					if rerr != nil {
						return nil, fmt.Errorf("critic_run_single: %w", rerr)
					}
				}
				run, err := d.StartSingle(ctx, p.UserID, p.Owner, in.SourceType, source, in.Critic)
				if err != nil {
					return nil, err
				}
				if reqID != "" && d.Idempotency != nil {
					d.Idempotency.Record("mcp:critic_run_single", p.Owner, reqID, run.ID)
				}
				return run, nil
			},
		})
	}

	if d.Rulebook != nil {
		tools = append(tools, Tool{
			Name:        "critic_rulebook_lookup",
			Description: "Look up Critic rulebook items: by id (for example UX-VIS-002) returns the one item with its pass and fail criteria; by category (claims, code, compliance, growth, ux) returns every item in that checklist. Use it to cite the exact rule behind a finding.",
			InputSchema: json.RawMessage(`{"type":"object","properties":{"id":{"type":"string"},"category":{"type":"string"}}}`),
			Call: func(ctx context.Context, p Principal, args json.RawMessage) (any, error) {
				var in struct {
					ID       string `json:"id"`
					Category string `json:"category"`
				}
				if len(args) > 0 {
					if err := json.Unmarshal(args, &in); err != nil {
						return nil, fmt.Errorf("critic_rulebook_lookup: arguments are not valid")
					}
				}
				if id := strings.TrimSpace(in.ID); id != "" {
					item, ok := d.Rulebook.ItemByID(id)
					if !ok {
						return nil, fmt.Errorf("critic_rulebook_lookup: no rulebook item with id %s", id)
					}
					return rulebookItemView(item.Lens, item), nil
				}
				if cat := strings.ToLower(strings.TrimSpace(in.Category)); cat != "" {
					items := d.Rulebook.Items(cat)
					if len(items) == 0 {
						return nil, fmt.Errorf("critic_rulebook_lookup: no checklist named %s (the checklists are %s)", cat, strings.Join(d.Rulebook.Lenses(), ", "))
					}
					out := make([]map[string]any, 0, len(items))
					for _, it := range items {
						out = append(out, rulebookItemView(cat, it))
					}
					return map[string]any{"category": cat, "items": out, "count": len(out)}, nil
				}
				return map[string]any{
					"items_total": d.Rulebook.ItemCount(),
					"categories":  d.Rulebook.Lenses(),
					"hint":        "pass an id for one item or a category for a whole checklist",
				}, nil
			},
		})
	}

	return tools
}

// withRef appends a git ref to a repo source the way the fetch
// paths read it: an @ref suffix on the slug or address. A source
// that already carries a ref is left alone.
// applyRef attaches a requested ref to a run source (API
// contracts lane item 44, Critic 5, 2026-12-07). The old
// helper appended "@"+ref to ANY source and silently dropped
// the ref whenever the source contained an "@" anywhere, so
// a ref on a website corrupted the address, and a ref on a
// git@-style repo address vanished without a word. The rules
// now: a ref is honored only on a repo source; a repo source
// already carrying a trailing @ref keeps it when the request
// agrees and refuses when it names a different one; anything
// else is an error the caller surfaces, never a silent drop
// and never an append to a source that cannot carry a ref.
// The trailing @ref is read off the final path segment only,
// so the "@" in a git@ SSH address or a URL's userinfo is
// never mistaken for a ref.
func applyRef(sourceType, source, ref string) (string, error) {
	ref = strings.TrimSpace(ref)
	source = strings.TrimSpace(source)
	if ref == "" {
		return source, nil
	}
	if !strings.EqualFold(strings.TrimSpace(sourceType), "repo") {
		return "", fmt.Errorf("a ref can only be honored on a repo source, not on a %s source", strings.TrimSpace(sourceType))
	}
	tail := source
	if i := strings.LastIndex(source, "/"); i >= 0 {
		tail = source[i+1:]
	}
	if at := strings.Index(tail, "@"); at >= 0 {
		existing := tail[at+1:]
		if existing == ref {
			return source, nil
		}
		return "", fmt.Errorf("the source already names ref %q; refusing to also apply ref %q", existing, ref)
	}
	return source + "@" + ref, nil
}

// criticReport counts a run record's critics by terminal state.
// A finished run whose record carries no critic states (every
// run that completed before T-H.15 persisted them) derives its
// shape from its findings instead: findings exist only for
// critics that ran to completion, so a terminal run with
// findings from all five critics reads as five reported, and a
// restricted run reads as however many critics actually left
// findings. A failed run with no states and no findings keeps
// the honest zero: nothing about it can be derived.
func (d ToolDeps) criticReport(run store.Run) (reported, total, failed int) {
	total = len(run.Critics)
	for _, c := range run.Critics {
		switch c.Status {
		case store.CriticDone:
			reported++
		case store.CriticFailed:
			reported++
			failed++
		}
	}
	if total > 0 || d.Runs == nil {
		return reported, total, failed
	}
	if run.Status != store.StatusDone && run.Status != store.StatusFailed {
		return 0, 0, 0
	}
	seen := map[int]bool{}
	for _, f := range d.Runs.ListFindings(run.Owner, run.ID) {
		seen[f.Critic] = true
	}
	if len(seen) == 0 {
		return 0, 0, 0
	}
	return len(seen), len(seen), 0
}

// withFallbackLabel adds the judge failover label to an MCP
// run output (release 1.9.0): when the run's calls fell back
// mid-run, the output names the fallback that actually judged
// and the judge route it took over from, so a status or
// verdict read can never present a failed-over run as judged
// by its original route alone. A run that never failed over
// gets no fallback keys at all.
func withFallbackLabel(out map[string]any, run store.Run) map[string]any {
	if run.FallbackStamp() == "" {
		return out
	}
	out["fallback"] = run.FallbackStamp()
	if run.JudgeRoute != "" {
		out["judge_route"] = run.JudgeRoute
	}
	return out
}

// assembleFor builds the merged report for a run exactly the way
// export_run does, so findings and verdicts read the same merge.
// Both build through the one shared builder (report_meta.go,
// Critic 1 fix, 2026-12-04).
func assembleFor(d ToolDeps, run store.Run) export.Report {
	findings := d.Runs.ListFindings(run.Owner, run.ID)
	return export.Assemble(metaForRun(run), exportFindings(findings), d.Rulebook)
}

// rulebookItemView is the wire shape of one rulebook item: the
// fields an agent cites, without the bundle's raw applicability
// and taxonomy payloads.
func rulebookItemView(lens string, it rulebook.Item) map[string]any {
	return map[string]any{
		"id": it.ID, "category": lens, "title": it.Title,
		"severity_if_failed": it.SeverityIfFailed, "level": it.Level,
		"pass_criteria": it.PassCriteria, "fail_criteria": it.FailCriteria,
		"how_to_test": it.HowToTest, "evidence_types": it.EvidenceTypes,
	}
}
