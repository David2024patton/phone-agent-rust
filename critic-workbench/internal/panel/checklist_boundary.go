package panel

// The checklist pick-list boundary (release 1.7.0).
//
// Before this boundary existed, a critic could cite any
// checklist_id string it liked: the prompt listed the real IDs
// and forbade inventing one, and the category gate dropped
// findings whose citation did not check out, after the fact.
// That is punishment, not prevention: a MiMo panel once lost
// 40 findings to unknown_checklist_id in a single run, work
// the panel had already paid for and then threw away.
//
// The boundary makes invention structurally impossible at the
// one place every model reply crosses into the panel: the
// parse boundary inside RunPanel, before any finding is gated
// or stored. It is built from the loaded rulebook and the lens
// set of the call the critic is answering (the pass's lenses,
// which are exactly the lenses the call's system prompt
// carried), and it holds, per lens, the exact set of checklist
// IDs that lens's checklist contains. A finding whose
// checklist_id is outside the set for its own lens never
// enters the panel's results, so it can never be stored.
//
// No provider route in the current catalog can carry the
// constraint for us: the MiMo route accepts JSON object mode
// only (Xiaomi's endpoint refuses json_schema), and the
// Anthropic, Google, and Bedrock clients all enforce the
// findings shape workbench-side. The boundary is therefore
// the enforcement on every route, applied identically
// whatever route produced the reply.
//
// Refusals are not silent: RunPanel emits one diag refusal
// line per refused finding naming the critic, the lens, and
// the refused ID, with the reason drawn from the same
// vocabulary the category gate uses. The gate itself is
// unchanged and stays as the backstop for findings that reach
// it by any other path (stored findings re-checked at read
// time, merge replays, direct callers).
//
// The lens guard (release 1.13.0): the boundary's first wave
// treated a real checklist ID filed under the wrong lens as a
// refusal, on the theory that the citation did not check out.
// The 2026-11-18 model study priced that theory: Glimmer's
// per-file pass over chat.ts lost its prompt-injection site
// (exact evidence, real code checklist ID) because the model
// filed the finding under the security lens, and the boundary
// refused it. A real ID names its own lens unambiguously in
// the registry, so a wrong-lens filing of a real ID is a
// labeling slip, not an invention, and Filter now corrects it
// when the item's true lens is one this call is running: the
// finding enters the panel with its lens rewritten to the
// item's lens, and the correction is reported beside the kept
// findings so RunPanel can emit one diag line per remap.
// Invented IDs gain nothing from the guard: an ID the
// registry does not know still refuses exactly as before, and
// a real ID whose true lens is outside this call's lens set
// still refuses too (the pass that does run that lens judges
// the same material with the right checklist in hand).

import (
	"criticworkbench/internal/rulebook"
)

// BoundaryRefusal is one finding the checklist boundary
// refused, with the finding itself beside the reason, in the
// same shape as DroppedFinding so callers can handle the two
// alike. A refusal is not a gate drop: it never enters the
// run's drop counts, because it never entered the panel.
type BoundaryRefusal struct {
	Finding Finding
	Reason  DropReason
}

// BoundaryRemap is one finding the lens guard kept by
// correcting its lens (release 1.13.0): the cited checklist
// ID names a real rulebook item, but the critic filed the
// finding under a different lens than the item's own.
// Finding is the finding as it enters the panel, with its
// Lens already rewritten to the item's lens; FiledLens
// records the lens the critic actually filed, so the
// correction is never silent and the diag line RunPanel
// emits can name both.
type BoundaryRemap struct {
	Finding   Finding
	FiledLens string
	TrueLens  string
}

// ChecklistBoundary is the pick-list for one critic call: the
// exact checklist IDs a finding may cite, per lens, for the
// lenses that call is running. The zero value is not usable;
// build one with NewChecklistBoundary. A nil *ChecklistBoundary
// in Options means no boundary, the pre-1.7.0 behavior, which
// is what direct callers that never resolved a lens set get.
type ChecklistBoundary struct {
	// lenses is the call's active lens set, normalized.
	lenses map[string]bool
	// allowed holds, per checklist-carrying lens in the
	// active set, the exact IDs that lens's checklist
	// contains. A lens absent from this map admits no ID.
	allowed map[string]map[string]bool
	// itemLens maps every checklist ID in the rulebook to
	// the lens its item belongs to, so a citation of a real
	// item under the wrong lens is refused as a lens
	// mismatch, distinct from an invented ID.
	itemLens map[string]string
}

