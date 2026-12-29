// Walker (PLAN S13, TODO T-E.4): the live page walk sidecar for
// the Critic Workbench. It is a small HTTP service that drives a
// headless Chromium to capture one page at desktop, tablet, and
// phone widths, the screenshots the Critic's UX lens demands as
// evidence (UX-RUP-001, UX-WTU-001: a real screenshot or live
// walkthrough, not a description of the design).
//
// Surface:
//
//	POST /walk     {"url": "..."} -> {"final_url", "page_title",
//	               "http_status", "shots": [{"name", "width",
//	               "height", "png_base64"}]}
//	GET  /healthz  -> {"ok": true, "walk_timeout_sec": N}
//
// Safety shape:
//
//   - The target passes the project SSRF guard
//     (internal/fetchguard, the identical policy the workbench
//     fetcher enforces) BEFORE any navigation: scheme, host, and
//     every resolved address must be public. A guarded HTTP probe
//     then follows redirects with per-hop revalidation to learn
//     the final URL and status.
//   - Chromium's own navigation after that is not hookable, so a
//     target that redirects only under a browser user agent could
//     still land somewhere the probe did not see. That residual
//     matches the fetch path's known gap (no dial-time IP
//     pinning) and is accepted for this lane: the walker runs on
//     the internal network with no published ports and no other
//     credentials.
//   - No shell anywhere: Chromium is exec'd with an argument
//     vector, the URL is one argument, and it is validated (no
//     whitespace or control characters, no leading dash, http
//     or https only) before it ever reaches the command line.
//   - Every Chromium invocation runs in its own process group
//     and a finished or cancelled invocation takes the whole
//     group down: a browser's helper tree (zygote, renderers,
//     utility processes) does not die with a killed parent.
//     Orphaned trees from timed-out walks accumulated by the
//     hundred in production (2026-10-30) before the group kill
//     landed. The kill is only half the hygiene: this process
//     is PID 1 in its container, so the tree's dead are
//     reparented to it and linger as zombies unless something
//     reaps them; a SIGCHLD reaper does (reaper.go). The
//     walker is a Linux container service, so the discipline
//     is Unix syscalls.
//   - Every failure is a typed walkFailure with a diag log line;
//     timeouts and size caps are environment configuration.
//
// Configuration (WALKER_ prefix): WALKER_ADDR (:8099),
// WALKER_CHROMIUM (/usr/bin/chromium, the distro package path
// in the walker image), WALKER_TIMEOUT_SEC (100),
// WALKER_MAX_PNG_BYTES (8388608), WALKER_MAX_REDIRECTS (3),
// WALKER_MAX_CONCURRENT (2).
//
// Timeout shape: WALKER_TIMEOUT_SEC is the total budget for one
// walk. The probe, each capture, and the title read get
// sub-deadlines derived from that one number (see the budget
// methods on walkConfig), and every Chromium exec runs under a
// context derived from the walk deadline, so no phase can
// outlive the total. The total must in turn fit inside the
// workbench client timeout (CRITIC_WALK_TIMEOUT_SEC, default
// 120) with at least walk.BudgetMargin to spare; when it did
// not (client 45 against walker 90, production 2026-10-30), the
// client deadline cancelled the request mid-capture and
// Chromium died with "signal: killed". The walker advertises
// its total in /healthz and the workbench checks the invariant
// at boot.
package main

import (
	"bytes"
	"context"
	"encoding/base64"
	"encoding/json"
	"errors"
	"fmt"
	"html"
	"io"
	"net/http"
	"net/url"
	"os"
	"os/exec"
	"path/filepath"
	"regexp"
	"strconv"
	"strings"
	"sync"
	"syscall"
	"time"

	"criticworkbench/internal/diag"
	"criticworkbench/internal/fetchguard"
	"criticworkbench/internal/walk"
)

const module = "walker"

// probeBodyCap bounds how much of the probed page is read for a
// title fallback. The title lives in the head; 256 KiB is generous.
const probeBodyCap = 256 << 10

