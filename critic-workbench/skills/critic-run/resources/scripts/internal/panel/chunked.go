package panel

// Chunked panel dispatch: running the five-critic panel over
// material that is far larger than any one model call can hold.
//
// The problem this solves: run and gate inputs used to be the
// whole flattened text joined and handed to the panel as one
// block. The real corpus PDF extracts to about 47.9 million
// characters, far past any model context, so a full-corpus run
// would be truncated into nonsense by the provider long before
// the critics saw most of it.
//
// The shape of the fix: split the material into sections on block
// boundaries, run the EXISTING RunPanel once per section with the
// section as that call's material (so the call site's runner
// frames exactly the section, and the evidence gate verifies
// quotes against the section the critic actually saw), then merge
// the per-section results back into one []CriticResult in critic
// order. Findings are stamped with their 1-based section index
// (Finding.Section) so a quote can always be traced to the slice
// of material that produced it.
//
// Token accounting needs no help from this layer: usage is
// recorded by the call site's runner closure per critic call, and
// chunking simply makes more calls (five per section), each of
// which the closure observes and records exactly as before.

import (
	"context"
	"errors"
	"fmt"
	"strings"
	"sync"
	"unicode/utf8"

	"criticworkbench/internal/diag"
)

// DefaultMaxSectionChars is the default maximum size of one
// material section, in characters (runes), used when
// Options.MaxSectionChars is not positive.
//
// The default is sized against the workbench's local judge,
// the tightest window the panel ever runs against: Qwen3-4B's
// trained context is 40,960 tokens, so one critic call (the
// pass system prompt, the section, and the findings reply)
// must fit inside 40,960 tokens. 60,000 characters is roughly
// 15,000 tokens of material at the usual four characters per
// token; the largest pass prompt (the claims, compliance and
// growth slices together) adds roughly another 15,000, which
// leaves about a quarter of the window for the reply. The
// previous default, 200,000 characters, built ONE section out
// of a 173 KB source folder and every call against the local
// judge was refused for exceeding its context before a single
// critic judged (calibration round 1, 2026-11-11). Callers
// override it through Options.MaxSectionChars, wired from
// configuration (CRITIC_PANEL_SECTION_CHARS in the workbench):
// the limit is deployment configuration, never a decision
// buried in logic. A deployment whose judge has a much larger
// window may raise it there.
const DefaultMaxSectionChars = 60_000

// Section is one piece of split material: an exact substring of
// the whole, cut on a block boundary whenever the material offers
// one, and never larger than the section cap.
type Section struct {
	// Index is the section's 0-based position in the split.
	Index int

	// Label is the block boundary that opens the section: the
	// file path from a seam line (===== FILE: path =====), or the
	// heading text of an ATX heading line. It is empty when the
	// section opens mid-block (a split continuation of a block
	// larger than the cap) or when the opening line is neither a
	// seam nor a heading.
	Label string

	// Text is the exact section text. Concatenating the Text of
	// every section in order reproduces the split material byte
	// for byte: splitting never adds, drops, or rewrites a byte,
	// so an evidence quote verified against a section is a quote
	// of the original material.
	Text string
}

// isHeadingLine reports whether a single line (no trailing
// newline) is a Markdown ATX heading. It mirrors
// internal/flatten's isHeading rule exactly, because the
// assembled material the panel receives keeps each flatten
// block's leading heading or seam line, so the same boundaries
// are recoverable here.
func isHeadingLine(line string) bool {
	if !strings.HasPrefix(line, "#") {
		return false
	}
	i := 0
	for i < len(line) && line[i] == '#' {
		i++
	}
	if i == 0 || i > 6 {
		return false
	}
	return i < len(line) && line[i] == ' '
}

// seamPath extracts the path from a file seam line, if the line is
// one. It mirrors internal/flatten's fileSeamPath rule exactly:
//
//	===== FILE: path/to/file.go =====
//	--- FILE: path/to/file.go ---
func seamPath(line string) (string, bool) {
	trimmed := strings.TrimSpace(line)
	const marker = "FILE:"
	idx := strings.Index(trimmed, marker)
	if idx < 0 {
		return "", false
	}
	if !strings.HasPrefix(trimmed, "=====") && !strings.HasPrefix(trimmed, "---") {
		return "", false
	}
	rest := strings.TrimSpace(trimmed[idx+len(marker):])
	rest = strings.Trim(rest, "=- ")
	if rest == "" {
		return "", false
	}
	return rest, true
}

