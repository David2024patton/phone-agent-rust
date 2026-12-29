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
//
// Seatings (Critic 1 fix, 2026-12-04): the chunked runner
// also records, per unit, the set of critics actually seated
// for that unit (the SectionCritics routing may seat fewer
// than the run's full set). A receipt is NEVER recorded for
// a critic that did not run the unit: the earlier code
// receipted unseated critics with zero findings, which
// fabricated proof of judging that never happened. The gap
// computation expects receipts only from a unit's seated
// set, and Reductions reports every unit seated below the
// run's full set, so a risk-routed reduction is visible in
// the coverage report instead of being papered over.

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
	seatings map[CoverageGap][]int
}

// NewCoverageSet returns an empty collector.
func NewCoverageSet() *CoverageSet {
	return &CoverageSet{seen: map[CoverageGap]bool{}, seatings: map[CoverageGap][]int{}}
}

// RecordSeating records the critic set actually seated for
// one (section, pass) unit, before the unit runs. The gap
// computation expects receipts from exactly this set for
// the unit; a unit with no recorded seating falls back to
// the caller's full critic list, so a unit nobody seated
// (or whose runner failed to build) still gaps loudly.
func (s *CoverageSet) RecordSeating(section int, pass string, critics []int) {
	if s == nil {
		return
	}
	key := CoverageGap{Section: section, Pass: pass}
	s.mu.Lock()
	defer s.mu.Unlock()
	s.seatings[key] = append([]int(nil), critics...)
}

// CoverageReduction is one unit that was judged by fewer
// critics than the run seated overall: the honest record
// of a risk-routed reduction, in place of the fabricated
// full-coverage receipts the earlier code wrote for it.
type CoverageReduction struct {
	Section  int
	Pass     string
	Seated   int // critics seated for this unit
	Expected int // critics seated for the run as a whole
}

// Reductions lists every recorded unit whose seated set is
// smaller than the run's full critic set, in section, pass
// order. critics is the run's full seated set.
func (s *CoverageSet) Reductions(critics []int) []CoverageReduction {
	if s == nil {
		return nil
	}
	s.mu.Lock()
	defer s.mu.Unlock()
	var out []CoverageReduction
	for key, seated := range s.seatings {
		if len(seated) < len(critics) {
			out = append(out, CoverageReduction{
				Section: key.Section, Pass: key.Pass,
				Seated: len(seated), Expected: len(critics),
			})
		}
	}
	sort.Slice(out, func(i, j int) bool {
		if out[i].Section != out[j].Section {
			return out[i].Section < out[j].Section
		}
		return out[i].Pass < out[j].Pass
	})
	return out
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
// order, critics the run's seated critic IDs. A unit with
// a recorded seating expects receipts only from its seated
// set (a risk-routed unit owes no receipt from a critic
// that never ran it); a unit with no seating expects the
// full set, so unseated or unbuilt units still gap.
func (s *CoverageSet) Gaps(sections int, passes []string, critics []int) []CoverageGap {
	have := map[CoverageGap]bool{}
	seatings := map[CoverageGap][]int{}
	if s != nil {
		s.mu.Lock()
		for k := range s.seen {
			have[k] = true
		}
		for k, v := range s.seatings {
			seatings[k] = v
		}
		s.mu.Unlock()
	}
	var gaps []CoverageGap
	for sec := 1; sec <= sections; sec++ {
		for _, pass := range passes {
			expected := critics
			if seated, ok := seatings[CoverageGap{Section: sec, Pass: pass}]; ok {
				expected = seated
			}
			for _, critic := range expected {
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