// NewChecklistBoundary builds the pick-list for one call from
// the loaded rulebook and the call's lens set. Only lenses in
// the set contribute IDs, and only from their own checklist:
// the set a critic may cite in this call is exactly the set
// its system prompt listed. A nil rulebook yields a boundary
// that admits no citation at all, mirroring the category
// gate's nil-rulebook behavior (a citation that cannot be
// validated does not pass on faith).
func NewChecklistBoundary(rb *rulebook.Rulebook, lenses []string) ChecklistBoundary {
	b := ChecklistBoundary{
		lenses:   make(map[string]bool, len(lenses)),
		allowed:  map[string]map[string]bool{},
		itemLens: map[string]string{},
	}
	for _, lens := range lenses {
		if category, ok := NormalizeCategory(lens); ok {
			b.lenses[category] = true
		}
	}
	if rb == nil {
		return b
	}
	for _, category := range AllLenses {
		for _, item := range rb.Items(category) {
			b.itemLens[item.ID] = category
		}
	}
	for category := range b.lenses {
		if checklistlessCategories[category] {
			continue
		}
		set := map[string]bool{}
		for _, item := range rb.Items(category) {
			set[item.ID] = true
		}
		if len(set) > 0 {
			b.allowed[category] = set
		}
	}
	return b
}

// Check validates one finding's checklist citation against
// the pick-list and returns DropReasonNone when the finding
// may pass the boundary, or the reason it is refused. A
// finding with no citation always passes: the pick-list
// governs citations, not findings. The checks mirror the
// category gate's citation rules, tightened by the call's
// lens set: a citation under a lens this call is not running
// is refused as outside the profile boundary of the call,
// even when the ID is real, because the critic was never
// shown that lens's checklist in this call.
func (b ChecklistBoundary) Check(f Finding) DropReason {
	if f.ChecklistID == "" {
		return DropReasonNone
	}
	category, ok := NormalizeCategory(f.Lens)
	if !ok {
		return DropReasonUnknownCategory
	}
	if checklistlessCategories[category] {
		return DropReasonChecklistIDNotAllowed
	}
	if !b.lenses[category] {
		return DropReasonOutsideProfile
	}
	if b.allowed[category][f.ChecklistID] {
		return DropReasonNone
	}
	if _, real := b.itemLens[f.ChecklistID]; real {
		return DropReasonChecklistLensMismatch
	}
	return DropReasonUnknownChecklistID
}

// remap applies the lens guard to one finding: when the
// finding cites a checklist ID that exists in the registry
// and the item's true lens is one this call is running, but
// the finding was filed under a different (real) lens, the
// finding's lens is rewritten to the item's lens and the
// second return is true. Every other shape returns false and
// the finding goes through Check unchanged: no citation, an
// invented ID, a lens string outside the closed set, a
// filing already under the true lens, or a true lens this
// call is not running (that citation still refuses, because
// the critic was never shown that checklist in this call).
func (b ChecklistBoundary) remap(f Finding) (Finding, bool) {
	if f.ChecklistID == "" {
		return f, false
	}
	trueLens, real := b.itemLens[f.ChecklistID]
	if !real {
		return f, false
	}
	filed, ok := NormalizeCategory(f.Lens)
	if !ok || filed == trueLens {
		return f, false
	}
	if !b.lenses[trueLens] {
		return f, false
	}
	f.Lens = trueLens
	return f, true
}

// Filter partitions findings at the boundary: the ones whose
// citations check out against the pick-list, in input order,
// the refusals, also in input order, each with its reason,
// and the lens-guard remaps, in input order, for the findings
// Filter corrected and kept. Findings without a citation
// pass untouched.
func (b ChecklistBoundary) Filter(in []Finding) (kept []Finding, refused []BoundaryRefusal, remapped []BoundaryRemap) {
	kept = make([]Finding, 0, len(in))
	for _, f := range in {
		if fixed, ok := b.remap(f); ok {
			remapped = append(remapped, BoundaryRemap{Finding: fixed, FiledLens: f.Lens, TrueLens: fixed.Lens})
			kept = append(kept, fixed)
			continue
		}
		if r := b.Check(f); r != DropReasonNone {
			refused = append(refused, BoundaryRefusal{Finding: f, Reason: r})
			continue
		}
		kept = append(kept, f)
	}
	return kept, refused, remapped
}
