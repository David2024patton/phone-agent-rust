package runexec

// The cross-check wiring (TODO T-H.16): after a pair run's
// panel finishes, one structured call checks every claim on
// the face against the code and the gated list lands on the
// run record. The seam (runCrosscheck) is a package variable
// so tests can substitute a canned list, the same discipline
// as buildPanelRunner. A cross-check failure never fails the
// run: it is logged as a refusal and the run keeps the nil
// verification that says "no verification list", which is a
// different statement from an empty list.

import (
	"context"
	"errors"
	"net/http"
	"os"
	"strconv"
	"strings"
	"time"

	"criticworkbench/internal/crosscheck"
	"criticworkbench/internal/judgeroute"
	"criticworkbench/internal/mimo"
	"criticworkbench/internal/provider"
	"criticworkbench/internal/store"
)

// crosscheckPartChars bounds each part handed to the
// cross-check call, in runes. It follows the panel section
// size's pattern: deployment config (CRITIC_CROSSCHECK_PART_
// CHARS) wins, the package default is the fallback.
func crosscheckPartChars() int {
	raw := strings.TrimSpace(os.Getenv("CRITIC_CROSSCHECK_PART_CHARS"))
	if raw == "" {
		return 60000
	}
	n, err := strconv.Atoi(raw)
	if err != nil || n <= 0 {
		return 60000
	}
	return n
}

func capRunes(s string, max int) string {
	r := []rune(s)
	if len(r) <= max {
		return s
	}
	return string(r[:max])
}

// RunCrosscheck is the crosscheck seam.
var RunCrosscheck = func(e *Engine, owner, runID, face, code string, attempt int, guard func() bool) ([]store.VerificationEntry, int, error) {
	// Speed guard consult (gate fix round 1, 2026-12-05;
	// attempt-scoped, gate fix round 2, 2026-12-05): the
	// cross-check builds its own client, so the panel
	// runner's latch check never sees its call. A run
	// whose panel latched the guard under the EXECUTING
	// attempt refuses here, before the call is spent on
	// the thrashing judge; the refusal is the guard's
	// typed error, and finishCrosscheck treats it as a
	// stop already named on the diag channel (the run
	// carries no verification list), the cross-check's
	// failure shape minus a second refusal line. The
	// attempt is threaded from the execution, the same way
	// the landing-gate closure travels: a superseded
	// execution's leftover mark must not stand down the
	// live attempt's cross-check.
	if _, stopped := e.thrashStopForStage(owner, runID, "crosscheck", attempt); stopped {
		return nil, 0, errLocalJudgeThrash
	}
	key := e.cfg.MiMoAPIKey
	if stored, ok := e.h().MiMoKey(context.Background()); ok {
		key = stored
	}
	// Cheap jobs ride the cheap route (provider choice,
	// 2026-11-09, Chris and Vivienne's rule: save the strong
	// model for the panel). When the run's account resolved a
	// provider route at panel start, the cross-check rides
	// that same route and its cheap model; otherwise it rides
	// the server's grunt model (flash) instead of the panel
	// model it used before.
	var client mimo.API
	model := e.cfg.MiMoGruntModel
	if settings, ok := e.panelSettingsFor(runID); ok && settings.route.name != "" && settings.route.name != provider.Server {
		route := settings.route
		if route.model != "" {
			model = route.model
		}
		if route.endpoint == "" && route.name == provider.MiMo {
			route.endpoint = e.cfg.MiMoBaseURL
		}
		client = newProviderClient(route, model, e.cfg.PanelCallTimeout(), e.log, guardLimitsFromConfig(e.cfg))
	} else if settings, ok := e.panelSettingsFor(runID); ok && settings.route.judgeRoute != "" {
		// Judge route switch (2026-11-14): a server-route
		// run's cross-check rides the same switch position
		// the panel judged through: the grunt model on a
		// MiMo position, the local model itself on the
		// local position, which has no cheaper sibling.
		route := settings.route
		vmodel := model
		if route.judgeRoute == judgeroute.Local {
			vmodel = route.model
		}
		mc := mimo.NewClient(route.endpoint, route.apiKey, vmodel)
		mc.HTTPClient = &http.Client{Timeout: e.cfg.PanelCallTimeout()}
		client = mc
	} else {
		mc := mimo.NewClient(e.cfg.MiMoBaseURL, key, model)
		mc.HTTPClient = &http.Client{Timeout: e.cfg.PanelCallTimeout()}
		client = mc
	}
	recorder := &TokenRecorder{}
	// The per-call diagnostic's route descriptor (Lane 6
	// item 3): the cross-check's calls are judge calls too,
	// and each one leaves its panel_critic_call event.
	callRoute, callEndpoint := "", ""
	if settings, ok := e.panelSettingsFor(runID); ok {
		callRoute = settings.route.name
		callEndpoint = settings.route.endpoint
	}
	chat := func(ctx context.Context, system, user string) (string, error) {
		callStart := time.Now()
		res, err := client.Chat(ctx, []mimo.Message{
			{Role: "system", Content: system},
			{Role: "user", Content: user},
		})
		e.logPanelCriticCall(owner, runID, 0, "crosscheck", callRoute, callEndpoint, model, client, res, err, time.Since(callStart))
		if err != nil {
			return "", err
		}
		recorder.add(owner, runID, res.Model, res.Usage)
		return res.Content, nil
	}
	ctx, cancel := context.WithTimeout(context.Background(), e.cfg.PanelTimeout())
	defer cancel()
	entries, drops, err := crosscheck.Run(ctx, chat,
		capRunes(face, crosscheckPartChars()), capRunes(code, crosscheckPartChars()),
		crosscheck.DefaultMaxClaims)
	// Interior landing gate (gate fix round 10,
	// 2026-12-05): the call above ran on a fresh context
	// the reap's cancel never reaches, so the watchdog
	// can record the execution's attempt and close the
	// run while the claims were being checked. The gate
	// is consulted before the token logs store, mirroring
	// the gap audit's post-judging check: a stood-down
	// cross-check stores no token logs and returns no
	// entries, and finishCrosscheck's own gate check
	// keeps the verification list off the closed record
	// too. A nil guard means no execution owns this call
	// and the check passes.
	if guard != nil && !guard() {
		return nil, 0, nil
	}
	for _, entry := range recorder.all() {
		if entry.Model == "" || entry.Model == "unknown" {
			entry.Model = model
		}
		if lerr := e.runs.AddTokenLog(entry); lerr != nil {
			e.log.Refuse("runs", "token_log_failed", "cross-check token log was not stored", "owner", owner, "run_id", runID, "error", lerr.Error())
		}
	}
	if err != nil {
		return nil, 0, err
	}
	out := make([]store.VerificationEntry, 0, len(entries))
	for _, e := range entries {
		out = append(out, store.VerificationEntry{
			Claim: e.Claim, Status: e.Status, FaceQuote: e.FaceQuote,
			CodeQuote: e.CodeQuote, Note: e.Note, FormatVersion: 1,
		})
	}
	return out, drops, nil
}

