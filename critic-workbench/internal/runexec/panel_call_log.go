package runexec

// panel_call_log.go is the per-call diagnostic for every
// judge call the panel pipeline spends (Lane 6 item 3,
// Critic 9, 2026-12-07). The finding: terminal critic-call
// errors were returned unlogged, so the failures the whole
// reliability story depends on (which route, which model,
// how long before it died, what class of error) existed
// nowhere in the log stream, and judge speed was sampled
// only on success.
//
// The shape: exactly one panel_critic_call diag event per
// judge call, from every call family the pipeline spends
// (the panel runner's calls, kind "panel"; the cross-check
// stage's calls, kind "crosscheck"; the verify stage's
// calls, kind "verify"), carrying the critic (0 for stage
// calls, which belong to no single critic), the route name,
// the model that answered (or the model the call intended,
// on error), the endpoint host (never the full URL, never a
// key), the elapsed time, the token counts, and the error
// class. A failed call logs at Warn, a completed one at
// Info. The same observation feeds the metrics histogram of
// Lane 6 item 2 through app.observeCallMetric, so the log
// stream and the exported series can never disagree about
// whether a call happened.

import (
	"context"
	"errors"
	"fmt"
	"net/url"
	"strings"
	"time"

	"criticworkbench/internal/mimo"
)

// panelCriticCallErrorClass names a judge call's failure in
// the small vocabulary dashboards and alerts group by. The
// empty string is a completed call. The classes ride the
// mimo package's own classifiers so this vocabulary can
// never drift from the retry and failover decisions the same
// errors drive.
func panelCriticCallErrorClass(err error) string {
	if err == nil {
		return ""
	}
	if errors.Is(err, context.Canceled) {
		return "canceled"
	}
	if mimo.IsTimeout(err) {
		return "timeout"
	}
	if mimo.QuotaExhausted(err) {
		return "quota"
	}
	if mimo.IsTransport(err) {
		return "transport"
	}
	var apiErr *mimo.APIError
	if errors.As(err, &apiErr) && apiErr.StatusCode > 0 {
		return fmt.Sprintf("http_%d", apiErr.StatusCode)
	}
	if errors.Is(err, context.DeadlineExceeded) {
		return "timeout"
	}
	return "other"
}

// endpointHostOf reduces an endpoint URL to the host the
// call was spent against. A value that does not parse as a
// URL with a host is returned as-is (a configured name is
// still more useful than nothing); an empty endpoint names
// nothing.
func endpointHostOf(endpoint string) string {
	endpoint = strings.TrimSpace(endpoint)
	if endpoint == "" {
		return ""
	}
	if u, err := url.Parse(endpoint); err == nil && u.Host != "" {
		return u.Host
	}
	return endpoint
}

// logPanelCriticCall emits the one panel_critic_call event
// for a judge call and feeds the same observation to the
// metrics export. routeName, endpoint, and routeModel are
// the call's intended route as the caller resolved it; when
// they are empty and the client is a *mimo.Client, the
// client's own base URL and model fill them (the server
// route's shape, whose descriptor names neither). res is
// the call's result, nil on error; callErr is the call's
// terminal error, nil on success.
func (e *Engine) logPanelCriticCall(owner, runID string, critic int, kind, routeName, endpoint, routeModel string, client mimo.API, res *mimo.Result, callErr error, elapsed time.Duration) {
	model := routeModel
	if mc, ok := client.(*mimo.Client); ok {
		if endpoint == "" {
			endpoint = mc.BaseURL
		}
		if model == "" {
			model = mc.Model
		}
	}
	var promptTokens, completionTokens, totalTokens int
	if res != nil {
		if res.Model != "" {
			model = res.Model
		}
		promptTokens = res.Usage.PromptTokens
		completionTokens = res.Usage.CompletionTokens
		totalTokens = res.Usage.TotalTokens
	}
	errClass := panelCriticCallErrorClass(callErr)
	fields := []any{
		"owner", owner,
		"run_id", runID,
		"critic", critic,
		"call_kind", kind,
		"route", routeName,
		"model", model,
		"endpoint_host", endpointHostOf(endpoint),
		"elapsed_ms", elapsed.Milliseconds(),
		"prompt_tokens", promptTokens,
		"completion_tokens", completionTokens,
		"total_tokens", totalTokens,
		"error_class", errClass,
	}
	outcome := "success"
	if callErr != nil {
		outcome = errClass
		fields = append(fields, "error", callErr.Error())
		e.log.Warn("panel", "panel_critic_call", "judge call ended in error", fields...)
	} else {
		e.log.Info("panel", "panel_critic_call", "judge call completed", fields...)
	}
	e.h().ObserveCallMetric(routeName, model, outcome, elapsed)
}
