// Package limit is the workbench's attempt budget module
// (modularity lane, Lane 8, Critic 8): the per-IP fixed
// window attempt counter the sign-in, setup, code, and MCP
// doors share, plus the environment override reader its
// constructors use. The HTTP middleware that answers 429
// stays with the wiring in cmd/workbench.
package limit

// Login rate limiter (audit 2026-10-29, finding 6): POST /api/login
// trades an email and password for a session token, the account
// emails are known, and PBKDF2 cost was the only brake on online
// guessing. This limiter adds the missing one: a fixed window cap
// on login attempts per client IP. Beyond the cap the handler
// answers 429 and emits a diag refusal, so a guessing spike is
// visible on the diagnostic channel, not just in HTTP logs.
//
// Limits are configuration with defaults, never buried constants:
// CRITIC_LOGIN_MAX_ATTEMPTS and CRITIC_LOGIN_WINDOW_SEC override
// the defaults (10 attempts per 60 seconds per IP) through the
// CRITIC_ env prefix the config package uses. Unparseable or
// non-positive overrides keep the defaults.
//
// Client IP: the workbench is reachable only through Traefik,
// which appends the address it saw connecting to X-Forwarded-For.
// The LAST entry of that header is therefore the trustworthy one:
// it is the entry Traefik itself added. Every earlier entry is
// client supplied and spoofable, so keying on the first entry
// would let a guesser rotate fake addresses and never trip the
// cap (audit 2026-10-29, finding 6 remainder, note N2). With no
// header, the key is the connection's remote address.
//
// The same fixed window limiter type backs two more budgets
// (re-audit, finding 6 remainder): POST /setup, the precious
// first-run door, gets a tight budget of its own, and /mcp, the
// agent endpoint, gets a generous one. One system, three
// budgets: each route's limiter is built by its own FromEnv
// constructor with its own defaults, and both new routes are
// wrapped by rateLimitHandler below, which shares login's 429
// shape and diag refusal form. Login keeps its inline check and
// its behavior is unchanged.

import (
	"os"
	"strconv"
	"strings"
	"sync"
	"time"
)

const (
	DefaultLoginMaxAttempts = 10
	DefaultLoginWindowSec   = 60
)

// loginWindow is one IP's current fixed window.
type loginWindow struct {
	start time.Time
	count int
}

// Limiter is a per-IP fixed window attempt counter. It is
// safe for concurrent use. The now field is a test seam.
type Limiter struct {
	mu     sync.Mutex
	max    int
	window time.Duration
	now    func() time.Time
	hits   map[string]*loginWindow
}

// newBudgetLimiter is the one constructor behind every budget
// in this file (login, setup, mcp). Callers pass their own
// defaults, so a non-positive max or window falls back to the
// budget that owns the limiter, never to another route's.
func NewBudgetLimiter(maxAttempts int, window time.Duration, defMax int, defWindow time.Duration) *Limiter {
	if maxAttempts <= 0 {
		maxAttempts = defMax
	}
	if window <= 0 {
		window = defWindow
	}
	return &Limiter{
		max:    maxAttempts,
		window: window,
		now:    time.Now,
		hits:   map[string]*loginWindow{},
	}
}

func NewLoginLimiter(maxAttempts int, window time.Duration) *Limiter {
	return NewBudgetLimiter(maxAttempts, window, DefaultLoginMaxAttempts, DefaultLoginWindowSec*time.Second)
}

// loginLimiterFromEnv builds the production limiter from the
// CRITIC_ prefixed environment overrides over the defaults.
func LoginLimiterFromEnv() *Limiter {
	max := EnvIntOr("CRITIC_LOGIN_MAX_ATTEMPTS", DefaultLoginMaxAttempts)
	winSec := EnvIntOr("CRITIC_LOGIN_WINDOW_SEC", DefaultLoginWindowSec)
	return NewLoginLimiter(max, time.Duration(winSec)*time.Second)
}

const (
	defaultSetupMaxAttempts = 5
	defaultSetupWindowSec   = 600

	defaultMCPMaxAttempts = 600
	defaultMCPWindowSec   = 60
)

// setupLimiterFromEnv builds the POST /setup budget (re-audit,
// finding 6 remainder). Setup attempts are rare and precious:
// the first successful one creates the admin account, and after
// that the door is closed anyway, so the default budget is
// tight, 5 attempts per 10 minutes per IP. Overrides:
// CRITIC_SETUP_MAX_ATTEMPTS and CRITIC_SETUP_WINDOW_SEC.
func SetupLimiterFromEnv() *Limiter {
	max := EnvIntOr("CRITIC_SETUP_MAX_ATTEMPTS", defaultSetupMaxAttempts)
	winSec := EnvIntOr("CRITIC_SETUP_WINDOW_SEC", defaultSetupWindowSec)
	return NewBudgetLimiter(max, time.Duration(winSec)*time.Second, defaultSetupMaxAttempts, defaultSetupWindowSec*time.Second)
}

// mcpLimiterFromEnv builds the /mcp budget (re-audit, finding 6
// remainder). Agents poll run progress and batch tool calls, so
// the budget is generous: 600 requests per minute. Overrides:
// CRITIC_MCP_MAX_ATTEMPTS and CRITIC_MCP_WINDOW_SEC.
//
// The budget is keyed per client IP, NOT per authenticated
// identity, and that choice is deliberate: the MCP handler
// authenticates inside itself, so at middleware time there is
// no validated key or session to key on, and validating here
// would run authentication twice per request. That second run
// is not a free check: the API key path stamps LastUsedAt and
// persists the key record on every success. Per IP it is, with
// the same last-X-Forwarded-For keying as the other budgets.
func MCPLimiterFromEnv() *Limiter {
	max := EnvIntOr("CRITIC_MCP_MAX_ATTEMPTS", defaultMCPMaxAttempts)
	winSec := EnvIntOr("CRITIC_MCP_WINDOW_SEC", defaultMCPWindowSec)
	return NewBudgetLimiter(max, time.Duration(winSec)*time.Second, defaultMCPMaxAttempts, defaultMCPWindowSec*time.Second)
}

func EnvIntOr(name string, fallback int) int {
	raw := strings.TrimSpace(os.Getenv(name))
	if raw == "" {
		return fallback
	}
	v, err := strconv.Atoi(raw)
	if err != nil || v <= 0 {
		return fallback
	}
	return v
}

// Allow records one login attempt for ip and reports whether it is
// inside the cap. A nil limiter allows everything, so tests and
// partial wirings that never installed one are not throttled.
func (l *Limiter) Allow(ip string) bool {
	if l == nil {
		return true
	}
	now := l.now()
	l.mu.Lock()
	defer l.mu.Unlock()
	w, ok := l.hits[ip]
	if !ok || now.Sub(w.start) >= l.window {
		l.hits[ip] = &loginWindow{start: now, count: 1}
		l.purgeLocked(now)
		return true
	}
	if w.count >= l.max {
		return false
	}
	w.count++
	return true
}

// purgeLocked drops expired windows once the table grows large, so
// a flood of one-attempt source IPs cannot grow the map forever.
// Callers hold l.mu.
func (l *Limiter) purgeLocked(now time.Time) {
	if len(l.hits) <= 1024 {
		return
	}
	for ip, w := range l.hits {
		if now.Sub(w.start) >= l.window {
			delete(l.hits, ip)
		}
	}
}
