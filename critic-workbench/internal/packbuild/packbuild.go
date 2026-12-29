package packbuild

// The pack bundle builder (pack-fed program Lane B,
// 2026-12-09): the Repomix audit-pack toolkit, built into the
// workbench as a stage the critic itself uses. Given a local
// checkout of a repo the workbench has already fetched, a
// mode, and a slice budget in tokens (Lane A's judge fit
// produces the number in production; this module just takes
// it), Build produces a stored, versioned pack bundle:
//
//   - .audit-packs/BUILD_AND_TEST_TRUTH.md in the checkout,
//     per the skill: commit stamp, branch, dirty count,
//     detected toolchain versions, fast static checks under
//     the configured cap with SKIPPED and TIMEOUT stated
//     plainly, and the redacted config surface (key names
//     only, never values).
//   - AUDIT_RUBRIC.md at the checkout root, tailored to the
//     detected stack, preserving any existing human
//     Intentional Design and Do Not Flag notes verbatim.
//   - .audit-packs/COMBINED_INSTRUCTIONS.md: rubric plus
//     truth plus the mode context (KERNEL_CONTEXT.md or the
//     CHANGE_DIFF), run through the skill's mandatory
//     pre-pack secret scrub. A scrub that fires is a bundle
//     fact in the manifest, never silent.
//   - The mode pack from Repomix (isolated
//     .audit-packs/mode.config.json for KERNEL, DIFF, SLICE
//     and the FULL_REPO overflow path; the root
//     repomix.config.json for the FULL_REPO main path).
//   - Budget-true slices: slice_pack.py counts and writes
//     the per-slice Repomix configs and SLICE_MANIFEST.md;
//     this module runs Repomix once per slice config.
//   - An integrity pass from verify_pack.py WITHOUT
//     --calibrate (calibration is Lane C). A failed verify
//     fails the build; no partial bundle is stored as good.
//
// The canonical skill scripts are invoked, never edited or
// ported. Oversize files the slicer cannot place are bundle
// facts in the manifest, recorded, not hidden.

import (
	"errors"
	"fmt"
	"time"
)

// Mode names the pack shape, following the skill's mode
// semantics.
type Mode string

const (
	ModeFullRepo Mode = "FULL_REPO"
	ModeKernel   Mode = "KERNEL"
	ModeDiff     Mode = "DIFF"
	ModeSlice    Mode = "SLICE"
)

// Valid reports whether the mode is one of the four.
func (m Mode) Valid() bool {
	switch m {
	case ModeFullRepo, ModeKernel, ModeDiff, ModeSlice:
		return true
	}
	return false
}

// Request is one bundle build: a checkout the workbench
// already fetched, a mode with its parameters, and the slice
// budget in tokens.
type Request struct {
	// CheckoutDir is the local checkout directory.
	CheckoutDir string
	// Mode is the pack shape.
	Mode Mode
	// KernelName names the kernel for ModeKernel.
	KernelName string
	// BaseRef is the diff base for ModeDiff; empty diffs the
	// staged and working changes against HEAD.
	BaseRef string
	// Paths are the requested paths for ModeSlice.
	Paths []string
	// SliceBudget is the per-slice token budget the slices
	// are cut to (Lane A's number in production).
	SliceBudget int
	// AllowEmptyDiff governs ModeDiff only: when the change
	// set against BaseRef is empty, the build normally
	// refuses (an operator asking for a diff of nothing
	// usually named the wrong base). Lane K's incremental
	// checking sets this for the same-head case, where the
	// empty change set is the honest answer: the operator
	// asked for a run, the head equals the watermark, and
	// the pack carries the instructions and the rubric with
	// the empty change set stated in its mode context and
	// on the manifest. Default false keeps every other
	// caller's refusal exactly as before.
	AllowEmptyDiff bool
}