// sectionLabel names a section from its first line: the seam path
// when the section opens on a file seam, the heading text when it
// opens on an ATX heading, and empty otherwise.
func sectionLabel(text string) string {
	first := text
	if i := strings.IndexByte(text, '\n'); i >= 0 {
		first = text[:i]
	}
	first = strings.TrimRight(first, "\r")
	if p, ok := seamPath(first); ok {
		return p
	}
	if isHeadingLine(first) {
		return strings.TrimSpace(first)
	}
	return ""
}

// splitUnits cuts material into block units at seam and ATX
// heading lines, the same boundaries flatten cut on. A boundary
// line starts a new unit that includes the line itself; the text
// before the first boundary (a preamble or a plain opening) is
// the first unit. Units are never empty.
func splitUnits(material string) []string {
	var units []string
	var cur strings.Builder
	flush := func() {
		if cur.Len() > 0 {
			units = append(units, cur.String())
			cur.Reset()
		}
	}
	for _, line := range strings.SplitAfter(material, "\n") {
		if line == "" {
			continue
		}
		trimmed := strings.TrimRight(line, "\r\n")
		if _, ok := seamPath(trimmed); ok || isHeadingLine(trimmed) {
			flush()
		}
		cur.WriteString(line)
	}
	flush()
	return units
}

// splitAtRune splits s so the head holds exactly n runes (or all
// of s, when s is shorter). The cut always lands on a rune
// boundary.
func splitAtRune(s string, n int) (head, tail string) {
	count := 0
	for i := range s {
		if count == n {
			return s[:i], s[i:]
		}
		count++
	}
	return s, ""
}

// declStart reports whether a line (no trailing newline)
// opens a top-level declaration: it begins at column zero
// with a declaration keyword of one of the languages the
// workbench judges, or opens with a decorator. Indented
// lines never open one: a declaration seam is a place a
// reader would agree a new top-level thing begins.
func declStart(line string) bool {
	if line == "" || line[0] == ' ' || line[0] == '\t' {
		return false
	}
	for _, kw := range declKeywords {
		if strings.HasPrefix(line, kw) {
			return true
		}
	}
	return line[0] == '@'
}

// declKeywords are the column-zero openers of top-level
// declarations across the judged languages (Go, Rust,
// Python, JS/TS, Java, C family). The list is a heuristic
// seam finder, not a parser: a miss only means the older
// line-boundary split handles that unit, never a wrong cut
// inside a declaration the list did recognize.
var declKeywords = []string{
	"func ", "func(", "type ", "var ", "const ", "package ",
	"pub ", "fn ", "impl ", "struct ", "enum ", "trait ", "mod ",
	"def ", "class ", "async def ",
	"function ", "export ", "let ", "interface ", "namespace ",
	"public ", "private ", "static ", "void ", "int ", "defn ",
}

// declSegments cuts one block unit into segments at
// top-level declaration seams: a segment opens at a
// declaration-start line, or right after a column-zero
// closing brace that ends the previous declaration, and
// runs to the next seam. Splitting between segments never
// lands inside a function; splitting inside one segment
// (a single declaration larger than the cap) still can,
// and falls back to line boundaries there.
func declSegments(unit string) []string {
	var segments []string
	var cur strings.Builder
	flush := func() {
		if cur.Len() > 0 {
			segments = append(segments, cur.String())
			cur.Reset()
		}
	}
	prevClose := false
	for _, line := range strings.SplitAfter(unit, "\n") {
		if line == "" {
			continue
		}
		trimmed := strings.TrimRight(line, "\r\n")
		if cur.Len() > 0 && (declStart(trimmed) || prevClose) {
			flush()
		}
		cur.WriteString(line)
		t := strings.TrimSpace(trimmed)
		prevClose = t == "}" || t == "};" || t == "})"
	}
	flush()
	return segments
}

