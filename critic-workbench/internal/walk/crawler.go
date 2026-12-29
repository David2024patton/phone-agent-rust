package walk

import (
	"context"
	"fmt"
	"io"
	"net/http"
	"net/url"
	"regexp"
	"sort"
	"strings"
	"sync"
	"time"

	"criticworkbench/internal/fetchguard"
)

const (
	maxCrawlPages       = 10
	maxCrawlAssets      = 15
	crawlConcurrency    = 4
	crawlInitialBodyCap = 256 << 10
	crawlSubpageBodyCap = 64 << 10
)

// CrawlStats summarizes bounded multi-page and asset crawl results.
type CrawlStats struct {
	PagesChecked  int `json:"pages_checked"`
	AssetsChecked int `json:"assets_checked"`
	BrokenLinks   int `json:"broken_links"`
	BrokenAssets  int `json:"broken_assets"`
}

var (
	reAnchorHref  = regexp.MustCompile(`(?is)<a\b[^>]*\bhref\s*=\s*["']([^"']+)["']`)
	reAssetSrc    = regexp.MustCompile(`(?is)<(?:img|script)\b[^>]*\bsrc\s*=\s*["']([^"']+)["']`)
	reStylesheet  = regexp.MustCompile(`(?is)<link\b[^>]*\brel\s*=\s*["'][^"']*stylesheet[^"']*["'][^>]*\bhref\s*=\s*["']([^"']+)["']`)
	reStylesheet2 = regexp.MustCompile(`(?is)<link\b[^>]*\bhref\s*=\s*["']([^"']+)["'][^>]*\brel\s*=\s*["'][^"']*stylesheet[^"']*["']`)
)

// CrawlSite performs a bounded same-origin crawl of internal links and
// static assets linked from baseURL's HTML, returning deterministic
// findings for broken links (4xx/5xx), broken assets, missing subpage
// titles, and mixed content. It also returns the response capture of
// every URL it fetched (see capture.go): the base page first when the
// crawl fetched it, the rest in URL order. When the caller supplies
// htmlBody the base page is not fetched, so no base capture exists;
// subpage and asset captures still ride along.
func CrawlSite(ctx context.Context, baseURL string, htmlBody []byte, guard *fetchguard.Guard, client *http.Client) ([]TelemetryIssue, CrawlStats, []PageCapture) {
	var stats CrawlStats
	var captures []PageCapture
	baseParsed, err := url.Parse(strings.TrimSpace(baseURL))
	if err != nil || (baseParsed.Scheme != "http" && baseParsed.Scheme != "https") || baseParsed.Host == "" {
		return nil, stats, nil
	}

	if client == nil {
		client = &http.Client{Timeout: 5 * time.Second}
	}

	if len(htmlBody) == 0 {
		if guard != nil {
			if err := guard.ValidateTarget(ctx, baseParsed.String()); err != nil {
				return nil, stats, nil
			}
		}
		req, err := http.NewRequestWithContext(ctx, http.MethodGet, baseParsed.String(), nil)
		if err != nil {
			return nil, stats, nil
		}
		req.Header.Set("User-Agent", "cortex-critic-crawler/1")
		resp, err := client.Do(req)
		if err != nil {
			return nil, stats, nil
		}
		captures = append(captures, captureResponse(responseFinalURL(resp, baseParsed.String()), resp))
		htmlBody, _ = io.ReadAll(io.LimitReader(resp.Body, crawlInitialBodyCap))
		resp.Body.Close()
		if resp.Request != nil && resp.Request.URL != nil {
			baseParsed = resp.Request.URL
		}
	}

	pages, assets := extractCrawlTargets(baseParsed, string(htmlBody))
	if len(pages) == 0 && len(assets) == 0 {
		return nil, stats, captures
	}

	type job struct {
		isPage bool
		target string
	}
	jobs := make(chan job, len(pages)+len(assets))
	for _, p := range pages {
		jobs <- job{isPage: true, target: p}
	}
	for _, a := range assets {
		jobs <- job{isPage: false, target: a}
	}
	close(jobs)

	var mu sync.Mutex
	var issues []TelemetryIssue
	var wg sync.WaitGroup
	workers := crawlConcurrency
	if total := len(pages) + len(assets); total < workers {
		workers = total
	}
	for i := 0; i < workers; i++ {
		wg.Add(1)
		go func() {
			defer wg.Done()
			for j := range jobs {
				if ctx.Err() != nil {
					return
				}
				if guard != nil {
					if err := guard.ValidateTarget(ctx, j.target); err != nil {
						continue
					}
				}
				if j.isPage {
					iss, broken, pc := checkInternalPage(ctx, client, j.target)
					mu.Lock()
					stats.PagesChecked++
					if broken {
						stats.BrokenLinks++
					}
					issues = append(issues, iss...)
					if pc.URL != "" {
						captures = append(captures, pc)
					}
					mu.Unlock()
				} else {
					iss, broken, pc := checkAsset(ctx, client, j.target)
					mu.Lock()
					stats.AssetsChecked++
					if broken {
						stats.BrokenAssets++
					}
					issues = append(issues, iss...)
					if pc.URL != "" {
						captures = append(captures, pc)
					}
					mu.Unlock()
				}
			}
		}()
	}
	wg.Wait()

	sort.Slice(issues, func(i, j int) bool {
		if issues[i].Rule != issues[j].Rule {
			return issues[i].Rule < issues[j].Rule
		}
		return issues[i].Evidence < issues[j].Evidence
	})
	// Captures arrive in worker order; sort them by URL so
	// the crawl result is deterministic. Consumers pick the
	// capture they need by URL, never by position.
	sort.SliceStable(captures, func(i, j int) bool {
		return captures[i].URL < captures[j].URL
	})
	return issues, stats, captures
}

