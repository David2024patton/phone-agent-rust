package repostate

import (
	"fmt"
	"os"
	"path/filepath"
	"sort"
	"strconv"
	"strings"
	"time"
	"unicode/utf8"

	"criticworkbench/internal/config"
)

// The living project brief (Wave 2 Lane L, 2026-12-09):
// markdown-shaped text stored in the repo's state record.
//
// Seeding: at the first run, the brief is built from what
// the checkout already carries (the repo's docs/RULES.md,
// docs/MAP.md, the relational map's summary, and STATUS or
// STATUS.md when present). Each source is named in the
// brief with whether it was found; a missing source is
// stated as missing, never filled with invented content.
// Found sources ride as verbatim excerpts capped by
// config's RepoBriefPieceBytes, with the cut marked.
//
// Closing: every closed run appends one dated entry (the
// run id, the range checked, the verdict, the surviving
// finding counts by severity, and the decisions the run
// record carries). The brief is capped by config's
// RepoBriefBudgetBytes: past the budget, the oldest middle
// entries fold into a one-line summary naming how many
// entries folded and the run and date range they spanned
// (the Lane 6 trim shape), never silently dropped.

// briefSource is one standing document the seed reads from
// the checkout, in brief order. Alt names a fallback path
// tried when the primary is absent.
type briefSource struct {
	Label string
	Path  string
	Alt   string
}

// BriefSources are the standing documents a brief seeds
// from, in the order they appear in the brief.
var BriefSources = []briefSource{
	{Label: "docs/RULES.md", Path: "docs/RULES.md"},
	{Label: "docs/MAP.md", Path: "docs/MAP.md"},
	{Label: "docs/relational-map/INVENTORY.md (the relational map summary)", Path: "docs/relational-map/INVENTORY.md"},
	{Label: "STATUS.md", Path: "STATUS.md", Alt: "STATUS"},
}

const (
	briefBaselinePrefix  = "Baseline commit: "
	briefWatermarkPrefix = "Watermark commit: "
	briefHistoryHeading  = "## Run history"
	briefFoldPrefix      = "_Folded run entries: "
	briefEntryPrefix     = "### Run "
)

// SeedBrief builds the brief for a repo's first run from
// the checkout at dir. pieceBytes caps each source excerpt
// (config's RepoBriefPieceBytes); a non-positive cap means
// the config default, config.DefaultRepoBriefPieceBytes.
func SeedBrief(dir, repoKey string, pieceBytes int, now time.Time) string {
	if pieceBytes <= 0 {
		pieceBytes = config.DefaultRepoBriefPieceBytes
	}
	var b strings.Builder
	fmt.Fprintf(&b, "# Project brief: %s\n\n", repoKey)
	fmt.Fprintf(&b, "Seeded by the Critic Workbench at this repo's first pack-fed run (%s). ", now.UTC().Format(time.RFC3339))
	b.WriteString("This brief is the panel's standing context: on every pack-fed run it is placed ahead of the audit pack, so read it first and drill into the pack for detail. ")
	b.WriteString("It is a living document: every closed run appends an entry under Run history, and the oldest middle entries fold into a summary line when the brief outgrows its budget.\n\n")
	b.WriteString(briefBaselinePrefix + "(set when the first run closes)\n")
	b.WriteString(briefWatermarkPrefix + "(set when the first run closes)\n\n")
	b.WriteString("## Standing sources\n\n")
	for _, src := range BriefSources {
		text, name, found := readBriefSource(dir, src)
		if !found {
			fmt.Fprintf(&b, "### %s (missing: not present in the checkout)\n\n", src.Label)
			continue
		}
		fmt.Fprintf(&b, "### %s (found, from %s)\n\n", src.Label, name)
		excerpt, cut := capPiece(text, pieceBytes)
		b.WriteString(excerpt)
		if !strings.HasSuffix(excerpt, "\n") {
			b.WriteString("\n")
		}
		if cut {
			fmt.Fprintf(&b, "\n[excerpt cut at %d bytes by the brief piece budget]\n", pieceBytes)
		}
		b.WriteString("\n")
	}
	b.WriteString(briefHistoryHeading + "\n\n")
	return b.String()
}

// readBriefSource reads one standing source from the
// checkout, trying the alternate path when the primary is
// absent. It returns the text, the path that answered, and
// whether either was found.
func readBriefSource(dir string, src briefSource) (string, string, bool) {
	for _, rel := range []string{src.Path, src.Alt} {
		if rel == "" {
			continue
		}
		raw, err := os.ReadFile(filepath.Join(dir, filepath.FromSlash(rel)))
		if err == nil {
			return string(raw), rel, true
		}
	}
	return "", "", false
}

// capPiece cuts text at the piece cap on a rune boundary,
// reporting whether it cut.
func capPiece(text string, cap int) (string, bool) {
	if cap <= 0 || len(text) <= cap {
		return text, false
	}
	cut := text[:cap]
	for len(cut) > 0 && !utf8.ValidString(cut) {
		cut = cut[:len(cut)-1]
	}
	return cut, true
}