// splitOversized breaks one unit that exceeds the cap into pieces
// no larger than the cap: first at top-level declaration
// seams (TODO T-H.26 pattern 7: a chunk boundary should
// never land inside a function when a declaration seam is
// available), then at line boundaries inside a declaration
// that alone exceeds the cap, and a single line still over
// the cap is hard-cut on rune boundaries. Every piece is an
// exact substring and the pieces concatenate back to the
// unit.
func splitOversized(unit string, maxChars int) []string {
	var pieces []string
	for _, seg := range declSegments(unit) {
		if utf8.RuneCountInString(seg) <= maxChars {
			pieces = append(pieces, seg)
			continue
		}
		pieces = append(pieces, splitOversizedLines(seg, maxChars)...)
	}
	return pieces
}

// splitOversizedLines is the pre-pattern-7 line splitter,
// kept for the one case declaration seams cannot help: a
// single declaration larger than the cap.
func splitOversizedLines(unit string, maxChars int) []string {
	var pieces []string
	for _, line := range strings.SplitAfter(unit, "\n") {
		if line == "" {
			continue
		}
		if utf8.RuneCountInString(line) <= maxChars {
			pieces = append(pieces, line)
			continue
		}
		rest := line
		for utf8.RuneCountInString(rest) > maxChars {
			head, tail := splitAtRune(rest, maxChars)
			pieces = append(pieces, head)
			rest = tail
		}
		if rest != "" {
			pieces = append(pieces, rest)
		}
	}
	return pieces
}

// SplitSections splits material into sections of at most
// maxChars characters (runes); a non-positive maxChars means
// DefaultMaxSectionChars.
// Split rule, in order:
//  1. Material that fits in one section comes back as exactly one
//     section whose Text is the material byte for byte. This is
//     the small-input guarantee the chunked panel dispatch relies
//     on: nothing about a one-section run differs from an
//     unchunked run.
//  2. Otherwise the material is cut into block units on file seam
//     lines and ATX heading lines (the flatten block boundaries,
//     which survive assembly as block-leading lines), and units
//     are packed greedily into sections up to the cap, so a
//     section normally holds whole blocks and every quote's
//     context stays inside one section.
//  3. A single unit larger than the cap is split further at
//     top-level declaration seams first (never inside a
//     function when a seam is available), then at line
//     boundaries inside an oversized declaration, and a
//     single line larger than the cap is hard-cut on rune
//     boundaries.
//
// In every case the sections concatenate back to the material
// byte for byte, and no section exceeds the cap.
func SplitSections(material string, maxChars int) []Section {
	if maxChars <= 0 {
		maxChars = DefaultMaxSectionChars
	}
	if utf8.RuneCountInString(material) <= maxChars {
		return []Section{{Index: 0, Label: sectionLabel(material), Text: material}}
	}
	var pieces []string
	for _, unit := range splitUnits(material) {
		if utf8.RuneCountInString(unit) <= maxChars {
			pieces = append(pieces, unit)
		} else {
			pieces = append(pieces, splitOversized(unit, maxChars)...)
		}
	}
	var sections []Section
	var cur strings.Builder
	curRunes := 0
	flush := func() {
		if cur.Len() == 0 {
			return
		}
		text := cur.String()
		sections = append(sections, Section{
			Index: len(sections),
			Label: sectionLabel(text),
			Text:  text,
		})
		cur.Reset()
		curRunes = 0
	}
	for _, p := range pieces {
		n := utf8.RuneCountInString(p)
		if curRunes > 0 && curRunes+n > maxChars {
			flush()
		}
		cur.WriteString(p)
		curRunes += n
	}
	flush()
	return sections
}

// splitFileUnits cuts material into units at file seam lines
// only (see seamPath): a seam line opens a new unit that
// includes the line itself, and the text before the first
// seam (a preamble) is the first unit. Unlike splitUnits it
// never cuts at ATX headings: inside a repository text copy
// a heading is file content, not a file boundary.
func splitFileUnits(material string) []string {
	var units []string
	var cur strings.Builder
	flush := func() {
		if cur.Len() > 0 {
			units = append(units, cur.String())
			cur.Reset()
		}
	}
	for _, line := range strings.SplitAfter(material, "\n") {
		if line == "" {
			continue
		}
		trimmed := strings.TrimRight(line, "\r\n")
		if _, ok := seamPath(trimmed); ok {
			flush()
		}
		cur.WriteString(line)
	}
	flush()
	return units
}

