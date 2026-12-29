// Package judgefit is the judge shelf (Lane A, pack-fed
// program, 2026-12-09): it runs the canonical repomix
// audit-pack toolkit's judge_fit.py for a judge, parses the
// fit manifest the script writes, and stores one current
// manifest per judge identity (endpoint plus model) with
// the prior manifest kept beside it for drift comparison.
//
// The toolkit scripts are canonical and live OUTSIDE this
// repo (the repomix-audit-pack skill); this package never
// carries a copy. Config names the directory that holds
// them (CRITIC_AUDIT_PACK_SCRIPTS_DIR). When the directory
// or judge_fit.py is absent the shelf reports itself
// unconfigured through its doors and nothing else in the
// app changes: no boot failure, no effect on any existing
// path.
//
// The manifest's numbers are kept SEPARATE and verbatim,
// exactly as the script stamps them: the model's trained
// maximum context, the context the server actually serves,
// the effective context (the smallest of served, KV cache
// fit, and trained max), and the slice budget the pack
// lanes cut to. The provenance label the script stamps
// (MEASURED, LOOKED_UP, or ESTIMATED) and the name of the
// constraint that binds ride along, and the raw manifest
// JSON is stored whole for provenance.
package judgefit

import (
	"errors"
	"fmt"
	"net/url"
	"os"
	"path/filepath"
	"strconv"
	"strings"
	"time"
)

// Judge kinds, matching judge_fit.py's own vocabulary: a
// local server probed on David's cards, or an API model.
const (
	KindLocal = "local"
	KindAPI   = "api"
)

// Drift states stored on a shelf record. A fresh fit resets
// the state to unchecked: the old verdict described the old
// manifest.
const (
	DriftUnchecked = "unchecked"
	DriftClean     = "clean"
	DriftDetected  = "drift"
)

// ScriptName is the toolkit entry point this lane runs.
// The sibling scripts (verify_pack.py, slice_pack.py) and
// model_book.json live in the same configured directory and
// belong to the later pack lanes.
const ScriptName = "judge_fit.py"

// Sentinel errors. The doors map them onto the wire
// contract; Lane D's dispatch reads them the same way.
var (
	// ErrUnconfigured: the scripts directory is unset, or
	// judge_fit.py is not in it.
	ErrUnconfigured = errors.New("judgefit: the audit pack scripts are not configured on this server")
	// ErrStoreUnconfigured: no record store is attached, so
	// a fit could not be kept even if it ran.
	ErrStoreUnconfigured = errors.New("judgefit: judge fit storage is not configured on this server")
	// ErrNotFound: no shelf record carries the asked id.
	ErrNotFound = errors.New("judgefit: no judge fit on the shelf with that id")
	// ErrBadSpec: the judge spec itself is invalid; the
	// wrapped message says which field and why.
	ErrBadSpec = errors.New("judgefit: invalid judge spec")
)

// Settings carries the shelf's runtime knobs, resolved by
// the caller from internal/config so this package stays
// free of the config module (the metrics package's shape).
type Settings struct {
	// ScriptsDir is the directory holding the canonical
	// toolkit scripts. Empty means unconfigured.
	ScriptsDir string
	// Timeout bounds one judge_fit.py run. Zero takes the
	// default below.
	Timeout time.Duration
	// Python is the interpreter that runs the script.
	// Empty takes "python3".
	Python string
}

// DefaultTimeout bounds one judge_fit.py run when the
// caller names none. Config's CRITIC_AUDIT_PACK_FIT_TIMEOUT_SEC
// is the operator-facing knob; this is only the floor for
// direct construction.
const DefaultTimeout = 180 * time.Second

func (s Settings) timeout() time.Duration {
	if s.Timeout > 0 {
		return s.Timeout
	}
	return DefaultTimeout
}

func (s Settings) python() string {
	if strings.TrimSpace(s.Python) != "" {
		return s.Python
	}
	return "python3"
}

// ScriptPath resolves judge_fit.py inside the configured
// directory. The second result is false when the shelf is
// unconfigured: no directory named, or the script is not
// there.
func (s Settings) ScriptPath() (string, bool) {
	if strings.TrimSpace(s.ScriptsDir) == "" {
		return "", false
	}
	p := filepath.Join(s.ScriptsDir, ScriptName)
	if info, err := os.Stat(p); err != nil || info.IsDir() {
		return "", false
	}
	return p, true
}

// Configured reports whether fits can run at all: the
// script is present in the configured directory. Storage
// is a separate question (see Store.Configured).
func (s Settings) Configured() bool {
	_, ok := s.ScriptPath()
	return ok
}