// ScrubRecord is the bundle manifest's account of the
// pre-pack secret scrub: whether it fired, how many
// replacements it made, and the NAMES of the patterns that
// hit. Matched text is never recorded anywhere.
type ScrubRecord struct {
	Fired        bool     `json:"fired"`
	Replacements int      `json:"replacements"`
	Patterns     []string `json:"patterns_hit,omitempty"`
}

// SliceFact is one slice of the bundle as the verify gate
// counted it.
type SliceFact struct {
	Index  int    `json:"index"`
	File   string `json:"file"`
	Tokens int    `json:"tokens"`
	Files  int    `json:"files"`
	Header string `json:"header"`
}

// OversizeFact is one file the slicer could not place in any
// slice at the budget. It is a bundle fact, not a failure.
type OversizeFact struct {
	Path   string `json:"path"`
	Tokens int    `json:"tokens"`
}

// VerifyRecord is the verify_pack integrity outcome for the
// bundle: the slice verdict (the gate Lane C calibrates
// against), the mode pack verdict, and the counting method
// the tool reported.
type VerifyRecord struct {
	SliceVerdict    string `json:"slice_verdict"`
	ModePackVerdict string `json:"mode_pack_verdict"`
	Counting        string `json:"counting"`
}

// Manifest is the bundle manifest: the stored, versioned
// record of one pack build. RunID stays empty until Lane D
// binds the bundle to a run.
type Manifest struct {
	FormatVersion int            `json:"format_version"`
	ID            string         `json:"id"`
	RunID         string         `json:"run_id"`
	Mode          Mode           `json:"mode"`
	KernelName    string         `json:"kernel_name,omitempty"`
	BaseRef       string         `json:"base_ref,omitempty"`
	Paths         []string       `json:"paths,omitempty"`
	SourceCommit  string         `json:"source_commit"`
	SourceStamp   string         `json:"source_stamp"`
	Branch        string         `json:"branch"`
	DirtyFiles    int            `json:"dirty_files"`
	SliceBudget   int            `json:"slice_budget"`
	ModeBudget    int            `json:"mode_budget"`
	PackFiles     []string       `json:"pack_files,omitempty"`
	IncludeFiles  []string       `json:"include_files,omitempty"`
	SliceCount    int            `json:"slice_count"`
	Slices        []SliceFact    `json:"slices,omitempty"`
	Oversize      []OversizeFact `json:"oversize,omitempty"`
	Scrub         ScrubRecord    `json:"scrub"`
	Verify        VerifyRecord   `json:"verify"`
	Files         []string       `json:"files"`
	Notes         []string       `json:"notes,omitempty"`
	CreatedAt     time.Time      `json:"created_at"`
}

// ManifestFormatVersion is the bundle manifest shape
// version; it rides config.FormatVersion's discipline (a
// shape change bumps it, readers refuse what they do not
// know).
const ManifestFormatVersion = 1

// Sentinel build failures. The doors map them onto the API
// error contract; callers test them with errors.Is.
var (
	// ErrUnconfigured: the pack tools are not configured on
	// this server (no scripts directory named, or the
	// scripts are not in it).
	ErrUnconfigured = errors.New("packbuild: audit pack tools are not configured")
	// ErrBadRequest: the build request itself is invalid.
	ErrBadRequest = errors.New("packbuild: invalid build request")
	// ErrVerifyFailed: verify_pack refused the pack set.
	ErrVerifyFailed = errors.New("packbuild: pack verification failed")
	// ErrToolFailed: an external tool (git, Repomix,
	// slice_pack) failed to run or refused its input.
	ErrToolFailed = errors.New("packbuild: tool run failed")
)

// badRequestf wraps a validation detail in ErrBadRequest.
func badRequestf(format string, args ...any) error {
	return fmt.Errorf("%w: %s", ErrBadRequest, fmt.Sprintf(format, args...))
}

// toolFailedf wraps a tool failure detail in ErrToolFailed.
func toolFailedf(format string, args ...any) error {
	return fmt.Errorf("%w: %s", ErrToolFailed, fmt.Sprintf(format, args...))
}
