package walk

import (
	"context"
	"io"
	"net/http"
	"net/url"
	"strings"
	"time"

	"criticworkbench/internal/fetchguard"
)

const (
	maxAuthProbePaths = 15
	authProbeBodyCap  = 16 << 10
)

// AuthProbeStats summarizes ProbeUnauthEndpoints results.
type AuthProbeStats struct {
	Probed  int
	Exposed int
}

var defaultSensitivePaths = []string{
	"/admin",
	"/debug",
	"/metrics",
	"/api/admin",
	"/api/users",
}

var publicAllowPrefixes = []string{
	"/api/health",
	"/api/healthz",
	"/api/ready",
	"/api/status",
	"/api/version",
	"/api/login",
	"/api/signup",
	"/api/public",
	"/api/docs",
	"/api/openapi",
}

// ProbeUnauthEndpoints sends strictly read-only unauthenticated GET
// requests (no cookies, no auth headers, no redirects followed) to
// discovered protected-looking paths on baseURL. Any 200 OK non-login
// response is flagged as AUTH-UNAUTH-200.
func ProbeUnauthEndpoints(ctx context.Context, baseURL string, routes []string, guard *fetchguard.Guard, client *http.Client) ([]TelemetryIssue, AuthProbeStats) {
	var stats AuthProbeStats
	u, err := url.Parse(strings.TrimSpace(baseURL))
	if err != nil || (u.Scheme != "http" && u.Scheme != "https") || u.Host == "" {
		return nil, stats
	}
	origin := u.Scheme + "://" + u.Host

	candidates := selectProbePaths(routes)
	if client == nil {
		client = &http.Client{
			Timeout: 5 * time.Second,
			CheckRedirect: func(*http.Request, []*http.Request) error {
				return http.ErrUseLastResponse
			},
		}
	}

	var issues []TelemetryIssue
	for _, p := range candidates {
		target := origin + p
		if guard != nil {
			if err := guard.ValidateTarget(ctx, target); err != nil {
				continue
			}
		}
		req, err := http.NewRequestWithContext(ctx, http.MethodGet, target, nil)
		if err != nil {
			continue
		}
		req.Header.Set("User-Agent", "cortex-critic-authprobe/1")
		resp, err := client.Do(req)
		if err != nil {
			continue
		}
		stats.Probed++
		body, _ := io.ReadAll(io.LimitReader(resp.Body, authProbeBodyCap))
		resp.Body.Close()

		if resp.StatusCode != http.StatusOK {
			continue
		}
		trimmed := strings.TrimSpace(string(body))
		if trimmed == "" || looksLikeLoginPage(trimmed) {
			continue
		}
		ct := strings.ToLower(resp.Header.Get("Content-Type"))
		if strings.Contains(ct, "application/json") || strings.HasPrefix(trimmed, "{") || strings.HasPrefix(trimmed, "[") || strings.Contains(p, "/debug") || strings.Contains(p, "/metrics") {
			issues = append(issues, TelemetryIssue{
				Rule:     "AUTH-UNAUTH-200",
				Severity: "high",
				Category: "security",
				Title:    "Protected-looking endpoint answered 200 OK without authentication: " + p,
				Evidence: "Unauthenticated GET " + target + " returned HTTP 200 (" + ct + ")",
				Scenario: "An unauthenticated caller can read " + target + " directly without a session or API key",
			})
			stats.Exposed++
		}
	}
	return issues, stats
}

func selectProbePaths(routes []string) []string {
	seen := map[string]bool{}
	var out []string
	add := func(raw string) {
		p := strings.TrimSpace(raw)
		if !strings.HasPrefix(p, "/") || strings.ContainsAny(p, "{}:*") {
			return
		}
		if i := strings.IndexAny(p, "?#"); i >= 0 {
			p = p[:i]
		}
		lower := strings.ToLower(p)
		for _, pub := range publicAllowPrefixes {
			if lower == pub || strings.HasPrefix(lower, pub+"/") {
				return
			}
		}
		if !(strings.HasPrefix(lower, "/api/") || strings.HasPrefix(lower, "/admin") || lower == "/debug" || lower == "/metrics") {
			return
		}
		if seen[p] || len(out) >= maxAuthProbePaths {
			return
		}
		seen[p] = true
		out = append(out, p)
	}
	for _, r := range routes {
		add(r)
	}
	if len(out) == 0 {
		for _, r := range defaultSensitivePaths {
			add(r)
		}
	}
	return out
}

func looksLikeLoginPage(body string) bool {
	lower := strings.ToLower(body)
	return strings.Contains(lower, "<form") && strings.Contains(lower, "password")
}
