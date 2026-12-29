package walk

import (
	"context"
	"crypto/sha256"
	"encoding/hex"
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

// The dual-viewport mobile pass (TODO T-I.17): money routes
// (checkout, billing, login, and routes whose URL or page
// signals payment) are fetched a second time under a mobile
// presentation, and the script surface of the two responses
// is compared. A script or injected node served ONLY to the
// mobile presentation is the mobile-cloaked skimmer pattern:
// the November 2026 Magecart WebRTC skimmer activated only
// on mobile devices at checkout, so a desktop-only review
// never sees the payload.
//
// Scope honesty: this pass works at the fetch layer, like
// the crawl it extends. The mobile presentation is what an
// HTTP fetch can honestly send: a 390x844 class mobile user
// agent and the client hints a browser of that class sends
// (Sec-CH-UA-Mobile, Sec-CH-UA-Platform, Sec-CH-UA). A fetch
// cannot send touch events, a rendered viewport, or executed
// JavaScript state, so a skimmer that cloaks on real touch
// input or on post-render DOM mutation is invisible to this
// pass; the Chromium walker (cmd/walker) is the surface that
// could see those, and this pass does not claim its fidelity.

// Mobile presentation identity: an iPhone-class device at
// the phone viewport the walk Specs already use (390x844).
const (
	mobileUserAgent = "Mozilla/5.0 (iPhone; CPU iPhone OS 17_4 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/17.4 Mobile/15E148 Safari/604.1"
	// desktopUserAgent matches the crawl's own agent, so the
	// desktop half of the comparison is the same presentation
	// the crawl itself fetched under.
	desktopUserAgent = "cortex-critic-crawler/1"
)

// mobileDiffBodyCap bounds one presentation's body read in
// the dual pass; the script surface lives in the document,
// and the crawl's own subpage cap is the precedent.
const mobileDiffBodyCap = crawlSubpageBodyCap

var (
	reScriptOpen  = regexp.MustCompile(`(?is)<script\b[^>]*>`)
	reIframeOpen  = regexp.MustCompile(`(?is)<iframe\b[^>]*>`)
	reSrcAttr     = regexp.MustCompile(`(?is)\bsrc\s*=\s*["']([^"']+)["']`)
	reScriptClose = regexp.MustCompile(`(?is)</script\s*>`)
)

// moneyPathSignals are the URL path fragments that mark a
// route as a money route on their own.
var moneyPathSignals = []string{"checkout", "billing", "login", "payment"}

// moneyBodySignals are the page fragments that mark a page
// as handling payment even when its URL says nothing: card
// field names and the two dominant payment SDK markers.
var moneyBodySignals = []string{
	"cc-number",
	"card-number",
	"cardnumber",
	`name="card`,
	"data-stripe",
	"js.stripe.com",
	"checkout.stripe.com",
	"paypal.com/sdk",
}

// IsMoneyRoute reports whether a route is a money route:
// its URL path names checkout, billing, login, or payment
// (or carries a bare "pay" segment), or its desktop body
// carries a payment signal. Body signals are checked
// case-insensitively against the already-fetched desktop
// response, so classifying costs no extra request.
func IsMoneyRoute(rawURL, desktopBody string) bool {
	if u, err := url.Parse(rawURL); err == nil {
		for _, seg := range strings.Split(strings.ToLower(u.Path), "/") {
			if seg == "pay" {
				return true
			}
			for _, sig := range moneyPathSignals {
				if strings.Contains(seg, sig) {
					return true
				}
			}
		}
	}
	lower := strings.ToLower(desktopBody)
	for _, sig := range moneyBodySignals {
		if strings.Contains(lower, sig) {
			return true
		}
	}
	return false
}

// scriptSurface extracts one response's script surface in
// document order, deduplicated by kind and key: external
// script srcs (resolved against the page URL, so the two
// presentations compare identities, not spellings), inline
// script bodies (keyed by a content hash; the raw body is
// not kept, the tag plus a body snippet is the quote), and
// iframe srcs.
func scriptSurface(pageURL, body string) []DiffItem {
	base, _ := url.Parse(pageURL)
	resolve := func(ref string) string {
		ref = strings.TrimSpace(ref)
		if ref == "" || base == nil {
			return ref
		}
		if r, err := base.Parse(ref); err == nil {
			return stripFragment(r)
		}
		return ref
	}
	var items []DiffItem
	seen := map[string]bool{}
	add := func(kind, key, quote string) {
		id := kind + "\x00" + key
		if seen[id] {
			return
		}
		seen[id] = true
		if len(quote) > 300 {
			quote = quote[:300]
		}
		items = append(items, DiffItem{Kind: kind, Key: key, Quote: quote})
	}
	for _, loc := range reScriptOpen.FindAllStringIndex(body, -1) {
		tag := body[loc[0]:loc[1]]
		if m := reSrcAttr.FindStringSubmatch(tag); m != nil {
			add("script_src", resolve(m[1]), tag)
			continue
		}
		// Inline script: the body up to the closing tag is
		// the identity. An empty body (a bare open tag the
		// scanner misread) carries no surface.
		rest := body[loc[1]:]
		end := len(rest)
		if cl := reScriptClose.FindStringIndex(rest); cl != nil {
			end = cl[0]
		}
		content := strings.TrimSpace(rest[:end])
		if content == "" {
			continue
		}
		sum := sha256.Sum256([]byte(content))
		snippet := content
		if len(snippet) > 120 {
			snippet = snippet[:120]
		}
		add("script_inline", "sha256:"+hex.EncodeToString(sum[:])[:16], tag+" "+snippet)
	}
	for _, loc := range reIframeOpen.FindAllStringIndex(body, -1) {
		tag := body[loc[0]:loc[1]]
		if m := reSrcAttr.FindStringSubmatch(tag); m != nil {
			add("iframe_src", resolve(m[1]), tag)
		}
	}
	return items
}

// DiffScriptSurface compares the two presentations of one
// page and returns the diff: the items the mobile response
// carries that the desktop response does not. The result is
// always non-nil for a page that was compared, so an empty
// MobileOnly reads as agreement, not as a skipped page.
func DiffScriptSurface(pageURL, desktopBody, mobileBody string) *WalkerDiff {
	desktop := scriptSurface(pageURL, desktopBody)
	mobile := scriptSurface(pageURL, mobileBody)
	desktopKeys := map[string]bool{}
	for _, it := range desktop {
		desktopKeys[it.Kind+"\x00"+it.Key] = true
	}
	diff := &WalkerDiff{URL: pageURL, DesktopItems: len(desktop), MobileItems: len(mobile)}
	for _, it := range mobile {
		if !desktopKeys[it.Kind+"\x00"+it.Key] {
			diff.MobileOnly = append(diff.MobileOnly, it)
		}
	}
	return diff
}

// ApplyMobileDiffs runs the dual-viewport pass over the
// crawl's captures and returns the captures with WalkerDiff
// set on every money route it compared. Non-money routes
// keep a nil WalkerDiff. The pass fetches each candidate
// page twice (desktop presentation, then mobile), bounded
// like the crawl: at most maxCrawlPages pages, crawl
// concurrency, the caller's context as the deadline. A page
// whose either fetch fails is left unexamined (nil diff),
// never half-compared: a divergence claim needs both sides.
func ApplyMobileDiffs(ctx context.Context, captures []PageCapture, guard *fetchguard.Guard, client *http.Client) []PageCapture {
	if client == nil {
		client = &http.Client{Timeout: 5 * time.Second}
	}
	out := append([]PageCapture(nil), captures...)
	type job struct{ idx int }
	jobs := make(chan job)
	var wg sync.WaitGroup
	workers := crawlConcurrency
	var idxs []int
	for i, pc := range out {
		if len(idxs) >= maxCrawlPages {
			break
		}
		if !captureIsPage(pc) {
			continue
		}
		idxs = append(idxs, i)
	}
	if len(idxs) == 0 {
		return out
	}
	if len(idxs) < workers {
		workers = len(idxs)
	}
	for w := 0; w < workers; w++ {
		wg.Add(1)
		go func() {
			defer wg.Done()
			for j := range jobs {
				pc := out[j.idx]
				diff := comparePresentations(ctx, pc.URL, guard, client)
				if diff != nil {
					out[j.idx].WalkerDiff = diff
				}
			}
		}()
	}
	for _, i := range idxs {
		jobs <- job{idx: i}
	}
	close(jobs)
	wg.Wait()
	return out
}

// captureIsPage reports whether a capture is an HTML page
// (the only captures with a script surface worth diffing):
// its recorded Content-Type is HTML or names no type.
func captureIsPage(pc PageCapture) bool {
	for name, values := range pc.Headers {
		if strings.EqualFold(name, "Content-Type") {
			for _, v := range values {
				ct := strings.ToLower(v)
				return strings.Contains(ct, "text/html") || strings.Contains(ct, "application/xhtml")
			}
			return true
		}
	}
	return true
}

// comparePresentations fetches one page under both
// presentations and diffs the script surfaces. It returns
// nil when the page is not a money route or when either
// fetch fails; the money classification reads the desktop
// body, so a non-money page costs one fetch, not two.
func comparePresentations(ctx context.Context, pageURL string, guard *fetchguard.Guard, client *http.Client) *WalkerDiff {
	desktopBody, ok := fetchPresentation(ctx, pageURL, false, guard, client)
	if !ok {
		return nil
	}
	if !IsMoneyRoute(pageURL, desktopBody) {
		return nil
	}
	mobileBody, ok := fetchPresentation(ctx, pageURL, true, guard, client)
	if !ok {
		return nil
	}
	return DiffScriptSurface(pageURL, desktopBody, mobileBody)
}

// fetchPresentation fetches one URL under one presentation
// and returns its body. The SSRF guard validates the target
// before the request, the same discipline as the crawl.
func fetchPresentation(ctx context.Context, target string, mobile bool, guard *fetchguard.Guard, client *http.Client) (string, bool) {
	if guard != nil {
		if err := guard.ValidateTarget(ctx, target); err != nil {
			return "", false
		}
	}
	req, err := http.NewRequestWithContext(ctx, http.MethodGet, target, nil)
	if err != nil {
		return "", false
	}
	if mobile {
		req.Header.Set("User-Agent", mobileUserAgent)
		req.Header.Set("Sec-CH-UA-Mobile", "?1")
		req.Header.Set("Sec-CH-UA-Platform", `"iOS"`)
		req.Header.Set("Sec-CH-UA", `"Safari";v="17.4", "WebKit";v="605.1.15"`)
	} else {
		req.Header.Set("User-Agent", desktopUserAgent)
		req.Header.Set("Sec-CH-UA-Mobile", "?0")
		req.Header.Set("Sec-CH-UA-Platform", `"Windows"`)
	}
	resp, err := client.Do(req)
	if err != nil {
		return "", false
	}
	defer resp.Body.Close()
	body, err := io.ReadAll(io.LimitReader(resp.Body, mobileDiffBodyCap))
	if err != nil {
		return "", false
	}
	return string(body), true
}

// SortDiffItems orders diff items deterministically (kind,
// then key); the engine re-sorts findings itself, this is
// for stable capture records and test comparisons.
func SortDiffItems(items []DiffItem) {
	sort.Slice(items, func(i, j int) bool {
		if items[i].Kind != items[j].Kind {
			return items[i].Kind < items[j].Kind
		}
		return items[i].Key < items[j].Key
	})
}
