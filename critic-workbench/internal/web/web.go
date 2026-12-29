// Package web serves the Cortex Critic Workbench web surface.
//
// Module: web
// Owns the landing page and the health endpoint. (The /debug
// endpoint moved to cmd/workbench in Lane 6 item 1, Critic 9,
// 2026-12-07: it serves the real diag snapshot and ring behind
// the admin gate, which this public package cannot do.) All
// HTML lives in template strings in this file. There
// are no external stylesheets, fonts, scripts, or CDN references,
// and no emojis anywhere in the markup. Icons are inline SVG only.
//
// Landing copy rule (DECISIONS 2026-10-29): the landing carries no
// access control language at all. It is the front door for David
// and Chris; it says what the workbench does and offers one Log in
// action, nothing about gates, accounts, or approvals.
package web

import (
	"encoding/json"
	"net/http"
	"sync/atomic"
)

// Version is the workbench release version, in real semantic
// versioning (SemVer): major.minor.patch, bumped by meaning.
const Version = "1.49.1"

// BuildNumber is the running build count. It rises on every build,
// released or not, so any copy can be told from any other.
const BuildNumber = 78

// Brand is the product name shown on every page.
const Brand = "Cortex Critic Workbench"

// Domain is the public domain this app is served from.
const Domain = "critic.alphaflux.net"

// counters holds this package's own page hit counters for the
// landing and health endpoints. Server diagnostics proper (the
// diag module's counters and event ring) are served by the
// workbench's admin /debug handler in cmd/workbench, not here.
type counters struct {
	landingHits atomic.Int64
	healthHits  atomic.Int64
}

var diagCounters counters

// NewHandler returns the routed HTTP handler for the workbench.
//
// Routes are registered exact first, then the root landing page.
func NewHandler() http.Handler {
	mux := http.NewServeMux()
	mux.HandleFunc("/healthz", healthz)
	mux.HandleFunc("/", landing)
	return mux
}

func writeJSON(w http.ResponseWriter, v any) {
	w.Header().Set("Content-Type", "application/json")
	_ = json.NewEncoder(w).Encode(v)
}

// healthz reports liveness and the running version.
func healthz(w http.ResponseWriter, r *http.Request) {
	if r.Method != http.MethodGet {
		http.Error(w, "method not allowed", http.StatusMethodNotAllowed)
		return
	}
	diagCounters.healthHits.Add(1)
	writeJSON(w, map[string]any{
		"status":  "ok",
		"version": Version,
		"build":   BuildNumber,
		"service": Brand,
		"domain":  Domain,
	})
}

// landing serves the entry page. It is public HTML; the workspace
// itself sits behind the login link, and no run, file, or report
// is reachable from this page.
func landing(w http.ResponseWriter, r *http.Request) {
	if r.URL.Path != "/" {
		http.NotFound(w, r)
		return
	}
	if r.Method != http.MethodGet {
		http.Error(w, "method not allowed", http.StatusMethodNotAllowed)
		return
	}
	diagCounters.landingHits.Add(1)
	w.Header().Set("Content-Type", "text/html; charset=utf-8")
	_, _ = w.Write([]byte(landingPage))
}

// The landing page is one template string, assembled from three
// modular sections. Each section is its own module in the grid:
// header module, main module, footer module. Edit a section in its
// own constant; the page is the three plugged together.