// Spec is one judge to fit: where it serves, which model,
// and the budget inputs the script needs. It mirrors the
// judge_fit.py flags the shelf passes.
type Spec struct {
	Kind string
	// BaseURL is the judge server's base URL (a local
	// llama.cpp or Ollama server, or an API endpoint).
	BaseURL string
	// Model names the model on that server. Optional for a
	// local judge (the script reports the served model);
	// required for an API judge.
	Model string
	// InstructionsTokens is the measured size of the audit
	// instructions the slices will carry. Zero lets the
	// script use its own default. The count is a number the
	// caller measured itself: the spec deliberately has no
	// file-path form, so no caller can aim the script at an
	// arbitrary server file and read its size back out of
	// the stored fit.
	InstructionsTokens int
	// OutputReserveTokens reserves room for the judge's
	// answer. Zero lets the script use its own default (at
	// least 15 percent of the window or the judge's max
	// output, whichever is known).
	OutputReserveTokens int
	// SpeedProbe opts in to the script's one short fixed
	// generation request that measures the judge's speed.
	SpeedProbe bool
}

// Validate refuses a spec the script could only fail on,
// naming the field. It wraps ErrBadSpec.
func (sp Spec) Validate() error {
	switch sp.Kind {
	case KindLocal, KindAPI:
	default:
		return fmt.Errorf("%w: kind = %q, must be %q or %q", ErrBadSpec, sp.Kind, KindLocal, KindAPI)
	}
	if strings.TrimSpace(sp.BaseURL) == "" {
		return fmt.Errorf("%w: base_url is required", ErrBadSpec)
	}
	u, err := url.Parse(strings.TrimSpace(sp.BaseURL))
	if err != nil || u.Host == "" || (u.Scheme != "http" && u.Scheme != "https") {
		return fmt.Errorf("%w: base_url = %q, must be an http or https URL naming a host", ErrBadSpec, sp.BaseURL)
	}
	if sp.Kind == KindAPI && strings.TrimSpace(sp.Model) == "" {
		return fmt.Errorf("%w: model is required for an api judge", ErrBadSpec)
	}
	if sp.InstructionsTokens < 0 {
		return fmt.Errorf("%w: instructions_tokens = %d, must not be negative", ErrBadSpec, sp.InstructionsTokens)
	}
	if sp.OutputReserveTokens < 0 {
		return fmt.Errorf("%w: output_reserve_tokens = %d, must not be negative", ErrBadSpec, sp.OutputReserveTokens)
	}
	return nil
}

// scriptArgs renders the spec as judge_fit.py flags.
// jsonOut, when non-empty, is where the script writes the
// manifest; drift checks pass empty and add
// --check-manifest themselves.
func (sp Spec) scriptArgs(jsonOut string) []string {
	args := []string{}
	if sp.Kind == KindAPI {
		args = append(args, "--api")
	}
	args = append(args, "--base-url", strings.TrimSpace(sp.BaseURL))
	if strings.TrimSpace(sp.Model) != "" {
		args = append(args, "--model", strings.TrimSpace(sp.Model))
	}
	if sp.InstructionsTokens > 0 {
		args = append(args, "--instructions-tokens", strconv.Itoa(sp.InstructionsTokens))
	}
	if sp.OutputReserveTokens > 0 {
		args = append(args, "--output-reserve", strconv.Itoa(sp.OutputReserveTokens))
	}
	if sp.SpeedProbe {
		args = append(args, "--speed-probe")
	}
	if jsonOut != "" {
		args = append(args, "--json-out", jsonOut)
	}
	return args
}

// Identity is the shelf key for one judge: its kind, the
// endpoint it serves on, and its model, slugged into a
// record id. One current manifest lives under each
// identity; a refresh under the same identity replaces the
// current manifest and keeps the replaced one as the prior.
//
// The endpoint is the whole base URL, not just its host:
// two judges behind one gateway host on different paths (a
// token plan path and a pay-as-you-go path) are different
// judges, so a non-root path joins the key with its
// scheme. A bare host URL keeps the key it has always had
// (kind, host, model). Keys for path-carrying URLs changed
// with this rule: a record shelved under an old host-only
// key keeps that id and stays readable under it, and its
// next refresh writes the new key.
func Identity(kind, baseURL, model string) string {
	host := strings.TrimSpace(baseURL)
	if u, err := url.Parse(host); err == nil && u.Host != "" {
		host = u.Host
		if p := strings.Trim(u.Path, "/"); p != "" {
			host = u.Scheme + "://" + u.Host + "/" + p
		}
	}
	m := slug(model)
	if m == "" {
		m = "default"
	}
	return slug(kind) + "--" + slug(host) + "--" + m
}

// slug flattens a value into a record-id segment: lowercase
// letters and digits kept, every other run folded to one
// dash, capped so ids stay readable.
func slug(s string) string {
	s = strings.ToLower(strings.TrimSpace(s))
	var b strings.Builder
	dash := false
	for _, r := range s {
		switch {
		case (r >= 'a' && r <= 'z') || (r >= '0' && r <= '9'):
			b.WriteRune(r)
			dash = false
		case b.Len() > 0 && !dash:
			b.WriteByte('-')
			dash = true
		}
	}
	out := strings.Trim(b.String(), "-")
	if len(out) > 64 {
		out = strings.Trim(out[:64], "-")
	}
	return out
}
