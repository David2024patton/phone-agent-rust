package walk

import (
	"net/http"
	"net/url"
	"regexp"
	"strings"
)

// TelemetryIssue is one deterministic finding observed during a live
// page walk (missing security headers, insecure cookies, mixed
// content, or DOM/a11y/supply-chain defects).
type TelemetryIssue struct {
	Rule     string `json:"rule"`
	Severity string `json:"severity"`
	Category string `json:"category"`
	Title    string `json:"title"`
	Evidence string `json:"evidence"`
	Scenario string `json:"scenario"`
}

// Telemetry holds deterministic runtime checks collected during a walk.
type Telemetry struct {
	SecurityHeaders []TelemetryIssue `json:"security_headers,omitempty"`
	CookieIssues    []TelemetryIssue `json:"cookie_issues,omitempty"`
	MixedContent    []TelemetryIssue `json:"mixed_content,omitempty"`
	DOMIssues       []TelemetryIssue `json:"dom_issues,omitempty"`
	CrawlIssues     []TelemetryIssue `json:"crawl_issues,omitempty"`
	ConsoleErrors   []string         `json:"console_errors,omitempty"`
}

// IssueCount returns the total number of telemetry issues detected.
func (t Telemetry) IssueCount() int {
	return len(t.SecurityHeaders) + len(t.CookieIssues) + len(t.MixedContent) + len(t.DOMIssues) + len(t.CrawlIssues)
}

// AllIssues returns every TelemetryIssue in deterministic order.
func (t Telemetry) AllIssues() []TelemetryIssue {
	out := make([]TelemetryIssue, 0, t.IssueCount())
	out = append(out, t.SecurityHeaders...)
	out = append(out, t.CookieIssues...)
	out = append(out, t.MixedContent...)
	out = append(out, t.DOMIssues...)
	out = append(out, t.CrawlIssues...)
	return out
}

var (
	reTitleTag    = regexp.MustCompile(`(?is)<title[^>]*>([^<]+)</title>`)
	reViewportTag = regexp.MustCompile(`(?is)<meta[^>]+name=["']?viewport["']?`)
	reMetaDesc    = regexp.MustCompile(`(?is)<meta[^>]+name=["']?description["']?`)
	reHTMLLang    = regexp.MustCompile(`(?is)<html[^>]+lang=`)
	reImgTag      = regexp.MustCompile(`(?is)<img\b[^>]*>`)
	reImgAlt      = regexp.MustCompile(`(?is)\balt\s*=`)
	reExtScript   = regexp.MustCompile(`(?is)<script\b[^>]+src=["'](https?://[^"']+)["'][^>]*>`)
	reIntegrity   = regexp.MustCompile(`(?is)\bintegrity\s*=`)
	reMixedAttr   = regexp.MustCompile(`(?is)\b(?:src|href)=["'](http://[^"']+)["']`)
)

