// Package depth carries the run depth tiers (TODO T-H.26
// pattern 8): how deep a run judges, and what each depth
// is allowed to conclude. The tiers are the honest shape
// of the workbench's run types: a cheap pass must not
// speak with the authority of a full review.
//
//   - Quick: findings only. No verdict word, no
//     verification stage, explicitly unverified.
//   - Standard: verified findings, but the best verdict
//     is capped below approve. No baseline stamp, no
//     survey cache write.
//   - Full: everything. The only tier that can approve,
//     stamp a baseline, or write the survey cache.
//
// An empty depth parses as Full: every run created
// before tiers existed was a full review, and the record
// keeps saying so.
package depth

import "strings"

// Tier is one run depth.
type Tier string

const (
	Quick    Tier = "quick"
	Standard Tier = "standard"
	Full     Tier = "full"
)

// FormatVersion versions the tier policy carried on run
// records, so a future tier change can tell old stamps
// from new ones.
const FormatVersion = 1

// Parse reads a stored or requested depth. ok is false
// for a value that is no tier at all, so creation can
// refuse it in plain words instead of guessing.
func Parse(s string) (Tier, bool) {
	switch Tier(strings.ToLower(strings.TrimSpace(s))) {
	case "":
		return Full, true
	case Quick:
		return Quick, true
	case Standard:
		return Standard, true
	case Full:
		return Full, true
	}
	return "", false
}

// Of parses a depth that is already trusted (a stored
// record), defaulting unknown values to Full, the
// pre-tier behavior.
func Of(s string) Tier {
	if t, ok := Parse(s); ok {
		return t
	}
	return Full
}

// IssuesVerdict reports whether the tier may speak a
// verdict word at all. Quick may not.
func (t Tier) IssuesVerdict() bool { return t != Quick }

// Verified reports whether the tier's findings go
// through the verification stage. Quick findings are
// explicitly unverified.
func (t Tier) Verified() bool { return t != Quick }

// CanApprove reports whether the tier's best verdict may
// be the approve word. Only Full approves.
func (t Tier) CanApprove() bool { return t == Full }

// CanStampBaseline reports whether the tier may stamp a
// clean baseline for a repo. Only Full.
func (t Tier) CanStampBaseline() bool { return t == Full }

// CanWriteSurveyCache reports whether a survey built for
// the tier may be written into the shared survey cache.
// Only Full: a shallower pass must not become the cached
// truth a later full run reads.
func (t Tier) CanWriteSurveyCache() bool { return t == Full }
