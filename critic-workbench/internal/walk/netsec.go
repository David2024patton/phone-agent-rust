package walk

import (
	"bytes"
	"context"
	"crypto/tls"
	"fmt"
	"io"
	"net"
	"net/http"
	"net/url"
	"regexp"
	"strings"
	"time"

	"criticworkbench/internal/diag"
	"criticworkbench/internal/fetchguard"
)

const netSecProbeCap = 4096

var reDotEnvLine = regexp.MustCompile(`(?m)^[A-Z_][A-Z0-9_]{1,40}=.+`)

// NetSecStats summarizes live TLS, HTTP redirect, robots.txt, and
// exposed dotfile checks performed by AuditSiteSecurity.
type NetSecStats struct {
	TLSChecked      bool   `json:"tls_checked"`
	TLSVersion      string `json:"tls_version,omitempty"`
	CertDaysLeft    int    `json:"cert_days_left,omitempty"`
	RedirectChecked bool   `json:"redirect_checked"`
	ExposedFiles    int    `json:"exposed_files"`
}

// AuditSiteSecurity inspects live TLS version and certificate expiry,
// HTTP-to-HTTPS redirect enforcement, robots.txt presence, and common
// accidentally exposed dotfiles (/.env, /.git/HEAD, /.git/config,
// /backup.zip, /.DS_Store).
func AuditSiteSecurity(ctx context.Context, targetURL string, guard *fetchguard.Guard, client *http.Client, log *diag.Logger) ([]TelemetryIssue, NetSecStats) {
	if log == nil {
		log = diag.Discard("walk")
	}
	var stats NetSecStats
	u, err := url.Parse(strings.TrimSpace(targetURL))
	if err != nil || (u.Scheme != "http" && u.Scheme != "https") || u.Host == "" {
		return nil, stats
	}
	origin := u.Scheme + "://" + u.Host
	hostOnly := u.Hostname()
	if client == nil {
		client = &http.Client{
			Timeout: 5 * time.Second,
			CheckRedirect: func(*http.Request, []*http.Request) error {
				return http.ErrUseLastResponse
			},
		}
	}

	var issues []TelemetryIssue

	if strings.EqualFold(u.Scheme, "https") {
		tlsAllowed := true
		if guard != nil {
			if err := guard.ValidateTarget(ctx, origin); err != nil {
				tlsAllowed = false
			}
		}
		if tlsAllowed {
			tlsIssues, tlsVer, daysLeft, checked := inspectTLS(ctx, u.Host, hostOnly)
			if checked {
				stats.TLSChecked = true
				stats.TLSVersion = tlsVer
				stats.CertDaysLeft = daysLeft
				issues = append(issues, tlsIssues...)
				log.Info("walk", "walk_tls_audited", "audited live TLS version and certificate expiry",
					"host", u.Host, "tls_version", tlsVer, "cert_days_left", daysLeft, "issues", len(tlsIssues))
			}
		}

		httpOrigin := "http://" + hostOnly
		if port := u.Port(); port != "" && port != "443" {
			httpOrigin = "http://" + u.Host
		}
		if guard == nil || guard.ValidateTarget(ctx, httpOrigin) == nil {
			redirIssues, checked := checkHTTPSRedirect(ctx, client, httpOrigin+"/")
			if checked {
				stats.RedirectChecked = true
				issues = append(issues, redirIssues...)
				log.Info("walk", "walk_https_redirect_checked", "checked HTTP-to-HTTPS redirect enforcement",
					"url", httpOrigin+"/", "issues", len(redirIssues))
			}
		}
	}

	type dotProbe struct {
		path string
		rule string
		sev  string
		desc string
		hit  func(status int, ct string, body []byte) bool
	}
	probes := []dotProbe{
		{
			path: "/.env",
			rule: "EXPOSED-DOTENV",
			sev:  "critical",
			desc: "Exposed environment file (/.env)",
			hit: func(status int, ct string, body []byte) bool {
				return status == http.StatusOK && !looksHTML(ct, body) && reDotEnvLine.Match(body)
			},
		},
		{
			path: "/.git/HEAD",
			rule: "EXPOSED-GIT",
			sev:  "critical",
			desc: "Exposed Git repository metadata (/.git/HEAD)",
			hit: func(status int, ct string, body []byte) bool {
				return status == http.StatusOK && !looksHTML(ct, body) && bytes.Contains(body, []byte("ref: refs/"))
			},
		},
		{
			path: "/.git/config",
			rule: "EXPOSED-GIT",
			sev:  "critical",
			desc: "Exposed Git repository configuration (/.git/config)",
			hit: func(status int, ct string, body []byte) bool {
				return status == http.StatusOK && !looksHTML(ct, body) && (bytes.Contains(body, []byte("[core]")) || bytes.Contains(body, []byte("[remote ")))
			},
		},
		{
			path: "/backup.zip",
			rule: "EXPOSED-BACKUP",
			sev:  "high",
			desc: "Exposed archive file (/backup.zip)",
			hit: func(status int, ct string, body []byte) bool {
				return status == http.StatusOK && len(body) >= 4 && bytes.HasPrefix(body, []byte{'P', 'K', 0x03, 0x04})
			},
		},
		{
			path: "/.DS_Store",
			rule: "EXPOSED-DSSTORE",
			sev:  "low",
			desc: "Exposed macOS directory metadata (/.DS_Store)",
			hit: func(status int, ct string, body []byte) bool {
				return status == http.StatusOK && !looksHTML(ct, body) && bytes.Contains(body, []byte("Bud1"))
			},
		},
	}

	for _, p := range probes {
		target := origin + p.path
		if guard != nil {
			if err := guard.ValidateTarget(ctx, target); err != nil {
				continue
			}
		}
		code, ct, body, ok := fetchProbe(ctx, client, target)
		if !ok {
			continue
		}
		if p.hit(code, ct, body) {
			stats.ExposedFiles++
			issues = append(issues, TelemetryIssue{
				Rule:     p.rule,
				Severity: p.sev,
				Category: "security",
				Title:    p.desc + " is publicly readable",
				Evidence: fmt.Sprintf("GET %s returned HTTP %d (%s)", target, code, ct),
				Scenario: "Unauthenticated visitors can download sensitive server or repository metadata from " + target,
			})
		}
	}
	log.Info("walk", "walk_exposed_files_checked", "checked common sensitive dotfiles and archives",
		"origin", origin, "exposed_files", stats.ExposedFiles)

	robotsTarget := origin + "/robots.txt"
	if guard == nil || guard.ValidateTarget(ctx, robotsTarget) == nil {
		if code, _, _, ok := fetchProbe(ctx, client, robotsTarget); ok && code >= 400 {
			issues = append(issues, TelemetryIssue{
				Rule:     "SEO-NO-ROBOTS",
				Severity: "low",
				Category: "ux",
				Title:    "Site missing /robots.txt",
				Evidence: fmt.Sprintf("GET %s returned HTTP %d", robotsTarget, code),
				Scenario: "Search crawlers receive an error instead of explicit crawl directives at /robots.txt",
			})
		}
	}

	log.Info("walk", "walk_netsec_audited", "completed live TLS, redirect, dotfile, and robots audit",
		"origin", origin, "issues", len(issues), "exposed_files", stats.ExposedFiles)
	return issues, stats
}

