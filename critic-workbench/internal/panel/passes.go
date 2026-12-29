package panel

// Lens-sliced passes: the panel schedule (David's order
// 2026-11-08, answering the harness audit in "How the Critics
// Work").
//
// The problem this answers: one critic call used to carry the
// whole rulebook section for the run's whole profile (about
// 79,900 characters for all eight lenses) plus up to a full
// 200,000-rune material section, and the model had to hold 195
// checklist items in attention across all of it at once. The
// fix slices the SCHEDULE, never the panel:
//
//   - A run's judging profile resolves to a PassPlan: the
//     profile's lenses grouped into a fixed sequence of passes
//     (code and security first, then the rendered-surface
//     lenses, then the claims family).
//   - Each pass runs the EXISTING RunPanel over one material
//     section, with the system prompt narrowed to the pass's
//     lenses only (SystemPrompt already narrows by lens set) and
//     the evidence and profile gates scoped to what the pass was
//     actually fed.
//   - The standing law is untouched (panel.go, David 2026-10-29):
//     every pass runs the same identical full-spectrum
//     critics, same framings, same lens-order rotation restricted
//     to the pass's lenses. The passes differ only in which lens
//     group is active and which material the pass is fed. Across
//     the plan every critic still judges every lens in the
//     profile, so merged findings keep counting distinct critics
//     and consensus stays k-of-N (N the run's panel size)
//     exactly as before. No critic is
//     ever assigned a lens another critic does not also judge in
//     its own pass.
//
// Integration contract for the chunked dispatcher: where
// RunPanelChunked today calls RunPanel once per section, it
// calls RunPass once per (section, pass) and merges exactly as
// it merges sections today (Finding.Section still stamps the
// section; a finding's pass is recoverable from its category,
// since the plan partitions the profile's lenses). The runner
// factory gains the pass as a second input: it builds the pass's
// prompt from Pass.SystemPrompt and frames the text
// Pass.MaterialFor returns for the section. Two caller duties
// come with the slice, both documented on RunPass: progress
// totals multiply by the pass count, and Options.OnCheckpoint
// fires before the pass narrowing, so a persisting caller
// narrows there too.

import (
	"context"
	"errors"

	"criticworkbench/internal/rulebook"
)

// passGroups is the fixed pass schedule: the panel's lenses in
// three groups, in the order the passes run. The groups
// partition AllLenses: every lens sits in exactly one group, so
// intersecting the groups with a profile's lens set partitions
// the profile too, with no lens judged twice and none skipped.
//
// The grouping follows how the material differs, not how critics
// differ (critics never differ): the code group judges source
// and execution evidence, the surface group judges the rendered
// artifact and its walk transcripts, and the claims group judges
// the artifact's words against what the first two groups
// verified.
var passGroups = []struct {
	name   string
	lenses []string
}{
	{"code-security", []string{"code", "security", "prompt-injection"}},
	{"ux-visual", []string{"ux", "visual"}},
	{"claims-compliance-growth", []string{"claims", "compliance", "growth"}},
}

// Pass is one lens-sliced pass of a panel run: a named lens
// subset of the run's profile, plus the selector that decides
// what material the pass is fed.
//
// Lenses is the pass's active lens set in AllLenses order. It is
// the set the pass's system prompt carries (Pass.SystemPrompt),
// the set each critic's lens order is restricted to
// (Pass.RestrictCritic), and the boundary the pass gate enforces
// (Pass.Narrow). A Pass is only meaningful as part of a PassPlan
// from PlanPasses; the zero Pass admits nothing and narrows a
// prompt to nothing honest, so do not construct one by hand.
type Pass struct {
	// Name is the pass's stable label ("code-security",
	// "ux-visual", "claims-compliance-growth"). Callers key
	// per-pass configuration, including material overrides, by
	// it.
	Name string

	// Lenses is the pass's lens subset, in AllLenses order.
	Lenses []string

	// Material, when non-nil, selects the text this pass is
	// fed for one section of material, replacing the section
	// text. Nil means the section whole, the v1 behavior for
	// passes the harness has no special evidence for. The
	// selector receives the whole section so it can return the
	// section, a replacement (the harness evidence pack for
	// this pass), or the two combined; whatever it returns is
	// also the text the evidence gate verifies this pass's
	// quotes against, so a pass can only cite what it was fed.
	Material func(sec Section) string
}

// Admits reports whether a finding category belongs to this
// pass's lens set. It mirrors Profile.Admits one level down:
// the profile is the run's judging boundary, the pass is the
// boundary for one slice of the schedule.
func (pass Pass) Admits(category string) bool {
	for _, lens := range pass.Lenses {
		if lens == category {
			return true
		}
	}
	return false
}

// MaterialFor returns the material this pass is fed for one
// section: the pass's selector output when a selector was
// supplied, the section text whole otherwise.
func (pass Pass) MaterialFor(sec Section) string {
	if pass.Material != nil {
		return pass.Material(sec)
	}
	return sec.Text
}

