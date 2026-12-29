package panel

// Finding categories (PLAN S13, TODO T-E.2).
//
// A finding's category is its lens, normalized into the panel's
// closed lens set (AllLenses). The five Critic rulebook lenses
// (claims, code, compliance, growth, ux) are the spine; the panel
// adds three lenses that carry no checklist (security,
// prompt-injection, visual). A category is never free text: the
// model proposes a lens on the wire, the gate normalizes it
// through NormalizeCategory, and anything outside the closed set
// drops. A category the wire tried to state directly is ignored;
// the stored Category is always the gate's derivation from Lens.

import (
	"strings"

	"criticworkbench/internal/rulebook"
)

// Category drop reasons. The evidence gate counts these alongside
// its own reasons (see RunPanel), so a panel that starts filing
// findings under invented categories or invented checklist items
// is visible in the same numbers as one inventing evidence.
const (
	// DropReasonUnknownCategory: the finding's lens is outside
	// the closed AllLenses set (or empty).
	DropReasonUnknownCategory DropReason = "unknown_category"
	// DropReasonUnknownChecklistID: checklist_id names no item in
	// the rulebook bundle, or names one while no rulebook is
	// loaded to validate it against.
	DropReasonUnknownChecklistID DropReason = "unknown_checklist_id"
	// DropReasonChecklistLensMismatch: checklist_id names a real
	// item, but the item's lens is not the finding's category.
	DropReasonChecklistLensMismatch DropReason = "checklist_lens_mismatch"
	// DropReasonChecklistIDNotAllowed: checklist_id is attached
	// to a finding in a category that carries no checklist
	// (security, prompt-injection, visual).
	DropReasonChecklistIDNotAllowed DropReason = "checklist_id_not_allowed"
	// DropReasonOutsideProfile: the finding's category is a
	// real lens, but outside the run's judging profile
	// (TODO T-H.16): a visual finding on a repo run, a code
	// finding on a site run. The profile is a judging
	// boundary, so the finding drops and is counted.
	DropReasonOutsideProfile DropReason = "category_outside_profile"
)

// checklistlessCategories are the panel lenses with no rulebook
// checklist. A checklist_id on a finding in one of them is always
// wrong: there is no item it could honestly cite.
var checklistlessCategories = map[string]bool{
	"security":         true,
	"prompt-injection": true,
	"visual":           true,
}

// NormalizeCategory folds a raw lens string (any case, any
// surrounding whitespace) into the closed AllLenses set. The
// second return is false when the lens names no category the
// panel runs.
func NormalizeCategory(lens string) (string, bool) {
	normalized := strings.ToLower(strings.TrimSpace(lens))
	for _, l := range AllLenses {
		if normalized == l {
			return l, true
		}
	}
	return "", false
}

// categoryGate validates one finding's category and checklist
// citation and, on success, stamps the derived Category onto it.
// It runs before the evidence gate in gateFindings and returns
// the drop reason, or DropReasonNone. rb may be nil (callers that
// never loaded a rulebook); a nil rulebook validates categories
// but cannot validate any checklist_id, so a finding carrying one
// drops as unknown rather than passing on faith.
func categoryGate(f *Finding, rb *rulebook.Rulebook) DropReason {
	category, ok := NormalizeCategory(f.Lens)
	if !ok {
		return DropReasonUnknownCategory
	}
	f.Category = category
	if f.ChecklistID == "" {
		return DropReasonNone
	}
	if checklistlessCategories[category] {
		return DropReasonChecklistIDNotAllowed
	}
	if rb == nil {
		return DropReasonUnknownChecklistID
	}
	item, found := rb.ItemByID(f.ChecklistID)
	if !found {
		return DropReasonUnknownChecklistID
	}
	if item.Lens != category {
		return DropReasonChecklistLensMismatch
	}
	return DropReasonNone
}