func inspectTLS(ctx context.Context, hostPort, serverName string) ([]TelemetryIssue, string, int, bool) {
	if !strings.Contains(hostPort, ":") {
		hostPort += ":443"
	}
	dialer := &net.Dialer{Timeout: 5 * time.Second}
	conn, err := dialer.DialContext(ctx, "tcp", hostPort)
	if err != nil {
		return nil, "", 0, false
	}
	defer conn.Close()
	tconn := tls.Client(conn, &tls.Config{ServerName: serverName})
	_ = tconn.SetDeadline(time.Now().Add(5 * time.Second))
	if err := tconn.HandshakeContext(ctx); err != nil {
		return nil, "", 0, false
	}
	st := tconn.ConnectionState()
	verName := tlsVersionName(st.Version)
	var issues []TelemetryIssue
	if st.Version < tls.VersionTLS12 {
		issues = append(issues, TelemetryIssue{
			Rule:     "TLS-WEAK-VERSION",
			Severity: "high",
			Category: "security",
			Title:    "Server negotiated deprecated TLS version: " + verName,
			Evidence: fmt.Sprintf("TLS handshake with %s negotiated %s", hostPort, verName),
			Scenario: "Legacy TLS (< 1.2) exposes connections to downgrade and cryptographic attacks",
		})
	}
	daysLeft := 0
	if len(st.PeerCertificates) > 0 {
		leaf := st.PeerCertificates[0]
		rem := time.Until(leaf.NotAfter)
		daysLeft = int(rem.Hours() / 24)
		if rem <= 0 {
			issues = append(issues, TelemetryIssue{
				Rule:     "TLS-CERT-EXPIRED",
				Severity: "critical",
				Category: "security",
				Title:    "TLS certificate is expired",
				Evidence: fmt.Sprintf("Leaf certificate for %s expired at %s", serverName, leaf.NotAfter.UTC().Format(time.RFC3339)),
				Scenario: "Browsers block visitors with certificate security errors",
			})
		} else if daysLeft < 30 {
			issues = append(issues, TelemetryIssue{
				Rule:     "TLS-CERT-EXPIRING",
				Severity: "high",
				Category: "security",
				Title:    fmt.Sprintf("TLS certificate expires in %d days", daysLeft),
				Evidence: fmt.Sprintf("Leaf certificate for %s expires at %s", serverName, leaf.NotAfter.UTC().Format(time.RFC3339)),
				Scenario: "Certificate renewal is imminent; an expired cert will break HTTPS access",
			})
		}
	}
	return issues, verName, daysLeft, true
}

