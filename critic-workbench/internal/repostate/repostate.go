// Package repostate owns the per-repo state behind
// incremental checking (Wave 2 Lane K, 2026-12-09) and the
// living project brief that rides in the same record
// (Lane L).
//
// One state record per repo, keyed by the canonical repo
// identity the pack dispatch computes (owner/repo,
// lowercased), holds:
//
//   - the baseline commit and a file inventory (paths plus
//     the git blob ids the checkout's own tree carries, the
//     cheap fingerprint the pack truth already computes),
//     captured at the first full run;
//   - the watermark commit: the head of the last run that
//     CLOSED on this repo. Later whole-repo runs pack in
//     DIFF mode past the watermark instead of the default
//     full mode. The watermark advances only at a closed
//     run, in the runexec landing path beside Lane H's
//     dataset trigger; a failed or refused run never
//     advances it;
//   - the living project brief (brief.go): seeded at the
//     first run from the checkout's standing documents,
//     appended with a dated entry at every close, folded
//     to a config-sized budget, and placed ahead of the
//     pack sections in the panel material so critics read
//     it first;
//   - run linkage: the ids of the runs that advanced the
//     record.
//
// The dispatch side (internal/packdispatch) talks to this
// module through the Service's Lookup and Capture methods;
// Capture records a per-run pending capture at prepare time
// and OnRunClosed consumes it at landing. The whole
// behavior rides the house switch pattern (switch.go): a
// stored ccw_setting record over the config key, default ON
// per the owner's standing pack posture; opting out returns
// dispatch to the pre-lane behavior exactly and the run
// record says it ran full by opt-out.
package repostate

import (
	"errors"
	"strings"
	"time"
)

// Module is the diag module name for this package's lines.
const Module = "repostate"

// FormatVersion is the current version of the state and
// pending record formats. Records carry it so future
// versions can read old data.
const FormatVersion = 1

// ErrStoreUnconfigured marks a read or write against a
// state store with no record store attached (no database
// configured at boot). Callers name it plainly instead of
// guessing at a repo's history.
var ErrStoreUnconfigured = errors.New("repostate: the repo state store is not configured on this server")

// FileFact is one inventoried file: its path in the repo
// and the git blob id the checkout's tree carries for it
// (the cheap fingerprint the pack truth already computes;
// empty when the tree named no blob).
type FileFact struct {
	Path string `json:"Path"`
	Blob string `json:"Blob,omitempty"`
}

// State is one repo's state record as stored, in the
// persistence seam's DTO discipline (internal/persist):
// explicit PascalCase tags, and a SurrealID shadow field
// that soaks up the record id the database injects on read
// while the tagged ID field always wins. PreviousBrief
// keeps the brief the current one replaced, the way the
// judge shelf keeps the prior manifest.
type State struct {
	SurrealID string `json:"id,omitempty"`
	// ID is the record id: the repo key with its slash
	// folded to a double dash (owner--repo).
	ID string `json:"ID"`
	// RepoKey is the canonical repo identity (owner/repo).
	RepoKey string `json:"RepoKey"`

	// BaselineCommit is the source commit of the first
	// full run (and of any later fallback full run, which
	// re-bases). Empty until the first run closes.
	BaselineCommit string `json:"BaselineCommit,omitempty"`
	// Inventory is the file inventory captured with the
	// baseline: every tracked path at the baseline commit
	// and its blob id.
	Inventory []FileFact `json:"Inventory,omitempty"`
	// InventoryAt is when the inventory was captured.
	InventoryAt time.Time `json:"InventoryAt,omitempty"`
	// WatermarkCommit is the head of the last run that
	// closed on this repo: the base the next incremental
	// run diffs from. Empty until the first run closes.
	WatermarkCommit string `json:"WatermarkCommit,omitempty"`

	// Brief is the living project brief text (markdown).
	Brief string `json:"Brief"`
	// BriefVersion counts the brief's revisions: 1 at the
	// seed, plus one per close entry appended.
	BriefVersion int `json:"BriefVersion"`
	// PreviousBrief is the brief the current one replaced
	// at the last close, kept for history.
	PreviousBrief string `json:"PreviousBrief,omitempty"`
	// PreviousBriefVersion is PreviousBrief's version.
	PreviousBriefVersion int `json:"PreviousBriefVersion,omitempty"`

	// RunIDs is the run linkage: the ids of the runs that
	// advanced this record, newest last, capped by config's
	// RepoBriefLinkCap. RunsAdvanced keeps the true total.
	RunIDs       []string  `json:"RunIDs,omitempty"`
	RunsAdvanced int       `json:"RunsAdvanced"`
	CreatedAt    time.Time `json:"CreatedAt"`
	UpdatedAt    time.Time `json:"UpdatedAt"`

	FormatVersion int `json:"FormatVersion"`
}

// Pending is one run's prepare-time capture, consumed by
// that run's close. It records what the dispatch decided
// and the facts the close needs (the run's head, the
// watermark it diffed from, and the inventory on a first or
// fallback capture) so the close path never re-derives
// them. A pending whose run never closes is superseded by
// the repo's next capture and never advances anything.
type Pending struct {
	SurrealID string `json:"id,omitempty"`
	// ID is the record id: the run id.
	ID string `json:"ID"`
	// RepoKey is the canonical repo identity.
	RepoKey string `json:"RepoKey"`
	// RunID is the run this capture belongs to.
	RunID string `json:"RunID"`
	// HeadCommit is the checkout head the run judged.
	HeadCommit string `json:"HeadCommit"`
	// Decision is the dispatch's incremental decision, in
	// the packdispatch kind words (first, incremental,
	// empty_diff, fallback_full).
	Decision string `json:"Decision"`
	// BaseCommit is the watermark the run diffed from, on
	// the diffing decisions.
	BaseCommit string `json:"BaseCommit,omitempty"`
	// Inventory rides first and fallback captures: the
	// inventory the close writes as the new baseline.
	Inventory []FileFact `json:"Inventory,omitempty"`
	// BriefVersionUsed is the brief version the run's
	// panel read first.
	BriefVersionUsed int       `json:"BriefVersionUsed"`
	CreatedAt        time.Time `json:"CreatedAt"`

	FormatVersion int `json:"FormatVersion"`
}

// StateID folds a canonical repo key into its record id.
func StateID(repoKey string) string {
	return strings.ReplaceAll(repoKey, "/", "--")
}

// CanonicalKey normalizes an operator- or caller-supplied
// repo identity to the canonical key (trimmed, lowercased).
// The second result is false when the value is not shaped
// like owner/repo.
func CanonicalKey(raw string) (string, bool) {
	key := strings.ToLower(strings.TrimSpace(raw))
	owner, repo, found := strings.Cut(key, "/")
	if !found || owner == "" || repo == "" || strings.Contains(repo, "/") ||
		strings.ContainsAny(key, " \t\r\n") {
		return "", false
	}
	return key, true
}
