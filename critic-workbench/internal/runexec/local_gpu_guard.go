package runexec

// Local judge speed guard (the local_gpu_guard module).
// The local judge shares the server's one graphics card
// with every other local model. When a second model loads
// beside it, the judge's weights spill out of video
// memory and its generation speed falls off a cliff (the
// 2026-12-04 incident: five models on one 24 GB card, the
// seated judge generating at about 1 token per second, a
// panel burning three one-hour attempts against it).
//
// observeLocalJudgeSpeed measures every completed local
// call's GENERATION speed against the configured thrash
// floor (config: LocalJudgeThrashMinTokPerSec over at
// least LocalJudgeThrashMinTokens of output). Generation
// only (gate fix round 1, 2026-12-05): the measure used
// to divide output tokens by the call's whole elapsed
// time, which includes the server's prompt processing,
// and panel prompts run to about 60k tokens, so a healthy
// judge's first call on a cold slot measured "thrash"
// from prompt work alone and stopped the run. The
// measure now takes the server's own generation rate
// when the server reports timings, and otherwise credits
// the elapsed time with a prompt-processing allowance
// (the fresh prompt tokens at the configured prefill
// floor) and judges only the window that is left; when
// no window is left, the call carries no generation
// signal and the guard takes no verdict on it.
//
// Before the reliability fix (2026-12-05) its verdict
// went nowhere: the only call site discarded both return
// values, so the guard computed the thrash condition and
// the run ground on regardless. The guard now latches
// per run: the first thrashed call marks the run, and
// every later judge call of that run is refused before
// any judge call is spent, with the typed
// errLocalJudgeThrash. The refusal covers every call a
// local judge serves: the panel runner (which the gap
// audit also rides, so its calls are covered by the
// runner's consult) refuses at its top, keyed on the
// client actually serving the call, so a call the local
// fallback judge serves after a failover is measured,
// can latch, and is refused once latched, exactly like
// a local-route call (gate fix round 8, 2026-12-05);
// and the tail stages that build their own clients, the
// findings verify and the pair cross-check, consult the
// latch before their calls (gate fix round 1,
// 2026-12-05). Every consult is attempt-scoped (gate
// fix round 2, 2026-12-05): a mark stops only the
// attempt that measured it, never a successor's stages.
// The failure lands as its own class
// (FailureKindLocalThrash), never a generic panel error,
// and the stop is named on the diag channel
// (local_judge_thrash_stop) at the moment it fires.

import (
	"errors"
	"fmt"
	"math"
	"time"

	"criticworkbench/internal/diag"
)

// The floor the guard carried as compiled constants
// before the thresholds became configuration: a hand
// built config or call with no positive values falls
// back to exactly these, never to a disabled guard.
const (
	localJudgeThrashMinTokPerSec = 5.0
	localJudgeThrashMinTokens    = 50
	// localJudgePrefillFloorTokPerSec is the fallback
	// prompt-processing credit rate, matching the config
	// default (LocalJudgePrefillFloorTokPerSec): a hand
	// built call with no positive floor credits prompt
	// time at exactly this rate.
	localJudgePrefillFloorTokPerSec = 250.0
)

// errLocalJudgeThrash is the typed refusal a latched
// run's judge calls return: the local judge measured
// thrash, so the call was never spent. Failure
// classification reads it with errors.Is and stamps
// FailureKindLocalThrash.
var errLocalJudgeThrash = errors.New("local judge stopped by the speed guard: generation speed below the thrash floor")

// localJudgeCallMeasure is one completed local call as
// the guard reads it: the token counts, the call's whole
// elapsed time, and the generation rate the server itself
// reported in its timings block (zero when it reported
// none). The elapsed time alone cannot judge generation:
// it includes the server's prompt processing, which on a
// panel-sized prompt dwarfs the generation window.
type localJudgeCallMeasure struct {
	promptTokens     int
	cachedTokens     int
	completionTokens int
	elapsed          time.Duration
	// reportedGenTokPerSec is the server's own measured
	// generation rate (mimo Timings predicted rate), or
	// zero when the server sent no timings.
	reportedGenTokPerSec float64
	// timedOut marks a call that hit its deadline with no
	// reply at all (Lane 6 item 3, Critic 9, 2026-12-07).
	// The token counts are unknown (no result came back),
	// so the measure carries the elapsed time alone and
	// the recorded sample's measure reads "timeout". The
	// thrash verdict still requires at least minTokens of
	// measured output, so a timeout sample is evidence on
	// the record, never a latch by itself: a dead endpoint
	// times out too, and that failure has its own class.
	timedOut bool
}

