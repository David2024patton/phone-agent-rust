// Package gapaudit carries the pure policy of the
// reverse-audit loop (TODO T-H.26 pattern 9): after a
// full panel, extra passes get the material plus the
// cumulative finding list and hunt only for gaps. The
// loop is bounded two ways: it stops after two
// consecutive rounds that add nothing new (convergence),
// and it never runs past a hard round cap that shrinks
// as the material grows. Hitting the cap is reported as
// a cap, never as convergence.
package gapaudit

import (
	"strings"

	"criticworkbench/internal/panel"
)

// FormatVersion versions the loop record carried on run
// records.
const FormatVersion = 1

// EmptyRoundsToConverge is the loop's stop rule: this
// many consecutive rounds adding nothing new end the
// hunt as converged.
const EmptyRoundsToConverge = 2

// Stop reasons, recorded on the run so a reader can tell
// a converged hunt from a capped or broken one.
const (
	StopConverged = "converged"
	StopRoundCap  = "round_cap"
	StopError     = "round_error"
)

// RoundCap computes the hard round cap for one run: the
// configured maximum, minus one round per full
// shrinkBytes of material, floored at 1 so a huge run
// still gets a single gap pass. A non-positive
// shrinkBytes disables the shrink; a non-positive
// maxRounds reads as 1.
func RoundCap(materialBytes, maxRounds, shrinkBytes int) int {
	if maxRounds < 1 {
		maxRounds = 1
	}
	cap := maxRounds
	if shrinkBytes > 0 && materialBytes > 0 {
		cap -= materialBytes / shrinkBytes
	}
	if cap < 1 {
		cap = 1
	}
	return cap
}

// Key is the dedupe key for one finding: its evidence
// quote, normalized the way the evidence gate normalizes
// (case folded, whitespace collapsed). The same quote is
// the same defect whatever label a later pass hangs on
// it, so a gap finding is new only when its quote is.
func Key(evidence string) string {
	return strings.Join(strings.Fields(strings.ToLower(evidence)), " ")
}

// FilterNew returns the candidates whose evidence key is
// not in known, adding each accepted key to known as it
// goes, so duplicates inside one round also collapse.
// Candidates with no evidence quote are never new: an
// unquotable gap claim cannot be told apart from a
// repeat, and the evidence gate would drop it anyway.
func FilterNew(known map[string]bool, candidates []panel.Finding) []panel.Finding {
	out := make([]panel.Finding, 0, len(candidates))
	for _, f := range candidates {
		k := Key(f.Evidence)
		if k == "" || known[k] {
			continue
		}
		known[k] = true
		out = append(out, f)
	}
	return out
}
