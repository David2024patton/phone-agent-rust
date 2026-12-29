// Package metrics is the workbench's OpenTelemetry metrics
// export (Lane 6 item 2, Critic 9, 2026-12-07). Until this
// lane the tree had no telemetry export at all: the diag
// counters and the panel's per-call timings existed only
// inside the process, readable on /debug by an admin who
// happened to look.
//
// The exporter ships two series to an OTLP/HTTP collector:
//
//   - diag_events_total, the diag module's counters (info,
//     warn, error, refusals, verdicts), split by a kind
//     attribute, read live from the diag logger's Snapshot at
//     every collection.
//   - panel_critic_call_duration, a histogram of judge call
//     durations in milliseconds with route, model, and
//     outcome attributes, fed by ObserveCall from the panel
//     call path (Lane 6 item 3 wires the call sites).
//   - judge_fit_runs_total, a counter of judge fit script
//     runs (fits and drift checks) with judge and outcome
//     attributes, fed by ObserveFit from the judge shelf
//     (Lane A, pack-fed program, 2026-12-09).
//   - pack_calibration_runs_total, a counter of pack
//     calibration runs (verify_pack.py --calibrate) with
//     judge and outcome attributes, fed by ObserveCalib
//     from the calibration gate (Lane C, pack-fed program,
//     2026-12-09).
//   - sandbox_gate_duration, a histogram of sandbox gate
//     (build, lint, test) durations in milliseconds with
//     engine, gate, and outcome attributes, fed by
//     ObserveSandboxGate from the sandbox stage (Lane F).
//   - run_log_saves_total, a counter of per-run log saves
//     with backend and outcome attributes, fed by
//     ObserveRunLogSave from the run log store seam
//     (Wave 2 Lane J, 2026-12-09).
//   - repo_incremental_runs_total, a counter of incremental
//     checking events with a kind attribute, fed by
//     ObserveIncremental from the pack dispatch and the
//     repo state close path (Wave 2 Lane K, 2026-12-09).
//
// David's telemetry rule binds the shape: the export is OFF
// by default behind a settings switch (config's
// TelemetryEnabled), and the endpoint comes from config
// (OTEL_EXPORTER_OTLP_ENDPOINT) naming our own collector on
// our own servers, never a vendor cloud endpoint. Nothing in
// this package dials anything until Start is called with the
// switch on.
package metrics

import (
	"context"
	"fmt"
	"net/url"
	"strings"
	"time"

	"go.opentelemetry.io/otel/attribute"
	"go.opentelemetry.io/otel/exporters/otlp/otlpmetric/otlpmetrichttp"
	otelmetric "go.opentelemetry.io/otel/metric"
	"go.opentelemetry.io/otel/sdk/metric"
	"go.opentelemetry.io/otel/sdk/resource"

	"criticworkbench/internal/diag"
)

// Options is the exporter's configuration, resolved by the
// caller from internal/config so this package stays free of
// the config module.
type Options struct {
	// Enabled is the settings switch. False builds a disabled
	// exporter whose ObserveCall is a no-op and which never
	// dials the endpoint.
	Enabled bool
	// Endpoint is the OTLP/HTTP collector endpoint URL (the
	// full URL, including the /v1/metrics path when the
	// collector expects it there).
	Endpoint string
	// Interval is the periodic export period.
	Interval time.Duration
	// ServiceName is the resource's service.name attribute.
	ServiceName string
}

// Exporter owns the OTEL meter provider while the export is
// on. The zero value and a nil *Exporter are both safe to
// call: every method no-ops on a disabled exporter.
type Exporter struct {
	enabled   bool
	provider  *metric.MeterProvider
	calls     otelmetric.Float64Histogram
	fits      otelmetric.Int64Counter
	calibs    otelmetric.Int64Counter
	dispatch  otelmetric.Int64Counter
	packs     otelmetric.Float64Histogram
	gates     otelmetric.Float64Histogram
	runlogs   otelmetric.Int64Counter
	trainrows otelmetric.Int64Counter
	incr      otelmetric.Int64Counter
}

