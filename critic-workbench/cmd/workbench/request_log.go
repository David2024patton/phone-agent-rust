package main

// request_log.go is the HTTP request diagnostic (Lane 6
// item 7, Critic 9, 2026-12-07). Until this lane the mux had
// no request logging and no request IDs: a client reporting
// a failed call could not be tied to anything in the log
// stream. The middleware wraps the whole mux: every request
// gets a random ID, the ID rides the request context and
// the X-Request-Id response header, and exactly one
// http_request diag event per request records the method,
// path, status, and duration. Handlers reach the bound
// logger through app.logFor, so the events THEY emit carry
// the same request_id and a report can be followed from the
// request line to the refusal it produced.

import (
	"context"
	"crypto/rand"
	"encoding/hex"
	"net/http"
	"time"

	"criticworkbench/internal/diag"
)

// requestIDContextKey is the context key the middleware
// stores the request ID under. An unexported struct type,
// so no other package can collide with it or forge it.
type requestIDContextKey struct{}

// requestIDFromContext reads the request ID the middleware
// stored, or "" outside a middleware-served request.
func requestIDFromContext(ctx context.Context) string {
	if id, ok := ctx.Value(requestIDContextKey{}).(string); ok {
		return id
	}
	return ""
}

// newRequestID mints one request ID: 16 random bytes, hex.
// A minting failure answers "unavailable" rather than
// reusing a guessable value; crypto/rand failure on a
// healthy host is not a state worth a fallback sequence.
func newRequestID() string {
	var b [16]byte
	if _, err := rand.Read(b[:]); err != nil {
		return "unavailable"
	}
	return hex.EncodeToString(b[:])
}

// logFor returns the app logger bound to the request's ID
// (diag.WithField), so events emitted while serving this
// request carry its request_id. Outside the middleware (a
// direct handler call in a test, a background seam) it
// returns the plain app logger.
func (a *app) logFor(r *http.Request) *diag.Logger {
	if a == nil || a.log == nil || r == nil {
		if a == nil {
			return nil
		}
		return a.log
	}
	if id := requestIDFromContext(r.Context()); id != "" {
		return a.log.WithField("request_id", id)
	}
	return a.log
}

// statusCaptureWriter records the status the handler
// answered with. It preserves http.Flusher (the progress
// stream flushes) and implements Unwrap so
// http.ResponseController reaches the underlying writer's
// optional interfaces.
type statusCaptureWriter struct {
	http.ResponseWriter
	status int
	wrote  bool
}

func (w *statusCaptureWriter) WriteHeader(code int) {
	if !w.wrote {
		w.status = code
		w.wrote = true
		w.ResponseWriter.WriteHeader(code)
	}
}

func (w *statusCaptureWriter) Write(b []byte) (int, error) {
	if !w.wrote {
		w.WriteHeader(http.StatusOK)
	}
	return w.ResponseWriter.Write(b)
}

func (w *statusCaptureWriter) Flush() {
	if !w.wrote {
		w.WriteHeader(http.StatusOK)
	}
	if f, ok := w.ResponseWriter.(http.Flusher); ok {
		f.Flush()
	}
}

func (w *statusCaptureWriter) Unwrap() http.ResponseWriter {
	return w.ResponseWriter
}

// requestLogMiddleware is the mux wrapper described at the
// top of this file. The event is emitted after the handler
// returns, so the status and duration are the request's
// real ones; a panic in a handler still crashes the same
// way it did without the middleware (no recover here: the
// server's own handling owns that).
func (a *app) requestLogMiddleware(next http.Handler) http.Handler {
	return http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		id := newRequestID()
		r = r.WithContext(context.WithValue(r.Context(), requestIDContextKey{}, id))
		w.Header().Set("X-Request-Id", id)
		start := time.Now()
		cw := &statusCaptureWriter{ResponseWriter: w, status: http.StatusOK}
		next.ServeHTTP(cw, r)
		if a.log != nil {
			a.log.Info("http", "http_request", "http request served",
				"request_id", id,
				"method", r.Method,
				"path", r.URL.Path,
				"status", cw.status,
				"duration_ms", time.Since(start).Milliseconds())
		}
	})
}