// Module: header. Document head, brand bar, inline SVG mark, nav
// with the login link. The palette and shapes are the app
// boilerplate (the candy theme the Flutter surface uses):
// deep violet ground, raised violet cards with a candy border,
// pink primary accent, cyan secondary accent, picture tiles in
// rows that slide sideways.
const headerSection = `<!DOCTYPE html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>Cortex Critic Workbench</title>
<style>
*{box-sizing:border-box}
html{-webkit-text-size-adjust:100%}
body{font-family:system-ui,sans-serif;margin:0;background:#1B1035;color:#F3EFFF;line-height:1.5;overflow-wrap:break-word}
header{display:flex;align-items:center;gap:12px;padding:12px 16px;border-bottom:1.5px solid #7159BC;flex-wrap:wrap}
header nav{margin-left:auto}
a{color:#8FE9FB}
header a{display:inline-flex;align-items:center;min-height:44px;padding:10px 18px;background:#FF5DA2;color:#2A0A1E;border-radius:999px;text-decoration:none;font-weight:700}
footer a{display:inline-flex;align-items:center;min-height:44px;padding:10px 12px}
main{width:100%;max-width:1120px;margin:0 auto;padding:24px 16px 40px}
h1{font-size:34px;line-height:1.2;margin:0 0 12px}
h2{font-size:22px;line-height:1.25;margin:0 0 10px}
p{max-width:65ch}
code,pre{overflow-wrap:anywhere}
.hero{background:#2B1852;border:1.5px solid #7159BC;border-radius:20px;padding:28px;margin:8px 0 28px}
.hero p{color:#C2B5EA;font-size:17px}
.card{background:#231344;border:1.5px solid #7159BC;border-radius:16px;padding:20px;margin:16px 0;width:100%}
.row{display:flex;gap:14px;overflow-x:auto;padding:4px 2px 16px;scroll-snap-type:x mandatory}
.tile{flex:0 0 240px;scroll-snap-align:start;background:#231344;border:1.5px solid #7159BC;border-radius:16px;padding:18px}
.tile .num{color:#FFA6CE;font-size:12px;font-weight:800;letter-spacing:1px}
.tile h3{margin:10px 0 6px;font-size:17px;line-height:1.3}
.tile p{color:#C2B5EA;font-size:14px;margin:0}
.tile .icon{color:#29D3EE}
.tile.trust .icon{color:#FF5DA2}
footer{padding:16px;border-top:1.5px solid #7159BC;color:#C2B5EA;font-size:14px}
.btn{display:inline-flex;align-items:center;justify-content:center;min-height:44px;background:#FF5DA2;color:#2A0A1E;padding:12px 22px;border-radius:999px;text-decoration:none;font-size:16px;font-weight:700}
input,select,textarea,button{font-size:16px;min-height:44px;padding:10px 12px}
img,svg{max-width:100%;height:auto}
@media (min-width: 901px){
main{padding:40px 24px 48px}
h1{font-size:42px}
.hero{padding:36px}
.tile{flex-basis:264px}
}
@media (max-width: 640px){
.btn{display:flex;width:100%}
header{padding:10px 12px}
main{padding:20px 12px 32px}
h1{font-size:30px}
h2{font-size:23px}
p{font-size:17px}
.hero{padding:20px}
.card{padding:16px;width:100%}
.tile{flex-basis:78vw}
}
</style>
</head>
<body>
<header>
<svg width="28" height="28" viewBox="0 0 24 24" fill="none" stroke="#FF5DA2" stroke-width="2" aria-hidden="true"><circle cx="12" cy="12" r="9"/><circle cx="12" cy="12" r="3"/></svg>
<strong>Cortex Critic Workbench</strong>
<nav><a href="/#/login">Log in</a></nav>
</header>
`

