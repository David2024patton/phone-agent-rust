package ghreview

import (
	"sort"
	"strconv"
	"strings"
)

// AnchorCandidate is one finding that wants an inline comment:
// the file and new-side line its evidence sits on, and the
// comment body. Candidates are validated against the pull
// request's diff before posting (see FilterAnchored), because
// GitHub refuses a whole review when one comment anchors to a
// line the diff does not contain.
type AnchorCandidate struct {
	Path string
	Line int
	Body string
}

// DiffHunks is a parsed unified diff: for each file (by its
// new-side path), the set of line numbers on the RIGHT side
// that the diff adds. Only added lines are anchorable for a
// review comment; context lines exist in the diff text but
// GitHub anchors review comments to added lines reliably, so
// this package keeps the conservative set.
type DiffHunks struct {
	added map[string]map[int]bool
}

// ParseDiff parses a unified diff (the pull request diff
// format) into per-file added-line sets. Renamed files are
// keyed by their NEW path. A file deleted by the diff has no
// added lines and never appears. The "no newline at end of
// file" marker lines carry no line number and are skipped.
func ParseDiff(diff string) DiffHunks {
	h := DiffHunks{added: make(map[string]map[int]bool)}
	var curFile string
	var newLine int
	inHunk := false
	record := func(line int) {
		if curFile == "" {
			return
		}
		set, ok := h.added[curFile]
		if !ok {
			set = make(map[int]bool)
			h.added[curFile] = set
		}
		set[line] = true
	}
	for _, line := range strings.Split(diff, "\n") {
		switch {
		case strings.HasPrefix(line, "diff --git "):
			curFile = ""
			newLine = 0
			inHunk = false
			// The b/ side of the header names the new path;
			// the +++ line (or a rename) refines it below.
			if parts := strings.Split(line, " b/"); len(parts) == 2 && parts[1] != "" {
				curFile = parts[1]
			}
		case strings.HasPrefix(line, "rename to "):
			curFile = strings.TrimSpace(strings.TrimPrefix(line, "rename to "))
			inHunk = false
		case strings.HasPrefix(line, "rename from "):
			inHunk = false
		case !inHunk && strings.HasPrefix(line, "+++ "):
			p := strings.TrimSpace(strings.TrimPrefix(line, "+++ "))
			if p == "/dev/null" {
				curFile = ""
			} else {
				curFile = strings.TrimPrefix(p, "b/")
			}
		case strings.HasPrefix(line, "@@"):
			start, ok := parseHunkNewStart(line)
			if ok {
				newLine = start
				inHunk = true
			}
		case strings.HasPrefix(line, "\\"):
			// "\ No newline at end of file": no line number
			// moves on either side.
			continue
		case inHunk && strings.HasPrefix(line, "+"):
			record(newLine)
			newLine++
		case inHunk && strings.HasPrefix(line, "-"):
			// A deletion exists only on the old side; the
			// new-side counter does not move and the line
			// is never anchorable.
			continue
		case inHunk && (strings.HasPrefix(line, " ") || line == ""):
			// A context line (a bare empty line is how some
			// diff producers render an empty context line).
			newLine++
		default:
			// Any other header or metadata line ends the
			// current hunk's line accounting. File headers
			// (index lines, --- markers) reset nothing:
			// they do not own hunk state, and index lines
			// sit between the diff header and the hunks.
			// (An earlier shape spelled this as an empty
			// if over the two prefixes; the lint gate's
			// SA4017 rightly called the dead condition,
			// Lane 6 item 8, 2026-12-07.)
		}
	}
	return h
}

// parseHunkNewStart reads the new-side start line from a
// hunk header of the shape @@ -a,b +c,d @@ (the counts are
// optional; a single line is written without one).
func parseHunkNewStart(line string) (int, bool) {
	// Fields after splitting on spaces: @@, -a[,b], +c[,d], @@
	fields := strings.Fields(line)
	for _, f := range fields {
		if strings.HasPrefix(f, "+") && len(f) > 1 {
			num := strings.SplitN(strings.TrimPrefix(f, "+"), ",", 2)[0]
			n, err := strconv.Atoi(num)
			if err != nil || n <= 0 {
				return 0, false
			}
			return n, true
		}
	}
	return 0, false
}

// Has reports whether (path, line) is an added line in the diff.
func (h DiffHunks) Has(path string, line int) bool {
	set, ok := h.added[path]
	return ok && set[line]
}

// Files returns the files that carry at least one added line,
// sorted.
func (h DiffHunks) Files() []string {
	out := make([]string, 0, len(h.added))
	for f := range h.added {
		out = append(out, f)
	}
	sort.Strings(out)
	return out
}

// AddedLines returns the added line numbers for one file,
// sorted. Empty for a file the diff does not add lines to.
func (h DiffHunks) AddedLines(path string) []int {
	set := h.added[path]
	out := make([]int, 0, len(set))
	for n := range set {
		out = append(out, n)
	}
	sort.Ints(out)
	return out
}

// FilterAnchored splits candidates into the ones that can
// anchor to the diff (their path and line name an added line)
// and the ones that cannot. Order is preserved in both lists;
// the dropped findings belong in the review summary instead
// of inline, never silently lost.
func FilterAnchored(candidates []AnchorCandidate, hunks DiffHunks) (kept, dropped []AnchorCandidate) {
	kept = make([]AnchorCandidate, 0, len(candidates))
	dropped = make([]AnchorCandidate, 0)
	for _, c := range candidates {
		if hunks.Has(c.Path, c.Line) {
			kept = append(kept, c)
		} else {
			dropped = append(dropped, c)
		}
	}
	return kept, dropped
}
