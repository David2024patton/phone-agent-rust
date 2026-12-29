package store

// completeness.go holds the ONE completeness predicate for a
// run's panel (Critic 1 fix, 2026-12-04). Before this file,
// every surface that needed to know whether a panel had
// actually finished invented its own check, and most never
// checked at all: a panel that lost critics mid-run landed
// done, and the export, the PR queue, the results filing, and
// the clean-baseline stamp all computed a verdict word from
// the surviving findings as if the panel had completed. A
// partial panel must be unable to produce a verdict word
// anywhere, so the definition lives here, on the record
// itself, and every consumer routes through it:
//
//   - export.Meta carries the predicate's answer (through
//     the workbench's one shared Meta builder and the MCP
//     package's builder), and export.VerdictFor returns a
//     no-verdict result for an incomplete panel.
//   - The results email, the PR review post, the PR queue,
//     and the baseline stamp ask PanelComplete before they
//     print, post, or stamp a verdict.
//
// The predicate reads only the run record: the per-critic
// stage states the panel wrote as it worked, the
// coverage_gap drop count the dispatch records when coverage
// receipts show material a seated critic never judged, and
// the finding_store_failed drop count the dispatch records
// when a finished critic's findings could not be stored even
// in the final pass (gate fix round, 2026-12-04: a verdict
// minted from the surviving findings while some are missing
// is the same lie as a verdict from a partial panel, so the
// two counts carry the same standing here). A run
// with no critic states at all (a record written before
// states existed, or a run the panel never reached) is NOT
// complete: the absence of evidence is read as the absence
// of a finished panel, never as a pass.

import "fmt"

// PanelSize is the historical number of critics in a full
// panel, and the size a record with no PanelSize stamp
// reads as (see Run.PanelSeats). Since Wave 2 Lane H
// (2026-12-09) a full panel seats the operator's configured
// size, five or more, stamped on the run at creation; the
// completeness predicate counts seated critics against the
// run's own size through PanelSeats, never against today's
// config.
const PanelSize = 5

// PanelComplete reports whether the run's panel actually
// completed: every seated critic reported done, and no
// coverage gap was recorded against the run. For a panel run
// the seated set is the run's full panel (Run.PanelSeats); a restricted
// run that seated fewer critics is by definition not a
// complete panel, whatever its critics did. For a
// single-critic run the seated set is the one critic.
func (r Run) PanelComplete() bool {
	return len(r.PanelGaps()) == 0
}

// PanelGaps names, in plain words, everything the run's
// panel is missing: the critics that never reported, the
// critics that did not finish, and any recorded coverage
// gaps. An empty result is a complete panel (see
// PanelComplete). The sentences are written for report
// surfaces and diag lines, so they say what is missing
// without raw error text.
func (r Run) PanelGaps() []string {
	var gaps []string
	if r.IsSingle() {
		switch {
		case len(r.Critics) == 0:
			gaps = append(gaps, "the single critic never reported")
		case len(r.Critics) != 1:
			gaps = append(gaps, fmt.Sprintf("%d critic states recorded for a single-critic run", len(r.Critics)))
		case r.Critics[0].Status != CriticDone:
			gaps = append(gaps, "the single critic did not finish")
		}
	} else {
		if len(r.Critics) == 0 {
			gaps = append(gaps, "no critic states were recorded for this run")
		} else if len(r.Critics) != r.PanelSeats() {
			gaps = append(gaps, fmt.Sprintf("only %d of %d critics reported", len(r.Critics), r.PanelSeats()))
		}
		for _, c := range r.Critics {
			if c.Status != CriticDone {
				gaps = append(gaps, fmt.Sprintf("critic %d did not finish", c.ID))
			}
		}
	}
	if n := r.Drops["coverage_gap"]; n > 0 {
		gaps = append(gaps, fmt.Sprintf("%d coverage units were never judged", n))
	}
	if n := r.Drops["finding_store_failed"]; n > 0 {
		gaps = append(gaps, fmt.Sprintf("%d panel findings could not be stored", n))
	}
	return gaps
}