// AuditHTTPResponse inspects live HTTP headers, cookies, and HTML body
// for deterministic security, accessibility, and supply-chain defects.
func AuditHTTPResponse(finalURL string, headers http.Header, htmlBody []byte) Telemetry {
	var tel Telemetry
	u, _ := url.Parse(finalURL)
	isHTTPS := u != nil && strings.EqualFold(u.Scheme, "https")

	if headers != nil {
		csp := headers.Get("Content-Security-Policy")
		if strings.TrimSpace(csp) == "" {
			tel.SecurityHeaders = append(tel.SecurityHeaders, TelemetryIssue{
				Rule: "HTTP-HDR-CSP", Severity: "medium", Category: "security",
				Title:    "Missing Content-Security-Policy header",
				Evidence: "GET " + finalURL + " returned no Content-Security-Policy header",
				Scenario: "Any injected inline script executes without CSP restriction on " + finalURL,
			})
		}
		if isHTTPS && strings.TrimSpace(headers.Get("Strict-Transport-Security")) == "" {
			tel.SecurityHeaders = append(tel.SecurityHeaders, TelemetryIssue{
				Rule: "HTTP-HDR-HSTS", Severity: "medium", Category: "security",
				Title:    "Missing Strict-Transport-Security (HSTS) header",
				Evidence: "GET " + finalURL + " over HTTPS returned no Strict-Transport-Security header",
				Scenario: "First-visit or downgrade HTTP requests are not forced onto HTTPS by the browser",
			})
		}
		if !strings.EqualFold(strings.TrimSpace(headers.Get("X-Content-Type-Options")), "nosniff") {
			tel.SecurityHeaders = append(tel.SecurityHeaders, TelemetryIssue{
				Rule: "HTTP-HDR-NOSNIFF", Severity: "low", Category: "security",
				Title:    "Missing X-Content-Type-Options: nosniff header",
				Evidence: "GET " + finalURL + " returned X-Content-Type-Options=" + headers.Get("X-Content-Type-Options"),
				Scenario: "Browsers may MIME-sniff uploaded or served responses as executable scripts",
			})
		}
		xfo := strings.TrimSpace(headers.Get("X-Frame-Options"))
		hasFrameAncestors := strings.Contains(strings.ToLower(csp), "frame-ancestors")
		if xfo == "" && !hasFrameAncestors {
			tel.SecurityHeaders = append(tel.SecurityHeaders, TelemetryIssue{
				Rule: "HTTP-HDR-FRAME", Severity: "medium", Category: "security",
				Title:    "Missing clickjacking protection (X-Frame-Options or CSP frame-ancestors)",
				Evidence: "GET " + finalURL + " returned neither X-Frame-Options nor CSP frame-ancestors",
				Scenario: "An attacker site can embed " + finalURL + " inside a hidden iframe for clickjacking",
			})
		}
		if strings.TrimSpace(headers.Get("Referrer-Policy")) == "" {
			tel.SecurityHeaders = append(tel.SecurityHeaders, TelemetryIssue{
				Rule: "HTTP-HDR-REFERRER", Severity: "low", Category: "security",
				Title:    "Missing Referrer-Policy header",
				Evidence: "GET " + finalURL + " returned no Referrer-Policy header",
				Scenario: "Outbound navigation may leak full URLs and query parameters in the Referer header",
			})
		}

		for _, rawCookie := range headers.Values("Set-Cookie") {
			lower := strings.ToLower(rawCookie)
			name := strings.SplitN(rawCookie, "=", 2)[0]
			if !strings.Contains(lower, "httponly") {
				tel.CookieIssues = append(tel.CookieIssues, TelemetryIssue{
					Rule: "COOKIE-HTTPONLY", Severity: "medium", Category: "security",
					Title:    "Cookie " + name + " missing HttpOnly flag",
					Evidence: "Set-Cookie for " + name + " lacks HttpOnly",
					Scenario: "Client-side JavaScript (including XSS payloads) can read document.cookie for " + name,
				})
			}
			if isHTTPS && !strings.Contains(lower, "secure") {
				tel.CookieIssues = append(tel.CookieIssues, TelemetryIssue{
					Rule: "COOKIE-SECURE", Severity: "medium", Category: "security",
					Title:    "Cookie " + name + " missing Secure flag on HTTPS site",
					Evidence: "Set-Cookie for " + name + " on " + finalURL + " lacks Secure",
					Scenario: "Browser may transmit " + name + " over plaintext HTTP connections",
				})
			}
			if !strings.Contains(lower, "samesite=") {
				tel.CookieIssues = append(tel.CookieIssues, TelemetryIssue{
					Rule: "COOKIE-SAMESITE", Severity: "low", Category: "security",
					Title:    "Cookie " + name + " missing SameSite attribute",
					Evidence: "Set-Cookie for " + name + " lacks SameSite",
					Scenario: "Cross-site requests may attach " + name + " without explicit SameSite protection",
				})
			}
		}
	}

	body := string(htmlBody)
	if strings.TrimSpace(body) == "" {
		return tel
	}

	if isHTTPS {
		for _, m := range reMixedAttr.FindAllStringSubmatch(body, 5) {
			tel.MixedContent = append(tel.MixedContent, TelemetryIssue{
				Rule: "MIXED-CONTENT", Severity: "high", Category: "security",
				Title:    "Mixed-content HTTP asset loaded on HTTPS page",
				Evidence: m[0],
				Scenario: "An active or passive asset (" + m[1] + ") is fetched over insecure HTTP on an HTTPS page",
			})
		}
	}

	if !reTitleTag.MatchString(body) {
		tel.DOMIssues = append(tel.DOMIssues, TelemetryIssue{
			Rule: "DOM-TITLE", Severity: "low", Category: "ux",
			Title:    "Page missing a non-empty <title> element",
			Evidence: "HTML document at " + finalURL + " has no <title>",
			Scenario: "Screen readers, browser tabs, and search results lack a page title",
		})
	}
	if !reViewportTag.MatchString(body) {
		tel.DOMIssues = append(tel.DOMIssues, TelemetryIssue{
			Rule: "DOM-VIEWPORT", Severity: "medium", Category: "ux",
			Title:    "Page missing mobile <meta name=\"viewport\"> tag",
			Evidence: "HTML document at " + finalURL + " has no viewport meta tag",
			Scenario: "Mobile browsers render the desktop layout zoomed out at 980px instead of responsive width",
		})
	}
	if !reMetaDesc.MatchString(body) {
		tel.DOMIssues = append(tel.DOMIssues, TelemetryIssue{
			Rule: "SEO-META-DESC", Severity: "low", Category: "ux",
			Title:    "Page missing <meta name=\"description\"> tag",
			Evidence: "HTML document at " + finalURL + " has no meta description tag",
			Scenario: "Search engines and link previews lack an explicit page summary",
		})
	}
	if !reHTMLLang.MatchString(body) {
		tel.DOMIssues = append(tel.DOMIssues, TelemetryIssue{
			Rule: "A11Y-LANG", Severity: "low", Category: "ux",
			Title:    "<html> element missing lang attribute",
			Evidence: "HTML document at " + finalURL + " has no <html lang=...>",
			Scenario: "Assistive screen readers cannot determine the document pronunciation language",
		})
	}
	missingAlt := 0
	for _, img := range reImgTag.FindAllString(body, -1) {
		if !reImgAlt.MatchString(img) {
			missingAlt++
		}
	}
	if missingAlt > 0 {
		tel.DOMIssues = append(tel.DOMIssues, TelemetryIssue{
			Rule: "A11Y-IMG-ALT", Severity: "low", Category: "ux",
			Title:    "Images missing alt attribute",
			Evidence: "Found <img> element(s) without alt= on " + finalURL,
			Scenario: "Screen readers announce raw filenames or skip image context for visually impaired users",
		})
	}
	for _, m := range reExtScript.FindAllStringSubmatch(body, 5) {
		tag := m[0]
		src := m[1]
		if u != nil && strings.Contains(src, "://"+u.Host+"/") {
			continue
		}
		if !reIntegrity.MatchString(tag) {
			tel.DOMIssues = append(tel.DOMIssues, TelemetryIssue{
				Rule: "CODE-SC-001", Severity: "high", Category: "code",
				Title:    "External script loaded without Subresource Integrity (SRI)",
				Evidence: tag,
				Scenario: "If the third-party CDN serving " + src + " is compromised, the page executes altered JavaScript",
			})
		}
	}
	return tel
}