func extractCrawlTargets(base *url.URL, body string) (pages []string, assets []string) {
	baseNoFrag := stripFragment(base)
	seenPages := map[string]bool{baseNoFrag: true}
	seenAssets := map[string]bool{}

	for _, m := range reAnchorHref.FindAllStringSubmatch(body, -1) {
		if len(pages) >= maxCrawlPages {
			break
		}
		ref := strings.TrimSpace(m[1])
		if ref == "" || strings.HasPrefix(ref, "#") ||
			strings.HasPrefix(strings.ToLower(ref), "mailto:") ||
			strings.HasPrefix(strings.ToLower(ref), "tel:") ||
			strings.HasPrefix(strings.ToLower(ref), "javascript:") {
			continue
		}
		resolved, err := base.Parse(ref)
		if err != nil || (resolved.Scheme != "http" && resolved.Scheme != "https") {
			continue
		}
		if !strings.EqualFold(resolved.Host, base.Host) {
			continue
		}
		clean := stripFragment(resolved)
		if seenPages[clean] {
			continue
		}
		seenPages[clean] = true
		pages = append(pages, clean)
	}

	addAsset := func(raw string) {
		if len(assets) >= maxCrawlAssets {
			return
		}
		ref := strings.TrimSpace(raw)
		if ref == "" || strings.HasPrefix(strings.ToLower(ref), "data:") {
			return
		}
		resolved, err := base.Parse(ref)
		if err != nil || (resolved.Scheme != "http" && resolved.Scheme != "https") {
			return
		}
		clean := stripFragment(resolved)
		if seenAssets[clean] {
			return
		}
		seenAssets[clean] = true
		assets = append(assets, clean)
	}

	for _, m := range reAssetSrc.FindAllStringSubmatch(body, -1) {
		addAsset(m[1])
	}
	for _, m := range reStylesheet.FindAllStringSubmatch(body, -1) {
		addAsset(m[1])
	}
	for _, m := range reStylesheet2.FindAllStringSubmatch(body, -1) {
		addAsset(m[1])
	}
	return pages, assets
}

func stripFragment(u *url.URL) string {
	cp := *u
	cp.Fragment = ""
	return cp.String()
}

