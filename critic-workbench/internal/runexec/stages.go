package runexec

// stages.go records the run pipeline's stage board state
// (TODO T-H.21): one StageState per pipeline stage, written
// onto the run record as the pipeline actually moves, so the
// run page can draw the pipeline as a board of stages (the
// n8n shape David asked for) from recorded state rather than
// from a view-side guess. Intake is seeded at creation; fetch,
// flatten, route, scripts, crosscheck, and file_email are
// marked at their pipeline points; panel, evidence, and
// verdict are derived by readers from the critic states and
// the run status. The three derived stages are never seeded
// and no pipeline point marks them to a terminal state: the
// seed used to lay waiting placeholders for them (gate fix
// round 12, 2026-12-05), and a recorded entry shadows the
// reader's derivation, so finished runs drew those three
// boxes from the seed instead of from the record's facts.
// The one recorded panel entry that can exist is the local
// panel acquire's wait mark; readers derive the panel box
// regardless of it. The relation
// map wave (TODO T-H.22) added three recorded stages: survey
// and relation around the precheck, and baseline at the
// panel's end (see survey.go).

import (
	"sort"
	"strings"

	"criticworkbench/internal/store"
)

// StageBoardOrder is the board's stage order, the order
// readers draw. The seed lays down the recorded stages in
// this order; the derived stages hold their places here
// but are never seeded.
var StageBoardOrder = []string{
	store.StageIntake, store.StageFetch, store.StageFlatten,
	store.StageRoute, store.StageSurvey, store.StageScripts,
	store.StagePanel, store.StageEvidence, store.StageVerdict,
	store.StageCrosscheck, store.StageRelation, store.StageBaseline,
	store.StageFileEmail,
}

// derivedStageIDs are the board stages readers derive from
// the critic states and the run status (see the header):
// panel, evidence, and verdict. They are never seeded, so
// the record carries no placeholder entry for them.
var derivedStageIDs = map[string]bool{
	store.StagePanel: true, store.StageEvidence: true, store.StageVerdict: true,
}

// recordedStageOrder is StageBoardOrder minus the derived
// stages: the stages a run record actually carries, in
// board order.
func recordedStageOrder() []string {
	out := make([]string, 0, len(StageBoardOrder)-len(derivedStageIDs))
	for _, id := range StageBoardOrder {
		if !derivedStageIDs[id] {
			out = append(out, id)
		}
	}
	return out
}

// seedStages builds the stage list a run is born with: intake
// already done (its detail names what the run was created
// from), crosscheck already skipped on a single-source run
// (there is no companion to check the face against), and
// every other recorded stage waiting. The derived stages
// (panel, evidence, verdict) are not seeded; readers derive
// them from the critic states and the run status. UpdatedAt
// stays zero on the seed; the first real mark stamps it.
func SeedStages(sourceType, companionType string) []store.StageState {
	detail := "run created from a " + sourceType + " source"
	if companionType != "" {
		detail = "run created from a " + sourceType + " source with a " + companionType + " companion"
	}
	recorded := recordedStageOrder()
	stages := make([]store.StageState, 0, len(recorded))
	for _, id := range recorded {
		st := store.StageState{ID: id, Status: store.StageWaiting, FormatVersion: store.FormatVersion}
		switch id {
		case store.StageIntake:
			st.Status = store.StageDone
			st.Detail = detail
		case store.StageCrosscheck:
			if companionType == "" {
				st.Status = store.StageSkipped
				st.Detail = "single-source run: no companion side to cross-check"
			}
		}
		stages = append(stages, st)
	}
	return stages
}

// MarkStage records one stage's new state on the run. A
// failed write is a diag refusal, never a pipeline failure:
// the board is a record of the run, not a gate on it. A
// stored transition also persists the run's diagnostic log
// up to this point (Lane 6 item 4, Critic 9, 2026-12-07):
// before that lane the per-run log was saved only at
// terminal states, so a process that died mid-pipeline
// took the whole run's log with it.
func (e *Engine) MarkStage(owner, runID, id, status, detail string) {
	if _, err := e.runs.SetRunStage(owner, runID, store.StageState{ID: id, Status: status, Detail: detail}); err != nil {
		e.log.Refuse("runs", "run_stage_failed", "pipeline stage state was not stored", "owner", owner, "run_id", runID, "stage", id, "status", status, "error", err.Error())
		return
	}
	e.persistRunLogSnapshot(runID)
}

