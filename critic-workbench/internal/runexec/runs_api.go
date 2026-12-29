package runexec

// Runs REST API (PLAN S5, S6, S10): the HTTP surface behind the
// Flutter Runs tab and behind agent clients that do not speak MCP.
//
//	POST /api/runs                 create a run, panel executes async
//	GET  /api/runs                 the caller's runs only
//	GET  /api/runs/{id}            one run with findings, owner scoped
//	GET  /api/runs/{id}/progress   SSE progress from the progress hub
//	GET  /api/runs/{id}/export     txt, md, or pdf via internal/export
//
// Every handler authenticates with the same proofs as /api/keys
// (session token, ccw_ API key, session cookie) and every read is
// owner scoped: another owner's run is a 404, exactly like a missing
// run. Every refusal goes through the diag seam.
//
// Honesty rule: when no MiMo key is configured, a run never pretends
// to pass and never hangs. Fetch, flatten, and persistence still run,
// then the run lands in the store's blocked status, which this layer
// reads back as the API status "blocked_no_key" with its reason.
// Blocked is a real persisted status, so the block and its reason
// survive a restart; there is no in-process registry to lose.

import (
	"context"
	"encoding/base64"
	"encoding/json"
	"errors"
	"fmt"
	"io"
	"math"
	"net"
	"net/http"
	"net/url"
	"os"
	"sort"
	"strconv"
	"strings"
	"sync"
	"sync/atomic"
	"time"

	"criticworkbench/internal/acctdoors"
	"criticworkbench/internal/anthropic"
	"criticworkbench/internal/bedrock"
	"criticworkbench/internal/config"
	"criticworkbench/internal/depth"
	"criticworkbench/internal/export"
	"criticworkbench/internal/fetchguard"
	"criticworkbench/internal/flatten"
	"criticworkbench/internal/ghapp"
	"criticworkbench/internal/google"
	"criticworkbench/internal/idempotency"
	"criticworkbench/internal/idgen"
	"criticworkbench/internal/inventory"
	"criticworkbench/internal/judgeroute"
	"criticworkbench/internal/laneroute"
	"criticworkbench/internal/mimo"
	"criticworkbench/internal/outcomes"
	"criticworkbench/internal/packdispatch"
	"criticworkbench/internal/pagination"
	"criticworkbench/internal/panel"
	"criticworkbench/internal/progress"
	"criticworkbench/internal/provider"
	"criticworkbench/internal/relmap"
	"criticworkbench/internal/riskscore"
	"criticworkbench/internal/secrets"
	"criticworkbench/internal/settingsdoors"
	"criticworkbench/internal/store"
	"criticworkbench/internal/surveysvc"
	"criticworkbench/internal/traindata"
	"criticworkbench/internal/walk"
	"criticworkbench/internal/webapi"
)

// statusBlockedNoKey is the API status of a run that completed the
// pipeline but could not call the panel because no MiMo key is
// configured on the server.
const statusBlockedNoKey = "blocked_no_key"

// blockedNoKeyReason is the reason served with a blocked run. In v1
// the missing MiMo key is the only block the pipeline produces, and
// the reason is a constant of the block kind, so it is derived from
// the persisted blocked status itself and stays correct after any
// restart without a side record to keep in sync.
const blockedNoKeyReason = "no_key: MIMO_API_KEY is not configured on the server, so the panel cannot run"

// RunJSON is the wire shape of a run: exactly the store record, with
// the API status layered over the stored one (blocked runs read
// blocked_no_key), plus detail fields on the single-run read. The
// whole shape is snake_case (API contracts lane item 31, Critic 5,
// 2026-12-07): the store record carries snake_case tags, and so do
// the fields layered on here, so REST, MCP, and the critic tools all
// serve one shape. Clients that still read the old PascalCase keys
// are served by their own dual-case reads for one release; the
// removal is named in the lane record.
type RunJSON struct {
	store.Run
	Status        string `json:"status"`
	BlockedReason string `json:"blocked_reason,omitempty"`
	// PersistFailure is the run's standing failed save
	// (store.PersistFailure), present only while the run's
	// durable state is behind its in-memory state. It is
	// the operator reader for the record item 7 of the
	// data integrity lane added: the run detail read is
	// where a run's state is inspected, so the fact that
	// its last save fell behind rides the same read
	// instead of existing only as a diag line in the
	// moment (gate fix round 1, 2026-12-06).
	PersistFailure *store.PersistFailure `json:"persist_failure,omitempty"`
	Findings       []store.Finding       `json:"findings,omitempty"`
	Groups         []FindingGroupJSON    `json:"groups,omitempty"`
	InputTokens    int                   `json:"input_tokens,omitempty"`
	OutputTokens   int                   `json:"output_tokens,omitempty"`
	Diff           *store.RunDiff        `json:"diff,omitempty"`
	Outcomes       []outcomes.Record     `json:"outcomes,omitempty"`
}

// FindingGroupJSON is one grouped claim on the run detail wire:
// the unit the detail page renders. Findings that cite the same
// evidence under the same lens fold into one group (see
// panel.ConsensusSort), so the page shows each distinct claim
// once, with the number of critics who raised it, instead of one
// card per critic phrasing.
type FindingGroupJSON struct {
	Claim       string `json:"claim"`
	Category    string `json:"category"`
	Severity    string `json:"severity"`
	Confidence  int    `json:"confidence"`
	Critics     int    `json:"critics"`
	CriticIDs   []int  `json:"critic_ids"`
	Band        string `json:"band"`
	ChecklistID string `json:"checklist_id"`
	// EngineRuleID names the deterministic engine rule behind
	// this group, or is empty for critic findings.
	EngineRuleID string `json:"engine_rule_id,omitempty"`
	Evidence     string `json:"evidence"`
	RawEvidence  string `json:"raw_evidence,omitempty"`
	Location     string `json:"location"`
	Instances    int    `json:"instances"`
}

// buildFindingGroups groups a run's stored findings for the
// detail wire, through the same Assemble path the report export
// uses, so the page and the report always agree on the grouping.
func (e *Engine) buildFindingGroups(run store.Run, findings []store.Finding) []FindingGroupJSON {
	rep := export.Assemble(e.MetaForRun(run), exportFindings(findings), e.h().Rulebook())
	groups := make([]FindingGroupJSON, 0, len(rep.Groups))
	for _, g := range rep.Groups {
		location := g.File
		if g.Line > 0 {
			location = fmt.Sprintf("%s:%d", g.File, g.Line)
		}
		groups = append(groups, FindingGroupJSON{
			Claim: g.Title, Category: g.Category, Severity: g.Severity,
			Confidence: g.Confidence, Critics: g.Critics, CriticIDs: g.CriticIDs,
			Band: string(g.Band), ChecklistID: g.ChecklistID,
			EngineRuleID: g.EngineRuleID,
			Evidence:     panel.DisplayEvidence(g.Evidence), RawEvidence: strings.TrimSpace(g.Evidence), Location: location,
			Instances: g.Instances,
		})
	}
	return groups
}

func (e *Engine) ViewRun(run store.Run) RunJSON {
	v := RunJSON{Run: run, Status: run.Status}
	// Runs created before the source-recording fix carry an empty
	// Source while their title holds the address verbatim. Heal
	// those records at read time so their cards and detail pages
	// show what was inspected instead of "No source recorded".
	if strings.TrimSpace(v.Run.Source) == "" {
		v.Run.Source = SourceFromTitle(run.Title)
	}
	if v.Run.DurationSec <= 0 {
		v.Run.DurationSec = run.ElapsedSeconds(time.Now().UTC())
	}
	if run.Status == store.StatusBlocked {
		v.Status = statusBlockedNoKey
		v.BlockedReason = blockedNoKeyReason
	}
	if e.runs != nil {
		if f, ok := e.runs.PersistFailure(run.ID); ok {
			v.PersistFailure = &f
		}
	}
	return v
}

// panelConfigured reports whether the panel can really call MiMo:
// either the environment key is set, or an admin stored a key in the
// encrypted Settings store (PUT /api/settings/mimo). It is a package
// variable so tests can drive the no-key and fake panel paths
// without a network or a real key.
var PanelConfigured = func(cfg config.Config) bool {
	if strings.TrimSpace(cfg.MiMoAPIKey) != "" {
		return true
	}
	// Judge route switch (2026-11-14): a key on either MiMo
	// route position configures the panel too, since the
	// server route now resolves through the switch.
	if strings.TrimSpace(cfg.MiMoPayGoAPIKey) != "" || strings.TrimSpace(cfg.MiMoPlanAPIKey) != "" {
		return true
	}
	if settingsdoors.Store() != nil && settingsdoors.Store().Configured() {
		if set, err := settingsdoors.Store().IsSet(context.Background(), secrets.ScopeGlobal, secrets.KeyMiMoAPIKey); err == nil && set {
			return true
		}
	}
	return false
}

// TokenRecorder collects MiMo usage from one panel execution so the
// handler can write owner-scoped token logs after the panel joins.
type TokenRecorder struct {
	mu      sync.Mutex
	entries []store.TokenLog
}

func (t *TokenRecorder) add(owner, runID, model string, usage mimo.Usage) {
	if model == "" {
		model = "unknown"
	}
	t.mu.Lock()
	t.entries = append(t.entries, store.TokenLog{
		RunID: runID, Owner: owner, Model: model,
		InputTokens: usage.PromptTokens, OutputTokens: usage.CompletionTokens,
		CachedInputTokens: usage.CachedInputTokens(),
	})
	t.mu.Unlock()
}

func (t *TokenRecorder) all() []store.TokenLog {
	t.mu.Lock()
	defer t.mu.Unlock()
	return append([]store.TokenLog(nil), t.entries...)
}

// errRunTokenCap marks a panel call refused, or a run stopped,
// because the run crossed its per-run token cap
// (config.MaxRunTokens, CRITIC_MAX_RUN_TOKENS; David's
// decision, 2026-11-08). The cap is a run-level control: when
// it trips, runners refuse further calls and the run is marked
// failed with a plain reason naming the cap. Nothing is ever
// silently truncated to fit under it.
var errRunTokenCap = errors.New("run token cap reached")

// runTokenCapError is the typed cap error carrying the spend
// at trip time, so the run's plain failure reason can name the
// cap and the numbers without printing raw provider text.
type runTokenCapError struct {
	Used int64
	Cap  int64
}

func (e *runTokenCapError) Error() string {
	return fmt.Sprintf("run token cap reached: used %d of %d allowed tokens", e.Used, e.Cap)
}

// Is lets errors.Is match the errRunTokenCap sentinel.
func (e *runTokenCapError) Is(target error) bool { return target == errRunTokenCap }

// errFindingStoreLoss is the failure the done tail lands a
// single-mode store loss with (gate fix round 3,
// 2026-12-04): the critic finished, but its findings could
// not be stored, so the run cannot be completed from them.
// plainFailureReasonMode names it in the panel branch.
var errFindingStoreLoss = errors.New("the panel finished, but its findings could not be stored")

// runTokenBudget is one panel run's shared token allowance.
// Every runner built for the run charges the same budget, so
// the cap binds across sections and critics, not per call.
type runTokenBudget struct {
	mu   sync.Mutex
	cap  int64
	used int64
}

// charge adds one completed call's usage to the run total.
// The provider's total wins; when it is absent, prompt plus
// completion is the total.
func (b *runTokenBudget) charge(usage mimo.Usage) {
	if b == nil {
		return
	}
	total := usage.TotalTokens
	if total <= 0 {
		total = usage.PromptTokens + usage.CompletionTokens
	}
	if total < 0 {
		total = 0
	}
	b.mu.Lock()
	b.used += int64(total)
	b.mu.Unlock()
}

// exceeded reports whether the run has crossed its cap.
func (b *runTokenBudget) exceeded() bool {
	if b == nil {
		return false
	}
	b.mu.Lock()
	defer b.mu.Unlock()
	return b.used > b.cap
}

// err returns the typed cap error once the budget is crossed,
// and nil before. Runners consult it before every call, so a
// tripped cap stops further spend immediately.
func (b *runTokenBudget) err() error {
	if b == nil {
		return nil
	}
	b.mu.Lock()
	defer b.mu.Unlock()
	if b.used <= b.cap {
		return nil
	}
	return &runTokenCapError{Used: b.used, Cap: b.cap}
}

// e.panelRunBudgets maps a run ID to the token budget its panel
// execution is spending against. executeRunCriticsOpts
// registers the budget before dispatch and removes it after;
// buildPanelRunner looks it up by run ID. The registry is what
// lets the cap bind one run across every per-(section, pass)
// runner build: the runner is rebuilt for each unit, and every
// build must charge the same budget.

func (e *Engine) visionPartsForPass(runID, passName, userText string) ([]mimo.ContentPart, int) {
	if runID == "" || passName != "ux-visual" {
		return nil, 0
	}
	v, ok := e.panelRunShots.Load(runID)
	if !ok {
		return nil, 0
	}
	shots, _ := v.([]walk.Shot)
	if len(shots) == 0 {
		return nil, 0
	}
	parts := make([]mimo.ContentPart, 0, len(shots)+1)
	parts = append(parts, mimo.ContentPart{Type: "text", Text: userText})
	for _, s := range shots {
		if len(s.PNG) == 0 {
			continue
		}
		uri := "data:image/png;base64," + base64.StdEncoding.EncodeToString(s.PNG)
		parts = append(parts, mimo.ContentPart{
			Type:     "image_url",
			ImageURL: &mimo.ImageURLPart{URL: uri},
		})
	}
	if len(parts) <= 1 {
		return nil, 0
	}
	return parts, len(parts) - 1
}

func (e *Engine) languagesForRun(runID string) []string {
	v, ok := e.panelRunLanguages.Load(runID)
	if !ok {
		return nil
	}
	langs, _ := v.([]string)
	return langs
}

func (e *Engine) linkContextForRunSection(runID, secLabel string) string {
	if runID == "" || secLabel == "" {
		return ""
	}
	v, ok := e.panelRunRelMaps.Load(runID)
	if !ok {
		return ""
	}
	rm, _ := v.(*relmap.RelMap)
	if rm == nil {
		return ""
	}
	hdr := relmap.FileLinkHeader(rm, secLabel)
	if hdr == "" {
		return ""
	}
	return hdr + "\n"
}

// runCancelEntry is one execution's registered panel
// cancel, owned by the attempt that registered it (gate
// fix round 5, 2026-12-05): the registry used to hold a
// bare cancel per run, and every execution's deferred
// unregister deleted the key unconditionally, so a reaped
// (zombie) execution exiting after its successor had
// registered deleted the SUCCESSOR's cancel, and the
// watchdog could never early-cancel the successor attempt
// after that. Registration and unregistration now carry
// the attempt number: an execution unregisters only its
// own cancel, and cancelActiveRun still finds the current
// attempt's.
//
// Registration is attempt-owned too (gate fix round 6,
// 2026-12-05): it used to overwrite unconditionally, and
// registration happens only after the local-panel acquire,
// so a zombie delayed in the acquire could register AFTER
// its successor, clobber the successor's entry, and its
// own attempt-owned unregister then deleted the entry,
// leaving the live successor with no registered cancel at
// all. Registration now refuses, with the refusal named on
// the diag channel, when the standing entry already
// carries a HIGHER attempt: the standing entry is left
// untouched, and the refused execution (already superseded
// by definition) defers no unregister, so it cannot delete
// the entry on its way out either. Its own attempt guard
// stands it down at its next guarded write, as before.
type runCancelEntry struct {
	attempt int
	cancel  context.CancelFunc
}

// registerRunCancel registers one execution's panel cancel
// under its attempt and reports whether the registration
// stands. A registration refused for a higher standing
// attempt returns false; the nil-shaped calls (no run, no
// cancel) also return false, as they registered nothing.
func (e *Engine) registerRunCancel(runID string, attempt int, cancel context.CancelFunc) bool {
	if runID == "" || cancel == nil {
		return false
	}
	e.activeRunMu.Lock()
	defer e.activeRunMu.Unlock()
	if e.activeCancels == nil {
		e.activeCancels = map[string]runCancelEntry{}
	}
	if standing, ok := e.activeCancels[runID]; ok && standing.attempt > attempt {
		if e.log != nil {
			e.log.Refuse("runs", "run_cancel_registration_refused", "a superseded execution tried to register its panel cancel over its successor's; the standing registration is left untouched", "run_id", runID, "attempt", attempt, "standing_attempt", standing.attempt)
		}
		return false
	}
	e.activeCancels[runID] = runCancelEntry{attempt: attempt, cancel: cancel}
	return true
}

func (e *Engine) unregisterRunCancel(runID string, attempt int) {
	if runID == "" {
		return
	}
	e.activeRunMu.Lock()
	defer e.activeRunMu.Unlock()
	if entry, ok := e.activeCancels[runID]; ok && entry.attempt == attempt {
		delete(e.activeCancels, runID)
	}
}

func (e *Engine) cancelActiveRun(runID string) {
	if runID == "" {
		return
	}
	e.activeRunMu.Lock()
	entry, ok := e.activeCancels[runID]
	delete(e.activeCancels, runID)
	e.activeRunMu.Unlock()
	if ok && entry.cancel != nil {
		if e.log != nil {
			e.log.Info("runs", "run_active_cancelled", "cancelled in-flight panel context for reaped run", "run_id", runID)
		}
		entry.cancel()
	}
} // runID (string) -> *runTokenBudget

func (e *Engine) runBudgetFor(runID string) *runTokenBudget {
	if v, ok := e.panelRunBudgets.Load(runID); ok {
		return v.(*runTokenBudget)
	}
	return nil
}

// panelRunSettings is one run's resolved panel model
// settings (thinking switch, 2026-11-08): the MiMo model
// its critics call and the deep thinking mode they call it
// in. Resolved once at creation from the per-run choice and
// the server config, stamped on the run record, and carried
// to every per-(section, pass) runner build through this
// registry, the same carrier the per-run token budget uses:
// the runner is rebuilt for each unit, and every build must
// use the run's settings, never a neighbour's.
type panelRunSettings struct {
	model    string
	thinking string
	// route is the run's resolved provider route (provider
	// choice, 2026-11-09). The zero value is the server route,
	// which is what every settings registration before
	// provider choice produced.
	route runProvider
	// fallback is the account's opt-in to the capacity
	// fallback chain (TODO T-H.26 pattern 4), resolved
	// from the saved profile at registration.
	fallback bool
}

func (e *Engine) panelSettingsFor(runID string) (panelRunSettings, bool) {
	if v, ok := e.panelRunSettingsByRun.Load(runID); ok {
		return v.(panelRunSettings), true
	}
	return panelRunSettings{}, false
}

// resolvePanelSettings turns a per-run model and thinking
// choice into the settings a run is judged under. An empty
// model means the configured panel model; a named model
// must be one this server offers (the panel model or the
// grunt model), so a typo is refused at creation instead of
// failing every critic mid-panel. An empty thinking choice
// means the configured default; "on" and "off" are accepted
// alongside the wire words "enabled" and "disabled".

// resolvePanelSettingsFor is resolvePanelSettings with the
// account's provider profile in view (provider choice,
// 2026-11-09): a model equal to the profile's model passes even
// though it is not one of the server's two MiMo models, because
// the account's own provider defines its model names. Every
// other rule is the base resolver's.
func (e *Engine) resolvePanelSettingsFor(userID, model, thinking string) (panelRunSettings, error) {
	if userID != "" {
		if prof, saved := e.LoadProviderProfile(context.Background(), userID); saved && prof.Provider != provider.Server && prof.Model != "" && (model == "" || model == prof.Model) {
			out := panelRunSettings{model: prof.Model}
			switch strings.ToLower(strings.TrimSpace(thinking)) {
			case "":
				out.thinking = e.cfg.MiMoThinking
			case "enabled", "on":
				out.thinking = mimo.ThinkingEnabled
			case "disabled", "off":
				out.thinking = mimo.ThinkingDisabled
			default:
				return panelRunSettings{}, ErrRunThinking
			}
			return out, nil
		}
	}
	return e.resolvePanelSettings(model, thinking)
}

func (e *Engine) resolvePanelSettings(model, thinking string) (panelRunSettings, error) {
	out := panelRunSettings{model: e.cfg.MiMoModel, thinking: e.cfg.MiMoThinking}
	if m := strings.TrimSpace(model); m != "" {
		if m != e.cfg.MiMoModel && m != e.cfg.MiMoGruntModel {
			return panelRunSettings{}, ErrRunModel
		}
		out.model = m
	}
	switch strings.ToLower(strings.TrimSpace(thinking)) {
	case "":
	case "enabled", "on":
		out.thinking = mimo.ThinkingEnabled
	case "disabled", "off":
		out.thinking = mimo.ThinkingDisabled
	default:
		return panelRunSettings{}, ErrRunThinking
	}
	return out, nil
}

// buildPanelRunner builds the real MiMo-backed panel runner for
// one (section, pass) unit of a run: content is the pass's view
// of the section (pass.MaterialFor at the factory), the system
// prompt is the pass's rulebook slice (pass.SystemPrompt), and
// the lens order shown to the critic is filtered by the pass.
// The profile still frames the call (its line and header name
// what the material is); the pass narrows what this one call
// judges. It is a package variable so tests can substitute the
// same kind of fake runner the panel package tests use: a plain
// applyMiMoWireShapes sets the two request fields that are
// Xiaomi MiMo wire shapes (the thinking toggle and the JSON
// object response format) on a server-route panel client.
// They are sent only when the judge route switch sits on a
// real MiMo position (paygo or plan), or when no position
// was resolved and the client rides the legacy pair, which
// is also a MiMo endpoint. A local model server does not
// promise to accept them, and llama.cpp in particular
// ENFORCES the json_object response format as a reply
// grammar: a local judge asked for a JSON object answers
// the empty object {} where the panel contract wants the
// empty array [], and wraps real findings in an object the
// strict parser cannot read as an array (observed live
// 2026-11-18, when every local-route run failed parsing
// with "panel reply has no JSON findings array" while the
// identical requests without the field answered []). The
// account-profile branch of the runner below already guards
// the same field by route name; this helper is the server
// route's guard, keyed on the switch position.
func ApplyMiMoWireShapes(mc *mimo.Client, judgeRoutePosition judgeroute.Route, thinking string) {
	if judgeRoutePosition == judgeroute.Local {
		return
	}
	mc.ThinkingType = thinking
	mc.ResponseFormatType = mimo.ResponseFormatJSONObject
}

// localJudgeModelIsQwen reports whether a local judge model
// name belongs to the Qwen family, whose reasoning control
// is the chat template thinking switch rather than the
// reasoning_effort field (model study, 2026-11-18: the
// effort field moved nothing on Qwen, in either direction,
// while chat_template_kwargs enable_thinking false took its
// reasoning to exactly zero). The match is on the served
// model name, the same name the deploy env and the route
// read-back carry.
func localJudgeModelIsQwen(model string) bool {
	return strings.Contains(strings.ToLower(model), "qwen")
}

// applyLocalReasoning sets the reasoning controls on a
// local judge client (release 1.13.0): the mirror image of
// applyMiMoWireShapes. Where that helper keeps MiMo-only
// shapes OFF the local route, this one puts the local
// route's own reasoning shapes ON, and it is called only
// for the local judge position and the local fallback judge
// (which is a local call when it fires), never for a MiMo
// position. Harmony-family models (gpt-oss, Muse Glimmer)
// take the reasoning_effort tier from configuration
// (CRITIC_LOCAL_REASONING_EFFORT, default low: the study's
// cleanest, fastest setting for the seated judge). A
// Qwen-family model takes the chat template thinking switch
// instead (CRITIC_LOCAL_THINKING), because the effort field
// does not reach its reasoning at all.
func applyLocalReasoning(mc *mimo.Client, model string, cfg config.Config) {
	if localJudgeModelIsQwen(model) {
		switch cfg.LocalThinking {
		case "enabled":
			mc.ChatTemplateKwargs = map[string]any{"enable_thinking": true}
		case "disabled":
			mc.ChatTemplateKwargs = map[string]any{"enable_thinking": false}
		}
		return
	}
	if cfg.LocalReasoningEffort != "" {
		mc.ReasoningEffort = cfg.LocalReasoningEffort
	}
}

// servingState is one panel runner build's serving pair:
// the client its calls ride and whether that client is a
// local judge. A failover swaps the pair (always to the
// local fallback client, so a swap sets local), and the
// swap is one-way inside a build: the calls never return
// to the primary. The panel fans the seated critics out
// concurrently over one build's runner, so every access
// rides the mutex, and every call snapshots the pair at
// issue time: its speed measurement keys on the snapshot,
// the client that actually served it, never on the pair
// as it stands when the call returns (gate fix round 9,
// 2026-12-05).
type servingState struct {
	mu     sync.Mutex
	client mimo.API
	local  bool
	// routeName, endpoint, and model describe the route
	// the current client serves (Lane 6 item 3, Critic 9,
	// 2026-12-07): the per-call diagnostic names the route
	// that actually served each call, and a failover swap
	// changes the serving route, so the descriptor rides
	// the same mutex and swaps with the client.
	routeName string
	endpoint  string
	model     string
}

// snapshot reads the serving pair as it stands now: the
// client the next call rides and whether it is local.
func (s *servingState) snapshot() (mimo.API, bool) {
	s.mu.Lock()
	defer s.mu.Unlock()
	return s.client, s.local
}

// routeSnapshot reads the serving route's descriptor as it
// stands now: the route name, endpoint, and model the next
// call rides. It is read together with snapshot at issue
// time (inside doCall) so a call's diagnostic names the
// route that served THAT call, never a sibling's swap.
func (s *servingState) routeSnapshot() (name, endpoint, model string) {
	s.mu.Lock()
	defer s.mu.Unlock()
	return s.routeName, s.endpoint, s.model
}

// isLocal reports whether the client currently serving
// the build's calls is a local judge: the latch consult's
// question about the call it is about to spend.
func (s *servingState) isLocal() bool {
	_, local := s.snapshot()
	return local
}

// swap moves the build's calls to a new serving client:
// a failover's local fallback client (local is true at
// every swap site). The route descriptor swaps with the
// client (Lane 6 item 3): after a failover the serving
// route IS the local fallback, and the per-call diagnostic
// must say so.
func (s *servingState) swap(client mimo.API, local bool, routeName, endpoint, model string) {
	s.mu.Lock()
	defer s.mu.Unlock()
	s.client = client
	s.local = local
	s.routeName = routeName
	s.endpoint = endpoint
	s.model = model
}

