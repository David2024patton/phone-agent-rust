package runexec

// Local judge failure classification (reliability fix,
// 2026-12-05; Critic 4, failover failure classes record).
// A panel that fails on the local judge route because the
// endpoint itself could not serve the calls (a deadline it
// never answered inside, a transport failure, or a
// quota-shaped answer from a route that has no account
// quota) used to be classified as provider quota
// exhaustion: the wrong kind on the record, Token Plan
// wording on the run page for a local service, retries
// treated as if a credit window were the problem, and the
// finish-panel door closed the way a spent quota closes
// it. Those stops now carry their own class end to end:
//
//   - the failure kind FailureKindLocalUnavailable, which
//     the finish-panel door accepts (a local service
//     coming back is exactly what a resume is for), and
//   - plain words that name the local service, never the
//     Token Plan.
//
// The quota path keeps its behavior on the mimo routes
// only: every consumer of this module checks whether the
// local judge served the failing attempt first
// (runJudgedLocally: the route, or the attempt's own
// served-local evidence), and mimo.QuotaExhausted itself
// is unchanged.

import (
	"criticworkbench/internal/judgeroute"
	"criticworkbench/internal/mimo"
	"criticworkbench/internal/provider"
	"criticworkbench/internal/store"
)

// runJudgedLocally reports whether the local judge served
// the FAILING ATTEMPT's calls: the run's route is the
// local one, or the runner recorded this attempt's
// served-local stop (markLocalServedStop below). Failure
// classification reads this, not the route alone (gate
// fix round 8, 2026-12-05): a fallback-served stop is a
// local stop however remote the stamped route is, and
// deriving locality from the route alone sent those stops
// to the generic timeout and transport classes with
// provider wording.
//
// Round 8 credited the run's Fallback stamp as the
// fallback evidence; gate fix round 9 (2026-12-05)
// replaced it with the per-attempt marker. The stamp is
// never-cleared HISTORY (the store says so on the split
// FallbackRoute and FallbackModel stamps, which are
// first-write-only and never cleared): it proves some
// attempt failed over, not that THIS attempt was served
// locally, and two shapes misclassified on it. Inside the stamping unit
// itself, one critic's failover stamped the run while
// its siblings' primary calls died on the remote route,
// and the partial landing took the local kind over a
// panel error whose unfinished critics all died
// remotely. And a later attempt serving on the primary
// while the stamp stood (the capacity chain can stamp
// with the failover knob off, and the runner's
// fallback-first start is gated on the knob) took the
// local kind and wording for a primary-served stop, and
// a primary quota-shaped stop additionally missed the
// quota kind, whose branch requires NOT local. The
// marker is the attempt's own evidence: recorded by the
// runner at the moment a locally served call of that
// attempt stops with a local-unavailable shape, and
// credited only to that attempt.
func (e *Engine) runJudgedLocally(run store.Run, attempt int) bool {
	if run.JudgeRoute == string(judgeroute.Local) || run.Provider == provider.Local {
		return true
	}
	return attempt > 0 && e.localServedStop(run.ID, attempt)
}

// markLocalServedStop records that the given attempt of
// the run had a call the local judge served stop with a
// local-unavailable shape: the per-attempt evidence
// runJudgedLocally credits. The evidence is in-memory,
// like the speed guard's thrash marks: classification
// runs in the same process moments after the panel
// returns, and a process death in between lands the run
// through the reap path, whose stage is not the panel
// stage the local branches require, so nothing is lost
// by the evidence dying with the process. One entry per
// run, the latest attempt to record a stop: a newer
// attempt's record replaces an older standing one, an
// older attempt's late record never clobbers a newer
// one, and the read is exact-attempt equality, so one
// attempt's evidence can never credit another.
func (e *Engine) markLocalServedStop(runID string, attempt int) {
	if attempt <= 0 {
		return
	}
	e.localStopMu.Lock()
	defer e.localStopMu.Unlock()
	if e.localStops == nil {
		e.localStops = map[string]int{}
	}
	if standing := e.localStops[runID]; standing < attempt {
		e.localStops[runID] = attempt
	}
}

// localServedStop reports whether the given attempt of
// the run recorded a locally served stop.
func (e *Engine) localServedStop(runID string, attempt int) bool {
	e.localStopMu.Lock()
	defer e.localStopMu.Unlock()
	return attempt > 0 && e.localStops[runID] == attempt
}

// localJudgeUnavailable reports whether a panel error is
// the local judge being unable to serve: a deadline the
// endpoint never answered inside (mimo.IsTimeout), a
// transport failure (mimo.IsTransport: stopped, refused,
// unreachable), or a quota-shaped answer
// (mimo.QuotaExhausted), which on the local route is the
// local service refusing, never an account quota. Callers
// apply it only to runs the local judge served
// (runJudgedLocally); on any other run the same error
// shapes keep their existing classes.
func localJudgeUnavailable(err error) bool {
	return mimo.IsTimeout(err) || mimo.IsTransport(err) || mimo.QuotaExhausted(err)
}

// plainLocalPanelReason is the run-page wording for a
// local judge stop: it names the local model service and
// the remedy, and never mentions a provider, a plan, or
// credits the local route does not have.
func plainLocalPanelReason(single bool) string {
	if single {
		return "The local judge could not take the call: the model service is stopped, unreachable, or did not answer in time. Nothing was scored; check the local model service and try again."
	}
	return "The local judge could not take the panel's calls: the model service is stopped, unreachable, or did not answer in time. Nothing was scored; check the local model service and try again."
}
