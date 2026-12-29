package main

// metrics_wiring.go attaches the OpenTelemetry metrics export
// (Lane 6 item 2, Critic 9, 2026-12-07; internal/metrics) to
// the app. The attach follows the house discipline for boot
// seams: production wires it here, so the export is live in
// the real server whenever the settings switch is on, and a
// build failure is a diag refusal at boot, never a silent
// absence. With the switch off (the default) the attach is a
// quiet no-op and the app carries a disabled exporter.

import (
	"net/url"
	"time"

	"criticworkbench/internal/config"
	"criticworkbench/internal/diag"
	"criticworkbench/internal/metrics"
)

// attachMetrics builds the exporter from config and the app
// logger's own snapshot. The boot line names the collector
// host only, never the full endpoint (an endpoint can carry
// a path an operator would rather not broadcast) and never
// any credential.
func attachMetrics(cfg config.Config, log *diag.Logger) *metrics.Exporter {
	exp, err := metrics.Start(metrics.Options{
		Enabled:     cfg.TelemetryEnabled,
		Endpoint:    cfg.OTLPEndpoint,
		Interval:    cfg.TelemetryInterval(),
		ServiceName: "critic-workbench",
	}, log.Snapshot)
	if err != nil {
		log.Refuse("workbench", "telemetry_unavailable", "OpenTelemetry metrics export could not be built; the server runs without it", "error", err.Error())
		return nil
	}
	if exp.Enabled() {
		host := cfg.OTLPEndpoint
		if u, perr := url.Parse(cfg.OTLPEndpoint); perr == nil && u.Host != "" {
			host = u.Host
		}
		log.Info("workbench", "telemetry_on", "OpenTelemetry metrics export on", "collector_host", host, "interval_sec", cfg.TelemetryIntervalSec)
	}
	return exp
}

// observeCallMetric records one judge call on the metrics
// histogram when the export is live (Lane 6 item 3 feeds it
// from the panel call path). Nil-safe on every layer: a
// direct test construction with no exporter attached simply
// records nothing.
func (a *app) observeCallMetric(route, model, outcome string, elapsed time.Duration) {
	if a == nil || a.metrics == nil {
		return
	}
	a.metrics.ObserveCall(route, model, outcome, elapsed)
}
