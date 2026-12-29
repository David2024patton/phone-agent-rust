package main

// The 429 middleware for the rate-limited doors (modularity
// lane, Lane 8, Critic 8): the attempt counter itself lives
// in internal/limit; this file keeps the HTTP shape that
// answers over-budget callers, named in the error contract
// sweep's allowlist as one of the surfaces that does not
// speak the /api/* JSON contract.

import (
	"net/http"

	"criticworkbench/internal/diag"
	"criticworkbench/internal/limit"
)

// rateLimitHandler wraps next with one of this file's fixed
// window budgets, keyed per client IP via loginClientIP. Over
// budget the request is refused with 429 and a diag refusal
// under the caller's module and event, the same refusal shape
// the login handler produces inline. It wraps POST /setup and
// /mcp; login keeps its inline check. A nil limiter allows
// everything (loginLimiter.allow is nil safe), so a partial
// wiring is never throttled by accident.
func rateLimitHandler(l *limit.Limiter, log *diag.Logger, module, event string, next http.Handler) http.Handler {
	return http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		ip := limit.LoginClientIP(r)
		if !l.Allow(ip) {
			if log != nil {
				log.Refuse(module, event, "request refused: rate limit reached for this client", "ip", ip)
			}
			http.Error(w, "too many requests, try again later", http.StatusTooManyRequests)
			return
		}
		next.ServeHTTP(w, r)
	})
}