// SplitSectionsByFile splits material into one section per
// file for the chunked panel's per-file mode (release
// 1.13.0): the split runs on file seam lines only, every
// file becomes exactly one section when it fits under the
// cap, and a file larger than the cap is split further by
// the same declaration-seam machinery SplitSections uses,
// its pieces becoming consecutive sections of that file
// alone. Sections are never packed across a file boundary:
// the model study (2026-11-18) showed one file per call is
// what unlocks a local judge's recall, because the critic's
// whole attention lands on the one file its evidence quotes
// must come from. Material with no file seams has no files
// to split on and falls back to SplitSections unchanged.
// In every case the sections concatenate back to the
// material byte for byte, and no section exceeds the cap.
func SplitSectionsByFile(material string, maxChars int) []Section {
	if maxChars <= 0 {
		maxChars = DefaultMaxSectionChars
	}
	units := splitFileUnits(material)
	if len(units) < 2 {
		return SplitSections(material, maxChars)
	}
	var sections []Section
	add := func(text string) {
		sections = append(sections, Section{
			Index: len(sections),
			Label: sectionLabel(text),
			Text:  text,
		})
	}
	for _, unit := range units {
		if utf8.RuneCountInString(unit) <= maxChars {
			add(unit)
			continue
		}
		for _, piece := range splitOversized(unit, maxChars) {
			add(piece)
		}
	}
	return sections
}

// RunnerFactory builds the Runner for one (section, pass) unit
// of a chunked panel run. The runner it returns must present
// THAT pass's view of the section to its critics (the call
// site's builder frames the material the pass hands it, exactly
// as it frames a whole run today), because the evidence gate
// verifies quotes against the text the critic actually saw.
//
// RunPanelChunked calls the factory sequentially, one unit at
// a time, on its own goroutine: a factory may append to shared
// call-site state (the workbench collects one token recorder
// per unit build this way) without locking.
type RunnerFactory func(sec Section, pass Pass) (Runner, error)