// dumpDOMCap bounds the dump-dom output scanned for a title.
const dumpDOMCap = 2 << 20

type walkConfig struct {
	Addr                string
	ChromiumPath        string
	Timeout             time.Duration
	MaxPNGBytes         int64
	MaxRedirects        int
	MaxConcurrent       int
	VirtualTimeBudgetMS int
}

func loadConfig() walkConfig {
	return walkConfig{
		Addr:                envString("WALKER_ADDR", ":8099"),
		ChromiumPath:        envString("WALKER_CHROMIUM", "/usr/bin/chromium"),
		Timeout:             time.Duration(envInt("WALKER_TIMEOUT_SEC", 100)) * time.Second,
		MaxPNGBytes:         int64(envInt("WALKER_MAX_PNG_BYTES", 8<<20)),
		MaxRedirects:        envInt("WALKER_MAX_REDIRECTS", 3),
		MaxConcurrent:       envInt("WALKER_MAX_CONCURRENT", 2),
		VirtualTimeBudgetMS: envNonNegInt("WALKER_VIRTUAL_TIME_BUDGET_MS", 8000),
	}
}

// Phase budgets, each a fixed share of the configured total so
// one override scales the whole walk coherently: the probe gets
// a fifth, each of the three captures a quarter, the title read
// a tenth. The shares overlap under the total deadline rather
// than summing to it; the total stays the hard bound.
func (c walkConfig) probeBudget() time.Duration   { return c.Timeout / 5 }
func (c walkConfig) captureBudget() time.Duration { return c.Timeout / 4 }
func (c walkConfig) titleBudget() time.Duration   { return c.Timeout / 10 }

func envString(name, fallback string) string {
	if v := strings.TrimSpace(os.Getenv(name)); v != "" {
		return v
	}
	return fallback
}

func envInt(name string, fallback int) int {
	raw := strings.TrimSpace(os.Getenv(name))
	if raw == "" {
		return fallback
	}
	n, err := strconv.Atoi(raw)
	if err != nil || n <= 0 {
		return fallback
	}
	return n
}

func envNonNegInt(name string, fallback int) int {
	raw := strings.TrimSpace(os.Getenv(name))
	if raw == "" {
		return fallback
	}
	n, err := strconv.Atoi(raw)
	if err != nil || n < 0 {
		return fallback
	}
	return n
}

// Failure kinds, carried in the error response body so the client
// (internal/walk) can map them to typed errors.
const (
	kindInvalid  = "invalid_url"
	kindSSRF     = "ssrf_refused"
	kindBusy     = "busy"
	kindTimeout  = "timeout"
	kindChromium = "chromium_failed"
	kindTooLarge = "shot_too_large"
	kindNotPNG   = "shot_not_png"
)

type walkFailure struct {
	kind string
	err  error
}

func (f *walkFailure) Error() string { return f.kind + ": " + f.err.Error() }
func (f *walkFailure) Unwrap() error { return f.err }

func fail(kind string, err error) *walkFailure { return &walkFailure{kind: kind, err: err} }

func statusForKind(kind string) int {
	switch kind {
	case kindInvalid:
		return http.StatusBadRequest
	case kindSSRF:
		return http.StatusForbidden
	case kindBusy:
		return http.StatusServiceUnavailable
	case kindTimeout:
		return http.StatusGatewayTimeout
	default:
		return http.StatusBadGateway
	}
}

// Wire shapes. These mirror internal/walk's private copies; the
// JSON is the contract, per the fixed T-E.4 API.
type walkRequest struct {
	URL string `json:"url"`
}

type shotJSON struct {
	Name      string `json:"name"`
	Width     int    `json:"width"`
	Height    int    `json:"height"`
	PNGBase64 string `json:"png_base64"`
}