// persistRunLogSnapshot stores the run's current diag
// events as its persisted log. It is the incremental half
// of Lane 6 item 4: the terminal save in setRunState still
// writes the final state, and every stage transition
// refreshes the stored log on the way, so the persisted
// copy is never older than the last stage boundary. The
// guards mirror the app's other seams: a hand-built app
// without a log store or a logger simply skips.
func (e *Engine) persistRunLogSnapshot(runID string) {
	if e.runLogs == nil || e.log == nil || runID == "" {
		return
	}
	if events := e.log.EventsForRun(runID); len(events) > 0 {
		e.runLogs.Save(runID, events)
	}
}

// markFileEmailStage closes the board's last stage from the
// run record after a terminal tail (the success path, or
// failRun) has run its filing and email calls: the detail
// says where the report was filed, or that filing is not
// configured, and whether the results email went out. The
// stage reads done when either half landed, skipped when
// neither did (a failed run whose email never sent, say).
func (e *Engine) markFileEmailStage(owner, runID string) {
	run, err := e.runs.GetRun(owner, runID)
	if err != nil {
		e.log.Refuse("runs", "run_stage_failed", "file and email stage could not be composed: the run could not be read back", "owner", owner, "run_id", runID, "error", err.Error())
		return
	}
	var parts []string
	filed := run.ResultsCommit != ""
	switch {
	case filed:
		parts = append(parts, "filed to "+run.ResultsRepo+" at "+run.ResultsPath)
	case e.h().ResultsGHApp() == nil || e.h().GHInstall() == nil:
		parts = append(parts, "filing not configured on this server")
	default:
		parts = append(parts, "no results repo filed")
	}
	emailed := !run.ResultEmailedAt.IsZero()
	if emailed {
		parts = append(parts, "results email sent")
	} else {
		parts = append(parts, "no results email sent")
	}
	status := store.StageSkipped
	if filed || emailed {
		status = store.StageDone
	}
	e.MarkStage(owner, runID, store.StageFileEmail, status, strings.Join(parts, "; "))
}

// scriptsStageDetail names the scripts stage's outcome from
// the rendered precheck section: the pack verdict line when
// the gates ran, the plain could-not-run outcome when the
// runner failed, and the no-gates fact when the repo declares
// none.
func scriptsStageDetail(section string) string {
	switch {
	case strings.Contains(section, "CHECKS DID NOT ALL PASS"):
		return "CHECKS DID NOT ALL PASS"
	case strings.Contains(section, "ALL CHECKS PASSED"):
		return "ALL CHECKS PASSED"
	case strings.Contains(section, "could not complete"):
		return "gate runner could not complete"
	case strings.Contains(section, "no gates discovered"):
		return "the repo declares no gates"
	default:
		return "gate results are in the material"
	}
}

// mergeRouteInventories sums two sides' route censuses (a
// pair whose primary and companion are both repos) into one,
// re-sorted the way inventory.Build sorts: file counts
// descending, keys ascending on ties. A nil side contributes
// nothing; both nil stays nil.
func mergeRouteInventories(x, y *store.RouteInventory) *store.RouteInventory {
	if x == nil {
		return y
	}
	if y == nil {
		return x
	}
	merge := func(xs, ys []store.RouteCount) []store.RouteCount {
		counts := make(map[string]int, len(xs)+len(ys))
		for _, c := range xs {
			counts[c.Key] += c.Files
		}
		for _, c := range ys {
			counts[c.Key] += c.Files
		}
		out := make([]store.RouteCount, 0, len(counts))
		for k, n := range counts {
			out = append(out, store.RouteCount{Key: k, Files: n})
		}
		sort.Slice(out, func(i, j int) bool {
			if out[i].Files != out[j].Files {
				return out[i].Files > out[j].Files
			}
			return out[i].Key < out[j].Key
		})
		return out
	}
	return &store.RouteInventory{
		TotalFiles:    x.TotalFiles + y.TotalFiles,
		ByLanguage:    merge(x.ByLanguage, y.ByLanguage),
		ByKind:        merge(x.ByKind, y.ByKind),
		FormatVersion: store.FormatVersion,
	}
}