func checkInternalPage(ctx context.Context, client *http.Client, target string) ([]TelemetryIssue, bool, PageCapture) {
	req, err := http.NewRequestWithContext(ctx, http.MethodGet, target, nil)
	if err != nil {
		return nil, false, PageCapture{}
	}
	req.Header.Set("User-Agent", "cortex-critic-crawler/1")
	resp, err := client.Do(req)
	if err != nil {
		return nil, false, PageCapture{}
	}
	pc := captureResponse(responseFinalURL(resp, target), resp)
	bodyBytes, _ := io.ReadAll(io.LimitReader(resp.Body, crawlSubpageBodyCap))
	resp.Body.Close()

	if resp.StatusCode >= 500 {
		return []TelemetryIssue{{
			Rule:     "LINK-BROKEN-5XX",
			Severity: "high",
			Category: "code",
			Title:    fmt.Sprintf("Internal link returned HTTP %d server error", resp.StatusCode),
			Evidence: fmt.Sprintf("GET %s returned HTTP %d", target, resp.StatusCode),
			Scenario: "Navigating to internal link " + target + " hits a server error",
		}}, true, pc
	}
	if resp.StatusCode >= 400 {
		return []TelemetryIssue{{
			Rule:     "LINK-BROKEN-4XX",
			Severity: "medium",
			Category: "ux",
			Title:    fmt.Sprintf("Broken internal link returned HTTP %d", resp.StatusCode),
			Evidence: fmt.Sprintf("GET %s returned HTTP %d", target, resp.StatusCode),
			Scenario: "Visitors clicking " + target + " land on a broken page",
		}}, true, pc
	}

	var issues []TelemetryIssue
	ct := strings.ToLower(resp.Header.Get("Content-Type"))
	body := string(bodyBytes)
	if (ct == "" || strings.Contains(ct, "text/html")) && strings.TrimSpace(body) != "" {
		if !reTitleTag.MatchString(body) {
			issues = append(issues, TelemetryIssue{
				Rule:     "DOM-TITLE",
				Severity: "low",
				Category: "ux",
				Title:    "Subpage missing a non-empty <title> element",
				Evidence: "HTML document at " + target + " has no <title>",
				Scenario: "Screen readers, browser tabs, and search results lack a page title on " + target,
			})
		}
		if strings.HasPrefix(strings.ToLower(target), "https://") {
			for _, m := range reMixedAttr.FindAllStringSubmatch(body, 2) {
				issues = append(issues, TelemetryIssue{
					Rule:     "MIXED-CONTENT",
					Severity: "high",
					Category: "security",
					Title:    "Mixed-content HTTP asset loaded on HTTPS subpage",
					Evidence: target + ": " + m[0],
					Scenario: "An asset (" + m[1] + ") is fetched over insecure HTTP on HTTPS subpage " + target,
				})
			}
		}
	}
	return issues, false, pc
}

func checkAsset(ctx context.Context, client *http.Client, target string) ([]TelemetryIssue, bool, PageCapture) {
	doReq := func(method string) (int, PageCapture, error) {
		req, err := http.NewRequestWithContext(ctx, method, target, nil)
		if err != nil {
			return 0, PageCapture{}, err
		}
		req.Header.Set("User-Agent", "cortex-critic-crawler/1")
		resp, err := client.Do(req)
		if err != nil {
			return 0, PageCapture{}, err
		}
		pc := captureResponse(responseFinalURL(resp, target), resp)
		_, _ = io.Copy(io.Discard, io.LimitReader(resp.Body, 4096))
		resp.Body.Close()
		return resp.StatusCode, pc, nil
	}

	code, pc, err := doReq(http.MethodHead)
	if err == nil && (code == http.StatusMethodNotAllowed || code == http.StatusNotImplemented) {
		code, pc, err = doReq(http.MethodGet)
	}
	if err != nil {
		return nil, false, PageCapture{}
	}
	if code >= 400 {
		return []TelemetryIssue{{
			Rule:     "ASSET-BROKEN",
			Severity: "medium",
			Category: "ux",
			Title:    fmt.Sprintf("Broken page asset returned HTTP %d", code),
			Evidence: fmt.Sprintf("Asset %s returned HTTP %d", target, code),
			Scenario: "Missing static asset " + target + " degrades visual layout or client behavior",
		}}, true, pc
	}
	return nil, false, pc
}