// finishCrosscheck runs the cross-check for a finished pair
// run and stores the list. Called on the done path only,
// before filing and email so both carry the list. It
// reports whether the speed guard stood the stage down,
// so the caller's stage board line can name the guard as
// the cause instead of the generic did-not-complete line
// (gate fix round 2, 2026-12-05).
//
// The guard is the caller's landing gate (gate fix round
// 9, 2026-12-05): the check call runs on a fresh context
// the reap's cancel never reaches, so the watchdog can
// record the execution's attempt and close the run while
// the claims are being checked. The gate is threaded
// into the seam and re-checked there before its token
// logs store, and re-checked here before the
// verification list is stored (gate fix round 10,
// 2026-12-05: the token logs rode inside the seam,
// upstream of the only check, so a reap landing during
// the call still appended them to the closed record):
// a stood-down cross-check stores nothing at all and
// claims no completion, and the caller re-checks the
// gate before it marks the stage either way. A nil
// guard means no execution owns this call and the check
// passes.
func (e *Engine) finishCrosscheck(owner, runID, face, code string, attempt int, guard func() bool) bool {
	entries, drops, err := RunCrosscheck(e, owner, runID, face, code, attempt, guard)
	if err != nil {
		if errors.Is(err, errLocalJudgeThrash) {
			// The speed guard stopped the run's judge
			// during its panel (gate fix round 1,
			// 2026-12-05): the consult named the stop on
			// the diag channel; the run carries no
			// verification list, as for any cross-check
			// that did not run. The caller names the
			// guard on the stage board.
			return true
		}
		e.log.Refuse("runs", "crosscheck_failed", "the pair cross-check did not complete; the run carries no verification list", "owner", owner, "run_id", runID, "error", err.Error())
		return false
	}
	if guard != nil && !guard() {
		return false
	}
	if _, err := e.runs.SetRunVerification(owner, runID, entries, drops); err != nil {
		e.log.Refuse("runs", "crosscheck_store_failed", "verification list was not stored on the run", "owner", owner, "run_id", runID, "error", err.Error())
		return false
	}
	e.log.Info("runs", "crosscheck_done", "pair cross-check stored", "owner", owner, "run_id", runID, "entries", len(entries), "dropped", drops)
	return false
}