// RestrictCritic returns a copy of c whose LensOrder keeps only
// this pass's lenses, in the critic's own rotated order. This is
// the exact restriction the runner builder applies with the
// profile today (filtering LensOrder by the admitted set),
// scoped to the pass: the rotation survives as a subsequence, so
// the critics still walk the pass's lenses in their
// different orders, and the framing is untouched. The returned
// order is an independent slice.
func (pass Pass) RestrictCritic(c Critic) Critic {
	order := make([]string, 0, len(pass.Lenses))
	for _, lens := range c.LensOrder {
		if pass.Admits(lens) {
			order = append(order, lens)
		}
	}
	c.LensOrder = order
	return c
}

// SystemPrompt returns the critic system prompt narrowed to
// this pass's lenses: the standing base instruction plus only
// this pass's rulebook category blocks. It is SystemPrompt
// called with the pass's lens set instead of the profile's, so
// a code pass carries the code checklist and never the growth
// one, and no critic call carries a category it is not judging
// in this pass.
func (pass Pass) SystemPrompt(rb *rulebook.Rulebook) string {
	return SystemPrompt(rb, pass.Lenses)
}

// SystemPromptSized is SystemPrompt rendered for a panel of
// the given size: the base instruction names the seated
// count (see SystemPromptSized).
func (pass Pass) SystemPromptSized(rb *rulebook.Rulebook, size int) string {
	return SystemPromptSized(rb, size, pass.Lenses)
}

// CompactSystemPrompt returns the compact critic system prompt
// narrowed to this pass's lenses (ID and title only, no HowToTest
// prose), optionally filtered to the repo's detected languages.
func (pass Pass) CompactSystemPrompt(rb *rulebook.Rulebook, languages ...[]string) string {
	var langs []string
	if len(languages) > 0 {
		langs = languages[0]
	}
	return CompactSystemPromptForLanguages(rb, langs, pass.Lenses)
}

// CompactSystemPromptSized is CompactSystemPrompt rendered
// for a panel of the given size (see SystemPromptSized).
func (pass Pass) CompactSystemPromptSized(rb *rulebook.Rulebook, size int, languages ...[]string) string {
	var langs []string
	if len(languages) > 0 {
		langs = languages[0]
	}
	return CompactSystemPromptForLanguagesSized(rb, size, langs, pass.Lenses)
}

// Narrow applies the pass boundary to findings that already
// passed the category, evidence, and profile gates: a finding
// whose category is outside the pass's lens set drops, counted
// under DropReasonOutsideProfile, the same reason the profile
// gate uses one level up. Kept findings preserve input order.
// The drops map is nil when nothing dropped, matching the
// CriticResult.Drops convention.
//
// RunPass applies Narrow to its results. It is exported because
// Options.OnCheckpoint fires inside RunPanel, before narrowing:
// a caller that persists findings from its checkpoint callback
// during a sliced run must run them through Narrow there, or
// persist from RunPass's returned results instead.
func (pass Pass) Narrow(findings []Finding) (kept []Finding, drops map[DropReason]int) {
	kept, drops, _ = pass.NarrowDetailed(findings)
	return kept, drops
}

// NarrowDetailed is Narrow plus the narrowed-out findings
// themselves, each with its reason, so a caller persisting
// drop content (the checkpoint path) loses nothing the
// counts record.
func (pass Pass) NarrowDetailed(findings []Finding) (kept []Finding, drops map[DropReason]int, dropped []DroppedFinding) {
	kept = make([]Finding, 0, len(findings))
	for _, f := range findings {
		if pass.Admits(f.Category) {
			kept = append(kept, f)
			continue
		}
		if drops == nil {
			drops = map[DropReason]int{}
		}
		drops[DropReasonOutsideProfile]++
		dropped = append(dropped, DroppedFinding{Finding: f, Reason: DropReasonOutsideProfile})
	}
	return kept, drops, dropped
}

// PassPlan is the sliced schedule for one run: the judging
// profile the plan was derived from and its passes in run
// order. Groups the profile does not admit at all are skipped,
// so a plan holds one to three passes, never an empty one.
type PassPlan struct {
	Profile Profile
	Passes  []Pass
}

// PlanPasses derives the pass plan for a judging profile: each
// schedule group intersected with the profile's lens set, in
// AllLenses order, skipping groups the intersection empties.
// Every lens the profile admits appears in exactly one pass.
//
// An unknown or empty profile resolves through Profile.Lenses,
// which returns all eight lenses, so an unresolved profile
// schedules the full book in three passes: the pre-profile
// behavior, sliced.
func PlanPasses(p Profile) PassPlan {
	admitted := p.Lenses()
	plan := PassPlan{Profile: p}
	for _, group := range passGroups {
		inGroup := make(map[string]bool, len(group.lenses))
		for _, lens := range group.lenses {
			inGroup[lens] = true
		}
		var lenses []string
		for _, lens := range AllLenses {
			if !inGroup[lens] {
				continue
			}
			for _, a := range admitted {
				if a == lens {
					lenses = append(lenses, lens)
				}
			}
		}
		if len(lenses) == 0 {
			continue
		}
		plan.Passes = append(plan.Passes, Pass{Name: group.name, Lenses: lenses})
	}
	return plan
}