type walkResponse struct {
	FinalURL   string          `json:"final_url"`
	PageTitle  string          `json:"page_title"`
	HTTPStatus int             `json:"http_status,omitempty"`
	Shots      []shotJSON      `json:"shots"`
	Telemetry  *walk.Telemetry `json:"telemetry,omitempty"`
}

type errorResponse struct {
	Error string `json:"error"`
	Kind  string `json:"kind"`
}

type server struct {
	cfg   walkConfig
	log   *diag.Logger
	guard fetchguard.Guard
	sem   chan struct{}
}

func newServer(cfg walkConfig, log *diag.Logger) *server {
	if log == nil {
		log = diag.Discard(module)
	}
	if cfg.MaxConcurrent <= 0 {
		cfg.MaxConcurrent = 1
	}
	return &server{
		cfg:   cfg,
		log:   log.WithModule(module),
		guard: fetchguard.Guard{},
		sem:   make(chan struct{}, cfg.MaxConcurrent),
	}
}

func (s *server) routes() http.Handler {
	mux := http.NewServeMux()
	mux.HandleFunc("GET /healthz", func(w http.ResponseWriter, r *http.Request) {
		// walk_timeout_sec advertises this walker's total walk
		// budget so the workbench can check the timeout
		// invariant (walker total plus margin inside the client
		// timeout) at boot.
		writeJSON(w, http.StatusOK, map[string]any{"ok": true, "walk_timeout_sec": int(s.cfg.Timeout / time.Second)})
	})
	mux.HandleFunc("POST /walk", s.handleWalk)
	return mux
}

func writeJSON(w http.ResponseWriter, status int, v any) {
	w.Header().Set("Content-Type", "application/json")
	w.WriteHeader(status)
	_ = json.NewEncoder(w).Encode(v)
}

func (s *server) handleWalk(w http.ResponseWriter, r *http.Request) {
	var req walkRequest
	dec := json.NewDecoder(io.LimitReader(r.Body, 16<<10))
	if err := dec.Decode(&req); err != nil {
		writeJSON(w, http.StatusBadRequest, errorResponse{Error: "request body is not a JSON object with a url", Kind: kindInvalid})
		return
	}
	select {
	case s.sem <- struct{}{}:
		defer func() { <-s.sem }()
	default:
		s.log.Refuse(module, "walk_busy", "walk refused: all capture slots are busy", "url", req.URL)
		writeJSON(w, http.StatusServiceUnavailable, errorResponse{Error: "walker is busy, retry shortly", Kind: kindBusy})
		return
	}
	ctx, cancel := context.WithTimeout(r.Context(), s.cfg.Timeout)
	defer cancel()
	res, err := s.walk(ctx, strings.TrimSpace(req.URL))
	if err != nil {
		var wf *walkFailure
		if errors.As(err, &wf) {
			writeJSON(w, statusForKind(wf.kind), errorResponse{Error: wf.err.Error(), Kind: wf.kind})
			return
		}
		writeJSON(w, http.StatusBadGateway, errorResponse{Error: err.Error(), Kind: kindChromium})
		return
	}
	writeJSON(w, http.StatusOK, res)
}

// validateWalkURL checks the target is even eligible to hand to
// Chromium: a single clean argument, no whitespace or control
// characters anywhere, no leading dash, a parseable http or https
// URL with a host. The SSRF guard makes the public/private call.
func validateWalkURL(raw string) error {
	if raw == "" {
		return errors.New("URL is empty")
	}
	if strings.HasPrefix(raw, "-") {
		return errors.New("URL must not begin with a dash")
	}
	for _, r := range raw {
		if r <= ' ' || r == 0x7f {
			return fmt.Errorf("URL contains a whitespace or control character %q", r)
		}
	}
	u, err := url.Parse(raw)
	if err != nil {
		return fmt.Errorf("unparseable URL: %w", err)
	}
	if u.Scheme != "http" && u.Scheme != "https" {
		return fmt.Errorf("scheme %q refused, only http and https are walked", u.Scheme)
	}
	if u.Hostname() == "" {
		return errors.New("URL has no host")
	}
	return nil
}