// Start builds the exporter. With the switch off it returns a
// disabled exporter and no error. With the switch on, a
// malformed endpoint is an error here as well as in config
// validation, so a caller that skips validation still fails
// loudly instead of exporting nowhere in silence. counters is
// the diag snapshot source, read at every collection; it may
// be nil, in which case the diag series reports zeros.
func Start(opts Options, counters func() diag.Counters) (*Exporter, error) {
	if !opts.Enabled {
		return &Exporter{}, nil
	}
	endpoint := strings.TrimSpace(opts.Endpoint)
	u, err := url.Parse(endpoint)
	if err != nil || (u.Scheme != "http" && u.Scheme != "https") || u.Host == "" {
		return nil, fmt.Errorf("metrics: endpoint %q is not an absolute http(s) URL", endpoint)
	}
	interval := opts.Interval
	if interval <= 0 {
		interval = time.Minute
	}
	service := strings.TrimSpace(opts.ServiceName)
	if service == "" {
		service = "critic-workbench"
	}
	ctx := context.Background()
	exp, err := otlpmetrichttp.New(ctx, otlpmetrichttp.WithEndpointURL(endpoint))
	if err != nil {
		return nil, fmt.Errorf("metrics: building the OTLP exporter: %w", err)
	}
	res, err := resource.New(ctx, resource.WithAttributes(
		attribute.String("service.name", service),
	))
	if err != nil {
		return nil, fmt.Errorf("metrics: building the resource: %w", err)
	}
	provider := metric.NewMeterProvider(
		metric.WithResource(res),
		metric.WithReader(metric.NewPeriodicReader(exp, metric.WithInterval(interval))),
	)
	meter := provider.Meter("criticworkbench")
	out := &Exporter{enabled: true, provider: provider}

	diagTotal, err := meter.Int64ObservableCounter("diag_events_total",
		otelmetric.WithDescription("Diagnostic events emitted through the diag channel, by kind"),
		otelmetric.WithUnit("1"),
	)
	if err != nil {
		_ = provider.Shutdown(ctx)
		return nil, fmt.Errorf("metrics: registering diag_events_total: %w", err)
	}
	_, err = meter.RegisterCallback(func(_ context.Context, obs otelmetric.Observer) error {
		var snap diag.Counters
		if counters != nil {
			snap = counters()
		}
		obs.ObserveInt64(diagTotal, snap.Info, otelmetric.WithAttributes(attribute.String("kind", "info")))
		obs.ObserveInt64(diagTotal, snap.Warn, otelmetric.WithAttributes(attribute.String("kind", "warn")))
		obs.ObserveInt64(diagTotal, snap.Error, otelmetric.WithAttributes(attribute.String("kind", "error")))
		obs.ObserveInt64(diagTotal, snap.Refusals, otelmetric.WithAttributes(attribute.String("kind", "refusal")))
		obs.ObserveInt64(diagTotal, snap.Verdicts, otelmetric.WithAttributes(attribute.String("kind", "verdict")))
		return nil
	}, diagTotal)
	if err != nil {
		_ = provider.Shutdown(ctx)
		return nil, fmt.Errorf("metrics: registering the diag callback: %w", err)
	}

	calls, err := meter.Float64Histogram("panel_critic_call_duration",
		otelmetric.WithDescription("Judge call duration by route, model, and outcome"),
		otelmetric.WithUnit("ms"),
	)
	if err != nil {
		_ = provider.Shutdown(ctx)
		return nil, fmt.Errorf("metrics: registering panel_critic_call_duration: %w", err)
	}
	out.calls = calls

	fits, err := meter.Int64Counter("judge_fit_runs_total",
		otelmetric.WithDescription("Judge fit script runs (fits and drift checks) by judge and outcome"),
		otelmetric.WithUnit("1"),
	)
	if err != nil {
		_ = provider.Shutdown(ctx)
		return nil, fmt.Errorf("metrics: registering judge_fit_runs_total: %w", err)
	}
	out.fits = fits

	calibs, err := meter.Int64Counter("pack_calibration_runs_total",
		otelmetric.WithDescription("Pack calibration runs (verify_pack.py --calibrate) by judge and outcome"),
		otelmetric.WithUnit("1"),
	)
	if err != nil {
		_ = provider.Shutdown(ctx)
		return nil, fmt.Errorf("metrics: registering pack_calibration_runs_total: %w", err)
	}
	out.calibs = calibs

	dispatch, err := meter.Int64Counter("pack_dispatch_runs_total",
		otelmetric.WithDescription("Pack pipeline run outcomes (Lane D) by path and outcome"),
		otelmetric.WithUnit("1"),
	)
	if err != nil {
		_ = provider.Shutdown(ctx)
		return nil, fmt.Errorf("metrics: registering pack_dispatch_runs_total: %w", err)
	}
	out.dispatch = dispatch

	packs, err := meter.Float64Histogram("pack_build_duration",
		otelmetric.WithDescription("Audit pack bundle build duration by mode and outcome"),
		otelmetric.WithUnit("ms"),
	)
	if err != nil {
		_ = provider.Shutdown(ctx)
		return nil, fmt.Errorf("metrics: registering pack_build_duration: %w", err)
	}
	out.packs = packs

	gates, err := meter.Float64Histogram("sandbox_gate_duration",
		otelmetric.WithDescription("Sandbox gate duration by engine, gate, and outcome"),
		otelmetric.WithUnit("ms"),
	)
	if err != nil {
		_ = provider.Shutdown(ctx)
		return nil, fmt.Errorf("metrics: registering sandbox_gate_duration: %w", err)
	}
	out.gates = gates

	runlogs, err := meter.Int64Counter("run_log_saves_total",
		otelmetric.WithDescription("Per-run log saves by durable backend and outcome"),
		otelmetric.WithUnit("1"),
	)
	if err != nil {
		_ = provider.Shutdown(ctx)
		return nil, fmt.Errorf("metrics: registering run_log_saves_total: %w", err)
	}
	out.runlogs = runlogs

	trainrows, err := meter.Int64Counter("train_dataset_rows_total",
		otelmetric.WithDescription("Training dataset export rows by outcome (written, not_ready, malformed)"),
		otelmetric.WithUnit("1"),
	)
	if err != nil {
		_ = provider.Shutdown(ctx)
		return nil, fmt.Errorf("metrics: registering train_dataset_rows_total: %w", err)
	}
	out.trainrows = trainrows

	incr, err := meter.Int64Counter("repo_incremental_runs_total",
		otelmetric.WithDescription("Incremental checking events by kind (dispatch decisions first, incremental, empty_diff, fallback_full, opt_out, not_applicable, and close outcomes watermark_advanced, close_skipped)"),
		otelmetric.WithUnit("1"),
	)
	if err != nil {
		_ = provider.Shutdown(ctx)
		return nil, fmt.Errorf("metrics: registering repo_incremental_runs_total: %w", err)
	}
	out.incr = incr
	return out, nil
}

