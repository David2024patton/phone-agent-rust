// Package diag is the diagnostic channel for the Cortex Critic
// Workbench. Every refusal, overage and verdict in every module
// emits through here: a structured slog line, an atomic counter,
// and an entry in the in-memory ring that /debug reads.
package diag

import (
	"context"
	"fmt"
	"io"
	"log/slog"
	"os"
	"strings"
	"sync/atomic"
	"time"
)

// Level names recorded on Event values.
const (
	LevelInfo  = "info"
	LevelWarn  = "warn"
	LevelError = "error"
)

// Kind names recorded on Event values.
const (
	KindLog     = "log"
	KindRefusal = "refusal"
	KindVerdict = "verdict"
)

// Counters is a point-in-time copy of the logger counters.
type Counters struct {
	Info     int64 `json:"info"`
	Warn     int64 `json:"warn"`
	Error    int64 `json:"error"`
	Refusals int64 `json:"refusals"`
	Verdicts int64 `json:"verdicts"`
	Total    int64 `json:"total"`
}

type counterSet struct {
	info     atomic.Int64
	warn     atomic.Int64
	errorN   atomic.Int64
	refusals atomic.Int64
	verdicts atomic.Int64
}

func (c *counterSet) snapshot() Counters {
	s := Counters{
		Info:     c.info.Load(),
		Warn:     c.warn.Load(),
		Error:    c.errorN.Load(),
		Refusals: c.refusals.Load(),
		Verdicts: c.verdicts.Load(),
	}
	s.Total = s.Info + s.Warn + s.Error + s.Refusals + s.Verdicts
	return s
}

// Logger is a structured diagnostic logger. It is safe for
// concurrent use. A Logger carries a default module name; each
// call also names its module and event explicitly so log lines,
// counters and ring entries always say who did what.
type Logger struct {
	slog     *slog.Logger
	module   string
	counters *counterSet
	ring     *Ring
	// level is the shared output level control (Lane 6
	// item 6, Critic 9, 2026-12-07): a slog.LevelVar the
	// handler reads on every line, so SetLevel changes the
	// output level at runtime. It is nil on loggers built
	// over a foreign handler (NewWith, Discard), whose
	// level is the handler's own business. The ring and
	// the counters record every event regardless of the
	// output level: the level filters what is printed,
	// never what is kept.
	level *slog.LevelVar
	// bound holds fields bound by WithField (Lane 6 item
	// 7): key/value pairs every event from this logger
	// carries, ahead of the call site's own fields, so a
	// call-site field of the same key wins.
	bound []any
}

// New returns a Logger writing JSON slog lines to stderr, with the
// given default module name.
func New(module string) *Logger {
	return NewLeveled(module, os.Stderr)
}

// NewLeveled returns a Logger writing JSON slog lines to w
// whose output level is adjustable at runtime through
// SetLevel (Lane 6 item 6). Production's New is this over
// stderr; tests use it over a buffer to watch the level
// change take effect.
func NewLeveled(module string, w io.Writer) *Logger {
	lv := &slog.LevelVar{}
	l := NewWith(module, slog.NewJSONHandler(w, &slog.HandlerOptions{Level: lv}))
	l.level = lv
	return l
}

// ParseLevel reads a level name (debug, info, warn, error,
// any case) into a slog.Level.
func ParseLevel(name string) (slog.Level, error) {
	switch strings.ToLower(strings.TrimSpace(name)) {
	case "debug":
		return slog.LevelDebug, nil
	case "info":
		return slog.LevelInfo, nil
	case "warn", "warning":
		return slog.LevelWarn, nil
	case "error":
		return slog.LevelError, nil
	}
	return slog.LevelInfo, fmt.Errorf("diag: unknown log level %q, want one of debug, info, warn, error", name)
}

// LevelName names a slog.Level in the vocabulary ParseLevel
// reads.
func LevelName(level slog.Level) string {
	switch {
	case level <= slog.LevelDebug:
		return "debug"
	case level <= slog.LevelInfo:
		return "info"
	case level <= slog.LevelWarn:
		return "warn"
	default:
		return "error"
	}
}

// SetLevel changes the output level at runtime and reports
// whether this logger's level is adjustable (false for
// loggers over a foreign handler). Children made with
// WithModule share the control, so one call moves the whole
// logger family.
func (l *Logger) SetLevel(level slog.Level) bool {
	if l == nil || l.level == nil {
		return false
	}
	l.level.Set(level)
	return true
}

// Level reports the current output level. A logger without
// a level control reports info, the slog default its
// handler was built with.
func (l *Logger) Level() slog.Level {
	if l == nil || l.level == nil {
		return slog.LevelInfo
	}
	return l.level.Level()
}

// NewWith returns a Logger using the supplied slog handler.
// Tests pass a handler over a buffer; production passes New.
func NewWith(module string, handler slog.Handler) *Logger {
	if handler == nil {
		handler = slog.NewJSONHandler(io.Discard, nil)
	}
	return &Logger{
		slog:     slog.New(handler),
		module:   module,
		counters: &counterSet{},
		ring:     NewRing(),
	}
}

// Discard returns a Logger that counts and keeps ring entries but
// writes no log lines. Useful in tests of other modules.
func Discard(module string) *Logger {
	return NewWith(module, slog.NewJSONHandler(io.Discard, nil))
}

// WithModule returns a Logger sharing counters and ring with the
// receiver, with a different default module name.
func (l *Logger) WithModule(module string) *Logger {
	return &Logger{
		slog:     l.slog,
		module:   module,
		counters: l.counters,
		ring:     l.ring,
		level:    l.level,
		bound:    l.bound,
	}
}