// probeOutcome is what the guarded probe learned. A soft probe
// failure (connection refused, TLS error) is not fatal: Chromium
// makes the final call and its failure is the typed error.
type probeOutcome struct {
	finalURL string
	status   int
	headers  http.Header
	body     []byte
	refusal  error // set when a redirect hop failed the SSRF guard
}

func (s *server) probeTarget(ctx context.Context, raw string) probeOutcome {
	out := probeOutcome{finalURL: raw}
	client := &http.Client{
		CheckRedirect: func(next *http.Request, via []*http.Request) error {
			if len(via) >= s.cfg.MaxRedirects {
				return fmt.Errorf("walk: redirect cap of %d exceeded", s.cfg.MaxRedirects)
			}
			if err := s.guard.ValidateTarget(next.Context(), next.URL.String()); err != nil {
				out.refusal = err
				return err
			}
			return nil
		},
	}
	req, err := http.NewRequestWithContext(ctx, http.MethodGet, raw, nil)
	if err != nil {
		return out
	}
	req.Header.Set("User-Agent", "cortex-critic-walker/1 (screenshot capture)")
	resp, err := client.Do(req)
	if err != nil {
		if out.refusal == nil {
			s.log.Warn(module, "walk_probe_failed", "page probe failed; Chromium decides the outcome", "url", raw, "error", err.Error())
		}
		return out
	}
	defer resp.Body.Close()
	body, _ := io.ReadAll(io.LimitReader(resp.Body, probeBodyCap))
	out.finalURL = resp.Request.URL.String()
	out.status = resp.StatusCode
	out.headers = resp.Header.Clone()
	out.body = body
	return out
}

// walk runs one full capture: validate, guard, probe, three
// screenshots, title.
func (s *server) walk(ctx context.Context, raw string) (*walkResponse, error) {
	if err := validateWalkURL(raw); err != nil {
		s.log.Refuse(module, "walk_invalid_url", "walk refused: URL is not a valid walk target", "url", raw, "error", err.Error())
		return nil, fail(kindInvalid, err)
	}
	if err := s.guard.ValidateTarget(ctx, raw); err != nil {
		s.log.Refuse(module, "walk_refused_ssrf", "walk refused by the SSRF guard", "url", raw, "error", err.Error())
		return nil, fail(kindSSRF, err)
	}
	probeCtx, probeCancel := context.WithTimeout(ctx, s.cfg.probeBudget())
	probe := s.probeTarget(probeCtx, raw)
	probeCancel()
	if probe.refusal != nil {
		s.log.Refuse(module, "walk_refused_ssrf", "walk refused: a redirect hop failed the SSRF guard", "url", raw, "error", probe.refusal.Error())
		return nil, fail(kindSSRF, probe.refusal)
	}

	// One workspace per walk: it holds the screenshots and
	// every per-invocation Chromium profile directory
	// (baseArgs). The deferred sweep removes the whole tree
	// when the walk ends, on success and on failure alike, so
	// no profile state accumulates on disk between walks.
	dir, err := os.MkdirTemp("", "critic-walk-*")
	if err != nil {
		return nil, fail(kindChromium, fmt.Errorf("create capture workspace: %w", err))
	}
	defer func() { _ = os.RemoveAll(dir) }()

	res := &walkResponse{FinalURL: probe.finalURL, HTTPStatus: probe.status}
	var desktopOutput []byte
	for _, spec := range walk.Specs {
		capCtx, capCancel := context.WithTimeout(ctx, s.cfg.captureBudget())
		png, out, err := s.capture(capCtx, spec, raw, dir)
		capCancel()
		if err != nil {
			return nil, err
		}
		if spec.Name == "desktop" {
			desktopOutput = out
		}
		res.Shots = append(res.Shots, shotJSON{
			Name: spec.Name, Width: spec.Width, Height: spec.Height,
			PNGBase64: base64.StdEncoding.EncodeToString(png),
		})
	}
	res.PageTitle = titleFromHTML(probe.body)
	if res.PageTitle == "" {
		titleCtx, titleCancel := context.WithTimeout(ctx, s.cfg.titleBudget())
		res.PageTitle = s.dumpTitle(titleCtx, raw, dir)
		titleCancel()
	}
	tel := walk.AuditHTTPResponse(probe.finalURL, probe.headers, probe.body)
	if consoleErrs, consoleIssues := walk.ParseChromiumConsoleErrors(desktopOutput); len(consoleErrs) > 0 {
		tel.ConsoleErrors = consoleErrs
		tel.DOMIssues = append(tel.DOMIssues, consoleIssues...)
	}
	res.Telemetry = &tel
	s.log.Info(module, "walk_telemetry_audited", "audited live page HTTP headers, cookies, and DOM hygiene",
		"url", raw, "final_url", res.FinalURL, "issues", tel.IssueCount(), "console_errors", len(tel.ConsoleErrors))
	s.log.Verdict(module, "walk_done", "page walked at three widths", "url", raw, "final_url", res.FinalURL, "status", res.HTTPStatus, "title", res.PageTitle)
	return res, nil
}