// Enabled reports whether the export is live.
func (e *Exporter) Enabled() bool {
	return e != nil && e.enabled
}

// ObserveCall records one judge call's duration on the
// histogram, keyed by the route and model that served it and
// its outcome class ("success", or the panel call error class
// of Lane 6 item 3). It no-ops on a disabled or nil exporter,
// so call sites never branch on the switch.
func (e *Exporter) ObserveCall(route, model, outcome string, elapsed time.Duration) {
	if e == nil || !e.enabled || e.calls == nil {
		return
	}
	e.calls.Record(context.Background(), float64(elapsed.Milliseconds()),
		otelmetric.WithAttributes(
			attribute.String("route", route),
			attribute.String("model", model),
			attribute.String("outcome", outcome),
		))
}

// ObserveFit records one judge fit script run (a fit or a
// drift check) on the counter, keyed by the judge identity
// and its outcome ("success", "failed", "drift_clean", or
// "drift_detected"). It no-ops on a disabled or nil
// exporter, so call sites never branch on the switch.
func (e *Exporter) ObserveFit(judge, outcome string) {
	if e == nil || !e.enabled || e.fits == nil {
		return
	}
	e.fits.Add(context.Background(), 1,
		otelmetric.WithAttributes(
			attribute.String("judge", judge),
			attribute.String("outcome", outcome),
		))
}

// ObserveCalib records one pack calibration run on the
// counter, keyed by the judge identity and its outcome
// ("calibrated", "miscalibrated", "skipped", or "failed")
// (Lane C, pack-fed program, 2026-12-09). It no-ops on a
// disabled or nil exporter, exactly like ObserveFit, so the
// calibration doors never branch on the telemetry switch.
func (e *Exporter) ObserveCalib(judge, outcome string) {
	if e == nil || !e.enabled || e.calibs == nil {
		return
	}
	e.calibs.Add(context.Background(), 1,
		otelmetric.WithAttributes(
			attribute.String("judge", judge),
			attribute.String("outcome", outcome),
		))
}