// panel.Runner func returning canned findings.
// BuildPanelRunner is the panel runner construction seam.
var BuildPanelRunner = func(e *Engine, attempt int, owner, runID, content string, profile panel.Profile, pass panel.Pass) (panel.Runner, *TokenRecorder) {
	// The attempt that owns this runner (gate fix round
	// 1, 2026-12-05; execution-bound capture, gate fix
	// round 2, 2026-12-05): the attempt is a build
	// argument, threaded from the execution that creates
	// the factory this build rides, and captured in the
	// runner closure below. The speed guard's marks and
	// consults inside the runner therefore act under the
	// attempt whose execution built it, by construction.
	// The capture used to read a run-scoped registry at
	// build time; a successor's registration overwrote
	// the single slot, so a superseded execution building
	// runners late (the gap audit builds per round, on
	// fresh contexts a reap's cancel never reaches)
	// captured its SUCCESSOR's attempt and its thrash
	// measurement latched the successor's panel. No
	// registry read remains on any runner build path: a
	// build with no owning execution (gate runs, direct
	// test builds) passes attempt zero explicitly, and
	// its marks and clears own attempt zero the same way.
	// Key resolution: a stored Settings key wins over the
	// environment fallback (settings_api.go mimoKey), so an admin
	// pasting the key into Settings lights the panel with no
	// redeploy.
	key := e.cfg.MiMoAPIKey
	if stored, ok := e.h().MiMoKey(context.Background()); ok {
		key = stored
	}
	// Per-run model settings (thinking switch, 2026-11-08):
	// the run's resolved model and thinking mode, registered
	// by executeRunCriticsOpts from the run record. A build
	// with no registered settings (the ingest gate) rides
	// the server config, exactly as every panel call did
	// before per-run settings existed.
	settings, _ := e.panelSettingsFor(runID)
	model := e.cfg.MiMoModel
	if settings.model != "" {
		model = settings.model
	}
	thinking := e.cfg.MiMoThinking
	if settings.thinking != "" {
		thinking = settings.thinking
	}
	// Provider choice (2026-11-09): when the run's account
	// saved a provider profile, the critics call that provider
	// with the account's own key. The route was resolved once
	// at panel start and registered with the run's settings.
	// The profile's model wins over the run stamp (they are
	// the same value whenever the resolver stamped from the
	// profile; the route is the fresher read on a resume).
	// A build with no registered route (the ingest gate) rides
	// the server route below, exactly as before.
	var client mimo.API
	if settings.route.name != "" && settings.route.name != provider.Server {
		route := settings.route
		routeModel := model
		if route.model != "" {
			routeModel = route.model
		}
		// The server base URL is the fallback for a mimo
		// route only: every other provider resolves its own
		// endpoint from the catalog or its key, and pointing
		// one at the MiMo endpoint would send its key to the
		// wrong host.
		if route.endpoint == "" && route.name == provider.MiMo {
			route.endpoint = e.cfg.MiMoBaseURL
		}
		client = newProviderClient(route, routeModel, e.cfg.PanelCallTimeout(), e.log, guardLimitsFromConfig(e.cfg))
		temperature := e.cfg.MiMoTemperature
		// Reasoning resolver (TODO T-H.26 pattern 5): the
		// run's thinking choice is translated ONCE, here,
		// into the dialect the route's catalog entry speaks,
		// and each client below applies the field of the
		// resolved request its wire carries. Before the
		// resolver, the thinking value was a MiMo-shaped
		// string applied by route-name special cases, so an
		// effort-dialect provider never heard the choice at
		// all and a local model's reasoning budget could not
		// be set deliberately.
		entry, _ := provider.Lookup(route.name)
		reasoning := provider.ResolveReasoning(entry, thinking, e.cfg.ThinkingBudgetTokens)
		switch c := client.(type) {
		case *mimo.Client:
			// The thinking mode and the JSON object mode are
			// MiMo wire shapes. An OpenAI-shaped route on a
			// non-MiMo endpoint (OpenAI, a local server) does
			// not promise to accept them, so they are sent
			// only on the mimo route itself.
			if route.name == provider.MiMo {
				c.ResponseFormatType = mimo.ResponseFormatJSONObject
			}
			// Local reply budget (calibration fix pack,
			// 2026-11-11): the shared 8,192 output ceiling
			// cut full lens pass replies off mid-JSON on
			// the local judge, so a local route's panel
			// calls run under the configured local budget
			// instead. Other routes keep the client default.
			if route.name == provider.Local && e.cfg.LocalPanelReplyTokens > 0 {
				c.MaxTokens = e.cfg.LocalPanelReplyTokens
			}
			if reasoning.Toggle != "" {
				c.ThinkingType = reasoning.Toggle
			}
			if reasoning.Effort != "" {
				c.ReasoningEffort = reasoning.Effort
			}
			c.Temperature = &temperature
		case *anthropic.Client:
			c.Temperature = &temperature
			if reasoning.BudgetTokens > 0 {
				c.ThinkingBudget = reasoning.BudgetTokens
			}
			if reasoning.Disabled {
				c.ThinkingDisabled = true
			}
		case *google.Client:
			c.Temperature = &temperature
		case *bedrock.Client:
			c.Temperature = &temperature
		}
	} else {
		// Judge route switch (2026-11-14): a server route
		// resolved through the switch builds its client from
		// the position's endpoint, key, and (for the local
		// position) model, instead of the legacy pair. A
		// build with no resolved position (the ingest gate)
		// keeps the legacy pair exactly as before the switch
		// existed.
		endpoint := e.cfg.MiMoBaseURL
		routeKey := key
		routeModel := model
		if settings.route.judgeRoute != "" {
			endpoint = settings.route.endpoint
			routeKey = settings.route.apiKey
			if settings.route.model != "" {
				routeModel = settings.route.model
			}
		}
		mc := mimo.NewClient(endpoint, routeKey, routeModel)
		temperature := e.cfg.MiMoTemperature
		mc.Temperature = &temperature
		ApplyMiMoWireShapes(mc, settings.route.judgeRoute, thinking)
		// The local position's calls carry the local reply
		// budget, like a local provider profile's calls: the
		// shared ceiling cut full pass replies off mid-JSON
		// on the local judge (calibration fix pack,
		// 2026-11-11).
		if settings.route.judgeRoute == judgeroute.Local && e.cfg.LocalPanelReplyTokens > 0 {
			mc.MaxTokens = e.cfg.LocalPanelReplyTokens
		}
		// The local position's reasoning controls (release
		// 1.13.0): the effort tier for a harmony-family
		// judge, the template thinking switch for a Qwen,
		// from configuration. Local position only, exactly
		// like the reply budget above.
		if settings.route.judgeRoute == judgeroute.Local {
			applyLocalReasoning(mc, routeModel, e.cfg)
		}
		mc.HTTPClient = &http.Client{Timeout: e.cfg.PanelCallTimeout(), Transport: mimo.PanelTransport()}
		client = mc
	}
	// Model parameter lock (2026-11-08): panel calls run at
	// the configured temperature (default 0.1,
	// CRITIC_MIMO_TEMPERATURE), sent exactly on every call so
	// no panel call ever rides the provider's unrecorded
	// default, and in JSON object mode, the only structured
	// format Xiaomi's direct endpoint accepts. The findings
	// schema itself is enforced strictly on this side by
	// parsePanelFindings. Diversity between the five critics
	// comes from lens order and framing, never from sampling
	// noise. Non-panel clients keep the old wire shape.
	// The run's token budget, when one is registered (panel
	// runs register one; the ingest gate does not, and keeps
	// its own stricter verdict rule instead).
	budget := e.runBudgetFor(runID)
	// The per-request timeout here is the PANEL timeout, not
	// the fetch timeout. One critic call sends the whole
	// rulebook prompt to a reasoning model and a healthy
	// answer can take minutes; the run as a whole is already
	// bounded by the PanelTimeout context in executeRun. Until
	// 2026-11-01 this client carried RequestTimeout (120s) and
	// David's first live run died at exactly that wall
	// mid-answer: all five critics failed "status 200: read
	// response" at 120.08s because the HTTP client cut the
	// body while the model was still generating. The fetch
	// timeout still governs page fetches, which is what it
	// is for.
	recorder := &TokenRecorder{}
	// serving is this unit's serving state: the client
	// its calls ride and whether that client is a local
	// judge (gate fix round 8, 2026-12-05; snapshot
	// discipline, gate fix round 9, 2026-12-05). The
	// speed guard's consult and measurement key on the
	// client actually serving the call, not on the run's
	// stamped route: a MiMo-route run that failed over
	// is served locally from the swap on, and when the
	// guard keyed on the route alone its later calls ran
	// unmeasured, unlatched, and unrefused. The state
	// starts at the route's own answer and swaps wherever
	// a unit starts on, or swaps to, the local fallback
	// client (the capacity fallback chain, TODO T-H.26
	// pattern 4, or the quota failover below), so every
	// later call in the unit, the schema retry included,
	// rides the route that answered. Round 8 read a
	// shared flag at OBSERVATION time; the panel runs
	// the seated critics concurrently over this one
	// runner, so a sibling critic's swap could land
	// while this call was in flight and the call's
	// remote result was then measured as a local call,
	// latching the run under the local thrash class with
	// the remote model on the mark. Every call now
	// snapshots the pair at issue time (see servingState)
	// and its observation keys on the snapshot.
	// The serving route's descriptor (Lane 6 item 3): the
	// name, endpoint, and model the build's calls start on,
	// resolved with the same fallbacks the client build
	// above used, so the per-call diagnostic names the
	// route a call was issued against.
	servingRouteName := settings.route.name
	if servingRouteName == "" {
		servingRouteName = provider.Server
	}
	servingEndpoint := settings.route.endpoint
	if servingEndpoint == "" && (servingRouteName == provider.MiMo || servingRouteName == provider.Server) {
		servingEndpoint = e.cfg.MiMoBaseURL
	}
	servingModel := settings.route.model
	if servingModel == "" {
		servingModel = model
	}
	serving := &servingState{client: client, local: settings.route.name == provider.Local ||
		settings.route.judgeRoute == judgeroute.Local,
		routeName: servingRouteName, endpoint: servingEndpoint, model: servingModel}
	// Server-route quota failover (release 1.9.0): this
	// unit's run resolved through a MiMo position of the
	// judge route switch, and the failover knob is on. A
	// unit built after an earlier unit of the same run
	// already failed over starts on the fallback judge
	// directly: the run record's fallback stamp is the
	// durable sign, so the remaining units never spend
	// another call against the spent route.
	failoverArmed := e.cfg.FallbackEnabled &&
		(settings.route.judgeRoute == judgeroute.MiMoPayGo ||
			settings.route.judgeRoute == judgeroute.MiMoPlan)
	if failoverArmed {
		if rec, gerr := e.runs.GetRun(owner, runID); gerr == nil && rec.FallbackModel != "" {
			serving.swap(e.newFallbackJudgeClient(), true, provider.Local, e.cfg.FallbackLocalBaseURL, e.cfg.FallbackLocalModel)
		}
	}
	// The panel size in force for this run, resolved the
	// way runExecution.seats resolves it (the record's
	// stamped size over the server config): the system
	// prompt names it, so a critic is told the size of the
	// panel it is actually on. A hand-built engine with no
	// run store (direct test builds) resolves from the
	// config alone.
	seats := e.cfg.PanelSize
	if e.runs != nil {
		if rec, gerr := e.runs.GetRun(owner, runID); gerr == nil && rec.PanelSize > 0 {
			seats = rec.PanelSize
		}
	}
	runner := func(ctx context.Context, c panel.Critic) ([]panel.Finding, error) {
		order := make([]string, 0, len(c.LensOrder))
		for _, lens := range c.LensOrder {
			if pass.Admits(lens) {
				order = append(order, lens)
			}
		}
		sysPrompt := pass.SystemPromptSized(e.h().Rulebook(), seats)
		if e.cfg.CompactRulebook {
			sysPrompt = pass.CompactSystemPromptSized(e.h().Rulebook(), seats, e.languagesForRun(runID))
		}
		secLabel := ""
		if v, ok := e.panelSectionLabels.Load(runID); ok {
			secLabel, _ = v.(string)
		}
		linkCtx := e.linkContextForRunSection(runID, secLabel)
		if linkCtx != "" {
			e.log.Info("runs", "panel_file_link_injected", "injected per-file relation header into critic call", "owner", owner, "run_id", runID, "file", secLabel, "header_bytes", len(linkCtx))
		}
		head := profile.ProfileLine() + "\n" + profile.Header() + "\n\n"
		userContent := fmt.Sprintf("Framing: %s\nLens order: %s\n\n%s%s%s", c.Framing, strings.Join(order, ", "), head, linkCtx, panel.FrameMaterial(content, runID))
		userMsg := mimo.Message{Role: "user", Content: userContent}
		if e.cfg.VisionEnabled {
			if parts, nShots := e.visionPartsForPass(runID, pass.Name, userContent); nShots > 0 {
				userMsg.Parts = parts
				e.log.Info("panel", "panel_vision_attached", "attached live walk screenshots to ux-visual pass", "owner", owner, "run_id", runID, "pass", pass.Name, "shots", nShots)
			}
		}
		messages := []mimo.Message{
			{Role: "system", Content: sysPrompt},
			userMsg,
		}
		// Speed guard latch (reliability fix, 2026-12-05;
		// local_gpu_guard.go): an earlier call of this run
		// measured the local judge thrashing, so this call
		// is refused before any judge call is spent, and
		// the run stops on the guard's own failure class
		// instead of grinding through every remaining unit
		// at thrash speed. The consult keys on the client
		// currently serving the build's calls (gate fix
		// round 8, 2026-12-05): only a locally served call
		// can thrash this way, and a failover-served call
		// is locally served however remote the run's route
		// is. The consult is a helper because the
		// malformed-reply retry below spends a second call
		// inside this same invocation and must pass it too
		// (gate fix round 8): a first reply that measured
		// thrash and failed to parse used to buy one more
		// unguarded call.
		refuseIfThrashLatched := func() error {
			if !serving.isLocal() {
				return nil
			}
			if mark, latched := e.localJudgeThrashLatched(runID, attempt); latched {
				e.log.Refuse("runs", "local_judge_thrash_stop", "judge call not spent: the local judge speed guard stopped this run after an earlier call measured generation below the thrash floor", "owner", owner, "run_id", runID, "critic", c.ID, "model", mark.model, "tokens_per_sec", mark.tokPerSec)
				return errLocalJudgeThrash
			}
			return nil
		}
		if err := refuseIfThrashLatched(); err != nil {
			return nil, err
		}
		// observeServedCall is the speed measurement every
		// locally served call passes (gate fix round 8):
		// the primary call, both failover swaps' calls,
		// and the malformed-reply retry. servedLocal is the
		// call's OWN snapshot, taken when the call was
		// issued (gate fix round 9): whether THIS call was
		// served locally, never the build's flag as it
		// stands when the call returns. A remotely served
		// call is never measured: the guard judges the
		// local endpoint's health, and a remote timing
		// says nothing about it.
		observeServedCall := func(res *mimo.Result, callStart time.Time, servedLocal bool) {
			if !servedLocal || res == nil {
				return
			}
			reportedGen := 0.0
			if rate, ok := res.Timings.GenerationTokPerSec(); ok {
				reportedGen = rate
			}
			tokPerSec, thrash := observeLocalJudgeSpeed(e.log, owner, runID, res.Model, localJudgeCallMeasure{
				promptTokens:         res.Usage.PromptTokens,
				cachedTokens:         res.Usage.CachedInputTokens(),
				completionTokens:     res.Usage.CompletionTokens,
				elapsed:              time.Since(callStart),
				reportedGenTokPerSec: reportedGen,
			}, e.cfg.LocalJudgeThrashMinTokPerSec, e.cfg.LocalJudgeThrashMinTokens, e.cfg.LocalJudgePrefillFloor())
			if thrash {
				// The guard's verdict acts (reliability
				// fix, 2026-12-05): the run is latched,
				// and every later call of this run stops
				// at the consult above instead of spending
				// itself against a judge that cannot
				// finish it in budget.
				e.markLocalJudgeThrash(runID, attempt, res.Model, tokPerSec)
			}
		}
		// noteLocalStop records the per-attempt locality
		// evidence failure classification reads (gate fix
		// round 9, 2026-12-05; local_failure.go): a call
		// served by the local judge (its snapshot says so)
		// stopped with a local-unavailable shape, under
		// this build's attempt. Classification credits the
		// local failure class only to the attempt that
		// recorded it, never to the run at large: the
		// Fallback stamp is history, and a stop's class
		// follows the attempt that actually stopped. Gate
		// builds (attempt 0) record nothing: zero is the
		// unset value, and gate runs classify on their
		// route alone, as they did before the marker
		// existed.
		noteLocalStop := func(servedLocal bool, callErr error) {
			if servedLocal && callErr != nil && attempt > 0 && localJudgeUnavailable(callErr) {
				e.markLocalServedStop(runID, attempt)
			}
		}
		// doCall issues ONE judge call (Lane 6 item 3,
		// Critic 9, 2026-12-07): every Chat this runner
		// spends, the primary call, each transport retry,
		// both failover chains' calls, and the
		// malformed-reply retry, passes through here, so
		// every call leaves exactly one panel_critic_call
		// diag event (panel_call_log.go) naming the route
		// that served it, and a locally served call that
		// times out leaves a speed sample too: before this
		// lane the speed observer only ever saw successes
		// and a terminal error left no record at all. The
		// serving snapshot discipline is unchanged (gate
		// fix round 9): the client, the locality, and now
		// the route descriptor are read together at issue
		// time, and the returned start time is the call's
		// own, for the success observation at the call
		// sites.
		doCall := func(callCtx context.Context, msgs []mimo.Message) (res *mimo.Result, servedLocal bool, callStart time.Time, callErr error) {
			callClient, isLocal := serving.snapshot()
			routeName, routeEndpoint, routeModel := serving.routeSnapshot()
			callStart = time.Now()
			res, callErr = callClient.Chat(callCtx, msgs)
			elapsed := time.Since(callStart)
			e.logPanelCriticCall(owner, runID, c.ID, "panel", routeName, routeEndpoint, routeModel, callClient, res, callErr, elapsed)
			if isLocal && callErr != nil && mimo.IsTimeout(callErr) {
				observeLocalJudgeSpeed(e.log, owner, runID, routeModel, localJudgeCallMeasure{
					elapsed:  elapsed,
					timedOut: true,
				}, e.cfg.LocalJudgeThrashMinTokPerSec, e.cfg.LocalJudgeThrashMinTokens, e.cfg.LocalJudgePrefillFloor())
			}
			return res, isLocal, callStart, callErr
		}
		if berr := budget.err(); berr != nil {
			return nil, berr
		}
		res, callLocal, callStart, err := doCall(ctx, messages)
		// Transport retry (TODO T-H.17a): a transient failure
		// (the reply body cut mid-read, a reset, a timeout, a
		// 429, a 5xx) gets fresh attempts with backoff before
		// the critic counts as failed. Run 3 on 2026-11-08
		// lost its verdict to exactly one such cut on critic
		// 2, section 1. Permanent failures (auth, quota,
		// other 4xx) fail fast: replaying them burns money.
		for attempt := 1; err != nil && mimo.Retryable(err) && attempt <= transportRetries(); attempt++ {
			if berr := budget.err(); berr != nil {
				return nil, berr
			}
			e.log.Warn("runs", "panel_transport_retry", "critic call failed with a transient error; retrying", "owner", owner, "run_id", runID, "critic", c.ID, "attempt", attempt, "error", err.Error())
			select {
			case <-ctx.Done():
				return nil, ctx.Err()
			case <-time.After(transportBackoff(attempt)):
			}
			// Each retry re-snapshots inside doCall (gate
			// fix round 9): the serving pair may have
			// swapped while the earlier attempt was in
			// flight or backing off, and this retry's
			// observation keys on the client that serves
			// THIS attempt.
			res, callLocal, callStart, err = doCall(ctx, messages)
		}
		noteLocalStop(callLocal, err)
		if err == nil {
			observeServedCall(res, callStart, callLocal)
		}
		// Server-route quota failover (release 1.9.0):
		// the judge route switch sits on a MiMo position
		// and that provider reports out of credits (a 402,
		// or a 429 the classifier marks quota exhausted).
		// This call, and every later call in the run,
		// moves to the local fallback judge (the gpt-oss
		// service the local position judges on), and the
		// run record is stamped with the model that took
		// over so every surface can say what actually
		// judged. ONLY the out-of-credits shape fails
		// over: an auth failure, a bad request, or an
		// overload answer fails honestly on the MiMo
		// route, because switching judges would hide a
		// sick provider behind a healthy one. If the
		// fallback judge cannot answer either, the call
		// fails with a typed error naming both failures.
		if err != nil && failoverArmed && mimo.QuotaExhausted(err) {
			quotaErr := err
			e.log.Warn("runs", "route_failover", "the MiMo judge route ran out of credits; the call moves to the local fallback judge", "owner", owner, "run_id", runID, "critic", c.ID, "from_route", string(settings.route.judgeRoute), "to_model", e.cfg.FallbackLocalModel, "reason", "quota_exhausted", "outcome", "moved_to_local_fallback", "error", quotaErr.Error())
			if serr := e.stampRunFallback(owner, runID); serr != nil {
				e.log.Refuse("runs", "run_fallback_stamp_failed", "the fallback stamp was not stored on the run", "owner", owner, "run_id", runID, "error", serr.Error())
			}
			serving.swap(e.newFallbackJudgeClient(), true, provider.Local, e.cfg.FallbackLocalBaseURL, e.cfg.FallbackLocalModel)
			if berr := budget.err(); berr != nil {
				return nil, berr
			}
			res, callLocal, callStart, err = doCall(ctx, messages)
			noteLocalStop(callLocal, err)
			if err != nil {
				e.log.Warn("runs", "route_failover", "the local fallback judge could not answer either; the call fails naming both failures", "owner", owner, "run_id", runID, "critic", c.ID, "from_route", string(settings.route.judgeRoute), "to_model", e.cfg.FallbackLocalModel, "reason", "quota_exhausted", "outcome", "fallback_failed", "error", err.Error())
				return nil, &routeFailoverError{
					Position:    settings.route.judgeRoute,
					Model:       e.cfg.FallbackLocalModel,
					QuotaErr:    quotaErr,
					FallbackErr: err,
				}
			}
			// The fallback call is a locally served call
			// (gate fix round 8): it is measured like one,
			// so a thrashing fallback judge latches the run
			// instead of absorbing every remaining call
			// unmeasured.
			observeServedCall(res, callStart, callLocal)
		}
		// Capacity fallback (TODO T-H.26 pattern 4): the
		// account opted in, the chosen route died on a
		// capacity-class refusal (quota, 429, 503, 529),
		// and the route is not already the local one. This
		// call, and every later call in the unit, moves to
		// the local route, and the run record is stamped
		// so a verdict always says which model actually
		// judged. A non-capacity failure (auth, a bad
		// request) never falls back: the fallback route
		// would refuse it too.
		if err != nil && settings.fallback && settings.route.name != provider.Local && mimo.CapacityClass(err) {
			fbRoute := runProvider{name: provider.Local, endpoint: e.cfg.FallbackLocalBaseURL, model: e.cfg.FallbackLocalModel, shape: provider.ShapeOpenAI}
			fb := newProviderClient(fbRoute, e.cfg.FallbackLocalModel, e.cfg.PanelCallTimeout(), e.log, guardLimitsFromConfig(e.cfg))
			if mc, ok := fb.(*mimo.Client); ok {
				temperature := e.cfg.MiMoTemperature
				mc.Temperature = &temperature
				// The fallback route IS the local route, so
				// its calls carry the local reply budget too.
				if e.cfg.LocalPanelReplyTokens > 0 {
					mc.MaxTokens = e.cfg.LocalPanelReplyTokens
				}
			}
			e.log.Warn("runs", "provider_capacity_fallback", "the chosen route died on a capacity refusal; the call falls back to the local route", "owner", owner, "run_id", runID, "critic", c.ID, "error", err.Error())
			if _, serr := e.runs.SetRunFallbackRoute(owner, runID, provider.Local); serr != nil {
				e.log.Refuse("runs", "run_fallback_stamp_failed", "the fallback stamp was not stored on the run", "owner", owner, "run_id", runID, "error", serr.Error())
			}
			serving.swap(fb, true, provider.Local, e.cfg.FallbackLocalBaseURL, e.cfg.FallbackLocalModel)
			res, callLocal, callStart, err = doCall(ctx, messages)
			noteLocalStop(callLocal, err)
			if err == nil {
				observeServedCall(res, callStart, callLocal)
			}
		}
		if err != nil {
			return nil, err
		}
		recorder.add(owner, runID, res.Model, res.Usage)
		budget.charge(res.Usage)
		if res.FinishReason == "length" {
			e.log.Warn("runs", "panel_reply_truncated", "critic reply hit the output ceiling and was cut off", "owner", owner, "run_id", runID, "critic", c.ID, "output_tokens", res.Usage.CompletionTokens)
		}
		findings, coercions, perr := parsePanelFindingsCounted(res.Content)
		if perr == nil {
			if coercions > 0 {
				e.log.Warn("runs", "panel_severity_coerced", "critic answered severity as a bare number; the parser coerced it onto the severity bands", "owner", owner, "run_id", runID, "critic", c.ID, "coercions", coercions)
			}
			return findings, nil
		}
		// One retry on a malformed reply (TODO T-H.16e): a
		// reasoning model occasionally returns findings JSON
		// with a syntax slip, and before this retry that one
		// slip failed the whole critic and blocked the run's
		// verdict (David's site run, 2026-11-07: critic 5,
		// section 1). The retry is a fresh call whose messages
		// carry the exact validation error that rejected the
		// first reply (which finding, which field or rule), so
		// the model corrects the named defect instead of
		// guessing blind; its tokens are recorded like any
		// call. A second malformed reply fails the critic
		// honestly.
		e.log.Warn("runs", "panel_reply_retry", "critic reply was not valid findings JSON; retrying once", "owner", owner, "run_id", runID, "critic", c.ID, "error", perr.Error())
		if berr := budget.err(); berr != nil {
			return nil, berr
		}
		// The retry spends a second judge call inside this
		// invocation, so it passes the latch consult first
		// (gate fix round 8, 2026-12-05): when the first
		// reply both measured thrash and failed to parse,
		// the mark already stands, and the retry used to
		// fire unguarded. Its result is measured like the
		// first call's, through the same observe path.
		if err := refuseIfThrashLatched(); err != nil {
			return nil, err
		}
		retryMessages := make([]mimo.Message, 0, len(messages)+1)
		retryMessages = append(retryMessages, messages...)
		retryMessages = append(retryMessages, mimo.Message{Role: "user", Content: "Your previous reply was rejected: " + perr.Error() + ". Return only the corrected JSON array of findings."})
		// The retry snapshots like every call, inside
		// doCall (gate fix round 9): the serving pair may
		// have swapped since the first reply was issued,
		// and the retry's observation keys on its own
		// server.
		res, callLocal, callStart, err = doCall(ctx, retryMessages)
		noteLocalStop(callLocal, err)
		if err != nil {
			return nil, err
		}
		observeServedCall(res, callStart, callLocal)
		recorder.add(owner, runID, res.Model, res.Usage)
		budget.charge(res.Usage)
		findings, coercions, perr = parsePanelFindingsCounted(res.Content)
		if perr == nil && coercions > 0 {
			e.log.Warn("runs", "panel_severity_coerced", "critic answered severity as a bare number; the parser coerced it onto the severity bands", "owner", owner, "run_id", runID, "critic", c.ID, "coercions", coercions)
		}
		return findings, perr
	}
	return runner, recorder
}

// newFallbackJudgeClient builds the client for the local
// fallback judge (release 1.9.0): the endpoint and model the
// CRITIC_FALLBACK_* knobs name, which by default are the
// gpt-oss service the local judge route position uses. The
// wire is the plain local shape: no MiMo thinking toggle and
// no JSON object response format (a local llama.cpp server
// enforces that format as a grammar; see applyMiMoWireShapes),
// no key (the local route needs none), and the local reply
// budget, like every other local-route panel call.
func (e *Engine) newFallbackJudgeClient() *mimo.Client {
	mc := mimo.NewClient(e.cfg.FallbackLocalBaseURL, "", e.cfg.FallbackLocalModel)
	temperature := e.cfg.MiMoTemperature
	mc.Temperature = &temperature
	// The fallback judge is a local call when it fires, so
	// it carries the local reasoning controls too (release
	// 1.13.0): a failover that changed the judge's reasoning
	// behavior mid-run would judge the rest of the run under
	// different rules than the run started with.
	applyLocalReasoning(mc, e.cfg.FallbackLocalModel, e.cfg)
	if e.cfg.LocalPanelReplyTokens > 0 {
		mc.MaxTokens = e.cfg.LocalPanelReplyTokens
	}
	mc.HTTPClient = &http.Client{Timeout: e.cfg.PanelCallTimeout(), Transport: mimo.PanelTransport()}
	return mc
}

// stampRunFallback records the server-route quota failover
// on the run: the stamp names the fallback model that took
// over judging, so the record reads as judged by that model
// with the original judge route (Run.JudgeRoute) still
// beside it. It stamps through the quota failover's own
// store door (data integrity lane item 4, Critic 3,
// 2026-12-06): the capacity chain stamps its route through
// SetRunFallbackRoute, in its own field, so neither chain's
// stamp can overwrite the other's.
func (e *Engine) stampRunFallback(owner, runID string) error {
	_, err := e.runs.SetRunFallbackModel(owner, runID, e.cfg.FallbackLocalModel)
	return err
}

// routeFailoverError is the typed failure of a critic call
// whose MiMo judge route ran out of credits AND whose local
// fallback judge also failed (release 1.9.0). It carries
// both causes so the run's plain failure reason can name
// both failures instead of blaming one route for the other.
type routeFailoverError struct {
	Position    judgeroute.Route
	Model       string
	QuotaErr    error
	FallbackErr error
}

func (e *routeFailoverError) Error() string {
	return fmt.Sprintf("judge route %s ran out of credits (%v); the local fallback judge %s also failed (%v)",
		e.Position, e.QuotaErr, e.Model, e.FallbackErr)
}

// Unwrap exposes both causes: the quota classification
// still sees the provider refusal through the chain, and
// the plain-reason mapper checks for this type first so a
// two-failure stop is never reported as a quota stop alone.
func (e *routeFailoverError) Unwrap() []error {
	return []error{e.QuotaErr, e.FallbackErr}
}

// judgeRoutePlainName names a judge route switch position
// in the words a run's failure reason uses.
func judgeRoutePlainName(r judgeroute.Route) string {
	switch r {
	case judgeroute.MiMoPayGo:
		return "pay-as-you-go"
	case judgeroute.MiMoPlan:
		return "Token Plan"
	case judgeroute.Local:
		return "local"
	}
	return string(r)
}

// panelFindingWire is the on-the-wire shape of one finding in a
// model reply. It exists apart from panel.Finding for two
// reasons: the citation field is spelled checklist_id on the
// wire, which Go's case-insensitive field matching would not
// bind to ChecklistID, and a category stated on the wire must be
// ignored (the panel gate derives Category from Lens; see
// panel.NormalizeCategory), which a dedicated wire shape makes
// structural rather than a promise.
type panelFindingWire struct {
	Title string `json:"title"`
	// Severity tolerates the same numeric shape as the
	// checklist citation (2026-11-09), and a bare numeric
	// severity is then coerced onto the bands
	// before validation (coerceNumericSeverity, calibration
	// fix pack, 2026-11-11): small local models answer the
	// severity with a number on a 1 to 10 scale, and killing
	// the whole critic over a shape this parser can repair
	// without guessing at words lost whole panels. A number
	// outside 1 to 10, or any other non-band word, still
	// fails severity validation by name.
	Severity flexibleString `json:"severity"`
	Lens     string         `json:"lens"`
	// ChecklistID tolerates a numeric reply: small local
	// models answer the checklist citation with a bare
	// number (observed live on the local panel proof,
	// 2026-11-09), and the strict string binding rejected
	// the whole critic over a shape this decoder can
	// repair without guessing at meaning.
	ChecklistID flexibleString `json:"checklist_id"`
	Evidence    string         `json:"evidence"`
	Location    string         `json:"location"`
	Confidence  int            `json:"confidence"`
	// Scenario is required by the findings schema (TODO
	// T-H.26 pattern 1): the concrete trigger and wrong
	// outcome. A reply whose findings omit it fails strict
	// validation by name, like any other missing field.
	Scenario string `json:"scenario"`
}

// flexibleString decodes a JSON string or a JSON number into
// its text form. Anything else (object, array, bool) is a
// decode error, same as before.
type flexibleString string

func (f *flexibleString) UnmarshalJSON(data []byte) error {
	d := strings.TrimSpace(string(data))
	if d == "null" {
		*f = ""
		return nil
	}
	if strings.HasPrefix(d, `"`) {
		var s string
		if err := json.Unmarshal(data, &s); err != nil {
			return err
		}
		*f = flexibleString(s)
		return nil
	}
	var n json.Number
	dec := json.NewDecoder(strings.NewReader(d))
	dec.UseNumber()
	if err := dec.Decode(&n); err != nil {
		return fmt.Errorf("checklist_id must be a string or a number")
	}
	*f = flexibleString(n.String())
	return nil
}

// parsePanelFindings extracts a JSON findings array from a model
// reply. It accepts a bare array or an object with a findings key,
// and tolerates prose around the JSON by taking the outermost
// brackets. Since the model parameter lock (2026-11-08), every
// finding is then validated strictly against the findings schema
// in code (validatePanelFinding): panel calls run in JSON object
// mode because Xiaomi's endpoint refuses json_schema, so the
// schema lives here. A reply failing strict validation is an
// error for that critic, exactly like a malformed reply: the
// runner gives it the one fresh retry, then the critic fails
// honestly. Category and checklist MEMBERSHIP validation are
// still not done here: they are gate decisions, applied with
// drop counting by the panel gate to whatever this parser
// returns.
func ParsePanelFindings(content string) ([]panel.Finding, error) {
	findings, _, err := parsePanelFindingsCounted(content)
	return findings, err
}

// coerceNumericSeverity maps a bare numeric severity onto
// the severity bands (calibration fix pack, 2026-11-11), a
// deliberate behavior change: a critic that answers severity
// as a bare number no longer fails the whole critic over a
// shape the parser can repair. The number is read on the
// same 1 to 10 scale the findings schema already uses for
// confidence: 9 and 10 are critical, 7 and 8 high, 4 to 6
// medium, 1 to 3 low. Anything else (zero, over 10, a
// fraction, a word that is not a band) does not coerce, and
// strict validation then refuses it by name exactly as
// before.
func coerceNumericSeverity(raw string) (string, bool) {
	n, err := strconv.Atoi(strings.TrimSpace(raw))
	if err != nil {
		return "", false
	}
	switch {
	case n >= 9 && n <= 10:
		return "critical", true
	case n >= 7 && n <= 8:
		return "high", true
	case n >= 4 && n <= 6:
		return "medium", true
	case n >= 1 && n <= 3:
		return "low", true
	}
	return "", false
}

// parsePanelFindingsCounted is parsePanelFindings plus the
// number of bare numeric severities it coerced on the way,
// so the runner can name the repair on the diag channel
// instead of it passing silently.
func parsePanelFindingsCounted(content string) ([]panel.Finding, int, error) {
	findings, coercions, err := parsePanelFindingsStrict(content)
	if err == nil {
		return findings, coercions, nil
	}
	// Salvage (TODO T-H.26 pattern 10): small local models
	// wrap their findings in shapes the strict parser cannot
	// read (code fences, entity-encoded JSON, XML-style
	// finding tags, a bare single object, trailing commas).
	// The salvage step normalizes those wrappers into plain
	// findings JSON and the result goes through the SAME
	// strict validation: salvage repairs shape, never
	// meaning, and a salvaged reply that fails the schema
	// fails exactly like an unsalvaged one.
	salvaged, changed := SalvageFindingsJSON(content)
	if !changed {
		return nil, coercions, err
	}
	findings, more, serr := parsePanelFindingsStrict(salvaged)
	if serr != nil {
		return nil, coercions + more, fmt.Errorf("%v (a salvage pass normalized the reply wrappers and it still fails: %v)", err, serr)
	}
	return findings, coercions + more, nil
}

// parsePanelFindingsStrict is the original strict reader:
// see parsePanelFindings for the contract. It also reports
// how many bare numeric severities it coerced onto the
// bands before validation (coerceNumericSeverity).
func parsePanelFindingsStrict(content string) ([]panel.Finding, int, error) {
	trimmed := strings.TrimSpace(content)
	start := strings.Index(trimmed, "[")
	end := strings.LastIndex(trimmed, "]")
	if start < 0 || end <= start {
		return nil, 0, fmt.Errorf("panel reply has no JSON findings array")
	}
	var wire []panelFindingWire
	if err := json.Unmarshal([]byte(trimmed[start:end+1]), &wire); err != nil {
		return nil, 0, fmt.Errorf("panel reply is not valid findings JSON: %w", err)
	}
	findings := make([]panel.Finding, 0, len(wire))
	coercions := 0
	for i, wf := range wire {
		if coerced, ok := coerceNumericSeverity(string(wf.Severity)); ok {
			wf.Severity = flexibleString(coerced)
			coercions++
		}
		if err := validatePanelFinding(wf); err != nil {
			return nil, coercions, fmt.Errorf("panel reply finding %d fails the findings schema: %w", i+1, err)
		}
		findings = append(findings, panel.Finding{
			Title:       wf.Title,
			Severity:    panel.NormalizeSeverity(string(wf.Severity)),
			Lens:        wf.Lens,
			ChecklistID: string(wf.ChecklistID),
			Evidence:    wf.Evidence,
			Location:    wf.Location,
			Confidence:  wf.Confidence,
			Scenario:    wf.Scenario,
		})
	}
	return findings, coercions, nil
}

// validatePanelFinding checks one wire finding against the
// findings schema in code: title, severity, lens, evidence and
// location are required and non-empty; severity must be one of
// the four bands the report ranks; confidence must be 1 to 10;
// checklist_id is optional, but when present it must be shaped
// like an ID. Shape only: whether the ID names a real rulebook
// item under the right lens is the category gate's decision,
// with drop counting, downstream.
func validatePanelFinding(wf panelFindingWire) error {
	if strings.TrimSpace(wf.Title) == "" {
		return errors.New("missing title")
	}
	switch panel.NormalizeSeverity(string(wf.Severity)) {
	case "critical", "high", "medium", "low":
	default:
		return fmt.Errorf("severity %q is not one of critical, high, medium, low", string(wf.Severity))
	}
	if strings.TrimSpace(wf.Lens) == "" {
		return errors.New("missing lens")
	}
	if strings.TrimSpace(wf.Evidence) == "" {
		return errors.New("missing evidence")
	}
	if strings.TrimSpace(wf.Location) == "" {
		return errors.New("missing location")
	}
	if strings.TrimSpace(wf.Scenario) == "" {
		return errors.New("missing scenario: every finding must name the concrete input, state, or timing that triggers the problem and the wrong outcome")
	}
	if wf.Confidence < 1 || wf.Confidence > 10 {
		return fmt.Errorf("confidence %d is outside 1 to 10", wf.Confidence)
	}
	if wf.ChecklistID != "" && !validChecklistIDShape(string(wf.ChecklistID)) {
		return fmt.Errorf("checklist_id %q is malformed", wf.ChecklistID)
	}
	return nil
}

// validChecklistIDShape reports whether s is shaped like a
// rulebook item ID (UX-RUP-001): letters, digits, hyphens and
// underscores, starting with a letter or digit. It deliberately
// accepts any well-shaped ID; membership is the gate's call.
func validChecklistIDShape(s string) bool {
	if s == "" {
		return false
	}
	for i, r := range s {
		switch {
		case r >= 'a' && r <= 'z', r >= 'A' && r <= 'Z', r >= '0' && r <= '9':
		case (r == '-' || r == '_') && i > 0:
		default:
			return false
		}
	}
	return true
}

// scopedSourceLabel renders a repo source with its folder
// scope for run titles, so split runs over one repo stay
// distinguishable in lists, reports, and the results email.
// An unscoped repo keeps the plain source label it has always
// carried.
func scopedSourceLabel(source, scope string) string {
	if scope == "" {
		return source
	}
	return source + " (path: " + scope + ")"
}

func RunTitle(sourceType, source, scope string) string {
	switch sourceType {
	case "repo":
		return "Repo: " + scopedSourceLabel(source, scope)
	case "url":
		return "URL run: " + source
	default:
		first := strings.TrimSpace(strings.SplitN(source, "\n", 2)[0])
		if len(first) > 60 {
			first = first[:60]
		}
		if first == "" {
			return "Text run"
		}
		return "Text run: " + first
	}
}

// pairTitle names a linked pair run: face first, code second,
// whichever order the pair was submitted in. The scope labels
// the repo side, whichever position it sits in.
func PairTitle(sourceType, source, companionType, companionSource, scope string) string {
	var face, code string
	if sourceType == "repo" {
		face, code = companionSource, scopedSourceLabel(source, scope)
	} else {
		face, code = source, scopedSourceLabel(companionSource, scope)
	}
	return "Pair: " + face + " + " + code
}

// pairMaterial assembles the material for a pair run: the face
// and the code, each under a plain header naming what it is and
// where it came from, so the panel and the evidence gate work
// over one text whose parts are labeled. The argument order is
// face first, code second, whatever the submission order was.
// splitPairMaterial recovers the face and code parts from an
// assembled pair material (the pairMaterial shape), for the
// cross-check on a run whose material was supplied whole: a
// finish-panel resume carries the assembled text in, and the
// original fetch's parts are gone by then. A material
// without both labelled seams is not a pair material and
// answers false.
func splitPairMaterial(content string) (face, code string, ok bool) {
	faceStart := strings.Index(content, "===== THE FACE:")
	if faceStart < 0 {
		return "", "", false
	}
	rest := content[faceStart:]
	nl := strings.Index(rest, "\n")
	if nl < 0 {
		return "", "", false
	}
	body := rest[nl+1:]
	codeStart := strings.Index(body, "===== THE CODE:")
	if codeStart < 0 {
		return "", "", false
	}
	face = strings.TrimSpace(body[:codeStart])
	codePart := body[codeStart:]
	nl = strings.Index(codePart, "\n")
	if nl < 0 {
		return "", "", false
	}
	code = strings.TrimSpace(codePart[nl+1:])
	if face == "" || code == "" {
		return "", "", false
	}
	return face, code, true
}

func pairMaterial(faceSource, face, codeSource, code string) string {
	var b strings.Builder
	b.WriteString("===== THE FACE: the live website at " + faceSource + " =====\n")
	b.WriteString(face)
	b.WriteString("\n\n===== THE CODE: the repository at " + codeSource + " =====\n")
	b.WriteString(code)
	b.WriteString("\n")
	return b.String()
}

// sourceFromTitle recovers the inspected address from a run title
// built by runTitle, for records created before the run record
// carried its source. Only the url and repo title shapes encode
// an address; a text run's title holds pasted material, never a
// source, and yields "".
func SourceFromTitle(title string) string {
	for _, prefix := range []string{
		"URL run: ",
		"Repo bundle fetched as URL text (v1): ",
		"Repo bundle: ",
		"Repo: ",
	} {
		if rest, ok := strings.CutPrefix(title, prefix); ok {
			// A scoped run's title labels the repo side with
			// its folder; the address itself ends where the
			// label begins.
			if i := strings.Index(rest, " (path: "); i >= 0 {
				rest = rest[:i]
			}
			return strings.TrimSpace(rest)
		}
	}
	return ""
}