// Module: main. The hero card, the sign in card, and the two
// tile rows, mirroring the Flutter landing: "How a run flows"
// and "Why you can trust it", each a row of picture tiles that
// slides sideways. Tile icons are inline SVG only.
const mainSection = `<main>
<section class="hero">
<h1>Five identical critics. One workbench.</h1>
<p>Drop a repository link or upload documents, and a panel of five identical critics checks the result.</p>
<p><a class="btn" href="/#/login">Log in</a></p>
</section>
<section class="card">
<h2>Sign in</h2>
<p>Sign in to reach your workspace, your run history, and your exports.</p>
<p><a class="btn" href="/#/login">Log in</a></p>
</section>
<h2>How a run flows</h2>
<div class="row">
<article class="tile">
<span class="num">01</span>
<div class="icon"><svg width="30" height="30" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" aria-hidden="true"><path d="M12 3v10"/><path d="M7 9l5 5 5-5"/><path d="M4 17v2a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2v-2"/></svg></div>
<h3>Ingest</h3>
<p>Repository links and documents enter a controlled intake path.</p>
</article>
<article class="tile">
<span class="num">02</span>
<div class="icon"><svg width="30" height="30" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" aria-hidden="true"><path d="M12 3l9 5-9 5-9-5 9-5z"/><path d="M3 13l9 5 9-5"/></svg></div>
<h3>Flatten</h3>
<p>Source material is normalized into searchable Cortex chunks.</p>
</article>
<article class="tile">
<span class="num">03</span>
<div class="icon"><svg width="30" height="30" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" aria-hidden="true"><circle cx="4" cy="12" r="1.6"/><circle cx="8" cy="12" r="1.6"/><circle cx="12" cy="12" r="1.6"/><circle cx="16" cy="12" r="1.6"/><circle cx="20" cy="12" r="1.6"/></svg></div>
<h3>Panel of five</h3>
<p>Five identical critics inspect the full spectrum independently.</p>
</article>
<article class="tile">
<span class="num">04</span>
<div class="icon"><svg width="30" height="30" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" aria-hidden="true"><circle cx="12" cy="12" r="9"/><path d="M8.5 12.5l2.5 2.5 4.5-5.5"/></svg></div>
<h3>Evidence gate</h3>
<p>A finding survives only when the evidence supports it.</p>
</article>
<article class="tile">
<span class="num">05</span>
<div class="icon"><svg width="30" height="30" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" aria-hidden="true"><path d="M4 6h16"/><path d="M6 12h12"/><path d="M9 18h6"/></svg></div>
<h3>Consensus sort</h3>
<p>Agreement across the panel sets the order and confidence.</p>
</article>
<article class="tile">
<span class="num">06</span>
<div class="icon"><svg width="30" height="30" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" aria-hidden="true"><path d="M12 13V3"/><path d="M7 8l5-5 5 5"/><path d="M4 17v2a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2v-2"/></svg></div>
<h3>Export</h3>
<p>Reports leave as text, Markdown, or PDF with progress visible.</p>
</article>
</div>
<h2>Why you can trust it</h2>
<div class="row">
<article class="tile trust">
<div class="icon"><svg width="30" height="30" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" aria-hidden="true"><circle cx="4" cy="12" r="1.6"/><circle cx="8" cy="12" r="1.6"/><circle cx="12" cy="12" r="1.6"/><circle cx="16" cy="12" r="1.6"/><circle cx="20" cy="12" r="1.6"/></svg></div>
<h3>5 identical critics</h3>
<p>Five identical full spectrum critics run over the same material, and each one inspects the full spectrum independently.</p>
</article>
<article class="tile trust">
<div class="icon"><svg width="30" height="30" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" aria-hidden="true"><circle cx="12" cy="12" r="9"/><path d="M8.5 12.5l2.5 2.5 4.5-5.5"/></svg></div>
<h3>Evidence or it drops</h3>
<p>Findings pass an evidence gate. A finding survives only when the evidence supports it.</p>
</article>
<article class="tile trust">
<div class="icon"><svg width="30" height="30" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" aria-hidden="true"><rect x="3" y="5" width="18" height="14" rx="2"/><circle cx="8.5" cy="11" r="1.8"/><path d="M5.5 17c.6-1.6 1.7-2.4 3-2.4s2.4.8 3 2.4"/><path d="M14 9h5"/><path d="M14 13h5"/></svg></div>
<h3>Knowledge carries its passport</h3>
<p>Owner, ingest date, source kind, and trust state travel with the record. Material written by an AI starts unverified, and scripts earn proven status only by running.</p>
</article>
<article class="tile trust">
<div class="icon"><svg width="30" height="30" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" aria-hidden="true"><path d="M12 13V3"/><path d="M7 8l5-5 5 5"/><path d="M4 17v2a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2v-2"/></svg></div>
<h3>TXT, MD, PDF exports</h3>
<p>Reports leave as text, Markdown, or PDF with progress visible.</p>
</article>
</div>
</main>
`

// Module: footer. Brand, domain, and health link.
const footerSection = `<footer>
<span>Cortex Critic Workbench</span>
<span> | </span>
<span>critic.alphaflux.net</span>
<span> | </span>
<a href="/healthz">Health</a>
</footer>
</body>
</html>
`

// landingPage is the single landing template: header module, main
// module, and footer module plugged into the page grid in order.
const landingPage = headerSection + mainSection + footerSection
