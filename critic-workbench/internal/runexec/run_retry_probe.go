package runexec

// Judge health probe and backoff before a retry
// (reliability fix, 2026-12-05; Critic 4, retry design
// record). The harness used to relaunch a failed run the
// moment it failed: when the judge itself was down (the
// 2026-12-04 shape, a local judge throttled to a crawl by
// a crowded graphics card), every attempt burned its full
// panel budget against the dead endpoint, three attempts
// over about three hours, and the run died having never
// had a working judge. Now a retry first probes the
// judge endpoint the relaunch would dispatch on:
//
//   - A probe that answers: the retry launches at once,
//     exactly as before.
//   - A probe that does not answer: the retry waits on
//     an exponential backoff (config: base, cap) and
//     probes again, up to a total wait budget (config).
//     A judge that comes back inside the budget gets the
//     retry the moment it answers.
//   - A judge still down when the wait budget is spent:
//     the retry launches anyway and the attempt itself
//     classifies the dead judge through the ordinary
//     failure path. The probe is a courtesy to a
//     restarting judge, never a second failure path, and
//     it never consumes an attempt: attempts still cap at
//     RunMaxAttempts and the failure email still sends
//     exactly once at exhaustion.
//   - A route that cannot be probed (a dispatch refusal
//     already on the resolved route, or the bedrock
//     shape, whose client cannot list models): the probe
//     is skipped by name on the diag channel and the
//     retry launches; the attempt meets the same refusal
//     at dispatch and classifies it there.
//
// The endpoint probed is the one the relaunch would
// dispatch on FIRST (gate fix round 9, 2026-12-05): for
// a MiMo-route run carrying a standing Fallback stamp
// that is the local fallback endpoint, because the
// runner starts every unit on the fallback judge while
// the stamp stands. Probing the resolved route for such
// a run certified a judge the relaunch would not call
// first: fallback down and route up burned attempts
// against the dead fallback, and route down and fallback
// up parked the full wait budget in front of a launch
// that would have succeeded.
//
// Every decision emits on the runs diag channel
// (retry_probe_waiting, retry_probe_recovered,
// retry_probe_budget_spent, retry_probe_skipped). The
// probe rides the app seam (probeJudge, wired by
// buildServer to probeJudgeEndpoint below): direct test
// constructions leave it nil and keep the pre-probe
// behavior, the same wiring discipline as the auth
// store's Logger seam. The wait itself holds the run's
// failure stripe, because handleFailedAttempt runs
// inside failRunForAttempt's stripe: the wait is bounded
// by config, the same cost class as the synchronous
// exhaustion email the reap path already accepts, and no
// second failure processor can interleave with a retry
// that is mid-wait.

import (
	"context"
	"net/url"
	"time"

	"criticworkbench/internal/judgeroute"
	"criticworkbench/internal/mimo"
	"criticworkbench/internal/provider"
	"criticworkbench/internal/store"
)

// judgeProbeOutcome is one probe's verdict on the judge
// endpoint a retry would dispatch on. Endpoint carries
// the host only: a profile endpoint is the member's own
// address, and the diag channel never carries a full URL
// or anything that could ride in one.
type judgeProbeOutcome struct {
	probed   bool
	healthy  bool
	route    string
	endpoint string
	detail   string
}

// probeEndpointHost reduces a route endpoint to its host
// for diag lines. An endpoint that does not parse yields
// the empty string rather than the raw value.
func probeEndpointHost(endpoint string) string {
	u, err := url.Parse(endpoint)
	if err != nil || u.Host == "" {
		return ""
	}
	return u.Host
}

// waitForJudgeBeforeRetry is the retry gate: it probes
// the judge and waits out a down judge on the configured
// backoff before the caller launches the next attempt.
// It returns when the retry may launch: the judge
// answered, the route could not be probed, the probe is
// disabled or unwired, or the wait budget is spent.
//
// The budget is the park's WALL CLOCK, not its sleep
// total (gate fix round 6, 2026-12-05): each probe call
// is allowed the full probe timeout, and the loop used
// to accumulate only the sleep durations, so a park
// could run past the budget by one probe timeout per
// probe (about a minute past the 180 second default,
// and far more under a legal config pairing a short
// backoff with a long probe timeout). Probe elapsed
// time now charges against the same waited total, so
// the park's wall clock is the budget plus at most one
// probe timeout of overshoot (the probe that returns to
// find the budget spent).
func (e *Engine) waitForJudgeBeforeRetry(owner string, run store.Run, launch runLaunch, next int) {
	if e.probeJudge == nil {
		return
	}
	if !e.cfg.RetryProbeEnabled {
		e.log.Info("runs", "retry_probe_skipped", "judge health probe skipped before the retry: disabled by configuration", "owner", owner, "run_id", run.ID, "attempt", next, "reason", "disabled_by_config")
		return
	}
	base := e.cfg.RetryBackoffBase()
	cap := e.cfg.RetryBackoffCap()
	maxWait := e.cfg.RetryProbeWaitMax()
	var waited time.Duration
	step := base
	probes := 0
	for {
		probeStart := e.probeClock()
		outcome := e.probeJudge(context.Background(), launch.userID, run)
		probes++
		waited += e.probeClock().Sub(probeStart)
		if !outcome.probed {
			e.log.Info("runs", "retry_probe_skipped", "judge health probe skipped before the retry: the route cannot be probed, so the attempt launches and classifies the route at dispatch", "owner", owner, "run_id", run.ID, "attempt", next, "route", outcome.route, "reason", outcome.detail)
			return
		}
		if outcome.healthy {
			if probes > 1 {
				e.log.Info("runs", "retry_probe_recovered", "the judge answered a retry probe after reading down; the retry launches", "owner", owner, "run_id", run.ID, "attempt", next, "route", outcome.route, "endpoint", outcome.endpoint, "probes", probes, "waited_sec", int(waited.Seconds()))
			}
			return
		}
		if waited >= maxWait {
			e.log.Warn("runs", "retry_probe_budget_spent", "the judge still reads down after the full probe wait budget; the retry launches anyway and the attempt classifies the judge itself", "owner", owner, "run_id", run.ID, "attempt", next, "route", outcome.route, "endpoint", outcome.endpoint, "probes", probes, "waited_sec", int(waited.Seconds()), "error", outcome.detail)
			return
		}
		wait := step
		if waited+wait > maxWait {
			wait = maxWait - waited
		}
		e.log.Warn("runs", "retry_probe_waiting", "the judge reads down before a retry; the retry waits on the probe backoff instead of burning an attempt against a dead endpoint", "owner", owner, "run_id", run.ID, "attempt", next, "route", outcome.route, "endpoint", outcome.endpoint, "wait_sec", int(wait.Seconds()), "waited_sec", int(waited.Seconds()), "error", outcome.detail)
		e.sleepRetryProbe(wait)
		waited += wait
		step *= 2
		if step > cap {
			step = cap
		}
	}
}