// PassNamed returns the plan's pass with the given name, so
// callers can configure one pass (a material override, a log
// line) without depending on slice positions.
func (plan PassPlan) PassNamed(name string) (Pass, bool) {
	for _, pass := range plan.Passes {
		if pass.Name == name {
			return pass, true
		}
	}
	return Pass{}, false
}

// WithMaterial returns a copy of the plan with the named pass's
// material selector replaced by sel (see Pass.Material). This is
// the seam the throwaway-machine harness uses when it lands: it
// hands the surface pass the walk transcripts and the claims
// pass the verified routes, while passes it has nothing special
// for keep the section whole. The receiver is unchanged. An
// unknown pass name returns the plan as-is; check with PassNamed
// first when the name comes from configuration.
func (plan PassPlan) WithMaterial(name string, sel func(sec Section) string) PassPlan {
	next := PassPlan{Profile: plan.Profile, Passes: make([]Pass, len(plan.Passes))}
	for i, pass := range plan.Passes {
		if pass.Name == name {
			pass.Material = sel
		}
		next.Passes[i] = pass
	}
	return next
}

// RunPass runs one pass over one section of material: the
// integration unit the chunked dispatcher calls per (section,
// pass). It runs the existing RunPanel with the pass's material
// as the gate's material, every critic restricted to the pass's
// lenses, and the pass boundary (Pass.Narrow) applied to the
// results on top of the profile gate.
//
// opts is the caller's per-section options; RunPass owns exactly
// two fields, Material, which it sets from the pass and section
// (any caller value is replaced), and Boundary, which it derives
// from the pass's lens set and opts.Rulebook when the caller left
// it nil (release 1.7.0: the pick-list a critic call may cite is
// exactly the checklist set its own system prompt carried, which
// is the pass's slice of the rulebook). A caller-supplied Boundary
// is respected as-is. Everything else, Rulebook,
// Concurrency, Profile, CriticIDs, Progress, OnCheckpoint,
// passes through untouched, with two consequences the caller
// owns:
//
//   - The profile in opts should be the profile the pass was
//     planned from. RunPanel's profile gate then enforces the
//     run boundary and Narrow the tighter pass boundary; with
//     no profile set, Narrow alone enforces the pass.
//   - OnCheckpoint fires inside RunPanel with findings gated to
//     the profile but not yet narrowed to the pass (see Narrow).
//     Progress reports count this call as one section, as
//     RunPanel always does; a dispatcher running passes reports
//     totals multiplied by the number of passes, exactly as the
//     chunked layer already multiplies by the section count.
//
// Results and error follow RunPanel's convention: per-critic
// results in critic ID order, successful critics returned
// alongside a joined error when any critic failed.
func RunPass(ctx context.Context, pass Pass, sec Section, runner Runner, opts Options) ([]CriticResult, error) {
	if runner == nil {
		return nil, errors.New("panel: runner is nil")
	}
	opts.Material = pass.MaterialFor(sec)
	if opts.Boundary == nil {
		boundary := NewChecklistBoundary(opts.Rulebook, pass.Lenses)
		opts.Boundary = &boundary
	}
	inner := runner
	runner = func(ctx context.Context, c Critic) ([]Finding, error) {
		return inner(ctx, pass.RestrictCritic(c))
	}
	if opts.OnCheckpoint != nil {
		// The checkpoint fires inside RunPanel, before the
		// chunked layer stamps the merged findings with
		// their section (Lane D, 2026-12-09): stamp the
		// section here, where it is known, so a caller that
		// persists from the callback records the same
		// section the merged results will carry. Without
		// the stamp, checkpoint-stored findings read as
		// section 0 and no caller can attribute them to the
		// section (or, for a pack-fed run, the slice) they
		// came from.
		caller := opts.OnCheckpoint
		opts.OnCheckpoint = func(criticID int, kept []Finding, drops map[DropReason]int, dropped []DroppedFinding) {
			stamped := make([]Finding, len(kept))
			for i, f := range kept {
				f.Section = sec.Index + 1
				stamped[i] = f
			}
			stampedDropped := make([]DroppedFinding, len(dropped))
			for i, d := range dropped {
				d.Finding.Section = sec.Index + 1
				stampedDropped[i] = d
			}
			caller(criticID, stamped, drops, stampedDropped)
		}
	}
	results, err := RunPanel(ctx, runner, opts)
	for i := range results {
		kept, drops, dropped := pass.NarrowDetailed(results[i].Findings)
		results[i].Findings = kept
		for reason, n := range drops {
			if results[i].Drops == nil {
				results[i].Drops = map[DropReason]int{}
			}
			results[i].Drops[reason] += n
		}
		if len(dropped) > 0 {
			results[i].Dropped = append(results[i].Dropped, dropped...)
		}
	}
	return results, err
}