// handleCreateRun serves POST /api/runs.
func (e *Engine) HandleCreateRun(w http.ResponseWriter, r *http.Request) {
	user, err := e.h().AuthenticateUser(r)
	if err != nil {
		e.log.Refuse("runs", "auth_refused", "run create refused: not authenticated", "error", err.Error())
		webapi.WriteAPIError(w, http.StatusUnauthorized, "", "unauthorized")
		return
	}
	var body struct {
		SourceType      string `json:"source_type"`
		Source          string `json:"source"`
		Path            string `json:"path"`
		CompanionType   string `json:"companion_source_type"`
		CompanionSource string `json:"companion_source"`
		Model           string `json:"model"`
		Thinking        string `json:"thinking"`
		Depth           string `json:"depth"`
		Mode            string `json:"mode"`
		PRNumber        int    `json:"pr_number"`
		BaseRef         string `json:"base_ref"`
		HeadRef         string `json:"head_ref"`
	}
	limit := e.cfg.MaxUploadBytes
	if limit <= 0 {
		limit = 1 << 20
	}
	if err := json.NewDecoder(http.MaxBytesReader(w, r.Body, limit)).Decode(&body); err != nil {
		e.log.Refuse("runs", "run_bad_request", "run create refused: body is not valid JSON", "owner", string(user.Owner), "error", err.Error())
		webapi.WriteAPIError(w, http.StatusBadRequest, "", "bad request")
		return
	}
	// Idempotency (API contracts lane item 36, Critic 5,
	// 2026-12-07): a client may name this creation with an
	// Idempotency-Key header. A replay of a key that already
	// created a run inside the window returns that run instead
	// of creating a second one, answered before any limit or
	// validation check, because the operation already happened;
	// a key whose run has since been deleted falls through and
	// creates fresh. The key is recorded only on success, so a
	// refused creation never burns it.
	idemKey := strings.TrimSpace(r.Header.Get("Idempotency-Key"))
	if len(idemKey) > idempotency.MaxKeyLength {
		e.log.Refuse("runs", "run_bad_request", "run create refused: Idempotency-Key is too long", "owner", string(user.Owner), "length", len(idemKey))
		webapi.WriteAPIError(w, http.StatusBadRequest, "", "Idempotency-Key is too long")
		return
	}
	if idemKey != "" && e.h().Idem() != nil {
		if priorID, ok := e.h().Idem().Lookup("api", string(user.Owner), idemKey); ok {
			if prior, gerr := e.runs.GetRun(string(user.Owner), priorID); gerr == nil {
				e.log.Info("runs", "run_create_replayed", "run create replayed an earlier creation under the same Idempotency-Key", "owner", string(user.Owner), "run_id", prior.ID)
				w.Header().Set("X-Idempotent-Replay", "true")
				webapi.WriteJSON(w, http.StatusCreated, e.ViewRun(prior))
				return
			}
		}
	}
	// Website plan limit (websites.go): a URL or repo source whose
	// domain is new for a capped account already at its limit is
	// refused before any run record exists, and nothing is logged.
	sourceType := strings.ToLower(strings.TrimSpace(body.SourceType))
	// Normalise before anything keys off the source: a bare
	// domain (AlphaFlux.Net, alphaflux.net, with or without www,
	// with or without a scheme) becomes the canonical https
	// address here, so the website limit, the run record, and
	// the fetch all see the same address the person meant.
	// startRun applies the same normalisation for the MCP path.
	if sourceType == "url" || sourceType == "repo" {
		normalised, nerr := NormalizeWebSource(sourceType, body.Source)
		if nerr != nil {
			e.log.Refuse("runs", "run_bad_request", "run create refused: source is not a usable web address", "owner", string(user.Owner), "source_type", sourceType)
			webapi.WriteAPIError(w, http.StatusBadRequest, "", nerr.Error())
			return
		}
		body.Source = normalised
	}
	if sourceType == "url" || sourceType == "repo" {
		if _, refused := e.h().CheckWebsiteLimit(user, body.Source); refused {
			e.log.Refuse("runs", "website_limit_reached", "run create refused: account is at its website limit",
				"user_id", user.ID, "limit", e.h().UserWebsiteLimit(user))
			webapi.WriteAPIError(w, http.StatusForbidden, "", acctdoors.WebsiteLimitMessage)
			return
		}
	}
	companionType := strings.ToLower(strings.TrimSpace(body.CompanionType))
	if companionType == "url" || companionType == "repo" {
		if normalised, nerr := NormalizeWebSource(companionType, body.CompanionSource); nerr == nil {
			body.CompanionSource = normalised
		}
		if _, refused := e.h().CheckWebsiteLimit(user, body.CompanionSource); refused {
			e.log.Refuse("runs", "website_limit_reached", "run create refused: account is at its website limit",
				"user_id", user.ID, "limit", e.h().UserWebsiteLimit(user))
			webapi.WriteAPIError(w, http.StatusForbidden, "", acctdoors.WebsiteLimitMessage)
			return
		}
	}
	var run store.Run
	diffRequested := body.PRNumber != 0 || strings.TrimSpace(body.BaseRef) != "" || strings.TrimSpace(body.HeadRef) != ""
	switch {
	case diffRequested && (companionType != "" || strings.TrimSpace(body.CompanionSource) != ""):
		err = ErrRunDiffCompanion
	case diffRequested:
		run, err = e.StartRunDiffMode(string(user.Owner), body.SourceType, body.Source, user.ID, body.PRNumber, body.BaseRef, body.HeadRef, body.Model, body.Thinking, body.Mode)
	case companionType != "" || strings.TrimSpace(body.CompanionSource) != "":
		run, err = e.StartRunPairMode(string(user.Owner), body.SourceType, body.Source, companionType, body.CompanionSource, user.ID, body.Path, body.Model, body.Thinking, body.Mode)
	default:
		run, err = e.startRunDepth(string(user.Owner), body.SourceType, body.Source, user.ID, body.Path, body.Model, body.Thinking, body.Depth, body.Mode)
	}
	if err != nil {
		switch {
		case errors.Is(err, ErrRunSourceType), errors.Is(err, ErrRunSourceEmpty), errors.Is(err, ErrRunSourceInvalid), errors.Is(err, ErrRunCompanion), errors.Is(err, ErrRunSourcePath), errors.Is(err, ErrRunModel), errors.Is(err, ErrRunThinking), errors.Is(err, ErrRunDiffExclusive), errors.Is(err, ErrRunDiffRefs), errors.Is(err, ErrRunDiffRepo), errors.Is(err, ErrRunDiffCompanion), errors.Is(err, ErrRunDepth), errors.Is(err, ErrRunMode):
			webapi.WriteAPIError(w, http.StatusBadRequest, "", err.Error())
		case errors.Is(err, ErrRunQuotaExceeded):
			webapi.WriteAPIError(w, http.StatusTooManyRequests, "", err.Error())
		default:
			webapi.WriteAPIError(w, http.StatusInternalServerError, "", "run creation failed")
		}
		return
	}
	if idemKey != "" && e.h().Idem() != nil {
		e.h().Idem().Record("api", string(user.Owner), idemKey, run.ID)
	}
	e.h().LogActivity(user.ID, acctdoors.ActivityRunCreated, run.ID)
	if sourceType == "url" || sourceType == "repo" {
		e.h().TrackWebsiteUse(user, body.Source, false)
	}
	if companionType == "url" || companionType == "repo" {
		e.h().TrackWebsiteUse(user, body.CompanionSource, false)
	}
	webapi.WriteJSON(w, http.StatusCreated, e.ViewRun(run))
}

// Sentinel refusals from startRun. Their texts are the exact
// client-facing messages the REST handler has always sent, so the
// handler can write them verbatim and the MCP tool can surface
// them unchanged.
var (
	ErrRunSourceType    = errors.New("source_type must be url, repo, or text")
	ErrRunSourceEmpty   = errors.New("source is required")
	ErrRunSourceInvalid = errors.New("not a web address: type the site's name, like alphaflux.net")
	ErrRunQuotaExceeded = errors.New("run quota exceeded: this account is at its daily run limit")
	ErrRunCompanion     = errors.New("a linked pair needs a website and its repo: one url source and one repo source")
	ErrRunSourcePath    = errors.New("path must be a clean folder prefix inside the repo, like server or web/src: no leading slash, no backslash, no .. step, no empty step, no spaces at the edges of a step")
	ErrRunModel         = errors.New("model must be one of the models this server offers: the panel model or the grunt model from its config")
	ErrRunThinking      = errors.New("thinking must be on or off")
	ErrRunDiffExclusive = errors.New("a diff run names one change: give a pull request number or a base and head ref pair, not both")
	ErrRunDiffRefs      = errors.New("a diff run by refs needs both base_ref and head_ref")
	ErrRunDiffRepo      = errors.New("a diff run needs a repo source: a change lives in a repository")
	ErrRunDiffCompanion = errors.New("a diff run cannot carry a companion source: it reviews one change in one repo")
	ErrRunDepth         = errors.New("depth must be quick, standard, or full")
	ErrRunMode          = errors.New("mode must be panel or single")
)

// diffSpec names the one change a diff run judges (TODO
// T-H.22 wave 3): a pull request number, or a base and head
// ref pair. The zero value is an ordinary run.
type diffSpec struct {
	prNumber int
	baseRef  string
	headRef  string
}

func (d diffSpec) active() bool {
	return d.prNumber != 0 || d.baseRef != "" || d.headRef != ""
}

// validate checks the diff shape before any record exists:
// the two namings are mutually exclusive, a ref pair needs
// both halves, and a negative pull request number is not a
// pull request.
func (d diffSpec) validate() error {
	if d.prNumber < 0 {
		return ErrRunDiffRefs
	}
	if d.prNumber > 0 && (d.baseRef != "" || d.headRef != "") {
		return ErrRunDiffExclusive
	}
	if d.prNumber == 0 && (d.baseRef == "") != (d.headRef == "") {
		return ErrRunDiffRefs
	}
	return nil
}

// repoKeyForSource names a repo source as owner/repo for
// titles and repo-keyed records (learnings, surveys). A
// source that does not parse as a GitHub repo root passes
// through trimmed, so callers still get a stable label.
func RepoKeyForSource(source string) string {
	if owner, repo, _, ok := ParseGitHubRepoRef(source); ok {
		return owner + "/" + repo
	}
	return strings.TrimSpace(source)
}

// diffTitle names a diff run after the change it judges.
func diffTitle(source string, d diffSpec) string {
	key := RepoKeyForSource(source)
	if d.prNumber > 0 {
		return fmt.Sprintf("Diff: %s PR #%d", key, d.prNumber)
	}
	return fmt.Sprintf("Diff: %s %s..%s", key, d.baseRef, d.headRef)
}

// validateSourcePath checks a repo run's folder scope. The
// scope is a prefix the fetcher matches against repo paths, so
// it must be a clean relative prefix and nothing else: no
// leading slash, no backslash, no ".." step that could climb
// out of the tree, no empty step (a doubled or trailing slash),
// and no spaces at the edges of a step. An empty path is the
// unscoped run and is always valid. A valid path on a run with
// no repo side is ignored, the same treatment a ref gets on a
// non-repo source.
func ValidateSourcePath(path string) error {
	if path == "" {
		return nil
	}
	if strings.Contains(path, "\\") {
		return ErrRunSourcePath
	}
	for _, seg := range strings.Split(path, "/") {
		if seg == "" || seg == ".." || seg != strings.TrimSpace(seg) {
			return ErrRunSourcePath
		}
	}
	return nil
}

// normalizeWebSource turns what a person types for a url or repo
// run into the canonical address the pipeline fetches and the
// run record stores (David's order, 2026-11-01: "you should be
// able to type a website just with the name.com"). A bare domain
// gains https, scheme and host are lowercased, a typed http
// scheme is kept (the site may not serve https), a typed path
// and query are kept, default ports and any fragment or userinfo
// are dropped. A repo source in owner/name slug form expands to
// its GitHub address. The function is idempotent: startRun runs
// it after handleCreateRun already did, and the second pass
// changes nothing. Anything that does not resolve to an http or
// https address with a plausible host is ErrRunSourceInvalid.
func NormalizeWebSource(sourceType, source string) (string, error) {
	raw := strings.TrimSpace(source)
	if raw == "" {
		return "", ErrRunSourceEmpty
	}
	if sourceType == "repo" && !strings.Contains(raw, "://") {
		parts := strings.Split(raw, "/")
		if len(parts) == 2 && parts[0] != "" && parts[1] != "" && !strings.Contains(parts[0], ".") {
			raw = "github.com/" + raw
		}
	}
	if !strings.Contains(raw, "://") {
		raw = "https://" + raw
	}
	u, err := url.Parse(raw)
	if err != nil {
		return "", ErrRunSourceInvalid
	}
	scheme := strings.ToLower(u.Scheme)
	if scheme != "http" && scheme != "https" {
		return "", ErrRunSourceInvalid
	}
	host := strings.ToLower(u.Hostname())
	if host == "" || (!strings.Contains(host, ".") && host != "localhost") {
		return "", ErrRunSourceInvalid
	}
	u.Scheme = scheme
	u.User = nil
	u.Fragment = ""
	port := u.Port()
	switch {
	case port == "":
		u.Host = host
	case scheme == "https" && port == "443", scheme == "http" && port == "80":
		u.Host = host
	default:
		u.Host = host + ":" + port
	}
	return u.String(), nil
}

// startRun is the single run-creation path for the REST handler
// and the MCP start_panel_run tool: it normalises and validates
// the source, enforces the per-owner daily quota, creates the run
// record, and launches execution. All fetching, flattening, and
// panel work happens inside executeRun under the SSRF guard, so
// every entry point inherits the same guards.
// userID is the account that asked for the run: the REST handler
// passes the session's account and the MCP start seams pass the
// authenticated Principal's account (TODO T-H.25). It scopes the
// per-user GitHub token the fetch path may send and resolves the
// account's saved provider profile at creation and dispatch. It
// is empty only on paths that carry no account, the finish-panel
// resume among them.
func (e *Engine) StartRun(owner, sourceType, source, userID, sourcePath, model, thinking string) (store.Run, error) {
	return e.startRunInternal(owner, sourceType, source, userID, nil, "", "", sourcePath, model, thinking)
}

// StartRunCritics is startRun with an optional critic restriction
// (MCP front door, 2026-11-07): a non-empty critics list starts a
// restricted run judged by exactly those critics (critic_run_
// single passes one id). The record carries exactly the chosen
// critics from its first moment, so status and verdict tooling
// reads its shape from the record, and a restricted run can never
// be mistaken for a full panel downstream.
func (e *Engine) StartRunCritics(owner, sourceType, source, userID string, critics []int) (store.Run, error) {
	return e.startRunInternal(owner, sourceType, source, userID, critics, "", "", "", "", "")
}

// startRunPair starts a linked pair run (TODO T-H.16): a
// website and the repo behind it, judged together. Validation
// of the pairing lives in startRunInternal, shared with the
// single-source path.
func (e *Engine) startRunPair(owner, sourceType, source, companionType, companionSource, userID, sourcePath, model, thinking string) (store.Run, error) {
	return e.startRunInternal(owner, sourceType, source, userID, nil, companionType, companionSource, sourcePath, model, thinking)
}

// StartRunDiff starts a diff run (TODO T-H.22 wave 3): a
// repo run that judges one change, a pull request or a base
// and head ref pair, instead of the whole repo. Validation
// of the diff shape lives in startRunInternal, shared with
// every other creation path.
func (e *Engine) StartRunDiff(owner, sourceType, source, userID string, prNumber int, baseRef, headRef, model, thinking string) (store.Run, error) {
	return e.startRunInternalDiff(owner, sourceType, source, userID, nil, "", "", "", model, thinking, diffSpec{prNumber: prNumber, baseRef: strings.TrimSpace(baseRef), headRef: strings.TrimSpace(headRef)}, "", "")
}

func (e *Engine) startRunInternal(owner, sourceType, source, userID string, critics []int, companionType, companionSource, sourcePath, model, thinking string) (store.Run, error) {
	return e.startRunInternalDiff(owner, sourceType, source, userID, critics, companionType, companionSource, sourcePath, model, thinking, diffSpec{}, "", "")
}

// startRunDepth starts an ordinary run at a chosen depth
// tier (TODO T-H.26 pattern 8). The REST create path uses
// it; the MCP seam and the queue keep the full default.
func (e *Engine) startRunDepth(owner, sourceType, source, userID, sourcePath, model, thinking, depthRaw, mode string) (store.Run, error) {
	return e.startRunInternalDiff(owner, sourceType, source, userID, nil, "", "", sourcePath, model, thinking, diffSpec{}, depthRaw, mode)
}

// StartRunMode starts a run in a chosen critic mode
// (single-critic mode, release 1.8.0): the MCP critic_run_
// panel door's plain path. Mode validation and the critic
// restriction live in startRunInternalDiff, shared with
// every other creation path.
func (e *Engine) StartRunMode(owner, sourceType, source, userID, sourcePath, model, thinking, mode string) (store.Run, error) {
	return e.startRunInternalDiff(owner, sourceType, source, userID, nil, "", "", sourcePath, model, thinking, diffSpec{}, "", mode)
}

// StartRunPairMode is startRunPair with a critic mode
// (single-critic mode, release 1.8.0), for the doors that
// accept one.
func (e *Engine) StartRunPairMode(owner, sourceType, source, companionType, companionSource, userID, sourcePath, model, thinking, mode string) (store.Run, error) {
	return e.startRunInternalDiff(owner, sourceType, source, userID, nil, companionType, companionSource, sourcePath, model, thinking, diffSpec{}, "", mode)
}

// StartRunDiffMode is StartRunDiff with a critic mode
// (single-critic mode, release 1.8.0), for the doors that
// accept one.
func (e *Engine) StartRunDiffMode(owner, sourceType, source, userID string, prNumber int, baseRef, headRef, model, thinking, mode string) (store.Run, error) {
	return e.startRunInternalDiff(owner, sourceType, source, userID, nil, "", "", "", model, thinking, diffSpec{prNumber: prNumber, baseRef: strings.TrimSpace(baseRef), headRef: strings.TrimSpace(headRef)}, "", mode)
}

func (e *Engine) startRunInternalDiff(owner, sourceType, source, userID string, critics []int, companionType, companionSource, sourcePath, model, thinking string, diff diffSpec, depthRaw, mode string) (store.Run, error) {
	depthTier, depthOK := depth.Parse(depthRaw)
	if !depthOK {
		e.log.Refuse("runs", "run_bad_request", "run create refused: unknown depth tier", "owner", owner, "depth", depthRaw)
		return store.Run{}, ErrRunDepth
	}
	// Critic mode (single-critic mode, release 1.8.0): a
	// property of the run, never of server config. The empty
	// value and "panel" are the ordinary five-critic panel;
	// "single" seats critic 1 alone and stamps the record, so
	// no downstream surface can mistake the run for a panel.
	// Any other value is refused before a record exists.
	mode = strings.ToLower(strings.TrimSpace(mode))
	switch mode {
	case "", store.RunModePanel:
		mode = store.RunModePanel
	case store.RunModeSingle:
		critics = []int{1}
	default:
		e.log.Refuse("runs", "run_bad_request", "run create refused: unknown critic mode", "owner", owner, "mode", mode)
		return store.Run{}, ErrRunMode
	}
	sourceType = strings.ToLower(strings.TrimSpace(sourceType))
	source = strings.TrimSpace(source)
	switch sourceType {
	case "url", "repo", "text":
	default:
		e.log.Refuse("runs", "run_bad_request", "run create refused: unknown source_type", "owner", owner, "source_type", sourceType)
		return store.Run{}, ErrRunSourceType
	}
	if source == "" {
		e.log.Refuse("runs", "run_bad_request", "run create refused: empty source", "owner", owner)
		return store.Run{}, ErrRunSourceEmpty
	}
	// The same normalisation handleCreateRun applied (idempotent
	// there, authoritative here for the MCP path): the run record
	// and the fetch both work from the canonical address.
	if sourceType == "url" || sourceType == "repo" {
		normalised, nerr := NormalizeWebSource(sourceType, source)
		if nerr != nil {
			e.log.Refuse("runs", "run_bad_request", "run create refused: source is not a usable web address", "owner", owner, "source_type", sourceType)
			return store.Run{}, nerr
		}
		source = normalised
	}
	companionType = strings.ToLower(strings.TrimSpace(companionType))
	companionSource = strings.TrimSpace(companionSource)
	if companionType != "" || companionSource != "" {
		// A pair is exactly a website and its repo (TODO
		// T-H.16): the primary must be one of them and the
		// companion the other. Anything else is refused in
		// plain words before any record exists.
		if sourceType != "url" && sourceType != "repo" {
			e.log.Refuse("runs", "run_bad_request", "run create refused: only a website or repo run can carry a companion", "owner", owner, "source_type", sourceType)
			return store.Run{}, ErrRunCompanion
		}
		if companionSource == "" || (companionType != "url" && companionType != "repo") || companionType == sourceType {
			e.log.Refuse("runs", "run_bad_request", "run create refused: a pair needs the other kind, a website with its repo", "owner", owner, "companion_type", companionType)
			return store.Run{}, ErrRunCompanion
		}
		normalised, nerr := NormalizeWebSource(companionType, companionSource)
		if nerr != nil {
			e.log.Refuse("runs", "run_bad_request", "run create refused: companion is not a usable web address", "owner", owner, "companion_type", companionType)
			return store.Run{}, nerr
		}
		companionSource = normalised
	}
	// Diff shape (TODO T-H.22 wave 3): a diff run is a repo
	// run over one change. The naming must be well formed,
	// the source must be the repo the change lives in, and
	// a companion cannot ride along: a pair judges two
	// sources whole, a diff judges one change.
	if diff.active() {
		if err := diff.validate(); err != nil {
			e.log.Refuse("runs", "run_bad_request", "run create refused: bad diff shape", "owner", owner, "error", err.Error())
			return store.Run{}, err
		}
		if sourceType != "repo" {
			e.log.Refuse("runs", "run_bad_request", "run create refused: a diff run needs a repo source", "owner", owner, "source_type", sourceType)
			return store.Run{}, ErrRunDiffRepo
		}
		if companionType != "" || companionSource != "" {
			e.log.Refuse("runs", "run_bad_request", "run create refused: a diff run cannot carry a companion", "owner", owner)
			return store.Run{}, ErrRunDiffCompanion
		}
	}
	// The folder scope is validated whenever it is supplied,
	// before any record exists and before any fetch: a bad
	// shape is a create-time refusal in plain words. A valid
	// scope is then recorded only when the run has a repo
	// side for it to scope; on a url or text run it is
	// ignored, the same treatment a ref gets there.
	if err := ValidateSourcePath(sourcePath); err != nil {
		e.log.Refuse("runs", "run_bad_request", "run create refused: path is not a clean folder prefix", "owner", owner, "path", sourcePath)
		return store.Run{}, err
	}
	storedPath := ""
	if sourceType == "repo" || companionType == "repo" {
		storedPath = sourcePath
	}
	// Per-owner creation quota (finding 8): refuse before any
	// record exists when the owner is at the daily cap.
	// Preflight (TODO T-H.17e): a repo the owner's GitHub
	// App installation does not cover is refused here,
	// before the record exists; the fetch would refuse it
	// seconds later anyway, after a walk and a queue.
	if err := e.PreflightRun(owner, sourceType, source, companionType, companionSource); err != nil {
		return store.Run{}, err
	}
	if count, limit, exceeded := e.checkRunQuota(owner, time.Now().UTC()); exceeded {
		e.log.Refuse("runs", "run_quota_exceeded", "run create refused: owner is at the daily run quota", "owner", owner, "limit", limit, "window_hours", 24, "count", count)
		return store.Run{}, ErrRunQuotaExceeded
	}
	// The record carries its source from birth: url and repo
	// runs store the normalised address, so the run card and
	// detail always show exactly what was inspected. A text
	// run stores no source: the pasted text is the material,
	// and its title already carries the first line.
	storedSource := ""
	if sourceType == "url" || sourceType == "repo" {
		storedSource = source
	}
	// Per-run model settings (thinking switch, 2026-11-08):
	// resolved and refused here, before any record exists,
	// then stamped on the record at creation so the record
	// always shows which model and which thinking mode the
	// run is judged under.
	settings, serr := e.resolvePanelSettingsFor(userID, model, thinking)
	if serr != nil {
		e.log.Refuse("runs", "run_bad_request", "run create refused: bad panel model setting", "owner", owner, "error", serr.Error())
		return store.Run{}, serr
	}
	// Creation stamps (data integrity lane item 1, Critic 3,
	// 2026-12-06): the record names its provider, judge route,
	// and resolved model from birth, not from panel start, so a
	// record read at any moment names the judge that will
	// actually judge it. See creationStamps.
	provName, provRoute, provModel := e.creationStamps(context.Background(), userID, settings.model)
	var run store.Run
	var err error
	for attempt := 0; attempt < 3; attempt++ {
		title := RunTitle(sourceType, source, storedPath)
		if companionType != "" {
			title = PairTitle(sourceType, source, companionType, companionSource, storedPath)
		}
		if diff.active() {
			title = diffTitle(source, diff)
		}
		// Panel size stamp (Wave 2 Lane H, 2026-12-09): a panel
		// run records the size its panel seats, read from the
		// operator setting in force at creation, so every later
		// denominator uses the size the run ran with. Single
		// mode seats critic 1 alone and stamps nothing.
		panelStamp := 0
		if mode == store.RunModePanel {
			panelStamp = e.cfg.PanelSize
		}
		run, err = e.runs.CreateRun(store.Run{
			ID: idgen.NewPrefixedID("run"), Owner: owner,
			Title: title, Status: store.StatusQueued,
			SourceType: sourceType, Source: storedSource, SourcePath: storedPath,
			CompanionType: companionType, CompanionSource: companionSource,
			Model: provModel, Provider: provName, JudgeRoute: provRoute,
			Thinking: settings.thinking, Depth: string(depthTier),
			Mode:      mode,
			PanelSize: panelStamp,
			DiffPR:    diff.prNumber, DiffBase: diff.baseRef, DiffHead: diff.headRef,
			Stages: SeedStages(sourceType, companionType),
		})
		if err == nil {
			break
		}
	}
	if err != nil {
		e.log.Refuse("runs", "run_create_failed", "run record was not created", "owner", owner, "error", err.Error())
		return store.Run{}, err
	}
	// The run's critics are on the record from the run's first
	// moment, all waiting, so the progress the views render maps
	// to recorded state for the run's whole life, never to a
	// view-side guess. A full run seats the configured panel
	// size (five or more, Wave 2 Lane H); a restricted run
	// seats exactly the critics it was started with.
	seatIDs := critics
	if len(seatIDs) == 0 {
		seatIDs = make([]int, 0, e.cfg.PanelSize)
		for id := 1; id <= e.cfg.PanelSize; id++ {
			seatIDs = append(seatIDs, id)
		}
	}
	if mode == store.RunModePanel && e.hub != nil {
		// The progress hub divides this run's percent by its
		// own panel size from its first event on.
		e.hub.SetPanelSize(run.ID, e.cfg.PanelSize)
	}
	waiting := make([]store.CriticState, 0, len(seatIDs))
	for _, id := range seatIDs {
		waiting = append(waiting, store.CriticState{ID: id, Status: store.CriticWaiting})
	}
	if _, err := e.runs.UpdateRunCritics(owner, run.ID, waiting, 0); err != nil {
		e.log.Refuse("runs", "run_progress_failed", "initial critic state was not stored", "owner", owner, "run_id", run.ID, "error", err.Error())
	} else {
		run.Critics = waiting
	}
	if diff.active() {
		// A diff run is single-source by construction; its
		// cross-check stage is seeded skipped with the diff
		// reason, replacing the generic single-source line.
		if _, serr := e.runs.SetRunStage(owner, run.ID, store.StageState{ID: store.StageCrosscheck, Status: store.StageSkipped, Detail: "diff run"}); serr != nil {
			e.log.Refuse("runs", "run_stage_failed", "diff run cross-check seed was not stored", "owner", owner, "run_id", run.ID, "error", serr.Error())
		} else if fresh, gerr := e.runs.GetRun(owner, run.ID); gerr == nil {
			run = fresh
		}
	}
	e.log.Info("runs", "run_created", "run created", "owner", owner, "run_id", run.ID, "source_type", sourceType, "critics", len(seatIDs))
	// The launch registry (release 1.10.0, run_retry.go)
	// remembers the exact launch arguments, so a failed
	// attempt can be relaunched from the start with the
	// same material (a text run's pasted text lives here,
	// never on the run record).
	e.rememberLaunch(run.ID, runLaunch{sourceType: sourceType, source: source, userID: userID, critics: critics})
	go e.executeRunCritics(owner, run.ID, sourceType, source, userID, critics)
	return run, nil
}

// handleListRuns serves GET /api/runs: the caller's runs only.
func (e *Engine) HandleListRuns(w http.ResponseWriter, r *http.Request) {
	user, err := e.h().AuthenticateUser(r)
	if err != nil {
		e.log.Refuse("runs", "auth_refused", "run list refused: not authenticated", "error", err.Error())
		webapi.WriteAPIError(w, http.StatusUnauthorized, "", "unauthorized")
		return
	}
	page, ok := pagination.ParseListPage(e.log, w, r)
	if !ok {
		return
	}
	runs := e.runs.ListRuns(string(user.Owner))
	runs, next, err := pagination.ApplyListPage(runs, func(run store.Run) string { return run.ID }, page)
	if err != nil {
		e.log.Refuse("runs", "list_bad_cursor", "run list refused: cursor names no run of the caller", "owner", string(user.Owner))
		webapi.WriteAPIError(w, http.StatusBadRequest, "", "cursor does not name one of your runs")
		return
	}
	views := make([]RunJSON, 0, len(runs))
	for _, run := range runs {
		views = append(views, e.ViewRun(run))
	}
	webapi.WriteJSON(w, http.StatusOK, map[string]any{"runs": views, "next_cursor": next})
}

// LookupRun authenticates and resolves one owner-scoped run, writing
// the refusal response itself. ok is false when it already answered.
func (e *Engine) LookupRun(w http.ResponseWriter, r *http.Request) (store.Run, string, bool) {
	user, err := e.h().AuthenticateUser(r)
	if err != nil {
		e.log.Refuse("runs", "auth_refused", "run read refused: not authenticated", "error", err.Error())
		webapi.WriteAPIError(w, http.StatusUnauthorized, "", "unauthorized")
		return store.Run{}, "", false
	}
	owner := string(user.Owner)
	run, err := e.runs.GetRun(owner, r.PathValue("id"))
	if err != nil {
		e.log.Refuse("runs", "run_not_found", "run read refused: not found in caller scope", "owner", owner, "run_id", r.PathValue("id"))
		webapi.WriteAPIError(w, http.StatusNotFound, "", "run not found")
		return store.Run{}, "", false
	}
	return run, owner, true
}

// handleGetRun serves GET /api/runs/{id}: one run with its findings
// and token totals.
func (e *Engine) HandleGetRun(w http.ResponseWriter, r *http.Request) {
	run, owner, ok := e.LookupRun(w, r)
	if !ok {
		return
	}
	view := e.ViewRun(run)
	view.Findings = e.runs.ListFindings(owner, run.ID)
	if view.Findings == nil {
		view.Findings = []store.Finding{}
	}
	view.Groups = e.buildFindingGroups(run, view.Findings)
	view.InputTokens, view.OutputTokens = e.runs.TokenTotals(owner, run.ID)
	if run.Status == store.StatusDone {
		if prev, ok := e.runs.PreviousCompletedRun(owner, run); ok {
			prevFindings := e.runs.ListFindings(owner, prev.ID)
			view.Diff = store.ComputeRunDiff(prev.ID, prevFindings, view.Findings)
			e.log.Info("runs", "run_diff_computed", "computed run-over-run regression diff",
				"owner", owner, "run_id", run.ID, "previous_run_id", prev.ID,
				"new", view.Diff.NewCount, "fixed", view.Diff.FixedCount, "open", view.Diff.OpenCount)
		}
	}
	if e.h().Outcomes() != nil {
		view.Outcomes = e.h().Outcomes().ListForRun(owner, run.ID)
	}
	webapi.WriteJSON(w, http.StatusOK, view)
}

// handleRunExport serves GET /api/runs/{id}/export?format=txt|md|pdf.
func (e *Engine) HandleRunExport(w http.ResponseWriter, r *http.Request) {
	run, owner, ok := e.LookupRun(w, r)
	if !ok {
		return
	}
	format := strings.ToLower(strings.TrimSpace(r.URL.Query().Get("format")))
	if format == "" {
		format = export.FormatTXT
	}
	findings := e.runs.ListFindings(owner, run.ID)
	out := exportFindings(findings)
	meta := e.MetaForRun(run)
	// A completed live walk earns its report section (PLAN S13,
	// TODO T-E.4). A walk record that cannot be read costs the
	// section, never the export: the findings are the contract.
	if facts, found, werr := e.h().WalkFactsForExport(r.Context(), owner, run.ID); werr != nil {
		e.log.Error("runs", "export_walk_unavailable", "walk record could not be read; export proceeds without the live walk section", "owner", owner, "run_id", run.ID, "error", werr.Error())
	} else if found {
		meta.Walk = &facts
	}
	rep := export.Assemble(meta, out, e.h().Rulebook())
	data, err := export.Export(rep, format)
	if err != nil {
		e.log.Refuse("runs", "export_refused", "run export refused: unsupported format", "owner", owner, "run_id", run.ID, "format", format)
		webapi.WriteAPIError(w, http.StatusBadRequest, "", "format must be json, txt, md, or pdf")
		return
	}
	contentType := "text/plain; charset=utf-8"
	if format == export.FormatJSON {
		contentType = "application/json"
	}
	if format == export.FormatMD {
		contentType = "text/markdown; charset=utf-8"
	}
	if format == export.FormatPDF {
		contentType = "application/pdf"
	}
	w.Header().Set("Content-Type", contentType)
	w.Header().Set("Content-Disposition", fmt.Sprintf("attachment; filename=%q", run.ID+"."+format))
	w.WriteHeader(http.StatusOK)
	_, _ = w.Write(data)
}

// handleRunProgress serves GET /api/runs/{id}/progress as SSE: it
// replays the hub history for the run, then streams live events
// until the run reaches a terminal state or the client leaves.
func (e *Engine) HandleRunProgress(w http.ResponseWriter, r *http.Request) {
	run, _, ok := e.LookupRun(w, r)
	if !ok {
		return
	}
	events, unsubscribe := e.hub.Subscribe()
	defer unsubscribe()

	w.Header().Set("Content-Type", "text/event-stream")
	w.Header().Set("Cache-Control", "no-cache")
	w.Header().Set("Connection", "keep-alive")
	w.Header().Set("X-Accel-Buffering", "no")
	w.WriteHeader(http.StatusOK)
	rc := http.NewResponseController(w)

	// Events already in history may also arrive on the subscription
	// channel (subscribed first so nothing is missed); a multiset of
	// history keys lets the live loop skip those duplicates.
	seen := map[string]int{}
	writeEvent := func(e progress.Event) bool {
		raw, err := json.Marshal(e)
		if err != nil {
			return true
		}
		if _, err := fmt.Fprintf(w, "event: progress\ndata: %s\n\n", raw); err != nil {
			return false
		}
		return rc.Flush() == nil
	}
	terminal := func(e progress.Event) bool {
		if e.CriticID != 0 {
			return false
		}
		switch e.Status {
		case store.StatusDone, store.StatusFailed, statusBlockedNoKey:
			return true
		}
		return false
	}

	for _, e := range e.hub.History(run.ID) {
		seen[eventKey(e)]++
		if !writeEvent(e) {
			return
		}
		if terminal(e) {
			return
		}
	}
	// A run that already reached a terminal stored state ends the
	// stream here instead of hanging on a silent channel, even if
	// its terminal event somehow never reached the hub.
	if current, err := e.runs.GetRun(run.Owner, run.ID); err == nil &&
		(current.Status == store.StatusDone || current.Status == store.StatusFailed || current.Status == store.StatusBlocked) {
		return
	}
	for {
		select {
		case <-r.Context().Done():
			return
		case e, open := <-events:
			if !open {
				return
			}
			if e.RunID != run.ID {
				continue
			}
			key := eventKey(e)
			if seen[key] > 0 {
				seen[key]--
				continue
			}
			if !writeEvent(e) {
				return
			}
			if terminal(e) {
				return
			}
		}
	}
}