// observeLocalJudgeSpeed records one completed local
// call's generation speed on the diag channel and reports
// whether the call measured thrash: at least minTokens of
// output generated at under minTokPerSec. A call that timed
// out is recorded too, as a timeout sample (Lane 6 item 3):
// before that lane the observer only ever saw successes, so
// the slowest calls of all left no sample behind. The generation
// rate is the server's reported rate when it sent one;
// otherwise it is the output tokens over the generation
// window, the elapsed time minus a prompt-processing
// allowance (the FRESH prompt tokens, prompt minus
// cache-served, at the prefill floor rate). When the
// allowance covers the whole elapsed time the call
// carries no generation signal: the guard records the
// call and takes no verdict on it, rather than latching
// a judge whose only measured fault is a huge prompt.
// Non-positive thresholds and floor fall back to the
// guard's original constants.
func observeLocalJudgeSpeed(log *diag.Logger, owner, runID, model string, call localJudgeCallMeasure, minTokPerSec float64, minTokens int, prefillFloorTokPerSec float64) (float64, bool) {
	if log == nil {
		log = diag.Discard("panel")
	}
	if minTokPerSec <= 0 {
		minTokPerSec = localJudgeThrashMinTokPerSec
	}
	if minTokens <= 0 {
		minTokens = localJudgeThrashMinTokens
	}
	if prefillFloorTokPerSec <= 0 {
		prefillFloorTokPerSec = localJudgePrefillFloorTokPerSec
	}
	freshPrompt := call.promptTokens - call.cachedTokens
	if freshPrompt < 0 {
		freshPrompt = 0
	}
	var genTokPerSec float64
	basis := "prefill_allowance"
	genWindow := call.elapsed
	if call.timedOut {
		// A timeout sample carries no token-derived rate:
		// the basis names why, and the verdict branch below
		// cannot fire on zero measured output.
		basis = "timeout"
	} else if call.reportedGenTokPerSec > 0 {
		genTokPerSec = call.reportedGenTokPerSec
		basis = "server_timings"
		if call.completionTokens > 0 {
			genWindow = time.Duration(float64(call.completionTokens) / call.reportedGenTokPerSec * float64(time.Second))
		}
	} else {
		allowance := time.Duration(float64(freshPrompt) / prefillFloorTokPerSec * float64(time.Second))
		genWindow = call.elapsed - allowance
		if genWindow > 0 && call.completionTokens > 0 {
			genTokPerSec = float64(call.completionTokens) / genWindow.Seconds()
		}
	}
	rounded := math.Round(genTokPerSec*100) / 100
	loggedWindow := genWindow
	if loggedWindow < 0 {
		loggedWindow = 0
	}

	log.Info("panel", "local_judge_speed", "recorded local judge generation speed",
		"owner", owner, "run_id", runID, "model", model,
		"prompt_tokens", call.promptTokens, "cached_tokens", call.cachedTokens, "completion_tokens", call.completionTokens,
		"elapsed_ms", call.elapsed.Milliseconds(), "generation_window_ms", loggedWindow.Milliseconds(),
		"measure", basis, "tokens_per_sec", rounded)

	if basis == "prefill_allowance" && genWindow <= 0 {
		// The prompt credit covers the whole call: this
		// call says nothing about generation speed, and a
		// verdict taken on it would be a verdict on the
		// prompt's size, not the judge's health.
		return rounded, false
	}
	if call.completionTokens >= minTokens && genTokPerSec < minTokPerSec {
		log.Warn("panel", "local_judge_vram_thrash", fmt.Sprintf("local judge generation speed dropped below %g tok/s; likely duplicate model or GPU VRAM spillover", minTokPerSec),
			"owner", owner, "run_id", runID, "model", model,
			"tokens_per_sec", rounded, "elapsed_ms", call.elapsed.Milliseconds(), "measure", basis)
		return rounded, true
	}
	return rounded, false
}