// probeClock reads the probe gate's clock: the probeNow
// seam when a test installs one, the wall clock in
// production. The wait loop measures each probe call's
// elapsed time with it, so a scripted probe can state
// the time it consumed without real waiting.
func (e *Engine) probeClock() time.Time {
	if e.probeNow != nil {
		return e.probeNow()
	}
	return time.Now()
}

// sleepRetryProbe waits one backoff step, through the
// app's seam: time.Sleep in production, a recorder in
// tests.
func (e *Engine) sleepRetryProbe(d time.Duration) {
	if e.retrySleep != nil {
		e.retrySleep(d)
		return
	}
	time.Sleep(d)
}

// probeJudgeEndpoint is the production probe (wired in
// buildServer): it asks the endpoint the retry's launch
// would dispatch on first for its model list under the
// configured probe timeout. The launch route is resolved
// FIRST, for the launch's own account, and every branch
// keys on that fresh resolution (gate fix round 11,
// 2026-12-05): the record's JudgeRoute stamp names the
// FAILED attempt's position, and keying the fallback
// branch on it certified an endpoint the relaunch would
// not call first whenever the judge switch moved, or a
// profile was saved, between the attempts, in either
// direction. For a run carrying a standing Fallback
// stamp whose RESOLVED route sits on a MiMo position,
// the first dispatch is the local fallback endpoint
// (the file header names why). A resolution refusal
// reports not probed with the reason named, the route
// probe's own outcome for it: a refused relaunch fails
// at panel start and dispatches nothing, so there is no
// endpoint to certify. Any answer at all, even an empty
// list, is a live judge; an error is a down judge whose
// text rides the outcome for the diag lines. The
// bedrock shape (whose client cannot list models by
// design) reports not probed, with the reason named.
func (e *Engine) probeJudgeEndpoint(ctx context.Context, userID string, run store.Run) judgeProbeOutcome {
	route := e.resolveRunProvider(ctx, userID)
	out := judgeProbeOutcome{route: route.name, endpoint: probeEndpointHost(route.endpoint)}
	if route.refusal != "" {
		out.detail = "route_refused_at_resolution"
		return out
	}
	if run.FallbackModel != "" && e.cfg.FallbackEnabled &&
		(route.judgeRoute == judgeroute.MiMoPayGo || route.judgeRoute == judgeroute.MiMoPlan) {
		// The fallback-first shape (gate fix round 9,
		// 2026-12-05; keyed on the resolved route in
		// gate fix round 11, 2026-12-05): the knob on,
		// the RESOLVED route on a MiMo position, the
		// stamp standing: the runner's failoverArmed
		// unit-start pre-check reads the same three
		// conditions from the same fresh resolution the
		// relaunch dispatches on. A capacity-stamped
		// run on a non-MiMo route does not dispatch
		// fallback-first (its units re-fire the
		// capacity chain per unit), so it keeps the
		// route probe below.
		fb := judgeProbeOutcome{route: provider.Local, endpoint: probeEndpointHost(e.cfg.FallbackLocalBaseURL)}
		client := mimo.NewClient(e.cfg.FallbackLocalBaseURL, "", e.cfg.FallbackLocalModel)
		pctx, cancel := context.WithTimeout(ctx, e.cfg.RetryProbeTimeout())
		defer cancel()
		if _, err := client.Models(pctx); err != nil {
			fb.probed = true
			fb.detail = err.Error()
			return fb
		}
		fb.probed = true
		fb.healthy = true
		return fb
	}
	if route.shape == provider.ShapeBedrock {
		out.detail = "bedrock_client_cannot_list_models"
		return out
	}
	client := newProviderClient(route, route.model, e.cfg.RetryProbeTimeout(), e.log, guardLimitsFromConfig(e.cfg))
	pctx, cancel := context.WithTimeout(ctx, e.cfg.RetryProbeTimeout())
	defer cancel()
	if _, err := client.Models(pctx); err != nil {
		out.probed = true
		out.detail = err.Error()
		return out
	}
	out.probed = true
	out.healthy = true
	return out
}