// baseArgs are the Chromium flags every invocation shares. The
// profile directory is per-invocation inside the capture
// workspace, so no state leaks between walks.
func (s *server) baseArgs(dir, profile string) []string {
	return []string{
		"--headless=new",
		"--no-sandbox",
		"--disable-gpu",
		"--disable-dev-shm-usage",
		"--disable-extensions",
		"--no-first-run",
		"--user-data-dir=" + filepath.Join(dir, profile),
	}
}

// capture takes one screenshot at one viewport and returns the PNG
// bytes plus Chromium's combined stdout/stderr output.
func (s *server) capture(ctx context.Context, spec walk.Spec, raw, dir string) ([]byte, []byte, error) {
	t0 := time.Now()
	out := filepath.Join(dir, spec.Name+".png")
	args := s.baseArgs(dir, "profile-"+spec.Name)
	if spec.Name == "desktop" {
		args = append(args, "--enable-logging=stderr")
	}
	if s.cfg.VirtualTimeBudgetMS > 0 {
		args = append(args, fmt.Sprintf("--virtual-time-budget=%d", s.cfg.VirtualTimeBudgetMS))
	}
	args = append(args,
		"--hide-scrollbars",
		"--force-device-scale-factor=1",
		fmt.Sprintf("--window-size=%d,%d", spec.Width, spec.Height),
		"--screenshot="+out,
		raw,
	)
	output, err := s.runChromium(ctx, args)
	if err != nil {
		if ctx.Err() == context.DeadlineExceeded {
			s.log.Refuse(module, "walk_timeout", "walk timed out during capture", "url", raw, "viewport", spec.Name, "capture_budget", s.cfg.captureBudget().String(), "walk_timeout", s.cfg.Timeout.String())
			return nil, output, fail(kindTimeout, fmt.Errorf("capture of %s exceeded its %s capture budget (walk total %s)", spec.Name, s.cfg.captureBudget(), s.cfg.Timeout))
		}
		s.log.Refuse(module, "walk_chromium_failed", "chromium failed to capture a screenshot", "url", raw, "viewport", spec.Name, "error", err.Error(), "output", snippet(output))
		return nil, output, fail(kindChromium, fmt.Errorf("chromium capture of %s: %w", spec.Name, err))
	}
	data, err := os.ReadFile(out)
	if err != nil {
		s.log.Refuse(module, "walk_no_screenshot", "chromium exited without writing a screenshot", "url", raw, "viewport", spec.Name, "error", err.Error(), "output", snippet(output))
		return nil, output, fail(kindChromium, fmt.Errorf("chromium wrote no screenshot for %s", spec.Name))
	}
	if int64(len(data)) > s.cfg.MaxPNGBytes {
		s.log.Refuse(module, "walk_shot_too_large", "screenshot exceeds the size cap", "url", raw, "viewport", spec.Name, "bytes", len(data), "cap", s.cfg.MaxPNGBytes)
		return nil, output, fail(kindTooLarge, fmt.Errorf("screenshot for %s is %d bytes, cap is %d", spec.Name, len(data), s.cfg.MaxPNGBytes))
	}
	if !walk.IsPNG(data) {
		s.log.Refuse(module, "walk_shot_not_png", "chromium output was not a PNG", "url", raw, "viewport", spec.Name, "bytes", len(data))
		return nil, output, fail(kindNotPNG, fmt.Errorf("capture for %s is not a PNG", spec.Name))
	}
	s.log.Info(module, "walk_capture_done", "viewport screenshot captured",
		"url", raw, "viewport", spec.Name, "elapsed_ms", time.Since(t0).Milliseconds(), "bytes", len(data))
	return data, output, nil
}