func eventKey(e progress.Event) string {
	return fmt.Sprintf("%s|%d|%d|%s|%d", e.RunID, e.CriticID, e.Percent, e.Status, e.At.UnixNano())
}

// executeRun, a thin wrapper over executeRunCritics, was
// removed by Lane 6 item 8 (Critic 9, 2026-12-07): the
// lint gate's unused check found no call site for it; the
// pipeline's entry is executeRunCritics and its options
// form below.

type runExecOpts struct {
	resume  bool
	replace map[int]bool
	content string
	// attempt is the attempt number this execution was
	// launched under (gate fix round 3, 2026-12-04): the
	// finish-panel door and the retry starters stamp it
	// explicitly at launch; zero means the execution
	// resolves its number from the run record, as creation
	// launches do.
	attempt int
	// preserved carries the recorded states of the critics
	// a from-start retry EXCLUDED from this attempt because
	// their stored findings could not be cleared (gate fix
	// round 4, 2026-12-05): the execution does not judge
	// them, and every wholesale state write it makes (the
	// progress snapshots and the restricted final-states
	// write) must carry their states along, merged over the
	// freshly written set, or the record lands with fewer
	// states than the panel seats and no door can ever read
	// it complete. Resume executions need no such carry:
	// their writes already merge over the stored record.
	preserved []store.CriticState
}

// executeRunCritics is executeRun with an optional critic
// restriction (see StartRunCritics): the panel options carry the
// restriction into every section dispatch, and the final critic
// states written to the record cover exactly the seated critics,
// derived from the results rather than the five-slot tracker a
// full panel uses.
// executionServesLocally reports whether an execution of
// the run will serve its panel calls on the local judge
// (gate fix round 9, 2026-12-05): its route is local, or
// the run record carries a standing Fallback stamp at
// execution start AND the failover is armed for this
// execution under the same triple the runner's
// unit-start pre-check and the retry probe's fallback
// branch both require (gate fix round 10, 2026-12-05):
// the FallbackEnabled knob on, the resolved judge route
// on a MiMo position, and the stamp standing. Only then
// does the runner start every unit on the local fallback
// judge. A stamp standing WITHOUT the arming does not
// take the slot: the knob turned off after a quota
// failover stamped the run (the relaunch starts every
// unit on the primary route), a capacity-stamped run on
// a non-MiMo route (its units re-fire the capacity chain
// per unit instead of starting on the fallback), or the
// judge switch moved off the MiMo positions after
// stamping. Holding the slot for those shapes would only
// queue genuine local panels behind an execution that
// does not serve locally from the start and may never
// call the local judge at all in that attempt. The slot
// acquisition keys on this, not the route alone: before
// the round 9 fix a failover-served execution never held
// the slot, so its local calls interleaved with slotted
// local panels, and the watchdog's slot registry had no
// entry for it (no waiting exemption; had it ever queued,
// its queue time would have counted toward its attempt
// age). The remainder, named honestly: an execution
// whose FIRST failover happens mid-panel carries no
// stamp at start and cannot retroactively queue; its
// in-flight fallback calls ride unslotted until that
// execution ends, and the next execution takes the slot
// on the stamp this one leaves.
func (e *Engine) executionServesLocally(owner, runID string, route runProvider) bool {
	if route.name == provider.Local || route.judgeRoute == judgeroute.Local {
		return true
	}
	if !e.cfg.FallbackEnabled ||
		(route.judgeRoute != judgeroute.MiMoPayGo && route.judgeRoute != judgeroute.MiMoPlan) {
		return false
	}
	if rec, err := e.runs.GetRun(owner, runID); err == nil {
		return rec.FallbackModel != ""
	}
	return false
}

// acquireLocalPanel takes the local panel slot for one panel
// execution and returns its release (calibration fix pack,
// 2026-11-11). The local judge (the critics-llama server) runs
// a single slot: when two panels judged on the local route ran
// at once, as the calibration round 1 twins did, their calls
// interleaved unpredictably and the run that lost the race for
// the slot read as a panel failure. A run that finds the slot
// taken waits here, in its own execution goroutine, with the
// wait named on the diag channel and on its stage board; it is
// never refused and never interleaved. Runs judged on any
// other route never touch the slot.
//
// The wait is registered in the slot lifecycle registry
// before the lock is attempted (gate fix round 2,
// 2026-12-05): the watchdog reads the registry so the time
// an execution spends queued here never counts against its
// budget, and its age runs from the acquisition stamped
// when the lock is taken. The release unregisters (owned by
// this attempt) and then unlocks.
func (e *Engine) acquireLocalPanel(owner, runID string, attempt int) func() {
	e.registerLocalPanelWaiting(runID, attempt)
	release := func() {
		e.releaseLocalPanelSlot(runID, attempt)
		e.localPanelMu.Unlock()
	}
	if e.localPanelMu.TryLock() {
		e.markLocalPanelAcquired(runID, attempt)
		return release
	}
	e.log.Warn("runs", "local_panel_queued", "panel run waits for the local judge: another panel is judging on it, and the local judge serves one panel at a time", "owner", owner, "run_id", runID)
	e.MarkStage(owner, runID, store.StagePanel, store.StageRunning, "waiting for the local judge: another panel is running on it")
	e.localPanelMu.Lock()
	e.markLocalPanelAcquired(runID, attempt)
	e.MarkStage(owner, runID, store.StagePanel, store.StageRunning, "judging on the local model")
	return release
}

// recordDrops records gate drop counts on a run through
// the app's seam: the store's RecordRunDrops in
// production, a test double where a test needs the
// recording to fail.
func (e *Engine) recordDrops(owner, runID string, drops map[string]int) error {
	if e.recordRunDrops != nil {
		return e.recordRunDrops(owner, runID, drops)
	}
	_, err := e.runs.RecordRunDrops(owner, runID, drops)
	return err
}

// beginAttempt stamps a run's next attempt through the
// app's seam: the store's BeginRunAttempt in production, a
// test double where a test needs the stamp to fail.
func (e *Engine) beginAttempt(owner, runID string, number int, at time.Time) (store.Run, error) {
	if e.beginRunAttempt != nil {
		return e.beginRunAttempt(owner, runID, number, at)
	}
	return e.runs.BeginRunAttempt(owner, runID, number, at)
}

// restampAttemptStart restamps a begun attempt's start
// time at its real launch through the app's seam (gate
// fix round 4, 2026-12-05): the store's
// RestampRunAttemptStart in production, a test double
// where a test needs the restamp to fail. The begun
// starters call it at the position the fresh starters
// stamp at, so a refusal there is the begun path's begin
// refusal and nothing has been cleared yet.
func (e *Engine) restampAttemptStart(owner, runID string, number int) error {
	if e.restampRunAttemptStart != nil {
		return e.restampRunAttemptStart(owner, runID, number, time.Now().UTC())
	}
	_, err := e.runs.RestampRunAttemptStart(owner, runID, number, time.Now().UTC())
	return err
}

// setRunMode stamps a run's effective mode through the
// app's seam: the store's SetRunMode in production, a test
// double where a test needs the stamp write to fail (gate
// fix round 7, 2026-12-05).
func (e *Engine) setRunMode(owner, runID string, mode string) error {
	if e.stampRunMode != nil {
		return e.stampRunMode(owner, runID, mode)
	}
	_, err := e.runs.SetRunMode(owner, runID, mode)
	return err
}

// setRunDropCount sets one exact drop count through the
// app's seam: the store's SetRunDropCount in production, a
// test double where a test needs the coverage block's
// count write to fail for one reason (gate fix round 7,
// 2026-12-05).
func (e *Engine) setRunDropCount(owner, runID, reason string, n int) error {
	if e.writeRunDropCount != nil {
		return e.writeRunDropCount(owner, runID, reason, n)
	}
	_, err := e.runs.SetRunDropCount(owner, runID, reason, n)
	return err
}

// setRunDropFailures settles the drop family's per-critic
// shares through the app's seam: the store's
// SetRunDropRecordFailures in production, a test double
// where a test needs the settle write to fail (gate fix
// round 7, 2026-12-05).
func (e *Engine) setRunDropFailures(owner, runID string, shares map[int]int) error {
	if e.writeRunDropFailures != nil {
		return e.writeRunDropFailures(owner, runID, shares)
	}
	_, err := e.runs.SetRunDropRecordFailures(owner, runID, shares)
	return err
}

// setRunCoverage stores a run's coverage receipts through
// the app's seam: the store's SetRunCoverage in
// production, a test double where a test needs the
// from-start retry's receipt clear to fail (gate fix
// round 7, 2026-12-05).
func (e *Engine) setRunCoverage(owner, runID string, entries []store.CoverageEntry) error {
	if e.writeRunCoverage != nil {
		return e.writeRunCoverage(owner, runID, entries)
	}
	_, err := e.runs.SetRunCoverage(owner, runID, entries)
	return err
}

// The purposes of the execution reads routed through the
// readRun seam (gate fix round 3, 2026-12-04; extended gate
// fix round 4, 2026-12-05). Each routed read names its
// purpose so a test double can fail exactly that read: the
// seam's contract is "fail one named read and watch its
// emission", never "reads in general can be substituted".
// Two reads below carry no emission (the adversarial note
// read, gate fix round 14, 2026-12-05, and the verify note
// read, gate fix round 20, 2026-12-06): their failures are
// silent degradations of note decisions, and they route
// here so the degradations themselves are pinnable, for
// the same reason the round 7 mark read was routed.
const (
	readPurposeModeStamp      = "mode_stamp"
	readPurposeCoverageMerge  = "coverage_merge"
	readPurposeStandingCounts = "standing_counts"
	readPurposeSingleLanding  = "single_mode_landing"
	readPurposeAttemptGuard   = "attempt_guard"
	// readPurposeFindingStoreMark routes the checkpoint
	// flush's store-loss mark read (gate fix round 7,
	// 2026-12-05): it used to read the store directly
	// while its round-3 siblings routed through this
	// seam, so finding_store_mark_read_failed could not
	// be made to fire in a test.
	readPurposeFindingStoreMark = "finding_store_mark"
	// readPurposeAdversarialNote routes the adversarial
	// verify pass's note-ownership head read (gate fix
	// round 14, 2026-12-05): the read decides whether
	// the pass suppresses its resume narrowing, and its
	// failure silently leaves the narrowing in force, so
	// it routes here to be failable by name in a test.
	readPurposeAdversarialNote = "adversarial_note"
	// readPurposeVerifyNote routes the verify note
	// lifecycle's reads (gate fix round 20, 2026-12-06):
	// the ordinary verify pass's note head read, which
	// decides whether the pass suppresses its resume
	// narrowing (its failure counts the note as standing,
	// widening the pass to the full set, because every
	// downstream writer and retirer re-tests the note on
	// its own read), and the stand-down writer's class
	// check read, whose failure writes nothing, the
	// other five writers' direction. Both route here to
	// be failable by name in a test. Their failures carry
	// no emission, the adversarial_note discipline.
	readPurposeVerifyNote = "verify_note"
)

// readRunRecord reads one run record through the readRun
// seam (nil in production, where the store's own GetRun
// runs directly), naming the read's purpose. Only the
// execution reads whose failures carry their own named
// emissions route through it: the effective mode stamp, the
// coverage receipt merge, the standing store-loss counts,
// the single-mode landing check, the attempt-generation
// guard's currency proof (gate fix round 4, 2026-12-05:
// the guard's fail-closed branch, execution_attempt_check_failed,
// had no firing test while its read went straight to the
// store, because no test could make exactly that read fail),
// and the checkpoint flush's store-loss mark read
// (finding_store_mark_read_failed, gate fix round 7,
// 2026-12-05: it read the store directly while its round 3
// siblings routed through this seam, so the emission could
// not be made to fire in a test either).
// The exceptions are the note reads, whose failures carry
// no emission: the adversarial verify pass's note-ownership
// head read (gate fix round 14, 2026-12-05), whose failure
// silently leaves that pass's resume narrowing in force,
// and the verify note lifecycle's reads (gate fix round
// 20, 2026-12-06): the ordinary pass's note head read,
// whose failure counts the note as standing and widens
// that pass to the full set, and the stand-down writer's
// class check read, whose failure writes nothing. The
// head reads silently decide narrowing questions, and
// none of these had a pin while its read went straight
// to the store for the same reason.
func (e *Engine) readRunRecord(purpose, owner, runID string) (store.Run, error) {
	if e.readRun != nil {
		return e.readRun(purpose, owner, runID)
	}
	return e.runs.GetRun(owner, runID)
}

// riskRouteDecision is the risk-routing decision for one
// (section, pass) unit against one seated set (gate fix
// round 7, 2026-12-05): the full set judges, the unit is
// routed to critic 1 alone, or the unit is low risk but
// critic 1 is not in the seated set, so the full set judges
// and the skip is named on the log by the caller. The
// decision is a pure function of the unit and the seated
// set so the coverage recount at the end of the execution
// can evaluate the SAME decision against the run's full
// seated set: a unit the dispatch routed to critic 1 is
// expected to hold critic 1's receipt only, whichever
// execution's receipts are being recounted.
type riskRouteDecision int

const (
	riskRouteFull riskRouteDecision = iota
	riskRouteToCritic1
	riskRouteSkipped
)

// decideRiskRoute decides one unit's routing against a
// seated set: an unlabeled unit and a unit that does not
// score low risk take the full set; a low-risk unit routes
// to critic 1 when critic 1 is seated, and takes the full
// set (the skip the dispatch logs) when it is not.
func decideRiskRoute(rm *relmap.RelMap, sec panel.Section, seatedHas map[int]bool) riskRouteDecision {
	if sec.Label == "" {
		return riskRouteFull
	}
	if relmap.ScoreFileRisk(rm, sec.Label, sec.Text).Level != relmap.RiskLow {
		return riskRouteFull
	}
	if !seatedHas[1] {
		return riskRouteSkipped
	}
	return riskRouteToCritic1
}

func (e *Engine) executeRunCritics(owner, runID, sourceType, source, userID string, critics []int) {
	e.executeRunCriticsOpts(owner, runID, sourceType, source, userID, critics, runExecOpts{})
}

// Attempt-generation guard (gate fix round 3,
// 2026-12-04, the round's high finding): this execution
// carries the attempt number it was launched under, and
// attemptCurrent verifies that attempt is still the
// run's recorded current attempt before every terminal
// write class below (final critic states, finding
// stores from the merged results, the coverage write,
// the parked flush's count write, and the landing
// itself). The watchdog can reap a run whose execution
// never registered a cancel (a run still fetching, or
// waiting in the unbounded local-panel acquire): the
// reap's cancel is then a no-op, yet its failRun
// synchronously launches the next attempt, and the
// reaped execution used to run on and write a full
// second pass of findings (fresh IDs, after the retry
// cleared the old pass), replace coverage, write its
// exact-set count, and land over the new attempt's
// record. A superseded execution now stands down at the
// first guarded point it reaches: it emits
// execution_superseded once (the latch below) and
// stores and lands nothing further. A record read
// failure is fail-closed (execution_attempt_check_failed):
// an execution that cannot prove it is current does not
// write. Checkpoint stores are NOT exempted: the guard
// rides onCheckpoint too, so a reaped execution's
// in-flight section stores stand down the same way; the
// exemption the panel allowed for them is not needed
// once the guard is this cheap (one record read, the
// same read the checkpoint tail already performs).

// runExecution carries one panel execution's working state:
// the run's identity and launch options, the attempt guard,
// the fetched material and panel setup, the checkpoint and
// store-loss accounting, and the dispatch results the settle
// and landing stages consume. executeRunCriticsOpts builds
// one and walks it through the stage methods; the per-stage
// helper closures the execution used to define inline are
// methods on this type.
type runExecution struct {
	e *Engine

	owner, runID, sourceType, source, userID string
	critics                                  []int
	opts                                     runExecOpts
	myAttempt                                int
	supersededLatch                          atomic.Bool

	// Ingest and panel setup state.
	content              string
	faceRaw, codeRaw     string
	runInventory         *store.RouteInventory
	diffHeadSHA          string
	isDiffRun            bool
	engineSnapshotSource string
	assembled            strings.Builder
	relMapHeld           bool
	settingsHeld         bool
	releaseLocalPanel    func()

	material string
	paired   bool
	profile  panel.Profile
	budget   *runTokenBudget
	route    runProvider

	// Pack dispatch state (Lane D, 2026-12-09): on a
	// pack-fed run, the pre-cut sections the panel dispatches
	// (the pack's slices, in order, with any over-cap slice
	// split under the section cap), the parallel section to
	// slice map (1-based slice index, 0 for a section that is
	// not slice material, like the precheck suppression
	// tail), and the run's slice file ids for finding
	// attribution. All empty on a legacy run.
	packSections      []panel.Section
	packSectionSlices []int
	packSliceIDs      []string

	// Checkpoint and store-loss accounting state.
	recorders     []*TokenRecorder
	checkpointed  map[int]bool
	unstored      map[int][]panel.Finding
	unstoredDrops map[int]map[string]int
	checkpointMu  sync.Mutex
	// criticStateMu serializes this execution's
	// read-modify-write cycles over the run record's
	// critic states (the checkpoint tail's done write,
	// the progress write, and the checkpoint flush's
	// store-loss mark). UpdateRunCritics replaces the
	// whole state array, so two unsynchronized cycles
	// read the same base and the later write silently
	// restores the earlier writer's peers from its stale
	// snapshot: a checkpointed critic's done state (and
	// with it the flush's mark, which flips only a done
	// state) was lost to whichever peer callback wrote
	// last, and the retry snapshot then misread finished
	// critics as unfinished and store-loss critics as
	// unmarked. Every cycle below re-reads the record
	// inside this lock and changes only its own critic's
	// entry, so a state once written is never carried
	// backwards by a peer's stale array.
	criticStateMu            sync.Mutex
	executionStoreFailures   int
	executionDropLoss        map[int]int
	executionEngineFailures  int
	precheckRan              bool
	standingStoreFailures    int
	storeLossPending         map[int]bool
	standingFindingShares    map[int]int
	standingDropShares       map[int]int
	standingEngineShare      int
	fullSeatedCritics        []int
	standingCountsKnown      bool
	criticJudged             map[int]bool
	criticCompletedClean     map[int]bool
	criticStoreFailed        map[int]bool
	executionFindingFailures map[int]int
	// panelSeats caches the run's panel size (see seats()).
	panelSeats int

	// Dispatch and settle state.
	tracker          *criticTracker
	langsHeld        bool
	ctx              context.Context
	cancel           context.CancelFunc
	cancelRegistered bool
	coverage         *panel.CoverageSet
	results          []panel.CriticResult
	panelErr         error
	anyFindings      bool
	anySuccess       bool
}

// seats resolves the panel size this execution's run runs
// with (Wave 2 Lane H, 2026-12-09): the size stamped on the
// run record at creation, resolved once and cached, with
// the configured size as the fallback for a record that
// cannot be read or predates the stamp. Every denominator
// in the execution (the tracker, the dispatch options, the
// resume merge) reads through here, so a run always runs
// and reports at the size it was created with.
func (x *runExecution) seats() int {
	if x.panelSeats > 0 {
		return x.panelSeats
	}
	n := x.e.cfg.PanelSize
	if rec, err := x.e.runs.GetRun(x.owner, x.runID); err == nil && rec.PanelSize > 0 {
		n = rec.PanelSize
	}
	x.panelSeats = n
	return n
}

// newRunExecution builds the execution state and resolves
// the attempt number this execution was launched under.
func newRunExecution(e *Engine, owner, runID, sourceType, source, userID string, critics []int, opts runExecOpts) *runExecution {
	x := &runExecution{
		e: e, owner: owner, runID: runID, sourceType: sourceType,
		source: source, userID: userID, critics: critics, opts: opts,
	}
	x.myAttempt = opts.attempt
	if x.myAttempt <= 0 {
		x.myAttempt = 1
		if rec, gerr := e.runs.GetRun(owner, runID); gerr == nil && rec.AttemptNumber() > 1 {
			x.myAttempt = rec.AttemptNumber()
		}
	}
	return x
}

// executeRunCriticsOpts is the panel execution orchestrator:
// it builds the execution state, registers the execution's
// deferred cleanups in their standing order, and walks the
// execution through its stages: ingest and fetch, panel
// preparation, checkpoint and dispatch preparation, panel
// dispatch, evidence and verify, crosscheck, and landing. A
// stage returning true has ended the execution (a failure
// landing or a superseded stand-down) and the orchestrator
// returns with it.
func (e *Engine) executeRunCriticsOpts(owner, runID, sourceType, source, userID string, critics []int, opts runExecOpts) {
	x := newRunExecution(e, owner, runID, sourceType, source, userID, critics, opts)
	// The settle seam is deferred FIRST (Lane 5 item 7b,
	// 2026-12-07), before the panic handler and the
	// finding flush register their own defers below, so
	// it runs LAST: when it fires, this execution's tail
	// has fully landed and a test joining on it reads a
	// settled record. Nil in production.
	if e.execSettled != nil {
		defer e.execSettled(owner, runID, x.myAttempt)
	}
	defer x.recoverRunPanic()
	if e.execIngestAndFetch(x) {
		return
	}
	if x.relMapHeld {
		defer e.panelRunRelMaps.Delete(runID)
	}
	if e.execPreparePanel(x) {
		return
	}
	defer e.panelRunBudgets.Delete(runID)
	if x.settingsHeld {
		defer e.panelRunSettingsByRun.Delete(runID)
	}
	if x.releaseLocalPanel != nil {
		release := x.releaseLocalPanel
		defer release()
	}
	e.execPrepareCheckpointing(x)
	defer func() { x.flushParked() }()
	e.execPrepareDispatch(x)
	if x.langsHeld {
		defer e.panelRunLanguages.Delete(runID)
	}
	if x.cancelRegistered {
		defer e.unregisterRunCancel(runID, x.myAttempt)
	}
	defer e.panelSectionLabels.Delete(runID)
	// The speed guard's latch dies with the execution
	// that set it (reliability fix, 2026-12-05; the clear
	// is attempt-owned since gate fix round 1, 2026-12-05):
	// it removes only this attempt's mark, so this
	// execution unwinding late cannot delete a successor
	// attempt's latch, and a later attempt of this run
	// measures the local judge afresh.
	defer e.clearLocalJudgeThrash(runID, x.myAttempt)
	defer e.panelRunShots.Delete(runID)
	if e.execDispatchPanel(x) {
		return
	}
	if e.execVerifyAndSettle(x) {
		return
	}
	e.execCrosscheck(x)
	e.execLandRun(x)
}

// The speed guard's attempt ownership (gate fix round
// 1, 2026-12-05; execution-bound capture, gate fix
// round 2, 2026-12-05): every runner this execution
// builds is handed myAttempt at build time by the
// factories below, so its marks and consults act under
// this attempt by construction, and the deferred latch
// clear further down acts under it too. No registry
// carries the attempt: a run-scoped slot was
// overwritten by a successor's registration, and a
// superseded execution's late builds read the
// successor's attempt out of it.
func (x *runExecution) attemptCurrent() bool {
	e := x.e
	if x.supersededLatch.Load() {
		return false
	}
	rec, gerr := e.readRunRecord(readPurposeAttemptGuard, x.owner, x.runID)
	if gerr != nil {
		if x.supersededLatch.CompareAndSwap(false, true) {
			e.log.Refuse("runs", "execution_attempt_check_failed", "the run record could not be read to prove this execution is still the current attempt; the execution stands down and writes nothing further", "owner", x.owner, "run_id", x.runID, "attempt", x.myAttempt, "error", gerr.Error())
		}
		return false
	}
	if rec.AttemptNumber() != x.myAttempt {
		if x.supersededLatch.CompareAndSwap(false, true) {
			e.log.Refuse("runs", "execution_superseded", "this execution's attempt is no longer the run's current attempt; the newer attempt owns the record, and this execution stands down, storing and landing nothing further", "owner", x.owner, "run_id", x.runID, "attempt", x.myAttempt, "current_attempt", rec.AttemptNumber())
		}
		return false
	}
	return true
}

// attemptLandsCurrent is the landing gate (gate fix
// round 7, 2026-12-05): attemptCurrent plus the
// exhaustion stand-down. The attempt number alone
// cannot prove currency at a landing, because
// exhaustion is the one terminal transition that does
// not move it: an execution of the final attempt can
// still be unwinding after the watchdog reaped it (its
// verify and gap-audit stages run on fresh contexts
// cancelActiveRun never reaches, and can outlive the
// reap's twofold budget), the reap recorded the attempt
// and closed the run, and on the number alone the
// unwinding execution passed every check and could
// land DONE over the exhausted record, or land partial
// with a second history entry and its reason written
// over the exhaustion's. History records are written
// only by the two terminal landings for the owning
// execution (handleFailedAttempt and landPartialPanel),
// so a record already carrying a history entry for THIS
// execution's own attempt means its failure was already
// processed, and it must not land. The check rides the
// landing gates and the stage-stretch guard before
// the verify, gap-audit, and crosscheck stages (gate
// fix round 8, 2026-12-05), and the stages re-check it
// at their own store boundaries (gate fix round 9,
// 2026-12-05): between gap-audit rounds and before its
// audit record, before each verify pass applies a
// batch's outcomes, and before the cross-check stores
// its token logs or its verification list (the token
// logs joined in gate fix round 10, 2026-12-05),
// because a stage's judging runs on fresh contexts
// the reap's cancel never reaches and can outlive the
// stretch-head check. Two branch writes ahead of the
// gates consult it too (gate fix round 11,
// 2026-12-05): the token-cap branch's failure-kind
// stamp, which used to precede the handled check
// inside its own failure processing, and the resume
// final-states branch's status carry to done, which
// used to ride the number-only guard ahead of gate 1.
// Each is a landing-class write (a failure
// classification, a run status) sitting in front of
// the processing that would refuse it, so each takes
// the gate where it stands. It does NOT
// ride the shared attemptCurrent: the deferred flush's settle
// contract (pinned by
// TestSupersededFlushStopsMidDropsLoop and
// TestFinalPassDropRecordFailureSettles) requires the
// execution's own accounting to settle after its
// failure is recorded, while the number still stands;
// a landing-class write is where the record can be
// harmed, and such writes sit in more places than the
// landings and the stage stretch: the stages store on
// the record (finding deletions and confidence
// rewrites, gap-audit findings and its audit record,
// the cross-check's token logs and verification list)
// exactly as a landing does, and the two round-11
// branches write a failure kind and a run status
// ahead of their gates exactly as a landing does, so
// the gate is consulted at each landing-class write
// itself, not only at the tail's gates. A
// finish-panel resume is safe under the check: its
// attempt number has moved, and its own attempt carries
// no history entry yet.
func (x *runExecution) attemptLandsCurrent() bool {
	e := x.e
	if !x.attemptCurrent() {
		return false
	}
	rec, gerr := e.readRunRecord(readPurposeAttemptGuard, x.owner, x.runID)
	if gerr != nil {
		if x.supersededLatch.CompareAndSwap(false, true) {
			e.log.Refuse("runs", "execution_attempt_check_failed", "the run record could not be read to prove this execution may land; the execution stands down and lands nothing", "owner", x.owner, "run_id", x.runID, "attempt", x.myAttempt, "error", gerr.Error())
		}
		return false
	}
	for _, h := range rec.AttemptHistory {
		if h.Number == x.myAttempt {
			if x.supersededLatch.CompareAndSwap(false, true) {
				e.log.Refuse("runs", "execution_attempt_already_recorded", "this execution's attempt already carries a terminal history record: its failure was processed and the run closed, so the execution does not land over the closed record", "owner", x.owner, "run_id", x.runID, "attempt", x.myAttempt)
			}
			return false
		}
	}
	return true
}

// recoverRunPanic is the execution's deferred panic handler:
// a panicked pipeline is logged and routed through the
// attempt failure path like every other failure.
func (x *runExecution) recoverRunPanic() {
	e := x.e
	if rec := recover(); rec != nil {
		e.log.Error("runs", "run_panic", "run pipeline panicked; run marked failed", "owner", x.owner, "run_id", x.runID, "panic", fmt.Sprint(rec))
		if !x.attemptCurrent() {
			return
		}
		// Through failRun like every other failure
		// (release 1.10.0): before this, a panicked
		// run was written failed directly and sent no
		// email at all. Now the panic consumes an
		// attempt, retries while attempts remain, and
		// emails with the payload at exhaustion.
		e.failRunForAttempt(x.owner, x.runID, x.myAttempt, "panic", fmt.Errorf("run pipeline panicked: %v", rec), x.sourceType, x.source)
	}
}

