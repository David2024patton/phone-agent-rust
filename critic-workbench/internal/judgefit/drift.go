package judgefit

import (
	"context"
	"fmt"
	"os"
	"path/filepath"
	"strings"
	"time"
)

// DriftCheck re-runs judge_fit.py with --check-manifest
// against the record's stored manifest: the script
// re-probes the judge and compares judge name, served
// context, model max context, GPU pool composition, and
// free VRAM against what was shelved. Exit 0 is clean;
// exit 3 is drift, with one "DRIFT: <field> was <old>, now
// <new>" line per difference on stdout. The verdict (state,
// lines, and the check's stamp) is stored back on the
// record, so the shelf always shows how fresh each fit is.
// Lane D calls this before dispatching a pack-fed run.
func (s *Shelf) DriftCheck(ctx context.Context, id string) (FitRecord, error) {
	store, err := s.store()
	if err != nil {
		return FitRecord{}, err
	}
	script, err := s.script()
	if err != nil {
		return FitRecord{}, err
	}
	rec, err := s.Get(ctx, id)
	if err != nil {
		return FitRecord{}, err
	}

	tmp, err := os.MkdirTemp("", "judgefit-drift-*")
	if err != nil {
		return FitRecord{}, fmt.Errorf("judgefit: preparing the drift check: %w", err)
	}
	defer os.RemoveAll(tmp)
	storedPath := filepath.Join(tmp, "stored-manifest.json")
	if err := os.WriteFile(storedPath, []byte(rec.CurrentJSON), 0o600); err != nil {
		return FitRecord{}, fmt.Errorf("judgefit: writing the stored manifest for the drift check: %w", err)
	}

	args := append(rec.spec().scriptArgs(""), "--check-manifest", storedPath)
	res, err := s.run(ctx, script, args)
	if err != nil {
		return s.driftFailed(rec.ID, err)
	}

	switch res.ExitCode {
	case 0:
		rec.DriftState = DriftClean
		rec.DriftLines = nil
	case 3:
		rec.DriftState = DriftDetected
		rec.DriftLines = parseDriftLines(res.Stdout)
	default:
		return s.driftFailed(rec.ID, fmt.Errorf("judgefit: %s exited %d during the drift check: %s", ScriptName, res.ExitCode, scriptRefusal(res)))
	}
	rec.DriftCheckedAt = time.Now().UTC()
	if err := store.Save(ctx, rec); err != nil {
		return s.driftFailed(rec.ID, err)
	}

	if rec.DriftState == DriftClean {
		s.log.Info("judgefit", "drift_clean", "drift check clean: the judge still matches its shelved manifest",
			"judge", rec.ID)
		s.emit(rec.ID, "drift_clean")
	} else {
		s.log.Warn("judgefit", "drift_detected", "drift check found differences from the shelved manifest",
			"judge", rec.ID, "drift_lines", len(rec.DriftLines))
		s.emit(rec.ID, "drift_detected")
	}
	return rec, nil
}

// driftFailed is the drift check's one failure path: a
// diag error line, the failed outcome on the metric seam,
// and the error returned untouched. The stored drift state
// is left as it was; a failed check is not a verdict.
func (s *Shelf) driftFailed(judge string, err error) (FitRecord, error) {
	s.log.Error("judgefit", "drift_failed", "drift check failed", "judge", judge, "error", err.Error())
	s.emit(judge, "failed")
	return FitRecord{}, err
}

// parseDriftLines pulls the script's DRIFT lines out of a
// drift run's stdout, in order, trimmed of the prefix's
// trailing space only.
func parseDriftLines(stdout string) []string {
	var lines []string
	for _, line := range strings.Split(stdout, "\n") {
		line = strings.TrimSpace(line)
		if strings.HasPrefix(line, "DRIFT:") {
			lines = append(lines, line)
		}
	}
	return lines
}