// ObserveDispatch records one pack pipeline outcome (Lane
// D, pack-fed program, 2026-12-09), keyed by the path the
// run took ("pack" or "legacy") and the outcome class
// ("dispatched", "legacy", or a refusal kind). It no-ops on
// a disabled or nil exporter, exactly like ObserveCalib, so
// the run path never branches on the telemetry switch.
func (e *Exporter) ObserveDispatch(path, outcome string) {
	if e == nil || !e.enabled || e.dispatch == nil {
		return
	}
	e.dispatch.Add(context.Background(), 1,
		otelmetric.WithAttributes(
			attribute.String("path", path),
			attribute.String("outcome", outcome),
		))
}

// ObservePackBuild records one audit pack bundle build's
// duration on the histogram, keyed by the pack mode and the
// outcome class (pack-fed program Lane B, 2026-12-09). It
// no-ops on a disabled or nil exporter, exactly like
// ObserveCall, so the packbuild doors never branch on the
// telemetry switch.
func (e *Exporter) ObservePackBuild(mode, outcome string, elapsed time.Duration) {
	if e == nil || !e.enabled || e.packs == nil {
		return
	}
	e.packs.Record(context.Background(), float64(elapsed.Milliseconds()),
		otelmetric.WithAttributes(
			attribute.String("mode", mode),
			attribute.String("outcome", outcome),
		))
}

// ObserveSandboxGate records one sandbox gate execution's
// duration, keyed by the engine that ran it, the gate name
// (build, lint, test), and its outcome class (pass, fail,
// timeout, skipped). It no-ops on a disabled or nil exporter,
// so the sandbox stage never branches on the switch.
func (e *Exporter) ObserveSandboxGate(engine, gate, outcome string, elapsed time.Duration) {
	if e == nil || !e.enabled || e.gates == nil {
		return
	}
	e.gates.Record(context.Background(), float64(elapsed.Milliseconds()),
		otelmetric.WithAttributes(
			attribute.String("engine", engine),
			attribute.String("gate", gate),
			attribute.String("outcome", outcome),
		))
}

// ObserveRunLogSave records one per-run log save on the
// counter, keyed by the durable backend the store selected
// ("surreal", "files", or "memory") and its outcome
// ("saved", "failed", or "dropped") (Wave 2 Lane J,
// 2026-12-09). It no-ops on a disabled or nil exporter,
// exactly like ObserveCalib, so the run log store never
// branches on the telemetry switch.
func (e *Exporter) ObserveRunLogSave(backend, outcome string) {
	if e == nil || !e.enabled || e.runlogs == nil {
		return
	}
	e.runlogs.Add(context.Background(), 1,
		otelmetric.WithAttributes(
			attribute.String("backend", backend),
			attribute.String("outcome", outcome),
		))
}

// ObserveTrainExport records one training dataset sweep's
// row count on the counter, keyed by outcome ("written",
// "not_ready", or "malformed") (Wave 2 Lane H, 2026-12-09).
// It no-ops on a disabled or nil exporter, exactly like
// ObserveRunLogSave, so the export module never branches on
// the telemetry switch.
func (e *Exporter) ObserveTrainExport(outcome string, count int) {
	if e == nil || !e.enabled || e.trainrows == nil || count <= 0 {
		return
	}
	e.trainrows.Add(context.Background(), int64(count),
		otelmetric.WithAttributes(
			attribute.String("outcome", outcome),
		))
}

// ObserveIncremental records one incremental checking event
// (Wave 2 Lane K, 2026-12-09), keyed by kind: the dispatch
// decisions (first, incremental, empty_diff, fallback_full,
// opt_out, not_applicable) and the close outcomes
// (watermark_advanced, close_skipped). It no-ops on a
// disabled or nil exporter, exactly like ObserveTrainExport,
// so the dispatch and close paths never branch on the
// telemetry switch.
func (e *Exporter) ObserveIncremental(kind string) {
	if e == nil || !e.enabled || e.incr == nil {
		return
	}
	e.incr.Add(context.Background(), 1,
		otelmetric.WithAttributes(
			attribute.String("kind", kind),
		))
}

// Flush forces one collection and export now. It exists for
// shutdown paths and for tests; the periodic reader is the
// production cadence.
func (e *Exporter) Flush(ctx context.Context) error {
	if e == nil || !e.enabled || e.provider == nil {
		return nil
	}
	return e.provider.ForceFlush(ctx)
}

// Shutdown flushes and stops the exporter.
func (e *Exporter) Shutdown(ctx context.Context) error {
	if e == nil || !e.enabled || e.provider == nil {
		return nil
	}
	return e.provider.Shutdown(ctx)
}