// execIngestAndFetch is the execution's first stage: it
// fetches (or receives) the run's material, runs the
// mechanical checks and the repo survey into it, flattens
// it to text blocks, and records the route inventory. It
// returns true when the execution has ended (a fetch or
// flatten failure landing, or the panel not configured).
func (e *Engine) execIngestAndFetch(x *runExecution) bool {
	if !x.opts.resume {
		e.setRunState(x.owner, x.runID, store.StatusIngesting, 10, "ingesting")
	}
	var err error
	if x.opts.content != "" {
		// Resume path: the caller already holds the material
		// (TODO T-H.17d): a text run's source is not stored
		// on the record, so the finish handler carries the
		// material in from the request instead of fetching.
		x.content = x.opts.content
		e.MarkStage(x.owner, x.runID, store.StageFetch, store.StageSkipped, "material supplied by the resume call; nothing was fetched")
		// A resumed pair run carries its assembled material
		// in whole; recover the two parts so the cross-check
		// below still runs on the resume's done path.
		if f, c, ok := splitPairMaterial(x.opts.content); ok {
			x.faceRaw, x.codeRaw = f, c
		}
	} else if x.sourceType == "text" {
		x.content = x.source
		e.MarkStage(x.owner, x.runID, store.StageFetch, store.StageSkipped, "the submitted text is the material; nothing was fetched")
	} else {
		e.MarkStage(x.owner, x.runID, store.StageFetch, store.StageRunning, "fetching "+x.source)
		// The folder scope rides on the run record, so this
		// read serves the create path and the finish-panel
		// resume alike: a resumed repo run refetches the same
		// tree it started on. The scope reaches only the side
		// that is a repo.
		scope := ""
		var diffRec *store.Run
		if rec, gerr := e.runs.GetRun(x.owner, x.runID); gerr == nil {
			scope = rec.SourcePath
			if rec.IsDiff() {
				cp := rec
				diffRec = &cp
				x.isDiffRun = true
			}
		}
		primaryScope := ""
		if x.sourceType == "repo" {
			primaryScope = scope
		}
		// url and repo: a GitHub repo address builds its material
		// from the GitHub API (repo_fetch.go); every other address
		// is a plain fetch of the page. A diff run takes its own
		// branch: its material is the one change it names, built
		// by fetchDiffRunMaterial (diff_material.go).
		if diffRec != nil {
			x.content, x.runInventory, x.diffHeadSHA, err = e.fetchDiffRunMaterial(context.Background(), x.owner, *diffRec, x.userID)
		} else {
			x.content, x.runInventory, err = e.fetchRunMaterial(x.owner, x.sourceType, x.source, x.userID, primaryScope)
		}
		if err != nil {
			if !x.attemptCurrent() {
				return true
			}
			e.MarkStage(x.owner, x.runID, store.StageFetch, store.StageFailed, "the source could not be fetched")
			e.failRunForAttempt(x.owner, x.runID, x.myAttempt, "fetch", err, x.sourceType, x.source)
			return true
		}
		// Pair runs (TODO T-H.16): the companion source is
		// fetched through the same path as the primary, and
		// the two parts are assembled face first, code second,
		// whichever order they were submitted in. A companion
		// fetch failure fails the run exactly like a primary
		// fetch failure: a pair judged on one side is not a
		// pair.
		if rec, gerr := e.runs.GetRun(x.owner, x.runID); gerr == nil && rec.CompanionType != "" {
			companionScope := ""
			if rec.CompanionType == "repo" {
				companionScope = scope
			}
			var companionInv *store.RouteInventory
			companion, companionInv, cerr := e.fetchRunMaterial(x.owner, rec.CompanionType, rec.CompanionSource, x.userID, companionScope)
			if cerr != nil {
				if !x.attemptCurrent() {
					return true
				}
				e.MarkStage(x.owner, x.runID, store.StageFetch, store.StageFailed, "the companion source could not be fetched")
				e.failRunForAttempt(x.owner, x.runID, x.myAttempt, "fetch", cerr, x.sourceType, x.source)
				return true
			}
			x.runInventory = mergeRouteInventories(x.runInventory, companionInv)
			if x.sourceType == "url" {
				x.faceRaw, x.codeRaw = x.content, companion
				x.content = pairMaterial(x.source, x.content, rec.CompanionSource, companion)
			} else {
				x.faceRaw, x.codeRaw = companion, x.content
				x.content = pairMaterial(rec.CompanionSource, companion, x.source, x.content)
			}
			if rec.CompanionType == "url" {
				e.h().DoWalk(x.owner, x.runID, rec.CompanionSource)
			}
		}
		// Live walk (PLAN S13, TODO T-E.4): a URL run also spins
		// the page up in the walker and captures screenshots at
		// desktop, tablet, and phone widths as report evidence.
		// The walk is bounded by its own timeout and can never
		// fail the run; any walker problem lands as walk status
		// unavailable on the run (see doWalk in walk_api.go).
		if x.sourceType == "url" {
			e.h().DoWalk(x.owner, x.runID, x.source)
		}
		if diffRec != nil {
			label := fmt.Sprintf("%s..%s", diffRec.DiffBase, diffRec.DiffHead)
			if diffRec.DiffPR > 0 {
				label = fmt.Sprintf("PR #%d", diffRec.DiffPR)
			}
			e.MarkStage(x.owner, x.runID, store.StageFetch, store.StageDone, fmt.Sprintf("fetched the diff for %s (%d bytes of material)", label, len(x.content)))
		} else {
			e.MarkStage(x.owner, x.runID, store.StageFetch, store.StageDone, fmt.Sprintf("fetched %d bytes of material", len(x.content)))
		}
	}
	// Mechanical checks (2026-11-09): a repo side's gates run
	// ONCE here, before the panel, and their results join the
	// material every critic reads. Resume runs skip this: the
	// material a resume judges is carried in by the caller.
	// The rule engine snapshot source is the run's own
	// material, captured before any appended report sections
	// (mechanical precheck output is not target code).
	x.engineSnapshotSource = x.content

	if x.opts.content == "" && !x.opts.resume {
		companionType, companionSource := "", ""
		if rec, gerr := e.runs.GetRun(x.owner, x.runID); gerr == nil {
			companionType, companionSource = rec.CompanionType, rec.CompanionSource
		}
		if x.sourceType == "repo" || companionType == "repo" {
			e.MarkStage(x.owner, x.runID, store.StageScripts, store.StageRunning, "running the repo's gates once in a clean clone")
		}
		// A diff run's gates run against the head commit:
		// the precheck clone pins the source's ref, so the
		// diff's resolved head SHA rides in as the ref when
		// the source carries none. The rendered section is
		// NOT line-filtered to the changed files: the packs
		// render per-step and per-language verdicts, not
		// per-file lines, so filtering would empty the
		// section or corrupt its verdicts. The section
		// stands whole, exactly as a repo run's does.
		preSource := x.source
		if x.isDiffRun && x.diffHeadSHA != "" {
			if _, _, existingRef, ok := ParseGitHubRepoRef(x.source); ok && existingRef == "" {
				preSource = x.source + "@" + x.diffHeadSHA
			}
		}
		if section := e.precheckSection(x.owner, x.userID, x.sourceType, preSource, companionType, companionSource); section != "" {
			x.content += section
			e.MarkStage(x.owner, x.runID, store.StageScripts, store.StageDone, scriptsStageDetail(section))
			repoKey := preSource
			if x.sourceType != "repo" && companionType == "repo" {
				repoKey = companionSource
			}
			if rawArt, ok := e.precheckArtifactsByRepo.LoadAndDelete(repoKey); ok {
				if art, ok := rawArt.(precheckArtifacts); ok {
					if art.diagram != "" {
						if _, derr := e.runs.SetRunDiagram(x.owner, x.runID, art.diagram); derr != nil {
							e.log.Refuse("runs", "run_diagram_failed", "relationship diagram was not stored on the run", "owner", x.owner, "run_id", x.runID, "error", derr.Error())
						}
					}
					if art.relmap != nil {
						e.panelRunRelMaps.Store(x.runID, art.relmap)
						x.relMapHeld = true
					}
					if n := storeToolFindingsForRun(e.runs, e.log, x.owner, x.runID, art.toolFindings); n > 0 {
						e.log.Info("runs", "tool_findings_promoted", "deterministic static analyzer findings promoted at zero LLM tokens", "owner", x.owner, "run_id", x.runID, "count", n)
					}
					if n := storeWiringFindingsForRun(e.runs, e.log, x.owner, x.runID, art.wiringFindings); n > 0 {
						e.log.Info("relmap", "wiring_findings_promoted", "deterministic cross-layer wiring findings promoted at zero LLM tokens", "owner", x.owner, "run_id", x.runID, "count", n)
					}
				}
			}
		} else {
			e.MarkStage(x.owner, x.runID, store.StageScripts, store.StageSkipped, "no mechanical checks ran for this run")
		}
		// Repo survey (TODO T-H.22): the inventory plus
		// relation map for the repo's pinned commit, cached
		// per commit in the survey store. Its folded section
		// joins the material after the routed checks section,
		// and its stages are marked inside surveySection. A
		// survey failure never fails the run. A diff run
		// skips this: its material already carries the head
		// commit's survey context (diff_material.go), and a
		// second survey of the default branch would describe
		// a different commit than the change under review.
		if x.isDiffRun {
			e.MarkStage(x.owner, x.runID, store.StageSurvey, store.StageSkipped, "diff run: the survey rides in the diff material")
			e.MarkStage(x.owner, x.runID, store.StageRelation, store.StageSkipped, "diff run: relations ride in the diff material")
		} else {
			x.content += e.h().SurveySection(x.owner, x.userID, x.runID, surveysvc.RepoSourceOf(x.sourceType, x.source, companionType, companionSource))
		}
		// Owner learnings (TODO T-H.22 wave 3): the repo's
		// standing notes join the material for repo runs, so
		// the owner's earlier corrections are in front of
		// every critic. A diff run already carries them as
		// its material's fourth section, so it is not
		// injected twice.
		if !x.isDiffRun {
			if section := e.h().LearningsSectionFor(x.owner, x.sourceType, x.source, companionType, companionSource); section != "" {
				x.content += section
			}
		}
	} else {
		e.MarkStage(x.owner, x.runID, store.StageScripts, store.StageSkipped, "a resume pass does not rerun the repo gates")
		e.MarkStage(x.owner, x.runID, store.StageSurvey, store.StageSkipped, "a resume pass does not rebuild the survey")
		e.MarkStage(x.owner, x.runID, store.StageRelation, store.StageSkipped, "a resume pass does not rebuild the relation map")
	}
	name := x.source
	if x.sourceType == "text" {
		name = "inline-text"
	}
	capBytes := int(e.cfg.MaxUploadBytes)
	if e.cfg.MaxUploadBytes > int64(^uint(0)>>1) {
		capBytes = int(^uint(0) >> 1)
	}
	e.MarkStage(x.owner, x.runID, store.StageFlatten, store.StageRunning, "stripping the material to text blocks")
	blocks, err := flatten.FlattenText(name, x.content, capBytes)
	if err != nil {
		if !x.attemptCurrent() {
			return true
		}
		e.MarkStage(x.owner, x.runID, store.StageFlatten, store.StageFailed, "the material could not be stripped to text")
		e.failRunForAttempt(x.owner, x.runID, x.myAttempt, "flatten", err, x.sourceType, x.source)
		return true
	}
	for _, b := range blocks {
		x.assembled.WriteString(b.Text)
		x.assembled.WriteString("\n")
	}
	e.MarkStage(x.owner, x.runID, store.StageFlatten, store.StageDone, fmt.Sprintf("%d blocks", len(blocks)))
	// Router census (TODO T-H.21): the repo fetch counted the
	// files it walked; runs without a repo side get a one-item
	// census of their material itself, so every run's board
	// has a route line. The census is a record of the run,
	// never a gate on it: a store refusal lands the stage
	// done with "inventory unavailable" and a diag line.
	if x.runInventory == nil {
		x.runInventory = inventory.Build([]string{name})
	}
	if _, serr := e.runs.SetRunRoute(x.owner, x.runID, x.runInventory); serr != nil {
		e.log.Refuse("runs", "run_route_failed", "route inventory was not stored on the run", "owner", x.owner, "run_id", x.runID, "error", serr.Error())
		e.MarkStage(x.owner, x.runID, store.StageRoute, store.StageDone, "inventory unavailable")
	} else {
		e.MarkStage(x.owner, x.runID, store.StageRoute, store.StageDone, inventory.Summary(x.runInventory))
	}

	if !PanelConfigured(e.cfg) {
		if !x.attemptCurrent() {
			return true
		}
		if _, err := e.runs.UpdateRun(x.owner, x.runID, store.StatusBlocked, 10); err != nil {
			e.log.Refuse("runs", "run_update_failed", "blocked run state was not stored", "owner", x.owner, "run_id", x.runID, "error", err.Error())
		}
		e.log.Refuse("runs", "run_blocked_no_key", "run blocked: MiMo key is not configured; no panel call was made and no pass is claimed", "owner", x.owner, "run_id", x.runID)
		e.hub.Publish(progress.Event{RunID: x.runID, CriticID: 0, Percent: 10, Status: statusBlockedNoKey})
		return true
	}

	if !x.opts.resume {
		e.setRunState(x.owner, x.runID, store.StatusRunning, 30, "running")
	}
	// Baseline naming (TODO T-H.22): when this run's repo
	// already has a clean baseline, the baseline stage names
	// it as the panel starts, so the board shows the
	// comparison point the panel is judging against.
	e.h().MarkBaselineStage(x.owner, x.runID)
	// Stamp the rulebook the panel is about to judge against
	// (PLAN S13, TODO T-E.3): the stamp lands when the panel
	// runs, so a run the panel never judged (blocked, or a boot
	// whose bundle failed validation) keeps the empty hash and
	// its report says so.
	if e.h().Rulebook() != nil {
		if _, err := e.runs.SetRunRulebookHash(x.owner, x.runID, e.h().Rulebook().Stamp().RegistryHash); err != nil {
			e.log.Refuse("runs", "rulebook_stamp_failed", "rulebook stamp was not stored on the run", "owner", x.owner, "run_id", x.runID, "error", err.Error())
		}
	}
	// Chunked dispatch: the panel splits the material into
	// sections and runs the five critics per section, so an input
	// larger than one model call (the 47.9M character corpus)
	// is reviewed in full instead of truncating into nonsense.
	// The factory builds one runner per section, each framing
	// exactly its section; RunPanelChunked calls the factory
	// sequentially, so collecting the per-section token recorders
	// here needs no lock, and every critic call still lands its
	// own usage entry. A material that fits in one section builds
	// exactly one runner over the whole text, identical to the
	// pre-chunking path.
	return false
}

// execPreparePanel is the panel preparation stage: it
// assembles the judged material, stamps the judging
// profile, opens the run token budget, resolves the
// provider route (registering the per-run panel settings
// and the record's provider stamps), and takes the local
// panel slot when this execution will serve locally. It
// returns true when the execution has ended (a provider
// refusal landing).
func (e *Engine) execPreparePanel(x *runExecution) bool {
	x.material = x.assembled.String()
	// Judging profile (TODO T-H.16): resolved from the source
	// type and whether a companion source is linked to the
	// run. Stamped on the run beside
	// the rulebook hash so reports name the lens set in force.
	if rec, gerr := e.runs.GetRun(x.owner, x.runID); gerr == nil && rec.CompanionType != "" {
		x.paired = true
	}
	x.profile = panel.ProfileFor(x.sourceType, x.paired)
	if _, err := e.runs.SetRunProfile(x.owner, x.runID, string(x.profile)); err != nil {
		e.log.Refuse("runs", "profile_stamp_failed", "judging profile was not stored on the run", "owner", x.owner, "run_id", x.runID, "error", err.Error())
	}
	// Per-run token budget (David's decision, 2026-11-08):
	// one budget for the whole run, registered where the
	// per-section runners find it by run ID. Runners refuse
	// new calls once it trips, and the check right after the
	// panel returns fails the run if it was crossed.
	x.budget = &runTokenBudget{cap: e.cfg.MaxRunTokens}
	e.panelRunBudgets.Store(x.runID, x.budget)
	// The run's model settings ride the same pattern
	// (thinking switch, 2026-11-08): registered from the
	// record the creation path stamped, so a finish-panel
	// resume reruns its critics under the SAME model and
	// thinking mode the original panel used. A record with
	// no stamp (predating the switch) registers the config
	// resolution, which is what those runs ran under.
	x.route = e.resolveRunProvider(context.Background(), x.userID)
	if x.route.refusal != "" {
		// The endpoint guard refused the account's saved
		// provider endpoint at dispatch time (SSRF guard,
		// provider_endpoint_guard.go): the run fails plainly
		// here, before any call rides the refused endpoint and
		// before any server-route fallback can spend the
		// server's key in its place.
		e.failRun(x.owner, x.runID, "provider", errors.New(x.route.refusal), x.sourceType, x.source)
		return true
	}
	if x.route.name == provider.Server {
		// Visibility for the silent-fallback class (TODO
		// T-H.25): judging on the server route is normal for
		// accounts that chose it or saved nothing, but when the
		// run's account holds a saved non-server profile this
		// start path could not resolve, that is a fact worth
		// one diag line instead of a quiet wrong route.
		e.NoteServerRouteFallback(context.Background(), x.owner, x.userID)
	}
	if rec, gerr := e.runs.GetRun(x.owner, x.runID); gerr == nil {
		reg := panelRunSettings{model: rec.Model, thinking: rec.Thinking, route: x.route}
		if prof, saved := e.LoadProviderProfile(context.Background(), x.userID); saved {
			reg.fallback = prof.FallbackToLocal
		}
		if reg.model == "" {
			reg.model = e.cfg.MiMoModel
		}
		if reg.thinking == "" {
			reg.thinking = e.cfg.MiMoThinking
		}
		e.panelRunSettingsByRun.Store(x.runID, reg)
		x.settingsHeld = true
		// The record shows which provider produced the
		// findings beside the model and mode (provider
		// choice, 2026-11-09). Stamped at panel start from
		// the same resolved route the registry carries, so
		// the stamp and the dispatch can never disagree.
		if rec.Provider != x.route.name {
			if _, uerr := e.runs.SetRunProvider(x.owner, x.runID, x.route.name); uerr != nil {
				e.log.Refuse("runs", "provider_stamp_failed", "the run's provider stamp was not stored", "owner", x.owner, "run_id", x.runID, "error", uerr.Error())
			}
		}
		// The judge route stamp (judge route switch,
		// 2026-11-14): beside the provider stamp, the switch
		// position this run's server route resolved through,
		// so the record proves which route judged it. Only
		// server-route runs carry one; a profile run's
		// provider stamp already tells its story.
		if x.route.judgeRoute != "" && rec.JudgeRoute != string(x.route.judgeRoute) {
			if _, uerr := e.runs.SetRunJudgeRoute(x.owner, x.runID, string(x.route.judgeRoute)); uerr != nil {
				e.log.Refuse("runs", "judge_route_stamp_failed", "the run's judge route stamp was not stored", "owner", x.owner, "run_id", x.runID, "error", uerr.Error())
			}
		} else if x.route.judgeRoute == "" && rec.JudgeRoute != "" {
			// A positionless route (an account profile:
			// the profile path never carries a switch
			// position) following an attempt that carried
			// a position: the standing stamp names the
			// EARLIER attempt's route, not this one's,
			// and readers of the record (the failure
			// classifier's locality half above all) would
			// credit this attempt with it, so a wholly
			// remote stop on the profile route took the
			// local kind and wording off a stale "local"
			// stamp (gate fix round 11, 2026-12-05). The
			// repair is here, at the stamp site, not in
			// the readers: the record now names the
			// current attempt's truth or nothing.
			if _, uerr := e.runs.SetRunJudgeRoute(x.owner, x.runID, ""); uerr != nil {
				e.log.Refuse("runs", "judge_route_stamp_failed", "the run's stale judge route stamp was not cleared", "owner", x.owner, "run_id", x.runID, "error", uerr.Error())
			}
		}
		if x.route.model != "" && rec.Model != x.route.model {
			if _, uerr := e.runs.SetRunModel(x.owner, x.runID, x.route.model); uerr != nil {
				e.log.Refuse("runs", "model_stamp_failed", "the run's resolved model stamp was not stored", "owner", x.owner, "run_id", x.runID, "error", uerr.Error())
			} else {
				e.log.Info("runs", "run_model_resolved", "stamped resolved judge model on run record", "owner", x.owner, "run_id", x.runID, "model", x.route.model)
			}
		}
		// The reply budget stamp (calibration fix pack,
		// 2026-11-11): the output ceiling this run's critic
		// calls run under, recorded beside the provider so a
		// truncated-looking run can be read against the room
		// its critics actually had. Only the routes whose
		// ceiling this build sets are stamped; any other
		// route keeps zero, "not recorded".
		replyBudget := 0
		switch {
		case x.route.name == provider.Local || x.route.judgeRoute == judgeroute.Local:
			replyBudget = e.cfg.LocalPanelReplyTokens
		case x.route.name == provider.Server:
			replyBudget = mimo.DefaultMaxTokens
		}
		if replyBudget > 0 && rec.ReplyTokens != replyBudget {
			if _, uerr := e.runs.SetRunReplyTokens(x.owner, x.runID, replyBudget); uerr != nil {
				e.log.Refuse("runs", "reply_tokens_stamp_failed", "the run's reply budget stamp was not stored", "owner", x.owner, "run_id", x.runID, "error", uerr.Error())
			}
		}
	}
	// The pack pipeline (Lane D, pack-fed program,
	// 2026-12-09): with the route resolved and stamped, a
	// repo run's material is rebuilt as an audit pack and
	// its slices become the dispatch (or the run is labeled
	// legacy, or settles on a named refusal). The hook runs
	// before the local panel slot below is taken, so a
	// refusal never holds the slot.
	if e.execPackPipeline(x) {
		return true
	}
	// One panel at a time on the local judge (calibration fix
	// pack, 2026-11-11): a run that will serve its panel on
	// the local judge takes the local panel slot for its
	// whole panel phase, verification and gap audit
	// included, so no second locally judged panel can
	// interleave its calls on the single-slot server. That
	// is the local route, a server-route run whose judge
	// route switch sits on the local position, and (gate
	// fix round 9, 2026-12-05; arming matched to the
	// pre-check in round 10) a failover-armed stamped run
	// whose units all start on the local fallback judge;
	// executionServesLocally carries the rule and names
	// the mid-panel remainder it cannot cover.
	if e.executionServesLocally(x.owner, x.runID, x.route) {
		x.releaseLocalPanel = e.acquireLocalPanel(x.owner, x.runID, x.myAttempt)
	}
	return false
}

// execPrepareCheckpointing is the checkpoint preparation
// stage: it initializes the execution's checkpoint sets and
// store-loss accounting and adopts the standing counts a
// predecessor execution left on the record.
func (e *Engine) execPrepareCheckpointing(x *runExecution) {
	// Per-critic progress (David's standing spec: a live
	// overall bar plus one bar per critic): the panel reports
	// every critic start and section return, and each report
	// is written onto the run record as it happens, so the
	// run detail's bars and the list card's compact bar read
	// recorded stage state, never an animation. The overall
	// percent maps the panel phase (30 to 95) onto the mean of
	// the five critics' real section shares.
	// Checkpoint wiring (TODO T-H.17c): each critic section's
	// gated findings land in the store the moment the section
	// finishes (panel.Options.OnCheckpoint, forwarded by
	// RunPanelChunked). A checkpoint store failure used to be
	// swallowed here while the final assembly skipped the
	// critic as checkpointed, so the finding was lost for
	// good (Critic 1 fix, 2026-12-04). Now storeFinding
	// returns its error, a failed checkpoint store parks the
	// finding (and any failed drop counts) in the unstored
	// sets below, and flushParked (defined right after this
	// wiring) settles them on EVERY exit from this function,
	// the final pass, the early token-cap return, and the
	// panic unwind alike: a finding leaves this function
	// stored, or counted in the run's finding_store_failed
	// drops with a refusal in the log, never silently
	// dropped.
	x.checkpointed = map[int]bool{}
	x.unstored = map[int][]panel.Finding{}
	x.unstoredDrops = map[int]map[string]int{}
	// executionDropLoss counts, per critic, this execution's
	// gate drop counts whose recording failed even in the
	// flush (gate fix round 4, 2026-12-05): they settle under
	// their own drop key (drop_record_failed), never inside
	// finding_store_failed, whose sentence is about panel
	// findings that could not be stored, and with the same
	// per-critic share discipline as the finding count, so
	// the total discharges on repair instead of ratcheting.
	x.executionDropLoss = map[int]int{}
	// executionEngineFailures counts this execution's
	// engine-precheck store failures (gate fix round 5,
	// 2026-12-05): they settle under the engine share, never
	// under critic 1. precheckRan records whether this
	// execution's precheck actually EVALUATED, the only
	// event that may discharge a standing engine share: a
	// precheck that ran but could not evaluate (engine
	// down, eval failed) is not an evaluation (gate fix
	// round 6, 2026-12-05), and the share carries
	// untouched, exactly like a plain resume's.
	// The standing store-loss count, read before this
	// execution judges anything (gate fix round 3,
	// 2026-12-04): the settle below is exact-set for THIS
	// execution, so without a carry, a repair resume whose
	// judge calls all fail fast (endpoint down, deadline,
	// quota) would write its own zero over the predecessor's
	// count and erase a loss it did not repair, and the run
	// would read complete with findings still missing. The
	// standing count rides every write from this execution
	// until the loss is actually repaired: every critic
	// that stood unfinished beside the count was re-judged
	// here, completed, and stored clean (when no critic
	// stood unfinished, the set this execution judged
	// stands in for it: the finish door's whole-set repair
	// of a count no single critic was marked for). A first
	// execution reads a zero standing count and nothing
	// changes.
	//
	// Round 4 (2026-12-05) makes the carry PER CRITIC: the
	// round-3 shape carried the whole standing count until
	// the whole-set repair test passed, so once one pending
	// critic was re-judged to completion, its superseded
	// loss was counted again beside its new pass's failures
	// (standing 4, the re-judge loses 1, the settle wrote 5,
	// then 6, then 7: the count ratcheted on every repair
	// attempt). The settle now writes per-critic shares
	// (SetRunFindingStoreFailures): a critic this execution
	// re-judged to completion has its standing share
	// discharged and replaced by this execution's own
	// failures for it, clean or not; a critic judged but not
	// completed, and a critic never re-judged, keep their
	// shares standing. Share 0 (the unattributed remainder)
	// still discharges only under the whole-set repair test
	// below. The bare total every reader reads is the sum
	// of the shares, written by the same store call.
	x.storeLossPending = map[int]bool{}
	// standingFindingShares is the standing count's
	// per-critic split, read with it (gate fix round 4,
	// 2026-12-05): the settle below discharges shares per
	// critic, so it must know whose the standing loss was.
	// The unattributed remainder (a total written before
	// per-critic accounting existed) folds into share 0 and
	// rides under the whole-set repair test below, the only
	// discharge it ever had.
	x.standingFindingShares = map[int]int{}
	x.standingDropShares = map[int]int{}
	// standingEngineShare is the engine precheck's share of
	// the standing count (gate fix round 5, 2026-12-05),
	// lifted out of the per-critic map at the read below: no
	// per-critic loop (the pending set, the discharge test)
	// may ever see it, because no panel critic can repair an
	// engine loss; only a re-run precheck settles it.
	// fullSeatedCritics is the run's full seated set, read
	// from the same record (gate fix round 7, 2026-12-05):
	// the coverage recount at the end of the execution
	// judges the merged receipts against this set, not
	// against this execution's own critics, so a resume
	// that seats only the failed critics cannot discharge
	// a coverage gap the done critics still owe. While
	// the full set is unknown (the read below failed and
	// the coverage block's settle-time re-read did too),
	// the recount still runs over this execution's set,
	// so its gap flag names what this pass can prove,
	// but the gap count is NOT written: the standing
	// count stands untouched, exactly as the two settle
	// closures treat their families (gate fix round 8,
	// 2026-12-05).
	// standingCountsKnown records whether this execution
	// actually holds the standing counts (gate fix round
	// 7, 2026-12-05). The shape this replaces fell back to
	// EMPTY standing share maps when the read below
	// failed, and the settle closures then rewrote both
	// accounting families from those empty maps through
	// the store's exact-set rewrite, deleting a
	// predecessor's standing losses (the engine share
	// included) this execution never repaired, while the
	// emission claimed the count was merely "not carried".
	// The carry is now marked unknown on a failed read,
	// and both settle closures re-read at settle time
	// through ensureStandingCounts and SKIP their store
	// write while the count stays unreadable: the
	// standing count survives untouched, and this
	// execution's own losses go unrecorded, the honest
	// price the emission names. (One consequence stands:
	// the precheck re-run decision above reads the
	// start-of-execution value, so an execution that
	// could not read the count does not re-run the
	// precheck for an engine share it cannot see; the
	// share itself survives for an execution that can.)
	x.standingCountsKnown = false
	if rec, gerr := e.readRunRecord(readPurposeStandingCounts, x.owner, x.runID); gerr != nil {
		// The read failure emits (gate fix round 4,
		// 2026-12-05): this read used to skip silently on
		// error, so an execution that carried nothing
		// because it could not READ the standing count was
		// indistinguishable from one that read a zero.
		// Round 7 adds the consequence above: the carry
		// stays unknown, and the settles below write
		// nothing while it does.
		e.log.Refuse("runs", "standing_store_count_read_failed", "the run record could not be read for the standing store-loss count; the settles read it again before writing and write nothing while it stays unreadable, so a predecessor's standing count is never erased unseen, and this execution's own store losses go unrecorded meanwhile", "owner", x.owner, "run_id", x.runID, "error", gerr.Error())
	} else {
		x.adoptStandingCounts(rec)
	}
	// ensureStandingCounts settles the carry question at
	// criticJudged and criticCompletedClean track this
	// execution's per-critic outcomes from the merged
	// results; criticStoreFailed is marked by flushParked
	// for every critic whose findings failed to store in a
	// flush. storeLossRepaired reads all three at write
	// time, so a flush that runs before the results land
	// (the token-cap branch, a panic unwind) conservatively
	// carries the standing count.
	x.criticJudged = map[int]bool{}
	x.criticCompletedClean = map[int]bool{}
	x.criticStoreFailed = map[int]bool{}
	// executionFindingFailures is this execution's own
	// store-loss count per critic: the flush's parked
	// failures land under their critic, and the two later
	// folds (the engine precheck's refused promotions and
	// the gap audit's refused stores) land under critic 1,
	// whose pass both stages belong to. The settle combines
	// it with the standing shares; executionStoreFailures
	// above stays the execution's plain sum for the
	// single-mode landing check.
	x.executionFindingFailures = map[int]int{}
}

// execPrepareDispatch is the dispatch preparation stage:
// it builds the progress tracker, stores the run's
// languages for the panel prompts, and opens the panel
// context with its run cancel registered.
func (e *Engine) execPrepareDispatch(x *runExecution) {
	x.tracker = newCriticTrackerSized(x.seats())
	if len(x.critics) > 0 {
		// A restricted or single-critic execution seats a
		// subset: the tracker renders progress for exactly
		// the seated critics, so the record never grows
		// phantom panel members mid-flight (release 1.8.0).
		x.tracker = newCriticTrackerSeated(x.critics)
	}

	// Panel execution runs on the panel budget, not the
	// per-request timeout: sections run sequentially and a
	// corpus-scale run cannot finish inside RequestTimeout.
	if x.runInventory != nil && len(x.runInventory.ByLanguage) > 0 {
		langs := make([]string, 0, len(x.runInventory.ByLanguage))
		for _, c := range x.runInventory.ByLanguage {
			langs = append(langs, c.Key)
		}
		e.panelRunLanguages.Store(x.runID, langs)
		x.langsHeld = true
	}
	x.ctx, x.cancel = context.WithTimeout(context.Background(), e.cfg.PanelTimeout())
	// The unregister is deferred only when the registration
	// stands (gate fix round 6, 2026-12-05): a refused
	// registration means a successor owns the entry, and a
	// deferred unregister from this superseded execution
	// must never run against it (the attempt-owned
	// unregister would spare it, but the defer itself is
	// the wrong shape: this execution registered nothing).
	x.cancelRegistered = e.registerRunCancel(x.runID, x.myAttempt, x.cancel)
}

