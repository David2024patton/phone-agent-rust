// Package calib is the calibration gate of the pack-fed
// program (Lane C, 2026-12-09): it proves that the token
// counting the audit pack pipeline relies on agrees with
// the judge that will read the packs, and it refuses run
// dispatch inputs whose counting was never proven.
//
// The canonical toolkit's step 11 is the contract: before
// slices go to a judge, verify_pack.py --calibrate submits
// a 50,000 character sample from a pack to the judge's
// server and compares the server's prompt token count with
// the local count. Within 2 percent the judge is
// CALIBRATED and its counting is upgraded to MEASURED.
// Outside it the run is MISCALIBRATED and the script prints
// a correction factor to multiply local counts by. When no
// server answers the run is SKIPPED and changes nothing.
//
// This module runs that check as a server operation: given
// a judge (its shelf identity and server coordinates from
// internal/judgefit) and a pack bundle (from
// internal/packbuild), it runs the canonical script through
// a function variable exec seam, parses the verdict
// strictly, and records it durably through the persistence
// seam, one current record per judge, keeping the prior
// verdict the way the judge shelf keeps a prior fit. On
// top of the records it exposes the run-start gate Lane D
// calls before dispatch: the gate returns the effective
// counting label and the correction factor to apply, and
// refuses when the pack is unverified, when the judge was
// never calibrated, or when the latest calibration was
// skipped.
//
// Calibration is a property of the judge, not of the
// bundle: it compares the judge server's tokenizer against
// local counting, so the verdict keys on the judge identity
// and the bundle that supplied the sample rides on the
// record as provenance. The module README defends the
// keying in full.
//
// Like its sibling lanes the module never refuses boot: an
// unconfigured toolkit (no scripts directory, or
// verify_pack.py missing there) or an unattached store
// means the doors answer 503 with a named code.
package calib

import (
	"errors"
	"fmt"
	"os"
	"path/filepath"
	"regexp"
	"strconv"
	"strings"
	"time"
)

// ScriptName is the canonical toolkit script this module
// runs. It lives in the caller's scripts directory
// (CRITIC_AUDIT_PACK_SCRIPTS_DIR), shared with the judge
// shelf (Lane A) and the pack builder (Lane B); this module
// never ships or edits a copy.
const ScriptName = "verify_pack.py"

// The three verdicts verify_pack.py --calibrate prints,
// stored verbatim on the record.
const (
	VerdictCalibrated    = "CALIBRATED"
	VerdictMiscalibrated = "MISCALIBRATED"
	VerdictSkipped       = "SKIPPED"
)

// CountingMeasured is the counting label a CALIBRATED
// verdict upgrades a judge to, in the toolkit's own words.
const CountingMeasured = "MEASURED"

// verifyPass is the verdict verify_pack.py stamps on a
// pack that passed verification, the value the packbuild
// manifest carries for both its slice and mode pack
// verdicts. The gate accepts nothing else.
const verifyPass = "PASS"

var (
	// ErrUnconfigured: the toolkit is not configured on
	// this server: no scripts directory is named, or
	// verify_pack.py is not in it.
	ErrUnconfigured = errors.New("calib: the audit pack toolkit is not configured on this server (CRITIC_AUDIT_PACK_SCRIPTS_DIR is unset or verify_pack.py is missing)")
	// ErrStoreUnconfigured: no calibration store is
	// attached, so verdicts can be neither kept nor read.
	ErrStoreUnconfigured = errors.New("calib: calibration storage is not attached on this server")
	// ErrCalibrateFailed: verify_pack.py --calibrate ran
	// and failed, or its output broke the printed contract
	// (no verdict line, counts missing where the contract
	// prints them, a correction factor that does not
	// parse). The wrapped message carries the detail. A
	// failed calibration stores nothing and never degrades
	// to a silent factor of 1.0.
	ErrCalibrateFailed = errors.New("calib: the calibration run failed")
	// ErrNotFound: no calibration record carries the asked
	// judge identity.
	ErrNotFound = errors.New("calib: no calibration verdict is recorded for that judge")
	// ErrNoPack: the bundle carries no pack file to sample
	// (no slices and no mode pack), so there is nothing to
	// calibrate against.
	ErrNoPack = errors.New("calib: the bundle carries no pack file to sample")
	// ErrUnverifiedPack: the gate refuses a bundle whose
	// verify record is not PASS on both verdicts.
	ErrUnverifiedPack = errors.New("calib: the pack bundle is not verified")
	// ErrNotCalibrated: the gate refuses a judge with no
	// calibration record at all.
	ErrNotCalibrated = errors.New("calib: the judge has no calibration verdict")
	// ErrCalibrationSkipped: the gate refuses a judge whose
	// latest calibration was SKIPPED; the wrapped message
	// carries the stored reason. SKIPPED changes nothing,
	// so the gate has nothing to certify.
	ErrCalibrationSkipped = errors.New("calib: the latest calibration for the judge was skipped")
)

