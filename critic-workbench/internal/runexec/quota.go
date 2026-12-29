package runexec

// Per-owner run creation quota (audit 2026-10-29, finding 8):
// POST /api/runs used to create runs without any cap, so one
// owner, or one leaked key, could fan out unbounded 64 MiB runs
// against the MiMo budget and the container's memory. The create
// handler now checks this quota before it creates the record:
// an owner who has already created MaxRunsPerDay runs inside the
// trailing 24 hours is refused with 429 and a diag refusal, so a
// quota spike is visible on the diagnostic channel.
//
// The limit is configuration (config.MaxRunsPerDay, env
// CRITIC_MAX_RUNS_PER_DAY, default 200, validated positive at
// config load). The count comes from the run store's existing
// owner-scoped list surface; nothing in internal/store changed.
// The count covers every run the owner has in the store inside
// the window, however it was created (API or gate), which is the
// conservative direction: the budget being protected is spent by
// all of them.

import (
	"time"

	"criticworkbench/internal/store"
)

// runQuotaWindow is the trailing window the quota counts over.
const runQuotaWindow = 24 * time.Hour

// defaultMaxRunsPerDay mirrors the config default. It exists for
// hand-built app values in tests whose Config never went through
// config.Load: a non-positive limit falls back to the default
// rather than silently disabling the quota (the same keep-the-
// default rule the login limiter uses).
const defaultMaxRunsPerDay = 200

// runQuotaLimit resolves the effective per-owner daily cap.
func (e *Engine) runQuotaLimit() int {
	if e.cfg.MaxRunsPerDay > 0 {
		return e.cfg.MaxRunsPerDay
	}
	return defaultMaxRunsPerDay
}

// countRunsInWindow counts runs created inside the trailing
// window ending at now. A run counts when its creation time is
// strictly after the window start: a run exactly 24 hours old has
// aged out. Pure over the store's list output so the boundary is
// unit testable without a clock seam.
func countRunsInWindow(runs []store.Run, now time.Time, window time.Duration) int {
	cutoff := now.Add(-window)
	count := 0
	for _, run := range runs {
		if run.CreatedAt.After(cutoff) {
			count++
		}
	}
	return count
}

// checkRunQuota reports the owner's run count inside the
// trailing window, the effective limit, and whether one more
// creation would exceed it.
func (e *Engine) checkRunQuota(owner string, now time.Time) (count, limit int, exceeded bool) {
	limit = e.runQuotaLimit()
	if e.runs == nil {
		return 0, limit, false
	}
	count = countRunsInWindow(e.runs.ListRuns(owner), now, runQuotaWindow)
	return count, limit, count >= limit
}