// CloseEntry is one run's close facts, rendered into the
// brief at landing.
type CloseEntry struct {
	RunID   string
	At      time.Time
	Range   string // "full", or "<base>..<head>", with " (no changes)" on an empty diff
	Verdict string // the run's stored verdict word; empty renders as no verdict recorded
	Basis   string // the decisions the run record carries (its verdict basis)
	// FindingsTotal is the surviving finding count at
	// close; SeverityCounts breaks it down by severity.
	FindingsTotal  int
	SeverityCounts map[string]int
}

// RenderCloseEntry renders one close entry in the brief's
// entry shape. The basis is capped at the piece budget with
// the cut marked, like a seed excerpt.
func RenderCloseEntry(e CloseEntry, pieceBytes int) string {
	if pieceBytes <= 0 {
		pieceBytes = config.DefaultRepoBriefPieceBytes
	}
	var b strings.Builder
	fmt.Fprintf(&b, "%s%s (%s)\n\n", briefEntryPrefix, e.RunID, e.At.UTC().Format(time.RFC3339))
	fmt.Fprintf(&b, "- Range checked: %s\n", e.Range)
	verdict := e.Verdict
	if strings.TrimSpace(verdict) == "" {
		verdict = "no verdict recorded"
	}
	fmt.Fprintf(&b, "- Verdict: %s\n", verdict)
	fmt.Fprintf(&b, "- Findings at close: %d total", e.FindingsTotal)
	if counts := renderSeverityCounts(e.SeverityCounts); counts != "" {
		fmt.Fprintf(&b, ": %s", counts)
	}
	b.WriteString("\n")
	basis := strings.TrimSpace(e.Basis)
	if basis == "" {
		b.WriteString("- Decisions: none recorded on the run record\n")
	} else {
		capped, cut := capPiece(basis, pieceBytes)
		fmt.Fprintf(&b, "- Decisions: %s", capped)
		if cut {
			fmt.Fprintf(&b, " [cut at %d bytes by the brief piece budget]", pieceBytes)
		}
		b.WriteString("\n")
	}
	return b.String()
}

// renderSeverityCounts renders a severity breakdown in the
// standing order (critical, high, medium, low), then any
// other severities alphabetically. Zero counts are named
// for the four standing severities so the line's shape is
// stable across entries.
func renderSeverityCounts(counts map[string]int) string {
	if len(counts) == 0 {
		return ""
	}
	standing := []string{"critical", "high", "medium", "low"}
	seen := map[string]bool{}
	parts := []string{}
	for _, sev := range standing {
		parts = append(parts, fmt.Sprintf("%s %d", sev, counts[sev]))
		seen[sev] = true
	}
	var extra []string
	for sev := range counts {
		if !seen[sev] {
			extra = append(extra, sev)
		}
	}
	sort.Strings(extra)
	for _, sev := range extra {
		parts = append(parts, fmt.Sprintf("%s %d", sev, counts[sev]))
	}
	return strings.Join(parts, ", ")
}

// AppendBriefEntry appends one rendered close entry under
// the brief's Run history heading. A brief without the
// heading (a rebuilt shell always carries one; this is the
// defensive path) gains the heading first.
func AppendBriefEntry(brief, entry string) string {
	if !strings.Contains(brief, briefHistoryHeading) {
		brief = strings.TrimRight(brief, "\n") + "\n\n" + briefHistoryHeading + "\n\n"
	}
	return strings.TrimRight(brief, "\n") + "\n\n" + strings.TrimRight(entry, "\n") + "\n"
}

// SetBriefCommits rewrites the brief's baseline and
// watermark lines with the state's current commits, when
// the brief carries those lines (the seed writes them with
// placeholders).
func SetBriefCommits(brief, baseline, watermark string) string {
	lines := strings.Split(brief, "\n")
	for i, line := range lines {
		if strings.HasPrefix(line, briefBaselinePrefix) && baseline != "" {
			lines[i] = briefBaselinePrefix + baseline
		}
		if strings.HasPrefix(line, briefWatermarkPrefix) && watermark != "" {
			lines[i] = briefWatermarkPrefix + watermark
		}
	}
	return strings.Join(lines, "\n")
}

// foldSpan is the accumulated account of folded entries:
// how many, and the run and date range they spanned.
type foldSpan struct {
	count     int
	firstRun  string
	lastRun   string
	firstDate string
	lastDate  string
}

func (s *foldSpan) add(runID, date string) {
	if s.count == 0 {
		s.firstRun, s.firstDate = runID, date
	}
	s.lastRun, s.lastDate = runID, date
	s.count++
}

// addOlder folds an entry older than everything already in
// the span (the surviving first entry, folded last): it
// becomes the span's first, and the span's last stands.
func (s *foldSpan) addOlder(runID, date string) {
	if s.count == 0 {
		s.firstRun, s.firstDate = runID, date
		s.lastRun, s.lastDate = runID, date
	} else {
		s.firstRun, s.firstDate = runID, date
	}
	s.count++
}