// execDispatchPanel is the panel dispatch stage: it
// routes the risk lanes, runs the rule engine precheck,
// dispatches the panel over the material, and settles the
// panel's own bookkeeping (coverage receipts, token logs,
// the token-cap branch, and the resume merge of
// checkpointed results). It returns true when the
// execution has ended (a superseded stand-down or a
// failure landing inside the stage).
func (e *Engine) execDispatchPanel(x *runExecution) bool {
	concurrency := e.cfg.PanelConcurrency
	if x.route.sequential {
		concurrency = 1
	}
	langs := e.languagesForRun(x.runID)
	for _, pass := range panel.PlanPasses(x.profile).Passes {
		sysPrompt := pass.SystemPromptSized(e.h().Rulebook(), x.seats())
		if e.cfg.CompactRulebook {
			sysPrompt = pass.CompactSystemPromptSized(e.h().Rulebook(), x.seats(), langs)
		}
		fp := panel.PrefixFingerprint(sysPrompt)
		e.log.Info("panel", "panel_prefix_fingerprint", "panel prompt prefix fingerprint for this run and pass", "owner", x.owner, "run_id", x.runID, "pass", pass.Name, "fingerprint", fp)
		e.log.Info("panel", "panel_prompt_built", "assembled pass system prompt", "owner", x.owner, "run_id", x.runID, "pass", pass.Name, "compact", e.cfg.CompactRulebook, "languages", strings.Join(langs, ","), "prompt_chars", len(sysPrompt), "fingerprint", fp)
	}
	// Coverage receipts (TODO T-H.26 pattern 3): the
	// collector rides the panel options; after the panel
	// returns, its receipts land on the run record and any
	// gap is flagged below.
	x.coverage = panel.NewCoverageSet()
	// T-H.41 Risk Lanes: deterministic intake scoring and lane routing.
	th := riskscore.DefaultThresholds()
	if e.cfg.RiskMediumMax > 0 {
		th.LowMax = e.cfg.RiskLowMax
		th.MediumMax = e.cfg.RiskMediumMax
	}
	pol := laneroute.DefaultPolicy()
	if nl := e.cfg.RiskNeverLightList(); len(nl) > 0 {
		pol.NeverLightSurfaces = nl
	}
	pol.CohortRepos = e.cfg.RiskCohortRepoList()
	pol.CohortAuthors = e.cfg.RiskCohortAuthorList()
	if e.cfg.RiskVetoDelayHours > 0 {
		pol.VetoDelayHours = e.cfg.RiskVetoDelayHours
	}
	rs := riskscore.Score(riskscore.Input{Material: x.material, SourceType: x.sourceType, Source: x.source}, th, e.log)
	reqMode := store.RunModePanel
	if len(x.critics) == 1 {
		reqMode = store.RunModeSingle
	}
	dec := laneroute.Route(rs, x.source, x.owner, reqMode, pol, e.log)
	var rlFactors []store.RiskLaneFactor
	for _, fc := range rs.Factors {
		rlFactors = append(rlFactors, store.RiskLaneFactor{Name: fc.Name, Weight: fc.Weight, Detail: fc.Detail})
	}
	rlRec := &store.RiskLaneRecord{
		Score: dec.Score, Band: string(dec.Band), Lane: string(dec.Lane),
		EffectiveMode: dec.EffectiveMode, AdversarialVerify: dec.AdversarialVerify,
		Overridden: dec.Overridden, OverrideReason: dec.OverrideReason,
		Surfaces: rs.Surfaces, Factors: rlFactors,
		CohortMatched: dec.CohortMatched, Shadow: dec.Shadow, Rule: dec.Rule,
		FormatVersion: 1,
	}
	if _, rerr := e.runs.SetRunRiskLane(x.owner, x.runID, rlRec); rerr != nil {
		e.log.Refuse("runs", "risk_lane_stamp_failed", "risk lane record was not stored", "owner", x.owner, "run_id", x.runID, "error", rerr.Error())
	}
	if e.cfg.RiskLanesEnabled && !x.opts.resume && dec.Lane == laneroute.LaneLight && len(x.critics) != 1 {
		x.critics = []int{1}
		e.log.Info("runs", "risk_lane_applied", "light risk lane routed run to single critic",
			"owner", x.owner, "run_id", x.runID, "score", dec.Score, "band", string(dec.Band), "lane", string(dec.Lane))
	}

	// Effective mode stamp (Critic 1 fix, 2026-12-04): the
	// record's Mode must say what will actually run, stamped
	// here, before dispatch, beside the risk lane record
	// above. The light lane could cut a panel run to one
	// critic while the record still said panel, and the MCP
	// verdict gate then certified the one critic's outcome
	// as a full panel verdict. Creation stamped the
	// requested mode; when routing changed it, the record is
	// restamped to the effective mode. A resume never
	// restamps: its critic set is the rerun set, not the
	// run's mode. (The judge route and model stamps are a
	// separate lane's concern; this stamp touches Mode only.)
	if !x.opts.resume {
		effective := store.RunModePanel
		if len(x.critics) == 1 {
			effective = store.RunModeSingle
		}
		if rec, gerr := e.readRunRecord(readPurposeModeStamp, x.owner, x.runID); gerr != nil {
			// The read failure emits like its sibling write
			// failures (gate fix round 2, 2026-12-04): a
			// silent skip here left a mis-stamped mode
			// indistinguishable from a correct one.
			e.log.Refuse("runs", "run_mode_read_failed", "the run record could not be read for the effective mode stamp; dispatch continues with the creation-stamped mode", "owner", x.owner, "run_id", x.runID, "error", gerr.Error())
		} else if rec.ModeOrPanel() != effective {
			if merr := e.setRunMode(x.owner, x.runID, effective); merr != nil {
				e.log.Refuse("runs", "run_mode_stamp_failed", "effective mode was not stamped on the run before dispatch", "owner", x.owner, "run_id", x.runID, "mode", effective, "error", merr.Error())
			} else {
				e.log.Info("runs", "run_mode_stamped", "the run's effective mode was stamped before dispatch: routing changed what will run, and the record now says so", "owner", x.owner, "run_id", x.runID, "mode", effective, "requested_mode", rec.ModeOrPanel())
			}
		}
	}

	var sectionCritics func(sec panel.Section, pass panel.Pass) []int
	if e.cfg.RiskRouting && (len(x.critics) == 0 || len(x.critics) > 1) {
		var rm *relmap.RelMap
		if v, ok := e.panelRunRelMaps.Load(x.runID); ok {
			rm, _ = v.(*relmap.RelMap)
		}
		// The routed set is intersected with THIS execution's
		// seated critics (gate fix round, 2026-12-04): the
		// closure used to return critic 1 for a low-risk unit
		// on any multi-critic execution, including a resume
		// whose rerun set is {3, 5}. Critic 1 was called, its
		// result was discarded before the coverage receipts
		// (it is not in the merged index), the seating could
		// never be satisfied, and the run read incomplete
		// forever with no door able to repair it. Routing may
		// narrow the seated set; it may never seat a critic
		// outside it.
		seatedSet := x.critics
		if len(seatedSet) == 0 {
			seatedSet = []int{1, 2, 3, 4, 5}
		}
		seatedHas := make(map[int]bool, len(seatedSet))
		for _, id := range seatedSet {
			seatedHas[id] = true
		}
		sectionCritics = func(sec panel.Section, pass panel.Pass) []int {
			switch decideRiskRoute(rm, sec, seatedHas) {
			case riskRouteSkipped:
				e.log.Info("panel", "panel_risk_route_skipped", "low-risk file could not be routed to critic 1: critic 1 is not seated in this execution, so the seated critics judge the unit",
					"owner", x.owner, "run_id", x.runID, "file", sec.Label, "pass", pass.Name, "risk", string(relmap.RiskLow))
				return nil
			case riskRouteToCritic1:
				e.log.Info("panel", "panel_risk_routed", "low-risk file routed to single critic",
					"owner", x.owner, "run_id", x.runID, "file", sec.Label, "pass", pass.Name, "risk", string(relmap.RiskLow), "critics", 1)
				return []int{1}
			}
			return nil
		}
	}
	// Rule engine precheck (TODO T-I.9): deterministic
	// findings are promoted onto the run before the panel at
	// zero LLM tokens, and the panel material gains the
	// suppression list so critics do not re-report them. It
	// runs after risk lane scoring so the scorer sees the
	// run's own material only, and it is skipped on resume
	// (the first pass already promoted its findings). One
	// exception (gate fix round 5, 2026-12-05): a resume
	// whose record still carries a standing ENGINE share
	// re-runs the precheck, because that share is the count
	// of engine findings a predecessor lost at the store,
	// and the finish door launches only resume executions:
	// without the re-run, no execution could ever repair
	// the loss and the count would strand forever. The
	// re-run is safe: the precheck is deterministic and
	// dedupes against the findings already standing, so it
	// stores only what is still missing.
	if !x.opts.resume || x.standingEngineShare > 0 {
		// The attempt guard is checked BEFORE the precheck
		// runs (gate fix round 4, 2026-12-05): this block
		// used to be the first store on the post-fetch path
		// with no guard in front of it, so a run reaped
		// during its fetch or during the local-panel
		// acquire wait promoted its engine findings as a
		// zombie, and the successor promoted them again.
		// The precheck's own store loop re-checks the same
		// guard before every store.
		if !x.attemptCurrent() {
			return true
		}
		precheck := e.runEnginePrecheck
		if e.enginePrecheck != nil {
			precheck = e.enginePrecheck
		}
		// precheckRan takes the precheck's own evaluated
		// report (gate fix round 6, 2026-12-05): this used
		// to be set true unconditionally before the call,
		// so a repair resume whose engine was down or whose
		// eval failed "ran" the precheck on paper and the
		// settle discharged the standing engine share for
		// findings nothing re-promoted, landing the run
		// complete with the loss invisible and, the share
		// gone, no later resume ever re-running the
		// precheck for that run. A non-evaluating precheck
		// now leaves precheckRan false and the settle
		// carries the share untouched.
		var precheckEvaluated bool
		suppression, precheckStoreFailures, precheckEvaluated := precheck(x.ctx, x.owner, x.runID, x.sourceType, x.engineSnapshotSource, x.attemptCurrent)
		x.precheckRan = precheckEvaluated
		// The precheck's store failures fold into this
		// execution's settled finding_store_failed total
		// (gate fix round 3, 2026-12-04): a promoted engine
		// finding the store refused is a finding the run
		// is missing, and a run that landed done and
		// complete without it would mint its verdict from
		// a subset it cannot see. Since gate fix round 5
		// (2026-12-05) they fold under the ENGINE share
		// through noteEngineStoreFailures, not under
		// critic 1: the panel discharge must never clear
		// a loss only the precheck can repair.
		x.noteEngineStoreFailures(precheckStoreFailures)
		if suppression != "" {
			x.material += suppression
			if len(x.packSections) > 0 {
				// Pack-fed dispatch (Lane D): the suppression
				// text is not slice material, so it rides as
				// one trailing section whose slice map entry
				// is 0 (no slice): findings from it can never
				// be attributed to a slice they did not come
				// from.
				x.packSections = append(x.packSections, panel.Section{Label: "engine precheck suppressions", Text: suppression})
				x.packSectionSlices = append(x.packSectionSlices, 0)
			}
		}
	}

	// The last currency check before the panel spends
	// anything (gate fix round 3, 2026-12-04): a run reaped
	// during its fetch or precheck, the windows where no
	// cancel was registered yet, stops here instead of
	// judging material its successor attempt owns.
	if !x.attemptCurrent() {
		return true
	}

	x.results, x.panelErr = panel.RunPanelChunked(x.ctx, x.panelRunnerFor, panel.Options{
		Material: x.material, Log: e.log, Concurrency: concurrency,
		PanelSize:       x.seats(),
		Sections:        x.packSections,
		Rulebook:        e.h().Rulebook(),
		Profile:         x.profile,
		MaxSectionChars: e.panelSectionChars(),
		FileSections:    e.panelFileSections(),
		Progress:        x.onProgress,
		OnCheckpoint:    x.onCheckpoint,
		CriticIDs:       x.critics,
		SectionCritics:  sectionCritics,
		RequireScenario: true,
		Coverage:        x.coverage,
		// Deadline split (Critic 1 and Critic 4 fix,
		// 2026-12-04): per-call and per-unit budgets from
		// config, nested inside the whole-run context above.
		CallTimeout: e.cfg.PanelCallTimeout(),
		UnitTimeout: e.cfg.PanelUnitTimeout(),
	})
	x.cancel()

	// The panel has returned; everything below is terminal
	// bookkeeping (gate fix round 3, 2026-12-04). A reaped
	// execution whose cancel arrived mid-panel stands down
	// here, before the coverage write: the retry owns the
	// record now.
	if !x.attemptCurrent() {
		return true
	}

	// Coverage receipts land on the run record before any
	// terminal bookkeeping (TODO T-H.26 pattern 3). A gap
	// (material a seated critic never judged) also records
	// a coverage_gap count in the run's drops, which is
	// where reports render their unproven bucket: the flag
	// is visible on every report of the run, not only in
	// the server log. The panel already joined a
	// CoverageError into panelErr, so the run's failure
	// handling treats a fully unjudged panel exactly like
	// a failed one.
	{
		// The gap count's carry gate (gate fix round 8,
		// 2026-12-05): the recount below seats its grid
		// from fullSeatedCritics, which only a successful
		// standing read populates. While the count stays
		// unreadable, the recount falls back to this
		// execution's own seated set, and its exact-set
		// write would delete a predecessor's standing
		// coverage_gap over tail units this pass never
		// seated the owing critics for: the round-7
		// discharge defect re-entering through the
		// read-failure door, for the one count the
		// round-7 carry gate did not cover. So the block
		// settles the carry question first, exactly as
		// the two settle closures do: a successful
		// re-read here also adopts the full set the
		// recount seats from; while the count stays
		// unreadable, the recount still runs (its gap
		// flag names what this pass can prove) but the
		// gap count is not written, and the standing
		// count stands untouched.
		coverageCarryKnown := x.ensureStandingCounts()
		receipts := x.coverage.Receipts()
		entries := make([]store.CoverageEntry, 0, len(receipts))
		for _, r := range receipts {
			entries = append(entries, store.CoverageEntry{
				Section: r.Section, Pass: r.Pass, Critic: r.Critic,
				Findings: r.Findings, FormatVersion: r.FormatVersion,
			})
		}
		// A resume merges its receipts over the stored ones
		// per (section, pass, critic) cell instead of
		// replacing them (gate fix round, 2026-12-04):
		// SetRunCoverage replaces the whole set, so a resume
		// used to erase the first pass's proof for the kept
		// critics, and the record could no longer show who
		// judged what. This execution's receipt wins its
		// cell; every other stored cell stands. The gap
		// count below is recomputed from the MERGED
		// receipts against the run's full seated set (gate
		// fix round 7, 2026-12-05): the receipts are the
		// run's cumulative proof, and the count must say
		// what the proof still lacks, not what this one
		// pass happened to seat. The reduction count stays
		// per execution: it describes this pass's routing.
		//
		// The merge belongs to resume executions ONLY (gate
		// fix round 2, 2026-12-04): a from-start execution
		// re-judges every seated critic and the retry that
		// launched it cleared their findings, so merging
		// would leave stored receipts attesting judgments
		// whose findings no longer exist, and
		// criticsOwingCoverage would localize debt against
		// them. A from-start execution replaces the stored
		// set with its own receipts (and the from-start
		// retry clears the stored set up front, in
		// run_retry.go). A read failure on the merge path
		// emits like its sibling write failures and falls
		// back to this execution's receipts alone.
		if x.opts.resume {
			cur, gerr := e.readRunRecord(readPurposeCoverageMerge, x.owner, x.runID)
			if gerr != nil {
				e.log.Refuse("runs", "run_coverage_read_failed", "the run record could not be read for the coverage receipt merge; this execution's receipts are stored on their own", "owner", x.owner, "run_id", x.runID, "error", gerr.Error())
			} else if len(cur.Coverage) > 0 {
				type cell struct {
					section int
					pass    string
					critic  int
				}
				fresh := make(map[cell]store.CoverageEntry, len(entries))
				for _, e := range entries {
					fresh[cell{e.Section, e.Pass, e.Critic}] = e
				}
				merged := make([]store.CoverageEntry, 0, len(cur.Coverage)+len(entries))
				for _, e := range cur.Coverage {
					k := cell{e.Section, e.Pass, e.Critic}
					if f, ok := fresh[k]; ok {
						merged = append(merged, f)
						delete(fresh, k)
					} else {
						merged = append(merged, e)
					}
				}
				for _, e := range entries {
					if _, ok := fresh[cell{e.Section, e.Pass, e.Critic}]; ok {
						merged = append(merged, e)
					}
				}
				entries = merged
			}
		}
		if _, err := e.runs.SetRunCoverage(x.owner, x.runID, entries); err != nil {
			e.log.Refuse("runs", "run_coverage_failed", "coverage receipts were not stored on the run", "owner", x.owner, "run_id", x.runID, "error", err.Error())
		}
		plan := panel.PlanPasses(x.profile)
		passNames := make([]string, 0, len(plan.Passes))
		for _, p := range plan.Passes {
			passNames = append(passNames, p.Name)
		}
		seated := x.critics
		if len(seated) == 0 {
			seated = []int{1, 2, 3, 4, 5}
		}
		// The recount splits the material the same way the
		// run itself did (Critic 1 fix, 2026-12-04): with
		// file sections on, the run judged one section per
		// file, and recounting with the size split invented
		// a different grid whose cells no receipt could
		// ever fill.
		var sections []panel.Section
		if e.panelFileSections() {
			sections = panel.SplitSectionsByFile(x.material, e.panelSectionChars())
		} else {
			sections = panel.SplitSections(x.material, e.panelSectionChars())
		}
		sectionCount := len(sections)
		// The gap count is state, not an event: it is set
		// exactly (SetRunDropCount) from the recount below,
		// so a resume that closes a gap clears the flag its
		// first pass set, and a stale accumulated count
		// would mark a completed panel incomplete forever.
		// The completeness predicate reads coverage_gap.
		//
		// The recount (gate fix round 7, 2026-12-05) runs
		// over the MERGED receipts against the run's full
		// seated set. The shape it replaces computed the
		// count from a fresh CoverageSet holding only THIS
		// execution's receipts and seated critics, while
		// the receipts themselves merged cumulatively:
		// a first pass whose run context died at a section
		// boundary left tail sections with no receipts for
		// anyone, the done critics were marked done, the
		// finish door's rerun set named only the failed
		// critic (its owing test localizes only units
		// present in the receipts with exactly one critic
		// missing), and the resume then computed zero gaps
		// over its own seat set and deleted coverage_gap,
		// landing the run complete over tail sections the
		// done critics never judged. The merged recount
		// seats every unit of the split with the set the
		// run owes for it (the routed set when risk routing
		// narrows the unit against the full set, else the
		// full set), so the count stands until the merged
		// receipts actually cover the grid, and discharges
		// in the same recount once they do.
		recountSeated := seated
		if len(x.fullSeatedCritics) > 0 {
			union := make(map[int]bool, len(seated)+len(x.fullSeatedCritics))
			for _, id := range seated {
				union[id] = true
			}
			for _, id := range x.fullSeatedCritics {
				union[id] = true
			}
			if len(union) > len(seated) {
				recountSeated = make([]int, 0, len(union))
				for id := range union {
					recountSeated = append(recountSeated, id)
				}
				sort.Ints(recountSeated)
			}
		}
		mergedCoverage := panel.NewCoverageSet()
		for _, e := range entries {
			mergedCoverage.Record(panel.CoverageReceipt{
				Section: e.Section, Pass: e.Pass, Critic: e.Critic,
				Findings: e.Findings, FormatVersion: e.FormatVersion,
			})
		}
		{
			var rm *relmap.RelMap
			if e.cfg.RiskRouting {
				if v, ok := e.panelRunRelMaps.Load(x.runID); ok {
					rm, _ = v.(*relmap.RelMap)
				}
			}
			recountHas := make(map[int]bool, len(recountSeated))
			for _, id := range recountSeated {
				recountHas[id] = true
			}
			for _, sec := range sections {
				for _, passName := range passNames {
					expected := recountSeated
					if e.cfg.RiskRouting && len(recountSeated) > 1 {
						if decideRiskRoute(rm, sec, recountHas) == riskRouteToCritic1 {
							expected = []int{1}
						}
					}
					mergedCoverage.RecordSeating(sec.Index+1, passName, expected)
				}
			}
		}
		gaps := mergedCoverage.Gaps(sectionCount, passNames, recountSeated)
		if len(gaps) > 0 {
			e.log.Warn("runs", "coverage_gap_flag", "coverage receipts have gaps: some material was never judged by every seated critic", "owner", x.owner, "run_id", x.runID, "gaps", len(gaps))
		}
		// The write itself is gated on the known carry
		// (gate fix round 8, 2026-12-05; see the head of
		// this block): while the standing count is
		// unreadable, len(gaps) is this pass's subset
		// view, not the run's debt, and writing it would
		// erase the standing count unseen.
		if coverageCarryKnown {
			if err := e.setRunDropCount(x.owner, x.runID, "coverage_gap", len(gaps)); err != nil {
				e.log.Refuse("runs", "run_coverage_gap_failed", "coverage gap count was not recorded on the run", "owner", x.owner, "run_id", x.runID, "error", err.Error())
			}
		}
		// Reductions ride the same drops record (Critic 1
		// fix, 2026-12-04): a unit risk routing seated with
		// fewer critics than the run's full set is reported
		// as a coverage_reduced count beside the receipts,
		// so the report shows the panel judged some material
		// with fewer eyes instead of pretending full
		// coverage.
		reds := x.coverage.Reductions(seated)
		if len(reds) > 0 {
			e.log.Warn("runs", "coverage_reduced_flag", "coverage was reduced on some units: risk routing seated fewer critics than the run's full set", "owner", x.owner, "run_id", x.runID, "units_reduced", len(reds))
		}
		if err := e.setRunDropCount(x.owner, x.runID, "coverage_reduced", len(reds)); err != nil {
			e.log.Refuse("runs", "run_coverage_reduced_failed", "coverage reduction count was not recorded on the run", "owner", x.owner, "run_id", x.runID, "error", err.Error())
		}
	}

	// Token logs land before any terminal bookkeeping, so the
	// spend of a run that is about to fail (including on the
	// token cap) is recorded like any other run's.
	for _, recorder := range x.recorders {
		for _, entry := range recorder.all() {
			if entry.Model == "" || entry.Model == "unknown" {
				entry.Model = e.cfg.MiMoModel
			}
			if err := e.runs.AddTokenLog(entry); err != nil {
				e.log.Refuse("runs", "token_log_failed", "token log was not stored", "owner", x.owner, "run_id", x.runID, "error", err.Error())
			}
		}
	}

	// Token cap (David's decision, 2026-11-08): a run that
	// crossed its per-run token cap is failed with a plain
	// reason naming the cap, however the panel itself ended.
	// Partial findings stand in the store next to the reason,
	// exactly as they do for a partial panel failure; the run
	// is never quietly truncated into a pass. The stop also
	// carries the machine-readable failure kind
	// (store.FailureKindTokenBudget) on the run record, set
	// before the failure lands: the finish-panel path reads
	// it and refuses to resume a cap-stopped run, because
	// rerunning failed critics against the same cap would
	// just spend into the same wall.
	//
	// The stamp takes the landing gate (gate fix round 11,
	// 2026-12-05): it used to be the one failure-kind write
	// that preceded its handled check, where the quota and
	// timeout stamps sit behind theirs inside
	// failRunForAttempt. An execution reaped to exhaustion
	// whose own spend crossed the cap during the panel
	// reached this branch on the number alone (exhaustion
	// never moves it) and stamped the kind onto the closed
	// record before failRunForAttempt refused by name; the
	// finish door reads the kind marker as authoritative
	// before every other check, so the closed run was
	// reclassified as a cap stop it never hit, its real
	// close (attempt exhaustion) unnamed. A stood-down
	// branch now skips the stamp and lets failRunForAttempt
	// refuse exactly as it already does; the parked-findings
	// settle above it is the execution's own accounting and
	// still runs.
	if x.budget.exceeded() {
		if !x.attemptCurrent() {
			return true
		}
		// Settle the parked checkpoint findings before the
		// failure lands (gate fix round, 2026-12-04): this
		// branch returns before the final pass, and failRun
		// starts the retry machinery synchronously, so the
		// finding_store_failed count must stand on the
		// record first or the parked findings vanish
		// uncounted.
		x.flushParked()
		if x.attemptLandsCurrent() {
			if _, kerr := e.runs.SetRunFailureKind(x.owner, x.runID, store.FailureKindTokenBudget); kerr != nil {
				e.log.Refuse("runs", "run_failure_kind_failed", "token cap failure kind was not stored", "owner", x.owner, "run_id", x.runID, "error", kerr.Error())
			}
		}
		e.failRunForAttempt(x.owner, x.runID, x.myAttempt, "panel", x.budget.err(), x.sourceType, x.source)
		return true
	}

	// The critics' final states land on the record before any
	// terminal bookkeeping, so a failed run keeps honest bars
	// (the critics that finished show done, the ones that did
	// not show failed at their real share) next to its reason.
	// A full panel reads them from the tracker; a restricted
	// run derives them from the results themselves. A
	// superseded execution writes none of them (gate fix
	// round 3, 2026-12-04).
	if !x.attemptCurrent() {
		return true
	}
	if x.opts.resume {
		// Resume path (TODO T-H.17d): the critics that passed
		// are not in results; their done states and findings
		// already stand on the record. Mark the rerun critics
		// from the fresh results and leave the rest untouched.
		if cur, gerr := e.runs.GetRun(x.owner, x.runID); gerr == nil {
			states := cur.Critics
			for _, r := range x.results {
				st := store.CriticState{ID: r.Critic.ID, Status: store.CriticDone, Percent: 100}
				if r.Err != nil {
					st.Status = store.CriticFailed
					st.Percent = 0
				}
				found := false
				for i := range states {
					if states[i].ID == r.Critic.ID {
						states[i] = st
						found = true
					}
				}
				if !found {
					states = append(states, st)
				}
			}
			doneCount := 0
			for _, st := range states {
				if st.Status == store.CriticDone {
					doneCount++
				}
			}
			pct := 30 + int(math.Round(0.65*float64(doneCount)/float64(x.seats())))
			// A resume whose critics all report done is one
			// step from the run's own done state, written
			// moments below: it must not leave a stale
			// terminal status standing behind it (TODO
			// T-H.17d, live lesson 2026-11-08: the record
			// landed "failed 31" because the run was
			// StatusFailed when the resume began and nothing
			// in this branch moved it back). When every
			// critic is done, carry the status to done with
			// the critic write; the setRunState below then
			// writes the same state again, harmlessly.
			//
			// The carry takes the landing gate (gate fix
			// round 11, 2026-12-05): a status write is a
			// landing-class write, not the execution's own
			// accounting, so the number-only guard at this
			// block's head does not cover it. A resume
			// execution reaped to exhaustion while it waited
			// (the local-panel acquire is an unbounded wait
			// and cancel registration happens later, so the
			// reap's cancel can miss the execution entirely,
			// and a repo resume's refetch precedes
			// registration too) has its attempt already
			// recorded and the run closed failed; the number
			// never moved, so it reaches this block, and
			// carrying the status here would flip the closed
			// record to done ahead of the first landing
			// gate, which then stands the execution down
			// with nothing restoring the failed status. The
			// critic states below still write: they are the
			// execution's own accounting, the class the
			// number-only guard covers.
			if doneCount == x.seats() && x.attemptLandsCurrent() {
				if _, err := e.runs.UpdateRun(x.owner, x.runID, store.StatusDone, pct); err != nil {
					e.log.Refuse("runs", "run_progress_failed", "resumed run state was not restored to done", "owner", x.owner, "run_id", x.runID, "error", err.Error())
				}
			}
			if _, err := e.runs.UpdateRunCritics(x.owner, x.runID, states, pct); err != nil {
				e.log.Refuse("runs", "run_progress_failed", "final critic state was not stored", "owner", x.owner, "run_id", x.runID, "error", err.Error())
			}
		}
	} else if len(x.critics) == 0 {
		x.tracker.finish(x.results)
		finalStates, finalMean := x.tracker.snapshot()
		if _, err := e.runs.UpdateRunCritics(x.owner, x.runID, finalStates, 30+int(math.Round(0.65*float64(finalMean)))); err != nil {
			e.log.Refuse("runs", "run_progress_failed", "final critic state was not stored", "owner", x.owner, "run_id", x.runID, "error", err.Error())
		}
	} else {
		finalStates := make([]store.CriticState, 0, len(x.results))
		for _, r := range x.results {
			st := store.CriticState{ID: r.Critic.ID, Status: store.CriticDone, Percent: 100}
			if r.Err != nil {
				st.Status = store.CriticFailed
				st.Percent = 0
			}
			finalStates = append(finalStates, st)
		}
		// The excluded critics' recorded states join the
		// final write (gate fix round 4, 2026-12-05): this
		// branch replaces the record's whole critic list
		// with the results' set, which is exactly how an
		// excluded critic's state used to be erased at the
		// landing, leaving four states for a five-seat panel.
		if _, err := e.runs.UpdateRunCritics(x.owner, x.runID, x.withPreserved(finalStates), 95); err != nil {
			e.log.Refuse("runs", "run_progress_failed", "final critic state was not stored", "owner", x.owner, "run_id", x.runID, "error", err.Error())
		}
	}

	// (Token logs were flushed above, before the token cap
	// check, so an over-cap run's spend is on the record.)

	// The merged results store their findings from here
	// (gate fix round 3, 2026-12-04): a superseded execution
	// stores none of them.
	return false
}

// execVerifyAndSettle is the evidence and verify stage:
// it stores the merged results' findings, settles the
// parked flush and the drop counts, resolves the panel
// error branches, and runs the verify stage and the gap
// audit over the panel's findings. It returns true when
// the execution has ended (a superseded stand-down or a
// failure landing inside the stage).
func (e *Engine) execVerifyAndSettle(x *runExecution) bool {
	if !x.attemptCurrent() {
		return true
	}
	for _, result := range x.results {
		x.criticJudged[result.Critic.ID] = true
		status := "done"
		if result.Err != nil {
			status = "failed"
		} else {
			x.anySuccess = true
			x.criticCompletedClean[result.Critic.ID] = true
		}
		e.hub.Publish(progress.Event{RunID: x.runID, CriticID: result.Critic.ID, Percent: 100, Status: status})
		if x.checkpointed[result.Critic.ID] {
			// Checkpointed at section time (TODO T-H.17c):
			// already in the store; storing again would
			// double the findings.
			if len(result.Findings) > 0 {
				x.anyFindings = true
			}
			continue
		}
		for _, f := range result.Findings {
			if err := x.storeFinding(result.Critic.ID, f); err != nil {
				x.checkpointMu.Lock()
				x.unstored[result.Critic.ID] = append(x.unstored[result.Critic.ID], f)
				x.checkpointMu.Unlock()
			}
			x.anyFindings = true
		}
	}

	// Flush the checkpoint store failures (Critic 1 fix,
	// 2026-12-04): findings and drop counts whose checkpoint
	// store failed were parked in the unstored sets instead
	// of being swallowed. They are settled now, in the final
	// pass, from the parked copies (never from the merged
	// results, which would double the findings that did
	// store), through the same flushParked the early exits
	// use, so every path out of this function upholds the
	// stored-or-counted invariant.
	if stored, _ := x.flushParked(); stored > 0 {
		x.anyFindings = true
	}

	// Record the gate drops on the run (TODO T-E.3): the report's
	// unproven bucket is built from these recorded counts, and
	// dropped findings themselves are never stored. Checkpointed
	// critics recorded theirs at section time (TODO T-H.17c);
	// this pass covers only the rest. A superseded execution
	// records none of them (gate fix round 3, 2026-12-04).
	if !x.attemptCurrent() {
		return true
	}
	drops := map[string]int{}
	for _, result := range x.results {
		if x.checkpointed[result.Critic.ID] {
			continue
		}
		for reason, n := range result.Drops {
			drops[string(reason)] += n
		}
	}
	if len(drops) > 0 {
		// The final pass records per critic and routes
		// through the recordDrops seam like the checkpoint
		// path (gate fix round 4, 2026-12-05): a recording
		// failure parks the critic's counts back into the
		// unstored set, so the deferred flush retries them
		// and settles any loss under drop_record_failed
		// instead of this pass calling the store directly,
		// logging the failure, and losing the counts
		// entirely.
		for _, result := range x.results {
			if x.checkpointed[result.Critic.ID] || len(result.Drops) == 0 {
				continue
			}
			dmap := make(map[string]int, len(result.Drops))
			for reason, n := range result.Drops {
				dmap[string(reason)] += n
			}
			if len(dmap) == 0 {
				continue
			}
			if err := e.recordDrops(x.owner, x.runID, dmap); err != nil {
				e.log.Refuse("runs", "run_drops_failed", "gate drop counts were not stored on the run; the counts are parked for the settle", "owner", x.owner, "run_id", x.runID, "critic", result.Critic.ID, "error", err.Error())
				x.checkpointMu.Lock()
				if x.unstoredDrops[result.Critic.ID] == nil {
					x.unstoredDrops[result.Critic.ID] = map[string]int{}
				}
				for reason, n := range dmap {
					x.unstoredDrops[result.Critic.ID][reason] += n
				}
				x.checkpointMu.Unlock()
			}
		}
	}
	if x.opts.resume {
		if _, err := e.runs.SetRunFindingsTotal(x.owner, x.runID, len(e.runs.ListFindings(x.owner, x.runID))); err != nil {
			e.log.Refuse("runs", "findings_total_failed", "run findings total was not corrected after the resume", "owner", x.owner, "run_id", x.runID, "error", err.Error())
		}
	}

	// The failure and partial landings sit behind the
	// landing gate (gate fix round 7, 2026-12-05): an
	// execution whose own attempt is already recorded
	// (the exhaustion shape) reaches neither.
	if !x.attemptLandsCurrent() {
		return true
	}
	if x.panelErr != nil && !x.anySuccess {
		e.failRunForAttempt(x.owner, x.runID, x.myAttempt, "panel", x.panelErr, x.sourceType, x.source)
		return true
	}
	if x.panelErr != nil {
		// A partial panel lands resumable, never done
		// (Critic 1 fix, 2026-12-04): see landPartialPanel.
		e.landPartialPanel(x.owner, x.runID, x.myAttempt, x.results, x.panelErr)
		return true
	}
	_ = x.anyFindings
	// The verification, adversarial, and gap-audit stages
	// store on the run from here (gate fix round 3,
	// 2026-12-04): a superseded execution runs none of
	// them. The guard is the LANDING gate, not the shared
	// one (gate fix round 8, 2026-12-05): round 7 put the
	// exhaustion stand-down on the two landing gates
	// only, and this stretch sat between them behind the
	// number-only guard, so an execution reaped to
	// exhaustion while unwinding toward the stages (the
	// gap audit's rounds run on fresh contexts the
	// reap's cancel never reaches, and can outlive its
	// budget) still mutated the closed record here: the
	// verify stage deletes findings and rewrites
	// confidences, the gap audit stores findings and its
	// audit record and spends judge calls, the
	// crosscheck stores the verification list, and
	// MarkStage writes stage states. The stages are
	// landings in everything but name, so they take the
	// landing gate; the deferred flush's number-only
	// settle contract is untouched, because the flush is
	// not in this stretch. The head check alone still
	// left the reap-inside-a-stage window (gate fix
	// round 9, 2026-12-05): a stage's judging can outlive
	// it, so the gate is threaded into the stages
	// themselves and re-checked at their store
	// boundaries, and the crosscheck's stage marks below
	// re-check it before they write. The running mark is
	// one of those marks (gate fix round 10, 2026-12-05):
	// the whole crosscheck block re-checks the gate
	// before it, not only the done and failed marks after
	// the check returns.
	if !x.attemptLandsCurrent() {
		return true
	}
	// Findings verification (TODO T-H.26 pattern 2): the
	// merged, stored findings are re-checked by the cheap
	// verifier before the cross-check and the verdict
	// tail read them. The stage degrades to "findings
	// stand as filed" on any failure of its own; it is
	// not a gate on the run.
	// The stages read the RESOLVED attempt (gate fix
	// round 2, 2026-12-05): opts.attempt is zero for a
	// creation launch, whose number this execution
	// resolved from the record at its head, and the speed
	// guard consults inside the stages are attempt-scoped,
	// so they must be handed the attempt this execution
	// actually owns, never the unresolved zero.
	stageOpts := x.opts
	stageOpts.attempt = x.myAttempt
	verifyTier := depth.Full
	if rec, gerr := e.runs.GetRun(x.owner, x.runID); gerr == nil {
		verifyTier = depth.Of(rec.Depth)
	}
	if e.cfg.VerifyFindings && x.anySuccess && verifyTier.Verified() {
		e.verifyRunFindings(x.owner, x.runID, x.material, stageOpts, x.attemptLandsCurrent)
	} else if e.cfg.VerifyFindings && x.anySuccess {
		e.log.Info("runs", "verify_stage_skipped_depth", "the verification stage does not run at quick depth: the findings are explicitly unverified", "owner", x.owner, "run_id", x.runID)
	}
	if e.cfg.RiskLanesEnabled && x.anySuccess {
		if rec, gerr := e.runs.GetRun(x.owner, x.runID); gerr == nil && rec.RiskLane != nil && rec.RiskLane.AdversarialVerify {
			e.verifyHighCriticalAdversarial(x.owner, x.runID, x.material, stageOpts, x.attemptLandsCurrent)
		}
	}
	// Reverse-audit loop (TODO T-H.26 pattern 9): a
	// complete panel on a full-depth run earns extra gap
	// hunts before the verdict tail reads the findings.
	// First executions only: a resume's panel was not
	// completed here, and re-running the loop there would
	// double-hunt the same material.
	if e.cfg.GapAudit && x.anySuccess && x.panelErr == nil && !x.opts.resume {
		if rec, gerr := e.runs.GetRun(x.owner, x.runID); gerr == nil && depth.Of(rec.Depth) == depth.Full {
			// The audit's own store failures fold into this
			// execution's settled finding_store_failed total
			// here (gate fix round 2, 2026-12-04), before the
			// baseline stamp, the done state, and every
			// verdict surface below read the run's
			// completeness: a finding the audit lost makes
			// the panel incomplete, and that is the honest
			// state.
			x.noteStoreFailures(1, e.auditRunGaps(x.owner, x.runID, x.material, x.profile, x.myAttempt, x.attemptLandsCurrent))
		}
	}
	// Pair cross-check (TODO T-H.16): the panel has judged
	// both sides; now the face's claims are checked against
	// the code and the verification list lands on the run
	// before filing and email, so both carry it. The whole
	// block takes the landing gate before its first mark
	// (gate fix round 10, 2026-12-05): round 9 gated the
	// done and failed marks below, but the running mark
	// was written ungated ahead of them, so a reap that
	// landed during the verify or gap-audit stages still
	// advanced the stage to running on the closed record,
	// where it sat forever, the gated marks skipped and
	// the landing gate returning the execution right
	// after.
	return false
}

// execCrosscheck is the crosscheck stage: on a paired
// run it checks the face's claims against the code and
// stores the verification list.
func (e *Engine) execCrosscheck(x *runExecution) {
	if x.faceRaw != "" && x.attemptLandsCurrent() {
		e.MarkStage(x.owner, x.runID, store.StageCrosscheck, store.StageRunning, "checking the face's claims against the code")
		stoppedByThrash := e.finishCrosscheck(x.owner, x.runID, x.faceRaw, x.codeRaw, x.myAttempt, x.attemptLandsCurrent)
		// The stage marks take the landing gate too (gate
		// fix round 9, 2026-12-05): a reap that landed
		// while the cross-check was judging leaves the
		// stage exactly as it stands, neither done nor
		// failed, on the closed record; with the running
		// mark gated above (round 10), a reap that landed
		// before the block leaves the stage unmarked
		// entirely.
		if x.attemptLandsCurrent() {
			if rec, gerr := e.runs.GetRun(x.owner, x.runID); gerr == nil && rec.Verification != nil {
				e.MarkStage(x.owner, x.runID, store.StageCrosscheck, store.StageDone, fmt.Sprintf("%d claims checked", len(rec.Verification)))
			} else if stoppedByThrash {
				// The board line names the cause (gate fix
				// round 2, 2026-12-05): a speed guard
				// stand-down is not a generic failure, and
				// the run's readers look here, not only in
				// the diag ring.
				e.MarkStage(x.owner, x.runID, store.StageCrosscheck, store.StageFailed, "cross-check did not run: the local judge speed guard stopped this run; the run carries no verification list")
			} else {
				e.MarkStage(x.owner, x.runID, store.StageCrosscheck, store.StageFailed, "cross-check did not complete; the run carries no verification list")
			}
		}
	}
	// The landing itself (gate fix round 3, 2026-12-04):
	// a superseded execution neither fails the run through
	// the store-loss branch below nor lands it done; the
	// newer attempt's record stands exactly as it left it.
	// The gate is the landing gate (gate fix round 7,
	// 2026-12-05): an execution whose own attempt was
	// already recorded by an exhaustion reap does not land
	// done over the closed record either.
}

// execLandRun is the landing stage: it stamps the
// baseline and the stored verdict, lands the run done,
// posts the diff review, files and emails the results,
// and runs the self-learning tail.
func (e *Engine) execLandRun(x *runExecution) {
	if !x.attemptLandsCurrent() {
		return
	}
	// Single-mode store loss lands through the failure
	// path (gate fix round 3, 2026-12-04): a single-critic
	// run whose settle leaves this execution's store
	// failures standing has no repair door (finish-panel
	// refuses single mode by name, and a done run never
	// re-enters the harness), so landing it done would
	// leave it incomplete forever. It fails instead, with
	// the store-loss kind stamped, and the retry machinery
	// re-judges the single critic. Panel mode keeps its
	// done-with-count landing: finish-panel is its repair
	// door.
	if x.executionStoreFailures > 0 {
		// The mode read routes through the read seam and
		// emits on failure (gate fix round 4, 2026-12-05):
		// it used to skip silently, so a read failure was
		// indistinguishable from a panel-mode run and the
		// single-mode failure landing below was skipped
		// without a trace.
		rec, gerr := e.readRunRecord(readPurposeSingleLanding, x.owner, x.runID)
		if gerr != nil {
			e.log.Refuse("runs", "single_mode_landing_read_failed", "the run record could not be read for the single-mode landing check; the run lands on the panel-mode path", "owner", x.owner, "run_id", x.runID, "error", gerr.Error())
		} else if rec.IsSingle() {
			if _, kerr := e.runs.SetRunFailureKind(x.owner, x.runID, store.FailureKindFindingStore); kerr != nil {
				e.log.Refuse("runs", "run_failure_kind_failed", "finding store failure kind was not stored", "owner", x.owner, "run_id", x.runID, "error", kerr.Error())
			}
			e.failRunForAttempt(x.owner, x.runID, x.myAttempt, "panel", errFindingStoreLoss, x.sourceType, x.source)
			return
		}
	}
	// Clean baseline (TODO T-H.22): a repo run whose verdict
	// is the clean verdict stamps its pinned commit as the
	// repo's baseline before the run lands done, so the stamp
	// and the done state arrive together.
	e.h().StampBaselineIfClean(x.owner, x.runID)
	// Stored verdict (data integrity lane item 6, Critic 3,
	// 2026-12-06): the verdict this completion computed is
	// stored on the record in the same tail, so no later
	// restart can re-derive a different one for this run.
	e.storeRunVerdict(x.owner, x.runID)
	e.setRunState(x.owner, x.runID, store.StatusDone, 100, "done")
	durSec := 0
	panelClosed := false
	if doneRun, gerr := e.runs.GetRun(x.owner, x.runID); gerr == nil {
		durSec = doneRun.ElapsedSeconds(time.Now().UTC())
		panelClosed = !doneRun.IsSingle()
	}
	e.log.Verdict("runs", "run_done", "run completed", "owner", x.owner, "run_id", x.runID, "findings", len(e.runs.ListFindings(x.owner, x.runID)), "duration_sec", durSec)
	// Training dataset export (Wave 2 Lane H, 2026-12-09): a
	// panel run closing sweeps the placed critic-log records
	// into a fresh dataset, behind the traindata module's own
	// switch. The call sits ahead of the resume early return
	// on purpose, like the diff review hook: both completion
	// paths close the run here. The module no-ops when
	// unattached or opted out, sweeps in its own goroutine,
	// and can never fail or delay the landing.
	if panelClosed {
		traindata.NotifyRunClosed()
	}
	// Incremental checking (Wave 2 Lane K, 2026-12-09): a
	// run that closes advances its repo's watermark and
	// appends its close entry to the living brief (Lane L).
	// The hook sits beside the dataset trigger but outside
	// its panel condition on purpose: single-critic pack-fed
	// runs advance too, since their prepare recorded a
	// capture like any other. It reads the pending capture
	// the dispatch recorded, so runs without one (the legacy
	// path, other shapes, an opted-out run, a bare engine)
	// no-op; it runs synchronously, and the service logs its
	// own failures, so it can never fail the landing.
	e.advanceRepoState(x.owner, x.runID)
	// Diff review posting (TODO T-H.22 wave 5b): a diff run
	// that reached done posts its review back into its pull
	// request (review_post.go). The hook sits ahead of the
	// resume early return on purpose: a finish-panel resume
	// completes a diff run through this same tail, and the
	// first pass had no verdict, so its review was never
	// posted; both completion paths post from here. The hook
	// refuses anything that is not a pull request diff run
	// with a complete verdict, never touches the run's
	// state, and its claim stamp makes the post exactly once
	// per run.
	e.postRunReview(x.owner, x.runID, x.userID)
	if x.opts.resume {
		// The resume pass files and emails nothing (TODO
		// T-H.17d): the one results email already went out
		// for this run, and re-filing mid-repair would file
		// a moving target. The completed record is what the
		// run page and exports read.
		e.MarkStage(x.owner, x.runID, store.StageFileEmail, store.StageSkipped, "a resume pass files and emails nothing")
		e.forgetLaunch(x.runID)
		return
	}
	e.forgetLaunch(x.runID)
	e.h().FileRunResults(x.owner, x.runID)
	e.EmailRunResult(x.owner, x.runID)
	e.markFileEmailStage(x.owner, x.runID)
	// Self-learning loop (spec section 6, TODO T-I.10):
	// the run is done, filed, and emailed, so the loop
	// runs last and can never fail or delay the
	// completion; its own failures land in diag.
	e.learnFromCompletedRun(x.owner, x.runID)
}