// ParseChromiumConsoleErrors scans Chromium stderr output (from
// --enable-logging=stderr) for runtime JavaScript console errors and
// failed resource loads. Returns deduplicated raw console lines (capped
// at 10) and corresponding TelemetryIssue records.
func ParseChromiumConsoleErrors(output []byte) ([]string, []TelemetryIssue) {
	if len(output) == 0 {
		return nil, nil
	}
	const maxConsoleErrors = 10
	seen := make(map[string]bool)
	var msgs []string
	var issues []TelemetryIssue

	for _, rawLine := range strings.Split(string(output), "\n") {
		line := strings.TrimSpace(rawLine)
		if line == "" || !strings.Contains(line, "CONSOLE") {
			continue
		}
		isErrorLevel := strings.Contains(line, "ERROR:CONSOLE")
		isFailedRes := strings.Contains(line, "Failed to load resource")
		isJSErr := strings.Contains(line, "Uncaught") ||
			strings.Contains(line, "TypeError") ||
			strings.Contains(line, "ReferenceError") ||
			strings.Contains(line, "SyntaxError") ||
			strings.Contains(line, "ERR_")
		if !isErrorLevel && !isFailedRes && !isJSErr {
			continue
		}
		if len(line) > 300 {
			line = line[:300]
		}
		if seen[line] {
			continue
		}
		seen[line] = true
		msgs = append(msgs, line)

		if isFailedRes {
			issues = append(issues, TelemetryIssue{
				Rule:     "NET-FAILED-RES",
				Severity: "medium",
				Category: "ux",
				Title:    "Browser failed to load a page resource",
				Evidence: line,
				Scenario: "A subresource failed to load during headless Chromium rendering, which can break UI or assets",
			})
		} else {
			issues = append(issues, TelemetryIssue{
				Rule:     "JS-CONSOLE-ERR",
				Severity: "high",
				Category: "code",
				Title:    "Uncaught browser console error during page load",
				Evidence: line,
				Scenario: "Client-side JavaScript threw a runtime error while rendering the page",
			})
		}
		if len(msgs) >= maxConsoleErrors {
			break
		}
	}
	return msgs, issues
}
