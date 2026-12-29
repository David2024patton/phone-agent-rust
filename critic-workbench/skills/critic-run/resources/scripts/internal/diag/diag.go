// Package diag is the diagnostic channel for the Cortex Critic
// Workbench. Every refusal, overage and verdict in every module
// emits through here: a structured slog line, an atomic counter,
// and an entry in the in-memory ring that /debug reads.
package diag

import (
	"context"
	"io"
	"log/slog"
	"os"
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
	Info     int64
	Warn     int64
	Error    int64
	Refusals int64
	Verdicts int64
	Total    int64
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
}

// New returns a Logger writing JSON slog lines to stderr, with the
// given default module name.
func New(module string) *Logger {
	return NewWith(module, slog.NewJSONHandler(os.Stderr, nil))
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
	l.ring.Add(Event{
		Time:    time.Now(),
		Level:   level,
		Kind:    kind,
		Module:  module,
		Event:   event,
		Message: message,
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