// dumpTitle asks Chromium for the rendered DOM and extracts the
// title. Soft failure: an empty title is an honest answer, never
// a failed walk.
func (s *server) dumpTitle(ctx context.Context, raw, dir string) string {
	args := s.baseArgs(dir, "profile-dom")
	if s.cfg.VirtualTimeBudgetMS > 0 {
		args = append(args, fmt.Sprintf("--virtual-time-budget=%d", s.cfg.VirtualTimeBudgetMS))
	}
	args = append(args, "--dump-dom", raw)
	cmd := newChromiumCmd(ctx, s.cfg.ChromiumPath, args...)
	stdout := &cappedBuffer{max: dumpDOMCap}
	cmd.Stdout = stdout
	cmd.Stderr = &cappedBuffer{max: 64 << 10}
	err := cmd.Run()
	killProcessGroup(cmd)
	if err != nil {
		s.log.Warn(module, "walk_title_failed", "rendered DOM title unavailable", "url", raw, "error", err.Error())
		return ""
	}
	return titleFromHTML(stdout.Bytes())
}

// runChromium execs the configured Chromium with an argument
// vector only. There is no shell anywhere in this path. After
// the run ends, for any reason, the process group is swept so
// no helper outlives its browser.
func (s *server) runChromium(ctx context.Context, args []string) ([]byte, error) {
	cmd := newChromiumCmd(ctx, s.cfg.ChromiumPath, args...)
	combined := &cappedBuffer{max: 64 << 10}
	cmd.Stdout = combined
	cmd.Stderr = combined
	err := cmd.Run()
	killProcessGroup(cmd)
	return combined.Bytes(), err
}

// newChromiumCmd builds one Chromium invocation with the
// walker's process hygiene: the child leads its own process
// group (Setpgid, so the group ID is the child's PID), and
// when the invocation's context ends,
// Cancel kills the whole group rather than only the direct
// child, because exec.CommandContext's default cancel kills
// just the child and the browser's helper tree survives it.
// Killing the group also closes the output pipes at once,
// since every writer dies together; WaitDelay remains as the
// bound on the post-cancel pipe wait in case anything still
// holds them. Every Chromium exec in this service (captures,
// the dump-dom title read, and the boot --version probe) goes
// through here, so the discipline has no exceptions.
func newChromiumCmd(ctx context.Context, path string, args ...string) *exec.Cmd {
	cmd := exec.CommandContext(ctx, path, args...)
	cmd.SysProcAttr = &syscall.SysProcAttr{Setpgid: true}
	cmd.Cancel = func() error {
		killProcessGroup(cmd)
		return nil
	}
	cmd.WaitDelay = 5 * time.Second
	return cmd
}

// killProcessGroup SIGKILLs the process group led by cmd's
// child: the negative PID addresses every member of the group,
// not just the leader. Best effort by design: the child may
// already be gone (ESRCH), and cleanup must never fail a walk
// that is already ending.
func killProcessGroup(cmd *exec.Cmd) {
	if cmd == nil || cmd.Process == nil {
		return
	}
	_ = syscall.Kill(-cmd.Process.Pid, syscall.SIGKILL)
}