// WithField returns a Logger sharing counters, ring, and
// level with the receiver, whose every event carries the
// given field (Lane 6 item 7, Critic 9, 2026-12-07). It is
// how a request-scoped value, the request ID above all,
// rides the events a handler emits without every call site
// threading it by hand. A nil receiver returns nil; an
// empty key returns the receiver.
func (l *Logger) WithField(key, value string) *Logger {
	if l == nil || key == "" {
		return l
	}
	bound := make([]any, 0, len(l.bound)+2)
	bound = append(bound, l.bound...)
	bound = append(bound, key, value)
	return &Logger{
		slog:     l.slog,
		module:   l.module,
		counters: l.counters,
		ring:     l.ring,
		level:    l.level,
		bound:    bound,
	}
}

// Ring returns the shared event ring, for /debug handlers.
func (l *Logger) Ring() *Ring {
	return l.ring
}

// Snapshot returns the current counter values.
func (l *Logger) Snapshot() Counters {
	return l.counters.snapshot()
}

// Events returns a copy of the ring contents, oldest first.
func (l *Logger) Events() []Event {
	return l.ring.Snapshot()
}

// RingDropped reports how many events the ring has
// overwritten in global scope (Lane 6 item 5): the count
// the ring_truncated markers on reads name.
func (l *Logger) RingDropped() int64 {
	return l.ring.Dropped()
}

// EventsForRun returns a copy of the per-run diagnostic events for runID, oldest first.
func (l *Logger) EventsForRun(runID string) []Event {
	if l == nil || l.ring == nil {
		return nil
	}
	return l.ring.SnapshotForRun(runID)
}

// Info emits an informational event.
func (l *Logger) Info(module, event, message string, args ...any) {
	l.emit(LevelInfo, KindLog, slog.LevelInfo, module, event, message, args...)
	l.counters.info.Add(1)
}

// Warn emits a warning event.
func (l *Logger) Warn(module, event, message string, args ...any) {
	l.emit(LevelWarn, KindLog, slog.LevelWarn, module, event, message, args...)
	l.counters.warn.Add(1)
}

// Error emits an error event.
func (l *Logger) Error(module, event, message string, args ...any) {
	l.emit(LevelError, KindLog, slog.LevelError, module, event, message, args...)
	l.counters.errorN.Add(1)
}

// Refuse emits a refusal: a module declined to do work and says
// why. Refusals are logged at warn level and counted separately
// so a refusal spike is visible without parsing log lines.
func (l *Logger) Refuse(module, event, message string, args ...any) {
	l.emit(LevelWarn, KindRefusal, slog.LevelWarn, module, event, message, args...)
	l.counters.refusals.Add(1)
}

// Verdict emits a verdict: a panel, gate or check reached a
// decision. Verdicts are logged at info level and counted
// separately.
func (l *Logger) Verdict(module, event, message string, args ...any) {
	l.emit(LevelInfo, KindVerdict, slog.LevelInfo, module, event, message, args...)
	l.counters.verdicts.Add(1)
}

func (l *Logger) emit(level, kind string, slogLevel slog.Level, module, event, message string, args ...any) {
	if module == "" {
		module = l.module
	}
	if len(l.bound) > 0 {
		merged := make([]any, 0, len(l.bound)+len(args))
		merged = append(merged, l.bound...)
		merged = append(merged, args...)
		args = merged
	}
	runID, fields := extractRunAndFields(args...)
	l.ring.Add(Event{
		Time:    time.Now(),
		Level:   level,
		Kind:    kind,
		Module:  module,
		Event:   event,
		Message: message,
		RunID:   runID,
		Fields:  fields,
	})
	attrs := make([]any, 0, len(args)+6)
	attrs = append(attrs,
		slog.String("module", module),
		slog.String("event", event),
		slog.String("kind", kind),
	)
	attrs = append(attrs, args...)
	l.slog.Log(context.Background(), slogLevel, message, attrs...)
}

func extractRunAndFields(args ...any) (string, map[string]string) {
	if len(args) == 0 {
		return "", nil
	}
	var runID string
	fields := make(map[string]string)
	for i := 0; i < len(args); {
		if attr, ok := args[i].(slog.Attr); ok {
			recordField(attr.Key, attr.Value.String(), &runID, fields)
			i++
			continue
		}
		if key, ok := args[i].(string); ok && i+1 < len(args) {
			recordField(key, fmt.Sprint(args[i+1]), &runID, fields)
			i += 2
			continue
		}
		i++
	}
	if len(fields) == 0 {
		fields = nil
	}
	return runID, fields
}

func recordField(key, val string, runID *string, fields map[string]string) {
	k := strings.TrimSpace(key)
	if k == "" {
		return
	}
	lower := strings.ToLower(k)
	if lower == "run_id" || lower == "runid" {
		if v := strings.TrimSpace(val); v != "" {
			*runID = v
		}
		return
	}
	if isSensitiveFieldKey(lower) {
		fields[k] = "[redacted]"
		return
	}
	fields[k] = truncateRunes(val, 240)
}

func isSensitiveFieldKey(lower string) bool {
	switch lower {
	case "prompt_tokens", "completion_tokens", "total_tokens",
		"input_tokens", "output_tokens", "reply_tokens",
		"cached_tokens", "tokens":
		return false
	}
	for _, needle := range []string{
		"secret", "token", "password", "passwd",
		"api_key", "apikey", "auth", "cookie", "credential",
	} {
		if strings.Contains(lower, needle) {
			return true
		}
	}
	return false
}

func truncateRunes(s string, max int) string {
	r := []rune(s)
	if len(r) <= max {
		return s
	}
	return string(r[:max]) + "..."
}