func (x *runExecution) panelRunnerFor(sec panel.Section, pass panel.Pass) (panel.Runner, error) {
	e := x.e
	e.panelSectionLabels.Store(x.runID, sec.Label)
	runner, recorder := BuildPanelRunner(e, x.myAttempt, x.owner, x.runID, pass.MaterialFor(sec), x.profile, pass)
	x.recorders = append(x.recorders, recorder)
	return runner, nil
}

func (x *runExecution) storeFinding(criticID int, f panel.Finding) error {
	e := x.e
	file, line := export.SplitLocation(f.Location)
	sf := store.Finding{
		ID:          idgen.NewPrefixedID(fmt.Sprintf("finding-%d", criticID)),
		RunID:       x.runID,
		Owner:       x.owner,
		Critic:      criticID,
		Severity:    panel.NormalizeSeverity(f.Severity),
		Title:       f.Title,
		Evidence:    f.Evidence,
		File:        file,
		Line:        line,
		Confidence:  f.Confidence,
		Category:    f.Category,
		ChecklistID: f.ChecklistID,
		Scenario:    f.Scenario,
	}
	// Pack slice attribution (Lane D, 2026-12-09): on a
	// pack-fed run, the finding's panel section maps through
	// the execution's section to slice table to the one
	// slice file its material came from. A section with no
	// slice (the precheck suppression tail) or an unmapped
	// section leaves PackSlices empty here, and the store's
	// insert fill gives the finding the run's full slice
	// set, the honest granularity for a finding that cannot
	// be tied to one slice.
	if f.Section >= 1 && f.Section <= len(x.packSectionSlices) {
		if idx := x.packSectionSlices[f.Section-1]; idx >= 1 && idx <= len(x.packSliceIDs) {
			sf.PackSlices = []string{x.packSliceIDs[idx-1]}
		}
	}
	if _, err := e.runs.AddFinding(sf); err != nil {
		e.log.Refuse("runs", "finding_store_failed", "panel finding was not stored", "owner", x.owner, "run_id", x.runID, "critic", criticID, "error", err.Error())
		return err
	}
	return nil
}

func (x *runExecution) onCheckpoint(criticID int, kept []panel.Finding, drops map[panel.DropReason]int, dropped []panel.DroppedFinding) {
	e := x.e
	if !x.attemptCurrent() {
		return
	}
	x.checkpointMu.Lock()
	_, seen := x.checkpointed[criticID]
	x.checkpointed[criticID] = true
	x.checkpointMu.Unlock()
	if x.opts.resume && !seen && !x.opts.replace[criticID] {
		// Resume path (TODO T-H.17d): the chunked
		// dispatcher replays the checkpoint for EVERY
		// seated critic at merge time (RunPanelChunked
		// feeds each section aggregate through one
		// RunPanel call). A critic that is not being
		// rerun was not called at all; its replayed
		// aggregate is the record of its stored pass,
		// not new work, so it must store nothing, drop
		// nothing, and change no state.
		return
	}
	for _, f := range kept {
		// The guard is re-checked inside the loop
		// (gate fix round 4, 2026-12-05): the entry
		// check alone is check-then-write across a
		// whole callback of store round trips, and a
		// reap landing mid-loop would let the
		// remaining stores land on the successor's
		// record. A superseded callback stops at the
		// next store; nothing below it (drops, drop
		// details, the state write) runs either.
		if !x.attemptCurrent() {
			return
		}
		if err := x.storeFinding(criticID, f); err != nil {
			x.checkpointMu.Lock()
			x.unstored[criticID] = append(x.unstored[criticID], f)
			x.checkpointMu.Unlock()
		}
	}
	if len(drops) > 0 {
		if !x.attemptCurrent() {
			return
		}
		dmap := make(map[string]int, len(drops))
		for reason, n := range drops {
			dmap[string(reason)] += n
		}
		if err := e.recordDrops(x.owner, x.runID, dmap); err != nil {
			e.log.Refuse("runs", "run_drops_failed", "gate drop counts were not stored on the run", "owner", x.owner, "run_id", x.runID, "error", err.Error())
			x.checkpointMu.Lock()
			if x.unstoredDrops[criticID] == nil {
				x.unstoredDrops[criticID] = map[string]int{}
			}
			for reason, n := range dmap {
				x.unstoredDrops[criticID][reason] += n
			}
			x.checkpointMu.Unlock()
		}
	}
	// Drop content beside the counts (calibration fix
	// pack, 2026-11-11): which finding fell, where it
	// pointed, and a short quote of its evidence, so a
	// near-miss stays inspectable after the run instead
	// of existing only as a number.
	if len(dropped) > 0 {
		if !x.attemptCurrent() {
			return
		}
		details := make([]store.DropRecord, 0, len(dropped))
		for _, d := range dropped {
			file, line := export.SplitLocation(d.Finding.Location)
			details = append(details, store.DropRecord{
				Critic: criticID, Reason: string(d.Reason),
				Title: d.Finding.Title, File: file, Line: line,
				Quote: dropQuote(d.Finding.Evidence), Section: d.Finding.Section,
				FormatVersion: 1,
			})
		}
		if _, err := e.runs.AppendRunDropDetails(x.owner, x.runID, details); err != nil {
			e.log.Refuse("runs", "run_drop_details_failed", "dropped finding records were not stored on the run", "owner", x.owner, "run_id", x.runID, "error", err.Error())
		}
	}
	if x.opts.resume && !x.opts.replace[criticID] {
		return
	}
	if !x.attemptCurrent() {
		return
	}
	st := store.CriticState{ID: criticID, Status: store.CriticDone, Percent: 100}
	// The done write is a read-modify-write over the
	// whole state array, serialized with this
	// execution's other state writers on criticStateMu
	// (see the field's note): the read inside the lock
	// is current, and only this critic's entry changes,
	// so the write cannot restore a peer's state from a
	// stale snapshot.
	x.criticStateMu.Lock()
	if cur, gerr := e.runs.GetRun(x.owner, x.runID); gerr == nil {
		states := cur.Critics
		found := false
		for i := range states {
			if states[i].ID == criticID {
				states[i] = st
				found = true
			}
		}
		if !found {
			states = append(states, st)
		}
		if _, err := e.runs.UpdateRunCritics(x.owner, x.runID, states, cur.Progress); err != nil {
			e.log.Refuse("runs", "run_progress_failed", "critic progress was not stored", "owner", x.owner, "run_id", x.runID, "critic", criticID, "error", err.Error())
		}
	}
	x.criticStateMu.Unlock()
}

func (x *runExecution) adoptStandingCounts(rec store.Run) {
	x.standingStoreFailures = rec.Drops["finding_store_failed"]
	shares, unattributed := rec.FindingStoreFailedShares()
	x.standingFindingShares = shares
	if unattributed > 0 {
		x.standingFindingShares[0] += unattributed
	}
	if n, ok := x.standingFindingShares[store.ShareEngine]; ok {
		x.standingEngineShare = n
		delete(x.standingFindingShares, store.ShareEngine)
	}
	dshares, dunattributed := rec.DropRecordFailedShares()
	x.standingDropShares = dshares
	if dunattributed > 0 {
		x.standingDropShares[0] += dunattributed
	}
	if x.standingStoreFailures > 0 {
		for _, st := range rec.Critics {
			if st.Status != store.CriticDone {
				x.storeLossPending[st.ID] = true
			}
		}
	}
	// The pending set also populates for a standing
	// DROP count (gate fix round 5, 2026-12-05): the
	// drop family's repair test below reads the same
	// set, and a record carrying only a drop loss (no
	// finding loss) still has a set of critics whose
	// re-judgment would repair it. Populating it here
	// cannot change the finding family's outcome: with
	// no finding loss standing, that family's test
	// answers through its own zero-standing shortcut
	// before it ever consults the set.
	if rec.Drops["drop_record_failed"] > 0 {
		for _, st := range rec.Critics {
			if st.Status != store.CriticDone {
				x.storeLossPending[st.ID] = true
			}
		}
	}
	for _, st := range rec.Critics {
		x.fullSeatedCritics = append(x.fullSeatedCritics, st.ID)
	}
	sort.Ints(x.fullSeatedCritics)
	x.standingCountsKnown = true
}

// ensureStandingCounts settles the carry question at
// write time (gate fix round 7, 2026-12-05): true when
// this execution holds the standing counts, adopting
// them from a fresh read when the start read failed
// but this one succeeds; false when the count is
// still unreadable, in which case the caller skips
// its store write entirely.
func (x *runExecution) ensureStandingCounts() bool {
	e := x.e
	if x.standingCountsKnown {
		return true
	}
	rec, gerr := e.readRunRecord(readPurposeStandingCounts, x.owner, x.runID)
	if gerr != nil {
		return false
	}
	x.adoptStandingCounts(rec)
	return true
}

func (x *runExecution) storeLossRepaired() bool {
	if x.standingStoreFailures == 0 {
		return true
	}
	set := x.storeLossPending
	if len(set) == 0 {
		set = x.criticJudged
	}
	if len(set) == 0 {
		return false
	}
	for id := range set {
		if !x.criticCompletedClean[id] || x.criticStoreFailed[id] {
			return false
		}
	}
	return true
}

// dropLossRepaired is the DROP family's own whole-set
// repair test (gate fix round 5, 2026-12-05). The drop
// settle used to consult storeLossRepaired, whose
// zero-standing shortcut (no FINDING loss standing means
// repaired) erased a legacy bare-only drop_record_failed
// count on any execution's first flush, with no drop
// ever recorded by that execution: the two families'
// losses are independent, and one family's empty ledger
// proves nothing about the other's repair. The drop
// test has no cross-family shortcut: the unattributed
// drop share discharges only when every critic in the
// pending (or, failing that, judged) set completed clean
// AND this execution recorded its drops for that critic
// with no recording loss, which is what repair means
// for this family.
func (x *runExecution) dropLossRepaired() bool {
	set := x.storeLossPending
	if len(set) == 0 {
		set = x.criticJudged
	}
	if len(set) == 0 {
		return false
	}
	for id := range set {
		if !x.criticCompletedClean[id] || x.executionDropLoss[id] != 0 {
			return false
		}
	}
	return true
}

func (x *runExecution) writeStoreFailureCount() {
	e := x.e
	// The carry gate (gate fix round 7, 2026-12-05):
	// while the standing count is unknown, this
	// settle writes nothing, so the exact-set rewrite
	// can never erase a predecessor's losses from
	// empty maps.
	if !x.ensureStandingCounts() {
		return
	}
	shares := map[int]int{}
	for c, n := range x.standingFindingShares {
		if c > 0 && n > 0 {
			shares[c] = n
		}
	}
	for c, n := range x.executionFindingFailures {
		if n > 0 {
			shares[c] += n
		}
	}
	// The per-critic discharge (gate fix round 4,
	// 2026-12-05): a critic this execution re-judged
	// to completion trades its standing share for
	// this execution's own failures for it, zero
	// included. Every other critic's share stands as
	// computed above: carried, plus any failures this
	// execution attributed to it.
	for c := range shares {
		if x.criticCompletedClean[c] {
			if n := x.executionFindingFailures[c]; n > 0 {
				shares[c] = n
			} else {
				delete(shares, c)
			}
		}
	}
	// Share 0 discharges only under the whole-set
	// repair test: no single critic's completion can
	// prove a loss nobody attributed.
	if x.standingFindingShares[0] > 0 && !x.storeLossRepaired() {
		shares[0] = x.standingFindingShares[0]
	}
	// The engine share (gate fix round 5, 2026-12-05)
	// settles under its own rule, never the panel
	// discharge above: an execution whose precheck
	// EVALUATED trades the standing share for its own
	// precheck failures (zero included, so a clean
	// re-run discharges it); an execution whose
	// precheck did not evaluate (a plain resume, or a
	// repair resume whose engine was down or whose
	// eval failed, gate fix round 6, 2026-12-05)
	// carries the standing share untouched, because
	// nothing it did could have repaired the loss.
	if x.precheckRan {
		if x.executionEngineFailures > 0 {
			shares[store.ShareEngine] = x.executionEngineFailures
		}
	} else if x.standingEngineShare > 0 {
		shares[store.ShareEngine] = x.standingEngineShare
	}
	if _, err := e.runs.SetRunFindingStoreFailures(x.owner, x.runID, shares); err != nil {
		e.log.Refuse("runs", "run_drops_failed", "finding store failure count was not recorded on the run", "owner", x.owner, "run_id", x.runID, "error", err.Error())
	}
}

// writeDropRecordFailureCount settles the unrecorded
// drop counts under drop_record_failed with the same
// per-critic share discipline as the finding count
// above (gate fix round 4, 2026-12-05): standing shares
// from the record, plus this execution's recording
// losses; a critic re-judged to completion trades its
// standing share for this execution's own losses for it
// (or discharges it entirely when it recorded
// everything); critics never re-judged keep their
// shares; the unattributed share 0 discharges only under
// the whole-set repair test. It runs on every flush, so
// a repair execution that records all its drops
// discharges the standing count instead of leaving it
// standing forever.
func (x *runExecution) writeDropRecordFailureCount() int {
	e := x.e
	// The carry gate, as on the finding settle above
	// (gate fix round 7, 2026-12-05): while the
	// standing count is unknown the write is skipped;
	// the returned total is then this execution's own
	// unrecorded drop loss, the count the flush's
	// drop_record_failed emission reports.
	if !x.ensureStandingCounts() {
		own := 0
		for _, n := range x.executionDropLoss {
			own += n
		}
		return own
	}
	shares := map[int]int{}
	for c, n := range x.standingDropShares {
		if c > 0 && n > 0 {
			shares[c] = n
		}
	}
	for c, n := range x.executionDropLoss {
		if n > 0 {
			shares[c] += n
		}
	}
	for c := range shares {
		if x.criticCompletedClean[c] {
			if n := x.executionDropLoss[c]; n > 0 {
				shares[c] = n
			} else {
				delete(shares, c)
			}
		}
	}
	if x.standingDropShares[0] > 0 && !x.dropLossRepaired() {
		shares[0] = x.standingDropShares[0]
	}
	total := 0
	for _, n := range shares {
		total += n
	}
	if err := e.setRunDropFailures(x.owner, x.runID, shares); err != nil {
		e.log.Refuse("runs", "drop_record_count_failed", "the unrecorded drop count total was not recorded on the run", "owner", x.owner, "run_id", x.runID, "error", err.Error())
	}
	return total
}

// noteStoreFailures folds store failures from a later
// stage of this same execution into the settled total,
// under the critic whose pass the stage belongs to: the
// gap audit seats critic 1 alone, so its failures fold
// under critic 1. (The engine precheck's failures used
// to fold under critic 1 too; gate fix round 5,
// 2026-12-05, moved them to noteEngineStoreFailures
// below, because folding them under critic 1 let a
// resume that merely re-judged critic 1 clean discharge
// an engine loss the precheck never re-ran to repair.)
// The gap audit stores through the same AddFinding door in
// the done tail, after the final flush, and its failures
// belong to this execution's count so the one writer
// keeps exact-set semantics across the whole execution
// (the deferred flush at the exit writes the same total
// again, unchanged).
func (x *runExecution) noteStoreFailures(critic, n int) {
	if n <= 0 {
		return
	}
	if !x.attemptCurrent() {
		return
	}
	x.executionFindingFailures[critic] += n
	x.executionStoreFailures += n
	x.writeStoreFailureCount()
}

// noteEngineStoreFailures folds the engine precheck's
// store failures into the settled total under the engine
// share (gate fix round 5, 2026-12-05): the failures
// still count in executionStoreFailures (the bare total
// every reader reads), but their share belongs to the
// precheck, so only an execution whose precheck re-ran
// can discharge them.
func (x *runExecution) noteEngineStoreFailures(n int) {
	if n <= 0 {
		return
	}
	if !x.attemptCurrent() {
		return
	}
	x.executionEngineFailures += n
	x.executionStoreFailures += n
	x.writeStoreFailureCount()
}

// flushParked settles the checkpoint's parked sets
// (gate fix round, 2026-12-04): every parked finding is
// stored, or counted on the run as finding_store_failed
// with the refusal logged, never silently dropped.
// Parked drop counts settle apart (gate fix round 3,
// 2026-12-04): recorded, or counted under the
// drop_record_failed key, never inside the finding
// total. The
// final pass calls it on the normal path; the token-cap
// branch calls it explicitly before failing the run,
// because failRun starts the retry machinery
// synchronously and the retry must read the settled
// count; and the deferred cover below calls it on every
// exit that returns before the final pass, the panic
// path included (this defer is registered after the
// caller's panic recovery defer, so during an unwind it
// runs first and the count stands on the record before
// the recovery handler reads it). The parked sets are
// claimed and cleared under the checkpoint mutex, so a
// later call finds nothing new parked. The attempt guard
// is re-checked inside the flush's loops (gate fix
// round 4, 2026-12-05), not only at its entry: a reap
// landing mid-flush stops the remaining stores and the
// trailing count writes, and the claimed sets are
// dropped deliberately, the successor owning the record
// and the accounting from there.
//
// The count itself is settled with exact-set semantics
// for THIS execution (gate fix round 2, 2026-12-04):
// every flush call writes the execution's accumulated
// failure total, zero included, mirroring the
// coverage_gap settle in the coverage block below. The
// first shape wrote only when this execution still had
// failures outstanding, so a repair resume that stored
// everything wrote nothing and the first pass's count
// stood forever: PanelGaps kept the run incomplete, no
// verdict could ever issue, and finish-panel reruns
// changed nothing. A critic whose findings still fail
// in a flush is also marked failed beside the count:
// the count names no critic, and without the mark no
// resume door (finish-panel, the retry machinery) would
// ever re-judge the critic whose findings were lost, so
// the loss could never be repaired even in principle.
// Round 3 adds the other direction: the exact-set write
// carries the predecessor's standing count until this
// execution actually repairs it (see
// standingStoreFailures below), so a failed repair
// cannot erase the loss either.
func (x *runExecution) flushParked() (stored, failed int) {
	e := x.e
	if !x.attemptCurrent() {
		return 0, 0
	}
	x.checkpointMu.Lock()
	pending := x.unstored
	pendingDrops := x.unstoredDrops
	x.unstored = map[int][]panel.Finding{}
	x.unstoredDrops = map[int]map[string]int{}
	x.checkpointMu.Unlock()
	for criticID, fs := range pending {
		// The guard is re-checked inside the loop
		// (gate fix round 4, 2026-12-05): the entry
		// check alone is check-then-write across a
		// whole flush of store round trips, and a
		// reap landing mid-flush would let the
		// remaining stores, the mark-failed write,
		// and the count writes land on the
		// successor's record. A superseded flush
		// returns at the next store WITHOUT its
		// trailing writes: the claimed parked sets
		// are dropped from memory deliberately,
		// because the successor re-judges those
		// critics from its own cleared record and
		// owns the accounting from there.
		if !x.attemptCurrent() {
			return 0, 0
		}
		criticFailed := 0
		superseded := false
		for _, f := range fs {
			if !x.attemptCurrent() {
				superseded = true
				break
			}
			if err := x.storeFinding(criticID, f); err != nil {
				failed++
				criticFailed++
			} else {
				stored++
			}
		}
		if superseded {
			return 0, 0
		}
		if criticFailed > 0 {
			x.executionFindingFailures[criticID] += criticFailed
			x.criticStoreFailed[criticID] = true
			// The mark's read-flip-write is serialized
			// with this execution's other state writers
			// on criticStateMu (see the field's note):
			// the flip is judged on the record as the
			// checkpoint tails left it, never on a base
			// a peer's write has already moved past, and
			// the marked array cannot carry a peer's
			// state backwards either.
			x.criticStateMu.Lock()
			if cur, gerr := e.readRunRecord(readPurposeFindingStoreMark, x.owner, x.runID); gerr != nil {
				// The read failure emits like its sibling
				// read failures (gate fix round 3,
				// 2026-12-04): this block used to skip the
				// mark silently on a read error, so a
				// store-loss critic that stayed marked
				// done was indistinguishable from one the
				// mark had reached. The loss itself is
				// settled by the flush's trailing settle
				// while the standing count is readable
				// (gate fix round 8, 2026-12-05): since
				// round 7 that settle writes nothing
				// while the count is unreadable, so in
				// the combined failure the loss waits for
				// a flush that can read, and this
				// emission's earlier wording, which
				// promised the loss was still counted,
				// contradicted the
				// standing_store_count_read_failed line
				// in the same flush. Only the mark is
				// skipped here, and the skip is named.
				e.log.Refuse("runs", "finding_store_mark_read_failed", "the run record could not be read to mark a store-loss critic failed; the critic keeps its done state until a later pass marks it, and the loss itself is settled by the flush's trailing settle while the standing count is readable", "owner", x.owner, "run_id", x.runID, "critic", criticID, "error", gerr.Error())
			} else {
				states := cur.Critics
				changed := false
				for i := range states {
					if states[i].ID == criticID && states[i].Status == store.CriticDone {
						states[i].Status = store.CriticFailed
						states[i].Percent = 0
						changed = true
					}
				}
				if changed {
					if _, uerr := e.runs.UpdateRunCritics(x.owner, x.runID, states, cur.Progress); uerr != nil {
						e.log.Refuse("runs", "run_progress_failed", "critic state was not marked failed after its findings could not be stored", "owner", x.owner, "run_id", x.runID, "critic", criticID, "error", uerr.Error())
					} else {
						e.log.Refuse("runs", "finding_store_critic_failed", "a critic's findings could not be stored; the critic is marked failed so a resume re-judges it instead of the loss standing unrepairable", "owner", x.owner, "run_id", x.runID, "critic", criticID, "unstored", criticFailed)
					}
				}
			}
			x.criticStateMu.Unlock()
		}
	}
	if !x.attemptCurrent() {
		return 0, 0
	}
	dropLoss := 0
	for criticID, dmap := range pendingDrops {
		if len(dmap) == 0 {
			continue
		}
		// The guard is re-checked per critic here
		// too (gate fix round 5, 2026-12-05): the
		// drops loop and the settle writes below sat
		// behind the single check above the loop,
		// and RecordRunDrops only accumulates, so a
		// flush superseded mid-loop recorded the
		// remaining critics' drops onto the
		// SUCCESSOR's record and settled counts the
		// successor never owned, permanently
		// inflating its drop totals. A superseded
		// flush stops here, without its trailing
		// writes, exactly as the findings loop above
		// stops: the claimed parked sets are dropped
		// from memory and the successor owns the
		// accounting from its own cleared record.
		if !x.attemptCurrent() {
			return 0, 0
		}
		if err := e.recordDrops(x.owner, x.runID, dmap); err != nil {
			e.log.Refuse("runs", "run_drops_failed", "parked gate drop counts were not stored on the run", "owner", x.owner, "run_id", x.runID, "error", err.Error())
			n := 0
			for _, c := range dmap {
				n += c
			}
			if n > 0 {
				x.executionDropLoss[criticID] += n
				dropLoss += n
			}
		}
	}
	// The unrecorded drop counts settle under their own
	// accounting (gate fix round 4, 2026-12-05): the
	// findings behind them were judged, gated, and
	// dropped on purpose, so folding their loss into the
	// finding total made the completeness predicate
	// claim panel findings could not be stored. The loss
	// lands under the drop_record_failed key, which
	// PanelGaps does not read as findings, settled per
	// critic on every flush like the finding count. The
	// guard is re-checked before each trailing settle
	// write (gate fix round 5, 2026-12-05): a flush
	// superseded inside the drops loop must not stamp
	// its settle onto the successor's record either.
	if !x.attemptCurrent() {
		return 0, 0
	}
	settledDropLoss := x.writeDropRecordFailureCount()
	if dropLoss > 0 {
		e.log.Refuse("runs", "drop_record_failed", "gate drop counts could not be recorded on the run; the loss is recorded under its own count, apart from finding_store_failed", "owner", x.owner, "run_id", x.runID, "drops_unrecorded", settledDropLoss)
	}
	if failed > 0 {
		e.log.Refuse("runs", "finding_store_incomplete", "some panel findings could not be stored; the count is recorded on the run", "owner", x.owner, "run_id", x.runID, "unstored", failed)
	}
	if !x.attemptCurrent() {
		return 0, 0
	}
	x.executionStoreFailures += failed
	x.writeStoreFailureCount()
	return stored, failed
}

// withPreserved merges this execution's excluded
// critics' recorded states into a wholesale state write
// (gate fix round 4, 2026-12-05; see the preserved field
// on runExecOpts): the writes that replace the record's
// whole critic list (the progress snapshots and the
// restricted final-states write) carry the excluded
// critics along, exactly as the resume path's merges
// carry the critics it does not rerun. Entries the write
// already carries win; preserved states join in critic
// order.
func (x *runExecution) withPreserved(states []store.CriticState) []store.CriticState {
	if len(x.opts.preserved) == 0 {
		return states
	}
	have := make(map[int]bool, len(states))
	for _, st := range states {
		have[st.ID] = true
	}
	out := append([]store.CriticState(nil), states...)
	for _, st := range x.opts.preserved {
		if !have[st.ID] {
			out = append(out, st)
		}
	}
	sort.Slice(out, func(i, j int) bool { return out[i].ID < out[j].ID })
	return out
}

func (x *runExecution) onProgress(ev panel.CriticProgress) {
	e := x.e
	if !x.attemptCurrent() {
		// A superseded execution reports no progress
		// either (gate fix round 3, 2026-12-04): its
		// tracker writes would overwrite the retry's
		// reset states with its own running bars.
		return
	}
	if x.opts.resume && !x.opts.replace[ev.CriticID] {
		// Resume replay guard, same as onCheckpoint:
		// progress events for critics that were not
		// called are merge replays, not live work, and
		// must not touch the stored states.
		return
	}
	x.tracker.apply(ev)
	tracked, mean := x.tracker.snapshot()
	percent := 30 + int(math.Round(0.65*float64(mean)))
	// The progress write changes only the event
	// critic's entry, merged over a fresh read inside
	// criticStateMu (see the field's note). This write
	// used to store the tracker snapshot wholesale
	// (from-start) or merged over the record for every
	// rerun critic (resume): the tracker renders each
	// critic from its own progress events alone, so a
	// late event for one critic carried its peers'
	// entries as the tracker last saw them, and the
	// write restored a peer's checkpointed done state
	// to running whenever it landed after that peer's
	// checkpoint tail wrote. The checkpoint flush's
	// store-loss mark (which flips only a done state)
	// and the retry's resume snapshot then read states
	// decided by which callback wrote last. Merging
	// only the event critic over the current record
	// makes each critic's entry the product of its own
	// latest write: a resume's passing critics are not
	// in this execution's tracker at all and keep their
	// recorded entries untouched, exactly as the old
	// resume merge intended, and an excluded critic's
	// recorded state rides along the same way the old
	// withPreserved call carried it.
	x.criticStateMu.Lock()
	if cur, gerr := e.runs.GetRun(x.owner, x.runID); gerr == nil {
		states := cur.Critics
		for _, st := range tracked {
			if st.ID != ev.CriticID {
				continue
			}
			found := false
			for i := range states {
				if states[i].ID == ev.CriticID {
					states[i] = st
					found = true
				}
			}
			if !found {
				states = append(states, st)
			}
			break
		}
		if _, err := e.runs.UpdateRunCritics(x.owner, x.runID, states, percent); err != nil {
			e.log.Refuse("runs", "run_progress_failed", "critic progress was not stored", "owner", x.owner, "run_id", x.runID, "critic", ev.CriticID, "error", err.Error())
		}
	}
	x.criticStateMu.Unlock()
	criticPercent := 0
	unit := ""
	var callStart time.Time
	for _, s := range tracked {
		if s.ID == ev.CriticID {
			criticPercent = s.Percent
			unit = s.Unit
			callStart = s.StartedAt
		}
	}
	e.hub.Publish(progress.Event{RunID: x.runID, CriticID: ev.CriticID, Percent: criticPercent, Status: "running", Unit: unit, CallStartedAt: callStart})
}

// setRunState stores a run state change and mirrors it to the hub.
func (e *Engine) setRunState(owner, runID, status string, percent int, eventStatus string) {
	if _, err := e.runs.UpdateRun(owner, runID, status, percent); err != nil {
		e.log.Refuse("runs", "run_update_failed", "run state was not stored", "owner", owner, "run_id", runID, "status", status, "error", err.Error())
	}
	e.hub.Publish(progress.Event{RunID: runID, CriticID: 0, Percent: percent, Status: eventStatus})
	if e.runLogs != nil && e.log != nil && (status == store.StatusDone || status == store.StatusFailed || status == store.StatusBlocked) {
		if events := e.log.EventsForRun(runID); len(events) > 0 {
			e.runLogs.Save(runID, events)
		}
	}
}

// failRun lands a run in the failed state with a diag refusal and a
// terminal progress event. The plain-language reason is recorded
// FIRST, so a run never sits in the failed state without the words
// its page will show; the raw error goes to the diag log only.
// The failure then goes to the run level retry (release 1.10.0,
// run_retry.go): the attempt is recorded in the run's history and,
// while attempts remain, a fresh attempt starts automatically; no
// email goes out here. The one failure email, with the debug
// payload, sends only when the last attempt fails.
//
// failRun is the no-identity door, for callers whose
// failure processing is singular by construction: the
// gate runner and direct test calls. The gate half of
// that claim used to rest on the gate runner being
// unable to race a second failure processor, which was
// never true: the watchdog sweep could reap a stale gate
// run while its gate execution was still judging. Since
// gate fix round 7 (2026-12-05) the reap excludes gate
// runs outright (run_watchdog.go), so the gate execution
// is the only processor a gate run's failure ever has,
// and the per-run failure stripe serializes whatever
// processing remains. Callers that own an attempt and
// CAN race, the run execution and the watchdog reap, go
// through failRunForAttempt with their attempt's number.
func (e *Engine) failRun(owner, runID, stage string, err error, sourceType, source string) {
	e.failRunForAttempt(owner, runID, 0, stage, err, sourceType, source)
}