var titlePattern = regexp.MustCompile(`(?is)<title[^>]*>(.*?)</title>`)

// titleFromHTML extracts and cleans a document title: entities
// decoded, whitespace collapsed, length capped.
func titleFromHTML(b []byte) string {
	m := titlePattern.FindSubmatch(b)
	if m == nil {
		return ""
	}
	t := html.UnescapeString(string(m[1]))
	t = strings.Join(strings.Fields(t), " ")
	const maxTitle = 512
	if len(t) > maxTitle {
		t = t[:maxTitle]
	}
	return t
}

// cappedBuffer keeps at most max bytes of a stream and reports
// every write as fully consumed, so a chatty child never blocks
// on a full buffer. Writes are mutex guarded: the capture path
// points Chromium's stdout and stderr at one buffer, and os/exec
// may write to a shared non-file writer from two goroutines.
type cappedBuffer struct {
	mu  sync.Mutex
	buf bytes.Buffer
	max int
}

func (c *cappedBuffer) Write(p []byte) (int, error) {
	c.mu.Lock()
	defer c.mu.Unlock()
	if room := c.max - c.buf.Len(); room > 0 {
		keep := len(p)
		if keep > room {
			keep = room
		}
		c.buf.Write(p[:keep])
	}
	return len(p), nil
}

func (c *cappedBuffer) Bytes() []byte {
	c.mu.Lock()
	defer c.mu.Unlock()
	return c.buf.Bytes()
}

func snippet(b []byte) string {
	s := strings.TrimSpace(string(b))
	const maxSnippet = 400
	if len(s) > maxSnippet {
		s = s[:maxSnippet]
	}
	return s
}

// checkChromium probes the configured binary once at boot so a
// missing browser is a loud startup fact, not a surprise at the
// first walk. The service still serves: walks fail typed. The
// probe shares the exec helper (newChromiumCmd) with captures
// and the title read, so it runs under the same process group
// discipline even though --version spawns no tree of its own.
func (s *server) checkChromium() {
	ctx, cancel := context.WithTimeout(context.Background(), 10*time.Second)
	defer cancel()
	cmd := newChromiumCmd(ctx, s.cfg.ChromiumPath, "--version")
	out, err := cmd.CombinedOutput()
	killProcessGroup(cmd)
	if err != nil {
		s.log.Refuse(module, "chromium_missing", "chromium binary did not answer --version; walks will fail until it exists", "path", s.cfg.ChromiumPath, "error", err.Error())
		return
	}
	s.log.Verdict(module, "chromium_ready", "chromium binary answered", "path", s.cfg.ChromiumPath, "version", strings.TrimSpace(string(out)))
}

func main() {
	log := diag.New(module)
	cfg := loadConfig()
	startReaper(log)
	srv := newServer(cfg, log)
	srv.checkChromium()
	httpServer := &http.Server{
		Addr:              cfg.Addr,
		Handler:           srv.routes(),
		ReadHeaderTimeout: 10 * time.Second,
	}
	log.Verdict(module, "walker_listening", "walker service listening", "addr", cfg.Addr, "chromium", cfg.ChromiumPath, "timeout", cfg.Timeout.String(), "probe_budget", cfg.probeBudget().String(), "capture_budget", cfg.captureBudget().String(), "title_budget", cfg.titleBudget().String(), "max_png_bytes", cfg.MaxPNGBytes, "max_concurrent", cfg.MaxConcurrent, "virtual_time_budget_ms", cfg.VirtualTimeBudgetMS)
	if err := httpServer.ListenAndServe(); err != nil {
		log.Error(module, "walker_stopped", "walker HTTP server stopped with an error", "error", err.Error())
		os.Exit(1)
	}
}