// localThrashMark is one run's latched thrash evidence:
// the model that measured it, the speed it measured,
// when, and the attempt that measured it. The attempt is
// the mark's owner (gate fix round 1, 2026-12-05), the
// same discipline the run cancel registry keeps: an
// execution acts only on its own attempt's mark, so a
// superseded execution unwinding late can neither spend
// against its successor's latch nor clear it.
type localThrashMark struct {
	model     string
	tokPerSec float64
	at        time.Time
	attempt   int
}

// markLocalJudgeThrash latches a run's thrash evidence
// under the attempt that measured it. Within one attempt
// the first mark stands: it is the measurement that
// stopped the run, and later marks would only restate
// it. A NEWER attempt's mark replaces an older standing
// mark (the older execution failed to clear it on its
// way out; the current attempt measured the judge
// itself), and an OLDER attempt's late mark never
// clobbers a newer standing mark.
func (e *Engine) markLocalJudgeThrash(runID string, attempt int, model string, tokPerSec float64) {
	e.localThrashMu.Lock()
	defer e.localThrashMu.Unlock()
	if e.localThrash == nil {
		e.localThrash = map[string]localThrashMark{}
	}
	if standing, ok := e.localThrash[runID]; ok && standing.attempt >= attempt {
		return
	}
	e.localThrash[runID] = localThrashMark{model: model, tokPerSec: tokPerSec, at: time.Now().UTC(), attempt: attempt}
}

// localJudgeThrashLatched reports the thrash evidence
// latched under the given attempt, if any. A mark owned
// by another attempt is not this execution's latch: a
// later attempt measures the judge afresh, and an earlier
// attempt's leftover mark must not refuse its calls while
// its owner's clear is still unwinding.
func (e *Engine) localJudgeThrashLatched(runID string, attempt int) (localThrashMark, bool) {
	e.localThrashMu.Lock()
	defer e.localThrashMu.Unlock()
	mark, ok := e.localThrash[runID]
	if !ok || mark.attempt != attempt {
		return localThrashMark{}, false
	}
	return mark, true
}

// clearLocalJudgeThrash drops a run's latch when the
// execution that owns it ends: the latch exists to stop
// the spending of one attempt's remaining calls, and a
// later attempt of the same run must measure the judge
// afresh (the card may have been freed in the meantime,
// which is the remedy the failure words name). The clear
// is attempt-owned: it removes only the clearing
// attempt's own mark, so a superseded execution's
// deferred clear can never delete the live retry's latch.
func (e *Engine) clearLocalJudgeThrash(runID string, attempt int) {
	e.localThrashMu.Lock()
	defer e.localThrashMu.Unlock()
	if mark, ok := e.localThrash[runID]; ok && mark.attempt == attempt {
		delete(e.localThrash, runID)
	}
}

// thrashStopForStage is the tail stages' latch consult
// (gate fix round 1, 2026-12-05; attempt-scoped, gate
// fix round 2, 2026-12-05): when the EXECUTING attempt's
// own mark stands for the run, the stage named by stage
// must not spend its judge calls, and the refusal is
// named on the diag channel with the stage on it, the
// same local_judge_thrash_stop the panel runner fires
// for its own refusals. The stages are invoked from
// inside executeRunCriticsOpts, where the attempt is in
// scope, and it is threaded into them the same way the
// landing-gate closure already travels, so the consult
// reads only that attempt's mark (localJudgeThrashLatched),
// exactly like the panel runner's. The first shape read
// the standing mark under whichever attempt set it: a
// superseded execution's leftover or late latch then
// stood down the LIVE attempt's verify and cross-check,
// the cross-attempt interference the attempt ownership
// exists to prevent.
func (e *Engine) thrashStopForStage(owner, runID, stage string, attempt int) (localThrashMark, bool) {
	mark, latched := e.localJudgeThrashLatched(runID, attempt)
	if !latched {
		return localThrashMark{}, false
	}
	e.log.Refuse("runs", "local_judge_thrash_stop", "judge call not spent: the local judge speed guard stopped this run after an earlier call measured generation below the thrash floor", "owner", owner, "run_id", runID, "stage", stage, "model", mark.model, "tokens_per_sec", mark.tokPerSec)
	return mark, true
}