func checkHTTPSRedirect(ctx context.Context, client *http.Client, httpURL string) ([]TelemetryIssue, bool) {
	req, err := http.NewRequestWithContext(ctx, http.MethodGet, httpURL, nil)
	if err != nil {
		return nil, false
	}
	req.Header.Set("User-Agent", "cortex-critic-netsec/1")
	resp, err := client.Do(req)
	if err != nil {
		return nil, false
	}
	_, _ = io.Copy(io.Discard, io.LimitReader(resp.Body, 1024))
	resp.Body.Close()

	loc := strings.ToLower(resp.Header.Get("Location"))
	if resp.StatusCode >= 300 && resp.StatusCode < 400 && strings.HasPrefix(loc, "https://") {
		return nil, true
	}
	if resp.StatusCode == http.StatusOK {
		return []TelemetryIssue{{
			Rule:     "HTTP-NO-HTTPS-REDIRECT",
			Severity: "medium",
			Category: "security",
			Title:    "Plaintext HTTP endpoint does not redirect to HTTPS",
			Evidence: fmt.Sprintf("GET %s returned HTTP %d without redirecting to https://", httpURL, resp.StatusCode),
			Scenario: "Visitors typing the bare domain over HTTP stay on unencrypted transport",
		}}, true
	}
	return nil, true
}

func fetchProbe(ctx context.Context, client *http.Client, target string) (int, string, []byte, bool) {
	req, err := http.NewRequestWithContext(ctx, http.MethodGet, target, nil)
	if err != nil {
		return 0, "", nil, false
	}
	req.Header.Set("User-Agent", "cortex-critic-netsec/1")
	resp, err := client.Do(req)
	if err != nil {
		return 0, "", nil, false
	}
	body, _ := io.ReadAll(io.LimitReader(resp.Body, netSecProbeCap))
	resp.Body.Close()
	return resp.StatusCode, strings.ToLower(resp.Header.Get("Content-Type")), body, true
}

func looksHTML(ct string, body []byte) bool {
	if strings.Contains(ct, "text/html") {
		return true
	}
	trimmed := bytes.TrimSpace(bytes.ToLower(body))
	return bytes.HasPrefix(trimmed, []byte("<!doctype html")) || bytes.HasPrefix(trimmed, []byte("<html"))
}

func tlsVersionName(v uint16) string {
	switch v {
	case tls.VersionTLS13:
		return "TLS 1.3"
	case tls.VersionTLS12:
		return "TLS 1.2"
	case tls.VersionTLS11:
		return "TLS 1.1"
	case tls.VersionTLS10:
		return "TLS 1.0"
	default:
		return fmt.Sprintf("0x%04x", v)
	}
}