// RunPanelChunked runs the five-critic panel over opts.Material
// section by section and merges the results into one
// []CriticResult in critic ID order, the same shape RunPanel
// returns. With Options.FileSections set, the sections are
// one file each (SplitSectionsByFile) instead of size-packed
// sections, and the dispatch and merge diag lines name the
// split that ran.
//
// Each (section, pass) unit runs through RunPanel itself (via
// RunPass) with the pass's view of the section as the material,
// so the fencing (applied by the call site's runner builder to
// the material it is handed) and the quote-verifying evidence
// gate (which checks every quote against the text the critic
// actually saw) are literally the same code path as an unchunked
// run. A quote that exists in the whole material but NOT in the
// finding's own section drops, exactly like a fabricated quote.
//
// The unit of work is the (section, pass) pair: the judging
// profile (opts.Profile) is sliced into lens passes by
// PlanPasses, and every section is judged once per pass, so each
// critic call carries one lens family's rulebook slice instead
// of the whole book. The profile gate fires per unit exactly as
// it does on an unchunked run, and RunPass narrows each unit's
// findings to the pass's lenses on top of it. Sections and
// passes run sequentially; the five critics inside each unit run
// concurrently as usual (bounded by opts.Concurrency, which is
// threaded through to every per-unit RunPanel call).
// Sequential units keep the merge deterministic and the
// factory contract lock-free; the price is wall-clock time on
// very large inputs, which callers bound with their context.
//
// Merged findings carry Finding.Section, the 1-based section
// index (the pass is schedule, not provenance: a finding belongs
// to the section it quotes). Per-critic errors join across units
// into that critic's Err, and the returned error joins every
// unit's failure, mirroring RunPanel's convention of returning
// the successful results alongside a joined error. A factory
// error for one unit is recorded and the remaining units still
// run, so one bad unit build cannot silently void the rest of
// a large run.
//
// When the material fits in one section and the profile's plan
// holds exactly one pass, this is exactly one RunPanel call over
// the whole material with a runner the factory built from a
// section whose Text is the material byte for byte: same calls,
// same gating, same outputs as calling RunPanel directly.
func RunPanelChunked(ctx context.Context, factory RunnerFactory, opts Options) ([]CriticResult, error) {
	if factory == nil {
		return nil, errors.New("panel: runner factory is nil")
	}
	log := opts.Log
	if log == nil {
		log = diag.Discard("panel")
	}
	maxChars := opts.MaxSectionChars
	if maxChars <= 0 {
		maxChars = DefaultMaxSectionChars
	}
	splitMode := "sections"
	var sections []Section
	if opts.FileSections {
		splitMode = "files"
		sections = SplitSectionsByFile(opts.Material, maxChars)
	} else {
		sections = SplitSections(opts.Material, maxChars)
	}
	plan := PlanPasses(opts.Profile)
	if len(sections) > 1 {
		log.Info("panel", "panel_chunked_run",
			"material split into sections and lens passes for chunked panel dispatch",
			"sections", len(sections),
			"passes", len(plan.Passes),
			"split", splitMode,
			"max_section_chars", maxChars,
			"material_chars", utf8.RuneCountInString(opts.Material))
		if opts.FileSections {
			for _, sec := range sections {
				log.Info("panel", "panel_chunked_file",
					"one file section dispatched for chunked panel judging",
					"section", sec.Index+1,
					"file", sec.Label,
					"chars", utf8.RuneCountInString(sec.Text))
			}
		}
	}
	critics := BuildPanel()
	if len(opts.CriticIDs) > 0 {
		// Restricted run (see Options.CriticIDs): the merged
		// results cover exactly the named critics, indexed the
		// same way the per-section results below arrive (RunPanel
		// returns its restricted set in the same order).
		byID := make(map[int]Critic, len(critics))
		for _, c := range critics {
			byID[c.ID] = c
		}
		subset := make([]Critic, 0, len(opts.CriticIDs))
		seen := make(map[int]bool, len(opts.CriticIDs))
		for _, id := range opts.CriticIDs {
			c, ok := byID[id]
			if !ok {
				return nil, fmt.Errorf("panel: critic id %d is outside 1..%d", id, PanelSize)
			}
			if !seen[id] {
				seen[id] = true
				subset = append(subset, c)
			}
		}
		critics = subset
	}
	merged := make([]CriticResult, len(critics))
	for i, c := range critics {
		merged[i].Critic = c
	}
	// Progress aggregation: RunPanel reports each unit's starts
	// and returns as 0-of-1 and 1-of-1; the chunked layer owns
	// the unit count (sections times passes), so it rewrites
	// those reports into each critic's true share of the whole
	// run before they reach the caller's callback. Starts
	// forward at once with the critic's completed count so far;
	// a return advances it by one unit.
	totalUnits := len(sections) * len(plan.Passes)
	progress := opts.Progress
	var progressMu sync.Mutex
	completed := map[int]int{}
	criticFailed := map[int]bool{}
	sectionProgress := func(ev CriticProgress) {
		if progress == nil {
			return
		}
		progressMu.Lock()
		defer progressMu.Unlock()
		if ev.Started {
			progress(CriticProgress{
				CriticID: ev.CriticID, Started: true,
				CompletedSections: completed[ev.CriticID],
				TotalSections:     totalUnits,
				Failed:            criticFailed[ev.CriticID],
			})
			return
		}
		completed[ev.CriticID]++
		if ev.Failed {
			criticFailed[ev.CriticID] = true
		}
		progress(CriticProgress{
			CriticID:          ev.CriticID,
			CompletedSections: completed[ev.CriticID],
			TotalSections:     totalUnits,
			Failed:            criticFailed[ev.CriticID],
		})
	}
	var errs []error
	for _, sec := range sections {
		if err := ctx.Err(); err != nil {
			errs = append(errs, fmt.Errorf("panel: section %d: %w", sec.Index+1, err))
			break
		}
		for _, pass := range plan.Passes {
			runner, err := factory(sec, pass)
			if err != nil {
				errs = append(errs, fmt.Errorf("panel: build runner for section %d pass %s: %w", sec.Index+1, pass.Name, err))
				continue
			}
			// The checkpoint callback fires inside RunPanel with
			// findings gated to the profile but not yet narrowed
			// to this pass. A caller that persists from the
			// callback must never store a finding this pass will
			// narrow out of its results, or the stored record and
			// the merged results disagree. The chunked layer is
			// the one place that knows the pass, so it narrows
			// here: the caller's callback receives exactly the
			// findings RunPass returns for this unit, with the
			// narrowing drops folded into the drop counts.
			onCheckpoint := opts.OnCheckpoint
			if onCheckpoint != nil {
				caller, p := opts.OnCheckpoint, pass
				onCheckpoint = func(criticID int, kept []Finding, drops map[DropReason]int, dropped []DroppedFinding) {
					keptN, narrowDrops, narrowDropped := p.NarrowDetailed(kept)
					if len(narrowDrops) > 0 {
						folded := make(map[DropReason]int, len(drops)+len(narrowDrops))
						for reason, n := range drops {
							folded[reason] = n
						}
						for reason, n := range narrowDrops {
							folded[reason] += n
						}
						drops = folded
					}
					if len(narrowDropped) > 0 {
						dropped = append(dropped, narrowDropped...)
					}
					caller(criticID, keptN, drops, dropped)
				}
			}
			results, perr := RunPass(ctx, pass, sec, runner, Options{
				Log:          log,
				Concurrency:  opts.Concurrency,
				Rulebook:     opts.Rulebook,
				Profile:      opts.Profile,
				Progress:     sectionProgress,
				CriticIDs:    opts.CriticIDs,
				OnCheckpoint: onCheckpoint,
			})
			if perr != nil {
				errs = append(errs, fmt.Errorf("panel: section %d: %w", sec.Index+1, perr))
			}
			for i, r := range results {
				if r.Err == nil && opts.Coverage != nil {
					opts.Coverage.Record(CoverageReceipt{
						Section: sec.Index + 1, Pass: pass.Name,
						Critic: r.Critic.ID, Findings: len(r.Findings),
					})
				}
				if r.Err != nil {
					merged[i].Err = errors.Join(merged[i].Err,
						fmt.Errorf("section %d: %w", sec.Index+1, r.Err))
				}
				for _, f := range r.Findings {
					f.Section = sec.Index + 1
					merged[i].Findings = append(merged[i].Findings, f)
				}
				for reason, n := range r.Drops {
					if merged[i].Drops == nil {
						merged[i].Drops = map[DropReason]int{}
					}
					merged[i].Drops[reason] += n
				}
				for _, d := range r.Dropped {
					d.Finding.Section = sec.Index + 1
					merged[i].Dropped = append(merged[i].Dropped, d)
				}
			}
		}
	}
	if opts.Coverage != nil {
		passNames := make([]string, 0, len(plan.Passes))
		for _, p := range plan.Passes {
			passNames = append(passNames, p.Name)
		}
		criticIDs := make([]int, 0, len(critics))
		for _, c := range critics {
			criticIDs = append(criticIDs, c.ID)
		}
		if gaps := opts.Coverage.Gaps(len(sections), passNames, criticIDs); len(gaps) > 0 {
			log.Refuse("panel", "coverage_incomplete", "material sections were never judged by every seated critic; the run's coverage receipts have gaps",
				"gaps", len(gaps),
				"first_gap_section", gaps[0].Section,
				"first_gap_pass", gaps[0].Pass,
				"first_gap_critic", gaps[0].Critic)
			errs = append(errs, &CoverageError{Gaps: gaps})
		}
	}
	if len(sections) > 1 {
		mergedFindings := 0
		for _, r := range merged {
			mergedFindings += len(r.Findings)
		}
		log.Info("panel", "panel_chunked_merge",
			"chunked panel section results merged into one result set",
			"split", splitMode,
			"sections", len(sections),
			"passes", len(plan.Passes),
			"findings", mergedFindings)
	}
	if len(errs) > 0 {
		return merged, errors.Join(errs...)
	}
	return merged, nil
}