// Settings carries the gate's runtime knobs, resolved by
// the caller from internal/config so this package stays
// free of the config module (the judge shelf's shape).
type Settings struct {
	// ScriptsDir is the directory holding the canonical
	// toolkit scripts. Empty means unconfigured.
	ScriptsDir string
	// Timeout bounds one verify_pack.py --calibrate run.
	// Zero takes the default below.
	Timeout time.Duration
	// Python is the interpreter that runs the script.
	// Empty takes "python3".
	Python string
}

// DefaultTimeout bounds one calibration run when the
// caller names none. Config's
// CRITIC_AUDIT_PACK_CALIB_TIMEOUT_SEC is the
// operator-facing knob; this is only the floor for direct
// construction.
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

// ScriptPath resolves verify_pack.py inside the configured
// directory. The second result is false when the gate is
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

// Configured reports whether calibrations can run at all:
// the script is present in the configured directory.
// Storage is a separate question (see Store.Configured).
func (s Settings) Configured() bool {
	_, ok := s.ScriptPath()
	return ok
}

// parsedVerdict is one calibration run's outcome as parsed
// from the script's stdout, before it becomes a record.
type parsedVerdict struct {
	verdict           string
	factor            float64
	skipReason        string
	localTokens       int64
	serverTokens      int64
	differencePercent float64
}

var (
	localCountRe  = regexp.MustCompile(`^Local count: (\d+) tokens`)
	serverCountRe = regexp.MustCompile(`^Server count: (\d+) tokens`)
	differenceRe  = regexp.MustCompile(`^Difference: (\d+(?:\.\d+)?) percent`)
	// factorRe is the strict correction factor shape on
	// the MISCALIBRATED verdict line. Anything else on
	// that line is a contract breach, never a guess.
	factorRe = regexp.MustCompile(`correction factor (\d+(?:\.\d+)?):`)
)

// parseCalibrationOutput reads verify_pack.py --calibrate's
// stdout strictly. The verdict comes from the CALIBRATION
// line alone; the counts the script prints ahead of it are
// required for CALIBRATED and MISCALIBRATED (the contract
// prints them in both shapes), and the MISCALIBRATED factor
// must parse as a positive number. Any breach is
// ErrCalibrateFailed with the reason, so a changed script
// output fails loud instead of degrading the gate.
func parseCalibrationOutput(stdout string) (parsedVerdict, error) {
	var out parsedVerdict
	var verdictLine string
	for _, line := range strings.Split(stdout, "\n") {
		trimmed := strings.TrimSpace(line)
		switch {
		case localCountRe.MatchString(trimmed):
			m := localCountRe.FindStringSubmatch(trimmed)
			out.localTokens, _ = strconv.ParseInt(m[1], 10, 64)
		case serverCountRe.MatchString(trimmed):
			m := serverCountRe.FindStringSubmatch(trimmed)
			out.serverTokens, _ = strconv.ParseInt(m[1], 10, 64)
		case differenceRe.MatchString(trimmed):
			m := differenceRe.FindStringSubmatch(trimmed)
			out.differencePercent, _ = strconv.ParseFloat(m[1], 64)
		case strings.HasPrefix(trimmed, "CALIBRATION: "):
			verdictLine = trimmed
		}
	}
	if verdictLine == "" {
		return parsedVerdict{}, fmt.Errorf("%w: the script printed no CALIBRATION verdict line", ErrCalibrateFailed)
	}
	switch {
	case strings.HasPrefix(verdictLine, "CALIBRATION: CALIBRATED"):
		if out.localTokens <= 0 || out.serverTokens <= 0 {
			return parsedVerdict{}, fmt.Errorf("%w: a CALIBRATED verdict without the printed local and server counts", ErrCalibrateFailed)
		}
		out.verdict = VerdictCalibrated
		out.factor = 1
	case strings.HasPrefix(verdictLine, "CALIBRATION: MISCALIBRATED"):
		if out.localTokens <= 0 || out.serverTokens <= 0 {
			return parsedVerdict{}, fmt.Errorf("%w: a MISCALIBRATED verdict without the printed local and server counts", ErrCalibrateFailed)
		}
		m := factorRe.FindStringSubmatch(verdictLine)
		if m == nil {
			return parsedVerdict{}, fmt.Errorf("%w: the MISCALIBRATED verdict carries no parseable correction factor in %q", ErrCalibrateFailed, verdictLine)
		}
		factor, err := strconv.ParseFloat(m[1], 64)
		if err != nil || factor <= 0 {
			return parsedVerdict{}, fmt.Errorf("%w: the correction factor %q does not parse as a positive number", ErrCalibrateFailed, m[1])
		}
		out.verdict = VerdictMiscalibrated
		out.factor = factor
	case strings.HasPrefix(verdictLine, "CALIBRATION: SKIPPED"):
		open := strings.Index(verdictLine, "(")
		closing := strings.LastIndex(verdictLine, ")")
		if open < 0 || closing <= open {
			return parsedVerdict{}, fmt.Errorf("%w: the SKIPPED verdict carries no reason in %q", ErrCalibrateFailed, verdictLine)
		}
		out.verdict = VerdictSkipped
		out.skipReason = verdictLine[open+1 : closing]
	default:
		return parsedVerdict{}, fmt.Errorf("%w: an unrecognized CALIBRATION verdict line %q", ErrCalibrateFailed, verdictLine)
	}
	return out, nil
}