// failRunForAttempt is failRun with the failing attempt's
// identity (gate fix round 6, 2026-12-05). Failure
// processing used to carry no attempt identity, so two
// processors could land the same failure twice: a reap
// that had revalidated could still interleave with the
// execution's own failRun in the gap between its
// revalidation read and its failRun call, recording a
// phantom history entry under the successor's number,
// stamping StatusFailed over the live successor, and
// launching a third attempt over it. When attempt is
// positive, processing refuses, with the refusal named on
// the diag channel (failure_attempt_already_handled), once
// the record's current attempt has moved past the claimed
// one or its history already carries the claimed
// attempt's record: the failure was already handled, by
// the attempt's owner or by an earlier processor.
//
// The whole processing holds the run's failure stripe
// (gate fix round 7, 2026-12-05): the round-6 checks were
// check-then-write, and two concurrent processors (the
// reap's synchronous processing and the cancelled
// execution's own panel-error landing) could both pass
// them and both record, giving two history entries with
// the same number, duplicate emissions, and the reason
// written over the record after the other processor
// finished. Under the stripe exactly one processor
// records; the other refuses by the same name as before.
func (e *Engine) failRunForAttempt(owner, runID string, attempt int, stage string, err error, sourceType, source string) {
	unlock := e.lockRunFailure(runID)
	defer unlock()
	progressNow := 0
	single := false
	routeLocal := false
	isLocal := false
	if run, gerr := e.runs.GetRun(owner, runID); gerr == nil {
		if attempt > 0 && e.failureAttemptHandled(owner, run, attempt) {
			return
		}
		progressNow = run.Progress
		single = run.IsSingle()
		routeLocal = run.JudgeRoute == string(judgeroute.Local) || run.Provider == provider.Local
		// Locality follows the serving judge, not the
		// route alone (gate fix round 8, 2026-12-05;
		// per-attempt evidence, gate fix round 9,
		// 2026-12-05): an attempt the local fallback judge
		// served takes the local class for its stops, on
		// the attempt's own recorded evidence
		// (runJudgedLocally carries the full rule; the
		// never-cleared Fallback stamp is history and
		// classifies nothing by itself). routeLocal keeps
		// the route-only answer for the one reader that
		// speaks about the route itself: the quota guard
		// note below, whose text says "on local judge
		// route" and must not fire for a fallback-served
		// run.
		isLocal = e.runJudgedLocally(run, attempt)
	}
	if stage == "panel" && routeLocal && mimo.QuotaExhausted(err) {
		e.log.Warn("runs", "local_quota_guard", "suppressed quota exhaustion classification on local judge route", "owner", owner, "run_id", runID)
	}
	if stage == "panel" && !isLocal && mimo.QuotaExhausted(err) {
		if _, guardRefused := providerGuardCallReason(err); guardRefused {
			// The joined panel error carries a quota answer
			// from one call and a transport-guard refusal from
			// another (security gate round 7, finding 1). The
			// quota kind closes the finish-panel door on the
			// reasoning that a rerun fails identically, but
			// the refusal half is repairable: fix the saved
			// profile and the resume judges the refused
			// critics. A run whose error carries a typed
			// guard refusal therefore never takes the quota
			// stamp; the stamp is for runs quota alone
			// stopped. The skip is named here, never silent.
			e.log.Warn("runs", "quota_kind_skipped_guard_refusal", "quota failure kind not stamped: the panel error also carries a provider guard refusal a finish-panel resume can repair", "owner", owner, "run_id", runID)
		} else if _, kerr := e.runs.SetRunFailureKind(owner, runID, store.FailureKindQuota); kerr != nil {
			e.log.Refuse("runs", "run_failure_kind_failed", "quota failure kind was not stored", "owner", owner, "run_id", runID, "error", kerr.Error())
		}
	}
	// A panel stop the local judge speed guard ordered
	// carries the thrash kind (reliability fix,
	// 2026-12-05), unless a stronger kind is already
	// stamped. It is checked before the local unavailable
	// kind below: a thrashing judge also produces
	// deadlines, and the measured stop is the more
	// specific diagnosis, the one whose remedy (free the
	// graphics card) the owner can act on.
	if stage == "panel" && errors.Is(err, errLocalJudgeThrash) {
		if run, gerr := e.runs.GetRun(owner, runID); gerr == nil && run.FailureKind == "" {
			if _, kerr := e.runs.SetRunFailureKind(owner, runID, store.FailureKindLocalThrash); kerr != nil {
				e.log.Refuse("runs", "run_failure_kind_failed", "thrash failure kind was not stored", "owner", owner, "run_id", runID, "error", kerr.Error())
			}
		}
	}
	// A panel stop on the local route whose error is the
	// local judge being unable to serve (a deadline, a
	// transport failure, or a quota-shaped answer from a
	// route with no account quota) carries the local
	// unavailable kind (reliability fix, 2026-12-05;
	// local_failure.go), unless a stronger kind is already
	// stamped. It is checked before the generic timeout
	// kind below: a local deadline stop is a local service
	// stop first, and the timeout kind's readers would
	// otherwise fold it into an ordinary panel timeout.
	// The kind never refuses a finish-panel resume; the
	// local service coming back is what a resume is for.
	if stage == "panel" && isLocal && localJudgeUnavailable(err) {
		if run, gerr := e.runs.GetRun(owner, runID); gerr == nil && run.FailureKind == "" {
			if _, kerr := e.runs.SetRunFailureKind(owner, runID, store.FailureKindLocalUnavailable); kerr != nil {
				e.log.Refuse("runs", "run_failure_kind_failed", "local unavailable failure kind was not stored", "owner", owner, "run_id", runID, "error", kerr.Error())
			}
		}
	}
	// A panel stop on a deadline carries the timeout kind
	// (Critic 1 fix, 2026-12-04), unless a stronger kind is
	// already stamped: the token cap sets its own kind before
	// failRun, and the quota classification above outranks a
	// timeout that merely accompanied it. The kind never
	// refuses a finish-panel resume; it names the stop so
	// surfaces can say the panel timed out.
	if stage == "panel" && mimo.IsTimeout(err) {
		if run, gerr := e.runs.GetRun(owner, runID); gerr == nil && run.FailureKind == "" {
			if _, kerr := e.runs.SetRunFailureKind(owner, runID, store.FailureKindTimeout); kerr != nil {
				e.log.Refuse("runs", "run_failure_kind_failed", "timeout failure kind was not stored", "owner", owner, "run_id", runID, "error", kerr.Error())
			}
		}
	}
	reason := plainFailureReasonMode(stage, err, sourceType, source, single)
	if stage == "panel" && isLocal && localJudgeUnavailable(err) && !errors.Is(err, errLocalJudgeThrash) {
		// The generic wording has no route knowledge, so
		// a local stop it classifies by shape alone comes
		// out as Token Plan quota text or a generic panel
		// timeout (reliability fix, 2026-12-05). The
		// local wording replaces it, except where the
		// generic path already produced a more specific
		// authored reason: a provider guard refusal
		// carries its own text (the profile's problem and
		// its fix), and it wins exactly as it wins over
		// the quota and timeout branches inside
		// plainFailureReasonMode. A thrash stop in the
		// join also keeps its own wording (the typed
		// branch inside plainFailureReasonMode), the same
		// priority the kind stamps above give it. A
		// both-failed failover error keeps its authored
		// wording the same way (gate fix round 8,
		// 2026-12-05): its typed branch names the spent
		// route AND the dead fallback, and the local
		// sentence would hide the quota half; the run
		// still takes the local kind above, because the
		// fallback's stop is the local half of that
		// failure.
		var fbErr *routeFailoverError
		if _, guardRefused := providerGuardCallReason(err); !guardRefused && !errors.As(err, &fbErr) {
			reason = plainLocalPanelReason(single)
		}
	}
	if _, rerr := e.runs.SetRunFailure(owner, runID, reason); rerr != nil {
		e.log.Refuse("runs", "run_failure_reason_failed", "failure reason was not stored", "owner", owner, "run_id", runID, "error", rerr.Error())
	}
	if _, uerr := e.runs.UpdateRun(owner, runID, store.StatusFailed, progressNow); uerr != nil {
		e.log.Refuse("runs", "run_update_failed", "failed run state was not stored", "owner", owner, "run_id", runID, "error", uerr.Error())
	}
	e.log.Refuse("runs", "run_failed", "run failed", "owner", owner, "run_id", runID, "stage", stage, "reason", reason, "error", err.Error())
	e.hub.Publish(progress.Event{RunID: runID, CriticID: 0, Percent: progressNow, Status: store.StatusFailed})
	e.handleFailedAttempt(owner, runID, stage, err, reason, attempt)
}

// landPartialPanel lands a panel that finished with some
// critics successful and some failed (Critic 1 fix,
// 2026-12-04). Before this landing existed, a partial panel
// fell through to the done tail: it stamped the baseline,
// landed StatusDone, and every verdict surface computed a
// word from the surviving findings as if the panel had
// completed. Now the run lands FAILED with its progress and
// every stored finding kept, a plain reason that says the
// panel is incomplete and how to finish it, and the
// machine-readable failure kind when the stop classifies
// (a timeout stop carries FailureKindTimeout, which the
// finish-panel door accepts). The one results email goes
// out here with the incomplete headline; the run is NOT
// auto-retried (a retry would re-judge finished critics or
// wipe their checkpointed findings) and NOT filed (the
// completing resume files nothing either, so a partial
// report never lands in the results repo as if final).
// Completion runs through the finish-panel resume, which
// re-judges only the unfinished critics.
func (e *Engine) landPartialPanel(owner, runID string, attempt int, results []panel.CriticResult, panelErr error) {
	// The landing holds the run's failure stripe and
	// re-checks the attempt claim inside it (gate fix
	// round 7, 2026-12-05): the caller's currency check
	// and this landing's history write were not atomic,
	// so a reap landing in the gap recorded the attempt
	// first (and possibly launched the next one), and
	// this landing then appended a second history entry
	// under the successor's number and overwrote the
	// recorded reason. The claim is rechecked here, under
	// the same stripe failRunForAttempt holds: a moved
	// attempt or an already-recorded one refuses by name
	// and the landing stands down, leaving the recorded
	// failure exactly as it stands.
	unlock := e.lockRunFailure(runID)
	defer unlock()
	done, failed := 0, 0
	for _, r := range results {
		if r.Err != nil {
			failed++
		} else {
			done++
		}
	}
	total := done + failed
	progressNow := 95
	run, gerr := e.runs.GetRun(owner, runID)
	isLocal := false
	if gerr == nil {
		progressNow = run.Progress
		isLocal = e.runJudgedLocally(run, attempt)
		if attempt > 0 && e.failureAttemptHandled(owner, run, attempt) {
			return
		}
	}
	switch {
	case errors.Is(panelErr, errLocalJudgeThrash):
		// The speed guard's stop (reliability fix,
		// 2026-12-05): its own kind, ahead of the local
		// unavailable case below, with the same
		// stronger-kind care as the timeout case.
		if gerr == nil && run.FailureKind == "" {
			if _, kerr := e.runs.SetRunFailureKind(owner, runID, store.FailureKindLocalThrash); kerr != nil {
				e.log.Refuse("runs", "run_failure_kind_failed", "thrash failure kind was not stored", "owner", owner, "run_id", runID, "error", kerr.Error())
			}
		}
	case isLocal && localJudgeUnavailable(panelErr):
		// The local class (reliability fix, 2026-12-05):
		// a partial landing on the local route whose
		// unfinished critics died with the local judge
		// carries the local kind, with the same
		// stronger-kind care as the timeout case below.
		if gerr == nil && run.FailureKind == "" {
			if _, kerr := e.runs.SetRunFailureKind(owner, runID, store.FailureKindLocalUnavailable); kerr != nil {
				e.log.Refuse("runs", "run_failure_kind_failed", "local unavailable failure kind was not stored", "owner", owner, "run_id", runID, "error", kerr.Error())
			}
		}
	case !isLocal && mimo.QuotaExhausted(panelErr):
		if _, kerr := e.runs.SetRunFailureKind(owner, runID, store.FailureKindQuota); kerr != nil {
			e.log.Refuse("runs", "run_failure_kind_failed", "quota failure kind was not stored", "owner", owner, "run_id", runID, "error", kerr.Error())
		}
	case mimo.IsTimeout(panelErr):
		if gerr == nil && run.FailureKind == "" {
			if _, kerr := e.runs.SetRunFailureKind(owner, runID, store.FailureKindTimeout); kerr != nil {
				e.log.Refuse("runs", "run_failure_kind_failed", "timeout failure kind was not stored", "owner", owner, "run_id", runID, "error", kerr.Error())
			}
		}
	}
	reason := fmt.Sprintf("The panel finished incomplete: %d of %d critics reported, so no verdict was issued. The finished critics' findings are saved on this run. Finish the panel from the run page to complete it; the finished critics are not judged again.", done, total)
	var covErr *panel.CoverageError
	if failed == 0 && errors.As(panelErr, &covErr) {
		reason = "The panel finished incomplete: every critic reported, but the coverage receipts show material that was never judged, so no verdict was issued. The findings are saved on this run. Finish the panel from the run page to complete it; the finished critics are not judged again."
	}
	// The partial landing records its own attempt in the
	// history (gate fix round 3, 2026-12-04): it used to
	// write no entry, so the partial panel never appeared
	// in the run's attempts, and when the completing
	// finish-panel resume later failed, that failure was
	// recorded under the original attempt's number, two
	// executions sharing one history identity. The record
	// carries the same shape handleFailedAttempt writes.
	if gerr == nil {
		rec := e.attemptRecordFor(run, "panel", panelErr, reason, time.Now().UTC())
		if _, rerr := e.runs.RecordRunAttempt(owner, runID, rec); rerr != nil {
			e.log.Refuse("runs", "attempt_record_failed", "the partial panel's attempt was not recorded in the run history", "owner", owner, "run_id", runID, "attempt", rec.Number, "error", rerr.Error())
		}
	}
	if _, rerr := e.runs.SetRunFailure(owner, runID, reason); rerr != nil {
		e.log.Refuse("runs", "run_failure_reason_failed", "failure reason was not stored", "owner", owner, "run_id", runID, "error", rerr.Error())
	}
	if _, uerr := e.runs.UpdateRun(owner, runID, store.StatusFailed, progressNow); uerr != nil {
		e.log.Refuse("runs", "run_update_failed", "partial run state was not stored", "owner", owner, "run_id", runID, "error", uerr.Error())
	}
	// The landing is the run's terminal word for this
	// attempt, and a partial landing forbids auto-retry
	// by contract: completion runs through the
	// finish-panel door alone (gate fix round 5,
	// 2026-12-05). Any owed-retry stamp still standing
	// is therefore by definition not an owed auto-retry,
	// and it clears as part of the landing, through the
	// same helper the launch funnels use. Left standing,
	// the stamp would leave a terminally failed run for
	// a later restart's boot recovery to auto-relaunch,
	// clearing the preserved findings the partial
	// contract exists to keep: the exact relaunch the
	// contract reserves for the door.
	e.setRunRetryPending(owner, runID, false)
	e.log.Refuse("runs", "panel_partial_landing", "panel finished incomplete; the run lands failed and resumable with every finished critic's findings kept, and no verdict was issued", "owner", owner, "run_id", runID, "critics_done", done, "critics_failed", failed, "error", panelErr.Error())
	e.hub.Publish(progress.Event{RunID: runID, CriticID: 0, Percent: progressNow, Status: store.StatusFailed})
	e.forgetLaunch(runID)
	e.EmailRunResult(owner, runID)
	e.markFileEmailStage(owner, runID)
}

// plainFailureReason turns a pipeline failure into the words the
// run page shows its owner: what was tried and why it did not
// work, in plain language, with the next step when there is an
// obvious one. It classifies the pipeline's own errors (the
// fetchguard and fetch messages are this codebase's stable
// strings, and timeouts are recognised through mimo.IsTimeout,
// which understands transport deadlines); anything unrecognised
// gets the honest generic for its stage. Raw error text never
// reaches this function's output.
func plainFailureReason(stage string, err error, sourceType, source string) string {
	return plainFailureReasonMode(stage, err, sourceType, source, false)
}

// plainFailureReasonMode is plainFailureReason with the run's
// mode: a single-critic run's panel-stage reasons name the
// single critic, never the five-critic panel (release 1.8.0).
func plainFailureReasonMode(stage string, err error, sourceType, source string, single bool) string {
	what := "the page"
	if (sourceType == "url" || sourceType == "repo") && source != "" {
		if u, perr := url.Parse(source); perr == nil && u.Host != "" {
			what = u.Host
		}
	}
	msg := ""
	if err != nil {
		msg = err.Error()
	}
	switch stage {
	case "fetch":
		switch {
		case ghapp.IsNotInstalled(err):
			// Our own authored refusal (TODO T-H.12): the text
			// names the repo and the fix, so it goes to the run
			// page verbatim in substance.
			if owner, repo, _, ok := ParseGitHubRepoRef(source); ok {
				return (&ghapp.NotInstalledError{Owner: owner, Repo: repo}).Error() + " Nothing was scored."
			}
			return "The GitHub App is not installed on that repository: install the Critic Workbench GitHub App on it, then run it again. Nothing was scored."
		case strings.Contains(msg, "non-public"), strings.Contains(msg, "scheme"):
			return "That address is not a public website the panel can fetch. Use the site's public address, like alphaflux.net."
		case strings.Contains(msg, "did not resolve"), strings.Contains(msg, "no such host"), strings.Contains(msg, "resolved to no addresses"):
			return fmt.Sprintf("We could not find %s. Check the address for typos and try again.", what)
		case mimo.IsTimeout(err):
			return fmt.Sprintf("We tried to load %s, but the site took too long to answer. Try the run again in a moment.", what)
		default:
			if code, ok := fetchStatusCode(msg); ok {
				if code == http.StatusNotFound {
					return fmt.Sprintf("We could not load %s: the site answered that this page does not exist (404). Check the address and try again.", what)
				}
				return fmt.Sprintf("We could not load %s: the site answered with an error (status %d). Try the run again in a moment.", what, code)
			}
			return fmt.Sprintf("We could not load %s. The page could not be fetched; try the run again in a moment.", what)
		}
	case "provider":
		// Route resolution refused the run's provider route
		// before any call was made (security fix, 2026-12-04):
		// the error is the guard's own authored refusal text
		// (ProviderEndpointMessage, bedrockKeyMessage, or
		// providerAccountMessage),
		// naming the problem and the fix, so like the fetch
		// case's NotInstalledError it goes to the run page
		// verbatim. Before this case existed the stage fell
		// through to the generic default, whose "running it
		// again usually works" is deterministically wrong for
		// a guard refusal: the saved profile is re-refused at
		// every dispatch until the profile itself changes, so
		// the run page, the MCP reads, and the failure email
		// all showed advice that could never work while the
		// authored text sat in the diag log alone (security
		// gate round 3, finding 2). Anything else at this
		// stage gets the honest generic for it.
		if msg == ProviderEndpointMessage || msg == bedrockKeyMessage || msg == providerAccountMessage {
			return msg
		}
		return "The run's provider route was refused before judging started. Nothing was scored."
	case "pack":
		// The pack pipeline refused the run before dispatch
		// (Lane D, 2026-12-09): the error is the pipeline's
		// own authored refusal (a *packdispatch.Refusal whose
		// text leads with its stable kind and names the
		// problem and the fix), so it goes to the run page
		// verbatim in substance, the provider case's
		// discipline. The generic default's "running it again
		// usually works" would be wrong for these refusals:
		// an unfitted or drifted judge, a refused
		// calibration, and an over-budget slice are all
		// re-refused at every dispatch until the underlying
		// state changes. Anything else at this stage gets
		// the honest generic for it.
		var packRef *packdispatch.Refusal
		if errors.As(err, &packRef) {
			return msg + " Nothing was scored."
		}
		return "The pack pipeline refused this run before judging started. Nothing was scored."
	case "flatten":
		return "The page loaded, but it could not be turned into readable text for the panel. Nothing was scored."
	case "panel":
		if errors.Is(err, errFindingStoreLoss) {
			// The store-loss landing (gate fix round 3,
			// 2026-12-04): the judging finished; the
			// findings could not be saved. The words say
			// exactly that, never that nothing was scored
			// by the critic itself.
			if single {
				return "The single critic finished reviewing, but its findings could not be saved, so this run cannot be completed from them. Nothing was scored from the lost findings; running it again usually works."
			}
			return "The critics finished reviewing, but some findings could not be saved, so this run cannot be completed from them. Nothing was scored from the lost findings; running it again usually works."
		}
		var capErr *runTokenCapError
		if errors.As(err, &capErr) {
			return fmt.Sprintf("This run was stopped because it passed the per-run token limit: %d tokens used of %d allowed (CRITIC_MAX_RUN_TOKENS). Nothing was scored; split the material into smaller runs, or raise the limit in the server configuration.", capErr.Used, capErr.Cap)
		}
		var fbErr *routeFailoverError
		if errors.As(err, &fbErr) {
			// Two failures, both named (release 1.9.0):
			// the MiMo route ran out of credits and the
			// local fallback judge could not answer
			// either. Checked before the quota branch:
			// the combined error still unwraps to the
			// quota refusal, and blaming the quota alone
			// would hide the dead fallback.
			return fmt.Sprintf("This run stopped because the %s judge route ran out of credits and the local fallback judge (%s) could not answer either. Nothing was scored; the run can be tried again once credits renew, or judged on the local route instead.", judgeRoutePlainName(fbErr.Position), fbErr.Model)
		}
		if reason, ok := providerGuardCallReason(err); ok {
			// A member-route call refused by the provider
			// transport guard at dial or redirect time
			// (security gate round 4, finding 1): the guard's
			// authored reason, not the generic panel sentence
			// below. Round 3 gave the provider stage this
			// passthrough for dispatch refusals; the dial and
			// hop refusals route past that stage and land
			// here, and for the non-public shapes the generic
			// "running it again usually works" is
			// deterministically wrong, since the guard
			// re-refuses the same saved profile until the
			// profile itself changes.
			//
			// This branch sits BEFORE both the quota branch
			// and the timeout branch, because both of those
			// read through the whole error tree the panel
			// hands over, and that tree is a join of every
			// critic call's error. The timeout branch reads
			// the refusal's own resolver cause through its
			// Unwrap, and that cause can itself be
			// timeout-class (a DNS lookup that timed out, or
			// the guarded dial's own configured deadline
			// expiring during resolution), so it would claim
			// an unresolved refusal and store the generic
			// timeout sentence for it (security gate round 6,
			// finding 1). The quota branch runs errors.As
			// over the same join, so an answered 402 from ONE
			// call claims a mixed error whose later calls the
			// guard refused, the DNS-rebinding mid-run flip
			// (security gate round 7, finding 1). The typed
			// refusal is the more specific signal in both
			// contests: it is constructed only at guard
			// refusal points, so its presence names a cause
			// that really happened on this run, and a genuine
			// quota stop or panel timeout never carries one.
			// The two branches above cannot preempt it
			// either: the token cap error is a standalone
			// typed error the budget builds without wrapping
			// the panel error, so a refusal chain never
			// contains one; and the failover error wraps only
			// a quota-exhausted primary and the unguarded
			// local fallback (guardModeNone by design),
			// neither of which can be a member guard refusal.
			return reason
		}
		if errors.Is(err, errLocalJudgeThrash) {
			// The speed guard's stop (reliability fix,
			// 2026-12-05): typed, so it is read before the
			// shape classifiers below, exactly like the
			// guard refusal above: a thrash stop's joined
			// error also carries the deadlines the dying
			// calls hit, and blaming the timeout would hide
			// the measured cause and its remedy.
			return "The local judge is answering too slowly to judge this run: its generation speed fell below the safe floor, which usually means the graphics card is shared with another model or the model no longer fits in video memory. Nothing was scored from the stopped calls; free the card, then run again."
		}
		if mimo.QuotaExhausted(err) {
			if single {
				return "This run stopped because the model provider reports the account quota is used up (the Token Plan credit window is spent). Nothing was scored. The run can be tried again once the plan's credits renew or a paid balance is available."
			}
			return "This run stopped because the model provider reports the account quota is used up (the Token Plan credit window is spent). Nothing was scored. The panel can run again once the plan's credits renew or a paid balance is available."
		}
		if mimo.IsTimeout(err) || errors.Is(err, context.DeadlineExceeded) {
			if single {
				return "The run timed out: the single critic's model did not finish answering in time. Nothing was scored; running it again usually works."
			}
			return "The panel timed out: the critics' model did not finish answering in time. Nothing was scored; running it again usually works."
		}
		if strings.Contains(msg, "connection refused") || strings.Contains(msg, "status 502") || strings.Contains(msg, "status 503") {
			return "The judge model endpoint could not be reached (service stopped or restarting). Nothing was scored; check the model service and try again."
		}
		if single {
			return "The single critic could not finish reviewing this run. Nothing was scored; running it again usually works."
		}
		return "The five critics could not finish reviewing this run. Nothing was scored; running it again usually works."
	case "gate":
		return "The staged upload could not be read for the panel run. Nothing was scored."
	case "reaped":
		return "This run ran past its time limit and was stopped so it could not hang forever. Nothing was scored; running it again usually works."
	default:
		return "The run stopped before it finished. Nothing was scored; running it again usually works."
	}
}

// fetchStatusCode pulls the HTTP status out of the fetch path's
// "fetch: status %d" refusal. A boolean false means the error
// was not a status refusal.
func fetchStatusCode(msg string) (int, bool) {
	const marker = "status "
	i := strings.Index(msg, marker)
	if i < 0 {
		return 0, false
	}
	rest := msg[i+len(marker):]
	end := 0
	for end < len(rest) && rest[end] >= '0' && rest[end] <= '9' {
		end++
	}
	if end == 0 {
		return 0, false
	}
	code, err := strconv.Atoi(rest[:end])
	if err != nil {
		return 0, false
	}
	return code, true
}

// criticTracker folds panel.CriticProgress reports into the
// run's recorded per-critic stage state. It is the one place
// that knows how a report becomes a bar: a critic is waiting
// until its first start report, running while sections are
// outstanding, and done or failed when finish() applies the
// panel's merged verdicts. Percent is always sections finished
// over sections owed: recorded state, never an estimate.
type criticTracker struct {
	mu        sync.Mutex
	seated    []int
	started   map[int]bool
	completed map[int]int
	total     map[int]int
	failed    map[int]bool
	final     map[int]bool
	finalOK   map[int]bool
	// unit and callStart carry the in-flight (section,
	// pass) unit and its start time per critic (progress
	// honesty, Critic 1 fix, 2026-12-04), rendered into
	// the snapshot while the critic is running.
	unit      map[int]string
	callStart map[int]time.Time
}

func newCriticTracker() *criticTracker {
	return newCriticTrackerSized(progress.PanelSize)
}

// newCriticTrackerSized builds a tracker over the full
// panel of the given size (Wave 2 Lane H, 2026-12-09): a
// run that seats more than the default five tracks every
// critic it seated.
func newCriticTrackerSized(n int) *criticTracker {
	if n <= 0 {
		n = progress.PanelSize
	}
	seated := make([]int, 0, n)
	for id := 1; id <= n; id++ {
		seated = append(seated, id)
	}
	return &criticTracker{
		seated:    seated,
		started:   map[int]bool{},
		completed: map[int]int{},
		total:     map[int]int{},
		failed:    map[int]bool{},
		final:     map[int]bool{},
		finalOK:   map[int]bool{},
		unit:      map[int]string{},
		callStart: map[int]time.Time{},
	}
}

// newCriticTrackerSeated builds a tracker over exactly the
// given critic IDs: a restricted or single-critic execution
// (release 1.8.0) seats a subset of the panel, and its
// progress snapshots must name only the critics actually
// seated, never the full five. An empty list is the full
// panel, exactly like newCriticTracker.
func newCriticTrackerSeated(ids []int) *criticTracker {
	if len(ids) == 0 {
		return newCriticTracker()
	}
	t := newCriticTracker()
	t.seated = append([]int(nil), ids...)
	return t
}

func (t *criticTracker) apply(ev panel.CriticProgress) {
	t.mu.Lock()
	defer t.mu.Unlock()
	if ev.Started {
		t.started[ev.CriticID] = true
		if ev.Section > 0 {
			t.unit[ev.CriticID] = fmt.Sprintf("section %d, pass %s", ev.Section, ev.Pass)
		}
		if !ev.CallStartedAt.IsZero() {
			t.callStart[ev.CriticID] = ev.CallStartedAt
		}
	}
	if ev.TotalSections > 0 {
		t.total[ev.CriticID] = ev.TotalSections
	}
	if ev.CompletedSections > t.completed[ev.CriticID] {
		t.completed[ev.CriticID] = ev.CompletedSections
	}
	if ev.Failed {
		t.failed[ev.CriticID] = true
	}
}

// finish applies the merged panel verdicts: a critic whose calls
// all returned is done at 100; a critic with any failed call is
// failed at the share it truly completed.
func (t *criticTracker) finish(results []panel.CriticResult) {
	t.mu.Lock()
	defer t.mu.Unlock()
	for _, r := range results {
		t.final[r.Critic.ID] = true
		t.finalOK[r.Critic.ID] = r.Err == nil
		if r.Err == nil && t.total[r.Critic.ID] > 0 {
			t.completed[r.Critic.ID] = t.total[r.Critic.ID]
		}
	}
}

// snapshot renders the current state as the run record's
// critic entries for the seated critics only, plus their
// mean percent. A full panel seats all five; a restricted or
// single-critic execution seats its subset, and the record
// must never claim critics the run did not seat.
func (t *criticTracker) snapshot() ([]store.CriticState, int) {
	t.mu.Lock()
	defer t.mu.Unlock()
	states := make([]store.CriticState, 0, len(t.seated))
	sum := 0
	for _, id := range t.seated {
		percent := 0
		if t.total[id] > 0 {
			percent = t.completed[id] * 100 / t.total[id]
		}
		status := store.CriticWaiting
		switch {
		case t.final[id] && t.finalOK[id]:
			status, percent = store.CriticDone, 100
		case t.final[id]:
			status = store.CriticFailed
		case t.started[id]:
			status = store.CriticRunning
		}
		st := store.CriticState{ID: id, Status: status, Percent: percent}
		if status == store.CriticRunning {
			// The in-flight unit and call start ride the
			// state only while the critic is running: a
			// finished critic has no unit in flight, and
			// the record must not claim one.
			st.Unit = t.unit[id]
			st.StartedAt = t.callStart[id]
		}
		states = append(states, st)
		sum += percent
	}
	if len(t.seated) == 0 {
		return states, 0
	}
	return states, sum / len(t.seated)
}

// SSRF guard for the fetch path. The policy itself lives in
// internal/fetchguard, shared verbatim with the live page walker
// (cmd/walker) so both outbound paths enforce exactly one policy:
// the workbench container sits on the home LAN, so a user-supplied
// URL is never fetched, or navigated to, until it is proven public.
//
// Test seams (tests only, production leaves both at defaults):
// FetchResolver overrides DNS resolution so tests can map fake
// hostnames to chosen addresses without touching real DNS, and
// FetchAllowHosts is an exact-hostname allowlist so tests can admit
// an httptest server (which binds loopback) explicitly. There is no
// configuration or environment path that populates the allowlist.
var FetchResolver = func(ctx context.Context, host string) ([]net.IP, error) {
	return net.DefaultResolver.LookupIP(ctx, "ip", host)
}

var FetchAllowHosts = map[string]bool{}

// transportRetries is the number of EXTRA attempts a critic
// call gets when the failure is transient (TODO T-H.17a):
// a body read cut, a reset, a timeout, a 429, or a 5xx.
// Permanent answers (auth, quota, other 4xx) never retry.
// Config: CRITIC_PANEL_TRANSPORT_RETRIES, default 2.
func transportRetries() int {
	raw := strings.TrimSpace(os.Getenv("CRITIC_PANEL_TRANSPORT_RETRIES"))
	if raw == "" {
		return 2
	}
	n, err := strconv.Atoi(raw)
	if err != nil || n < 0 {
		return 2
	}
	if n > 5 {
		return 5
	}
	return n
}

// transportBackoff spaces transport retries: 5s, 20s, 60s,
// then 60s. A package var so tests can shrink it to nothing.
var transportBackoff = func(attempt int) time.Duration {
	switch attempt {
	case 1:
		return 5 * time.Second
	case 2:
		return 20 * time.Second
	default:
		return 60 * time.Second
	}
}

// panelSectionChars is the maximum size of one panel material
// section, in characters, for chunked panel dispatch. Like every
// other limit it is configuration: config.PanelSectionChars,
// loaded from CRITIC_PANEL_SECTION_CHARS and validated at load.
// A hand-built config with no positive value (direct test
// constructions) falls back to the panel package default, never
// to a decision buried in the dispatch logic.
func (e *Engine) panelSectionChars() int {
	if e.cfg.PanelSectionChars > 0 {
		return e.cfg.PanelSectionChars
	}
	return panel.DefaultMaxSectionChars
}

// panelFileSections reports whether chunked panel dispatch
// splits repo-shaped material one file per critic call
// (release 1.13.0). Like every other limit it is
// configuration: config.PanelFileSections, loaded from
// CRITIC_PANEL_FILE_SECTIONS.
func (e *Engine) panelFileSections() bool {
	return e.cfg.PanelFileSections
}

// maxFetchRedirects is the redirect cap. Like every other limit it
// is configuration, read from CRITIC_MAX_FETCH_REDIRECTS with a
// small default, never a decision buried in the fetch logic.
func maxFetchRedirects() int {
	const fallback = 3
	raw := strings.TrimSpace(os.Getenv("CRITIC_MAX_FETCH_REDIRECTS"))
	if raw == "" {
		return fallback
	}
	n, err := strconv.Atoi(raw)
	if err != nil || n < 0 {
		return fallback
	}
	return n
}

// validateFetchTarget proves one URL (the initial target or one
// redirect hop) is fetchable: scheme, host, and every address the
// host resolves to. It delegates to internal/fetchguard with the
// test seams above wired in, so the fetch path and the walker
// enforce the identical policy.
func validateFetchTarget(ctx context.Context, raw string) error {
	return fetchguard.Guard{Resolver: FetchResolver, AllowHosts: FetchAllowHosts}.ValidateTarget(ctx, raw)
}

// fetchText GETs a URL as text under the SSRF guard above, the
// config size cap, and the config request timeout.
func (e *Engine) fetchText(rawURL string) (string, error) {
	return e.fetchTextFor(rawURL, "")
}

// isGitHubHost reports whether a host is one the caller's stored
// GitHub token may be sent to. The token never goes anywhere else.
func isGitHubHost(host string) bool {
	return host == "github.com" || host == "api.github.com"
}

// fetchTextFor is fetchText on behalf of one account: when that
// account has a GitHub token stored (PUT /api/me/github), requests
// to github.com or api.github.com carry it as an Authorization
// header, on the first request and on any redirect hop that stays
// on a GitHub host. The SSRF guard is consulted exactly as before
// and is never weakened by the header.
func (e *Engine) fetchTextFor(rawURL, userID string) (string, error) {
	ctx, cancel := context.WithTimeout(context.Background(), e.cfg.RequestTimeout())
	defer cancel()
	if err := validateFetchTarget(ctx, rawURL); err != nil {
		e.log.Refuse("runs", "fetch_refused_ssrf", "URL fetch refused by the SSRF guard", "url", rawURL, "error", err.Error())
		return "", err
	}
	req, err := http.NewRequestWithContext(ctx, http.MethodGet, rawURL, nil)
	if err != nil {
		return "", fmt.Errorf("build fetch request: %w", err)
	}
	req.Header.Set("User-Agent", "cortex-critic-workbench/1")
	authHeader := ""
	if userID != "" {
		authHeader = e.h().GitHubAuthHeader(ctx, userID)
	}
	applyAuth := func(rq *http.Request) {
		if authHeader != "" && isGitHubHost(rq.URL.Hostname()) {
			rq.Header.Set("Authorization", authHeader)
		}
	}
	applyAuth(req)
	client := &http.Client{
		Timeout: e.cfg.RequestTimeout(),
		CheckRedirect: func(next *http.Request, via []*http.Request) error {
			if len(via) >= maxFetchRedirects() {
				return fmt.Errorf("fetch: redirect cap of %d exceeded", maxFetchRedirects())
			}
			if err := validateFetchTarget(next.Context(), next.URL.String()); err != nil {
				e.log.Refuse("runs", "fetch_refused_ssrf", "redirect target refused by the SSRF guard", "url", next.URL.String(), "error", err.Error())
				return err
			}
			applyAuth(next)
			return nil
		},
	}
	resp, err := client.Do(req)
	if err != nil {
		return "", fmt.Errorf("fetch: %w", err)
	}
	defer resp.Body.Close()
	if resp.StatusCode < 200 || resp.StatusCode > 299 {
		return "", fmt.Errorf("fetch: status %d", resp.StatusCode)
	}
	limit := e.cfg.MaxUploadBytes
	if limit <= 0 {
		limit = 1 << 20
	}
	raw, err := io.ReadAll(io.LimitReader(resp.Body, limit+1))
	if err != nil {
		return "", fmt.Errorf("read fetch body: %w", err)
	}
	if int64(len(raw)) > limit {
		return "", fmt.Errorf("fetch: body exceeds size cap of %d bytes", limit)
	}
	return string(raw), nil
}

// splitLocation parses a finding location of the form file:line.
// A location without a numeric suffix is kept whole as the file.
// dropDetailsForExport mirrors stored drop records into the
// export package's shape, so every report surface renders the
// same dropped findings the run record holds.
func dropDetailsForExport(details []store.DropRecord) []export.DropDetail {
	if len(details) == 0 {
		return nil
	}
	out := make([]export.DropDetail, 0, len(details))
	for _, d := range details {
		out = append(out, export.DropDetail{
			Critic: d.Critic, Reason: d.Reason, Title: d.Title,
			File: d.File, Line: d.Line, Quote: d.Quote, Section: d.Section,
		})
	}
	return out
}

// dropQuote shortens a dropped finding's evidence to the
// quote a drop record keeps: the first 240 characters, with
// an ellipsis marker when the evidence ran longer. A drop
// record is a pointer back at a near-miss, not a second copy
// of the material.
func dropQuote(evidence string) string {
	const maxDropQuoteChars = 240
	r := []rune(strings.TrimSpace(evidence))
	if len(r) <= maxDropQuoteChars {
		return string(r)
	}
	return string(r[:maxDropQuoteChars]) + " ..."
}