func (s foldSpan) render() string {
	return fmt.Sprintf("%s%d earlier entries (runs %s to %s, %s to %s) were folded into this line to keep the brief inside its budget._",
		briefFoldPrefix, s.count, s.firstRun, s.lastRun, s.firstDate, s.lastDate)
}

// parseFoldSpan reads a rendered fold line back, so a later
// fold merges into the same line instead of stacking lines.
func parseFoldSpan(block string) (foldSpan, bool) {
	line := strings.TrimSpace(block)
	if !strings.HasPrefix(line, briefFoldPrefix) {
		return foldSpan{}, false
	}
	rest := strings.TrimPrefix(line, briefFoldPrefix)
	countText, rest, ok := strings.Cut(rest, " earlier entries (runs ")
	if !ok {
		return foldSpan{}, false
	}
	count, err := strconv.Atoi(countText)
	if err != nil {
		return foldSpan{}, false
	}
	firstRun, rest, ok := strings.Cut(rest, " to ")
	if !ok {
		return foldSpan{}, false
	}
	lastRun, rest, ok := strings.Cut(rest, ", ")
	if !ok {
		return foldSpan{}, false
	}
	firstDate, lastDate, ok := strings.Cut(rest, " to ")
	if !ok {
		return foldSpan{}, false
	}
	lastDate = strings.TrimSuffix(strings.TrimSpace(lastDate), ") were folded into this line to keep the brief inside its budget._")
	return foldSpan{count: count, firstRun: firstRun, lastRun: lastRun, firstDate: firstDate, lastDate: lastDate}, true
}

// splitBrief splits a brief into its head (everything
// through the Run history heading) and its history blocks:
// the fold line when present, then one block per entry. The
// second result is false when the brief carries no Run
// history heading.
func splitBrief(brief string) (string, []string, bool) {
	idx := strings.Index(brief, briefHistoryHeading)
	if idx < 0 {
		return "", nil, false
	}
	headEnd := idx + len(briefHistoryHeading)
	head := brief[:headEnd]
	rest := strings.TrimLeft(brief[headEnd:], "\n")
	if rest == "" {
		return head, nil, true
	}
	var blocks []string
	// Blocks are separated by the entry prefix at a line
	// start; the fold line, when present, is the first
	// block and carries no entry prefix.
	parts := strings.Split("\n"+rest, "\n"+briefEntryPrefix)
	for i, part := range parts {
		part = strings.Trim(part, "\n")
		if part == "" {
			continue
		}
		if i == 0 {
			blocks = append(blocks, part)
		} else {
			blocks = append(blocks, briefEntryPrefix+part)
		}
	}
	return head, blocks, true
}

// entrySpan names the run id and date a history entry
// block carries, parsed from its heading line.
func entrySpan(block string) (string, string) {
	line := block
	if idx := strings.Index(block, "\n"); idx >= 0 {
		line = block[:idx]
	}
	line = strings.TrimPrefix(line, briefEntryPrefix)
	runID, rest, ok := strings.Cut(line, " (")
	if !ok {
		return strings.TrimSpace(line), ""
	}
	return runID, strings.TrimSuffix(rest, ")")
}

// FoldBrief folds a brief down to the byte budget: the
// oldest middle entries collapse into the fold line (which
// names the count and the run and date range folded),
// keeping the head, the first entry, and the newest
// entries. When even the first entry must fold to fit, it
// folds too; the newest entry and the head always stay. A
// brief already inside the budget, or one with no foldable
// history, comes back unchanged.
func FoldBrief(brief string, budget int) string {
	if budget <= 0 || len(brief) <= budget {
		return brief
	}
	head, blocks, ok := splitBrief(brief)
	if !ok || len(blocks) == 0 {
		return brief
	}
	var span foldSpan
	haveSpan := false
	entries := blocks
	if parsed, isFold := parseFoldSpan(blocks[0]); isFold {
		span, haveSpan = parsed, true
		entries = blocks[1:]
	}
	render := func() string {
		var b strings.Builder
		b.WriteString(head)
		b.WriteString("\n\n")
		if haveSpan {
			b.WriteString(span.render())
			b.WriteString("\n\n")
		}
		for i, entry := range entries {
			if i > 0 {
				b.WriteString("\n\n")
			}
			b.WriteString(entry)
		}
		b.WriteString("\n")
		return b.String()
	}
	// Fold the oldest middle entry (index 1: the first
	// entry and the newest stay) until the brief fits or
	// only the first and newest remain.
	for len(render()) > budget && len(entries) > 2 {
		runID, date := entrySpan(entries[1])
		span.add(runID, date)
		haveSpan = true
		entries = append(entries[:1], entries[2:]...)
	}
	// Still over: the first entry folds as well, leaving
	// the head, the fold line, and the newest entry. It is
	// older than anything already in the span, so it joins
	// as the span's first.
	for len(render()) > budget && len(entries) > 1 {
		runID, date := entrySpan(entries[0])
		span.addOlder(runID, date)
		haveSpan = true
		entries = entries[1:]
	}
	return render()
}
