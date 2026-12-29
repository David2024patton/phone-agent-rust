package panel

// coverage.go implements coverage receipts (TODO T-H.26
// pattern 3, from the Qwen Code study). Every (section,
// pass) unit of a chunked panel run owes one receipt per
// critic that judged it: a receipt is the proof that a
// named critic actually saw and judged a named slice of
// the material under a named pass. A run whose receipts do
// not cover the whole (section, pass, critic) grid has
// material nobody judged, and no verdict may pass over
// that silently: RunPanelChunked reports the gaps as an
// error (joined with any unit errors, so the run's partial
// failure handling treats them exactly like a failed unit)
// and the workbench flags them on the run's evidence
// stage.
//
// Receipts are recorded only for critic units that returned
// without error: a critic whose call failed did not judge,
// however much of the section it may have read first.

import (
	"fmt"
	"sort"
	"sync"
)

// CoverageFormatVersion versions the receipt shape.
const CoverageFormatVersion = 1

// CoverageReceipt is one (section, pass, critic) proof of
// judging. Section is 1-based, matching Finding.Section.
type CoverageReceipt struct {
	Section       int
	Pass          string
	Critic        int
	Findings      int // gated findings the unit produced
	FormatVersion int
}

// CoverageGap is one cell of the expected grid with no
// receipt: material that was never judged by that critic
// under that pass.
type CoverageGap struct {
	Section int
	Pass    string
	Critic  int
}

// CoverageSet collects receipts from a chunked run. It is
// safe for concurrent use; RunPanelChunked records into it
// from its sequential unit loop, and callers read it after
// the run returns.
type CoverageSet struct {
	mu       sync.Mutex
	receipts []CoverageReceipt
	seen     map[CoverageGap]bool
}

// NewCoverageSet returns an empty collector.
func NewCoverageSet() *CoverageSet {
	return &CoverageSet{seen: map[CoverageGap]bool{}}
}

// Record adds one receipt. A duplicate cell keeps the
// first receipt: a replayed unit (the chunked merge path
// replays aggregates through RunPanel) must not mint a
// second proof for the same judging.
func (s *CoverageSet) Record(r CoverageReceipt) {
	if s == nil {
		return
	}
	key := CoverageGap{Section: r.Section, Pass: r.Pass, Critic: r.Critic}
	s.mu.Lock()
	defer s.mu.Unlock()
	if s.seen[key] {
		return
	}
	s.seen[key] = true
	r.FormatVersion = CoverageFormatVersion
	s.receipts = append(s.receipts, r)
}

// Receipts returns the recorded receipts in record order.
func (s *CoverageSet) Receipts() []CoverageReceipt {
	if s == nil {
		return nil
	}
	s.mu.Lock()
	defer s.mu.Unlock()
	return append([]CoverageReceipt(nil), s.receipts...)
}

// Gaps returns the expected grid cells with no receipt,
// in section, pass, critic order. sections is the number
// of material sections, passes the pass names in plan
// order, critics the seated critic IDs.
func (s *CoverageSet) Gaps(sections int, passes []string, critics []int) []CoverageGap {
	have := map[CoverageGap]bool{}
	if s != nil {
		s.mu.Lock()
		for k := range s.seen {
			have[k] = true
		}
		s.mu.Unlock()
	}
	var gaps []CoverageGap
	for sec := 1; sec <= sections; sec++ {
		for _, pass := range passes {
			for _, critic := range critics {
				g := CoverageGap{Section: sec, Pass: pass, Critic: critic}
				if !have[g] {
					gaps = append(gaps, g)
				}
			}
		}
	}
	sort.Slice(gaps, func(i, j int) bool {
		if gaps[i].Section != gaps[j].Section {
			return gaps[i].Section < gaps[j].Section
		}
		if gaps[i].Pass != gaps[j].Pass {
			return gaps[i].Pass < gaps[j].Pass
		}
		return gaps[i].Critic < gaps[j].Critic
	})
	return gaps
}

// Complete reports whether the expected grid is fully
// receipted.
func (s *CoverageSet) Complete(sections int, passes []string, critics []int) bool {
	return len(s.Gaps(sections, passes, critics)) == 0
}

// CoverageError is the error RunPanelChunked joins into its
// result when receipts do not cover the grid.
type CoverageError struct {
	Gaps []CoverageGap
}

func (e *CoverageError) Error() string {
	return fmt.Sprintf("panel: coverage incomplete: %d (section, pass, critic) units were never judged, first gap section %d pass %s critic %d",
		len(e.Gaps), e.Gaps[0].Section, e.Gaps[0].Pass, e.Gaps[0].Critic)
}
