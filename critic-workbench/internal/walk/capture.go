package walk

import (
	"net/http"
	"sort"
	"strings"
)

// Header capture caps. The crawl records response headers so
// the rule engine can judge them; a hostile or broken server
// must not turn that record into a memory flood, so one
// page's capture is bounded by value count and by summed
// bytes, the same package const discipline as the crawl
// bounds in crawler.go (maxCrawlPages and friends). A capture
// the caps cut is marked Truncated and the caller reports the
// cut through diag; a silent partial capture would read as
// the site's whole answer.
const (
	// maxCaptureHeaderValues caps the header values kept for
	// one fetched URL, across all header names.
	maxCaptureHeaderValues = 128
	// maxCaptureHeaderBytes caps the summed header name and
	// value bytes kept for one fetched URL.
	maxCaptureHeaderBytes = 32 << 10
)

// PageCapture is one fetched URL's response capture: the
// status and headers exactly as the server sent them,
// recorded during the crawl so the rule engine's http_header
// primitive can judge the target's real response. URL is the
// final URL after redirects.
//
// Set-Cookie values ride in SetCookies only, never in
// Headers: the engine snapshot keeps the two apart and joins
// them for cookie checks, so a value kept in both places
// would be counted twice by the other header checks.
//
// The headers are a target site's public response headers:
// evidence, not secrets. They are never logged at info
// level; the crawl reports counts only.
type PageCapture struct {
	URL        string              `json:"url"`
	StatusCode int                 `json:"status_code"`
	Headers    map[string][]string `json:"headers"`
	SetCookies []string            `json:"set_cookies,omitempty"`
	// Truncated reports that the capture caps cut this
	// capture. The kept values are a prefix in sorted header
	// name order, so the cut is deterministic.
	Truncated bool `json:"truncated,omitempty"`
	// WalkerDiff is set only on captures whose page the
	// dual-viewport mobile pass (mobile.go) examined: money
	// routes get a second, mobile-presentation fetch and the
	// script surface of the two responses is compared. A nil
	// WalkerDiff means the pass never looked at this page,
	// which is a different fact from "looked, no divergence".
	WalkerDiff *WalkerDiff `json:"walker_diff,omitempty"`
}

// DiffItem is one script-surface item from one presentation
// of a page: an external script, an inline script body, or
// an iframe source. Key is the identity the diff compares
// (the resolved src URL, or a content hash for an inline
// body); Quote is the raw tag text, capped, kept as the
// finding's evidence.
type DiffItem struct {
	Kind  string `json:"kind"` // script_src, script_inline, or iframe_src
	Key   string `json:"key"`
	Quote string `json:"quote"`
}

// WalkerDiff is one money route's dual-viewport divergence:
// the script surface items the mobile presentation received
// that the desktop presentation did not. MobileOnly empty
// means the two presentations agreed, which the counts
// prove was a real comparison and not a skipped page.
type WalkerDiff struct {
	URL          string     `json:"url"`
	MobileOnly   []DiffItem `json:"mobile_only,omitempty"`
	DesktopItems int        `json:"desktop_items"`
	MobileItems  int        `json:"mobile_items"`
}

// captureResponse builds the PageCapture for one response.
// finalURL names the capture: the response's own request URL
// after redirects when known, else the requested URL.
func captureResponse(finalURL string, resp *http.Response) PageCapture {
	pc := PageCapture{URL: finalURL, StatusCode: resp.StatusCode, Headers: map[string][]string{}}
	names := make([]string, 0, len(resp.Header))
	for name := range resp.Header {
		names = append(names, name)
	}
	sort.Strings(names)
	values, bytes := 0, 0
	add := func(name, v string) bool {
		if values >= maxCaptureHeaderValues || bytes+len(name)+len(v) > maxCaptureHeaderBytes {
			pc.Truncated = true
			return false
		}
		values++
		bytes += len(name) + len(v)
		return true
	}
	for _, name := range names {
		if pc.Truncated {
			break
		}
		isCookie := strings.EqualFold(name, "Set-Cookie")
		for _, v := range resp.Header[name] {
			if !add(name, v) {
				break
			}
			if isCookie {
				pc.SetCookies = append(pc.SetCookies, v)
			} else {
				pc.Headers[name] = append(pc.Headers[name], v)
			}
		}
	}
	return pc
}

// responseFinalURL is the URL a response names for itself:
// its request URL after redirects, or the requested URL
// when the client recorded none.
func responseFinalURL(resp *http.Response, requested string) string {
	if resp != nil && resp.Request != nil && resp.Request.URL != nil {
		return resp.Request.URL.String()
	}
	return requested
}
