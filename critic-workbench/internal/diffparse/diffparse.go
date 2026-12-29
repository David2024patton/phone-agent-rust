// Package diffparse parses unified diffs (the GitHub API's
// diff media type) into per-file summaries: which file each
// hunk belongs to, the new-side line numbers the added lines
// land on, and how many hunks the file carries. It is pure
// text work with no I/O, so the diff run fetcher and any
// later review poster share one parser shape.
//
// This package exists because internal/ghreview (the GitHub
// review posting lane) had not landed when diff runs were
// built; ghreview should adopt this parser rather than grow
// a second one.
package diffparse

import (
	"strconv"
	"strings"
)

// FileDiff is one file's slice of a unified diff. Path is
// the old-side path and NewPath the new-side path; they
// differ on a rename, and NewPath is empty for a deleted
// file (a deletion has no new side, so it can carry no
// added lines). AddedLines holds the new-side line numbers
// of every "+" line, the set a finding's line must sit in
// for an inline review comment to anchor to it.
type FileDiff struct {
	Path       string
	NewPath    string
	AddedLines map[int]bool
	Hunks      int
}

// DisplayPath is the path readers should name for this
// file: the new path when the file still exists on the new
// side, else the old path (a deleted file is named by what
// it was).
func (f FileDiff) DisplayPath() string {
	if f.NewPath != "" {
		return f.NewPath
	}
	return f.Path
}

// Parse reads a unified diff and returns one FileDiff per
// file, in the order the files appear. Text that is not a
// diff yields no files, never an error: the caller's cap
// and emptiness checks decide what an empty parse means.
func Parse(text string) []FileDiff {
	var files []FileDiff
	var cur *FileDiff
	newLine := 0
	inHunk := false
	flush := func() {
		if cur != nil {
			files = append(files, *cur)
			cur = nil
		}
	}
	for _, line := range strings.Split(text, "\n") {
		switch {
		case strings.HasPrefix(line, "diff --git "):
			flush()
			inHunk = false
			cur = &FileDiff{AddedLines: map[int]bool{}}
			// The header carries both paths: "diff --git
			// a/old b/new". Quoted paths with spaces are a
			// Git feature the API diff media type does not
			// produce for the repos this serves; the ---
			// and +++ lines below refine the paths anyway.
			rest := strings.TrimPrefix(line, "diff --git ")
			if parts := strings.SplitN(rest, " ", 2); len(parts) == 2 {
				cur.Path = stripDiffPrefix(parts[0])
				cur.NewPath = stripDiffPrefix(parts[1])
			}
		case cur == nil:
			continue
		case strings.HasPrefix(line, "--- "):
			p := strings.TrimSpace(strings.TrimPrefix(line, "--- "))
			if p == "/dev/null" {
				cur.Path = ""
			} else {
				cur.Path = stripDiffPrefix(p)
			}
			inHunk = false
		case strings.HasPrefix(line, "+++ "):
			p := strings.TrimSpace(strings.TrimPrefix(line, "+++ "))
			if p == "/dev/null" {
				cur.NewPath = ""
			} else {
				cur.NewPath = stripDiffPrefix(p)
			}
			inHunk = false
		case strings.HasPrefix(line, "@@"):
			// Hunk header: "@@ -oldStart,oldCount +newStart,newCount @@".
			// Only the new-side start matters: added lines
			// count upward from it.
			cur.Hunks++
			inHunk = true
			newLine = hunkNewStart(line)
		case !inHunk:
			continue
		case strings.HasPrefix(line, "\\"):
			// "\ No newline at end of file": a marker about
			// the previous line, never a line itself.
			continue
		case strings.HasPrefix(line, "+"):
			cur.AddedLines[newLine] = true
			newLine++
		case strings.HasPrefix(line, "-"):
			// A removed line occupies no new-side line.
		default:
			// A context line (leading space) or a bare
			// empty line (some producers strip the space
			// on empty context lines): both advance the
			// new-side counter.
			newLine++
		}
	}
	flush()
	return files
}

// hunkNewStart extracts the new-side start line from a hunk
// header. A malformed header yields 0, which keeps added
// line numbers wrong-but-contained rather than panicking.
func hunkNewStart(line string) int {
	// Find the "+N" token after the closing of the old range.
	plus := strings.Index(line, "+")
	if plus < 0 {
		return 0
	}
	rest := line[plus+1:]
	end := 0
	for end < len(rest) && rest[end] >= '0' && rest[end] <= '9' {
		end++
	}
	if end == 0 {
		return 0
	}
	n, err := strconv.Atoi(rest[:end])
	if err != nil {
		return 0
	}
	return n
}

// stripDiffPrefix removes the a/ or b/ prefix git puts on
// diff paths. A path without the prefix passes through.
func stripDiffPrefix(p string) string {
	if strings.HasPrefix(p, "a/") || strings.HasPrefix(p, "b/") {
		return p[2:]
	}
	return p
}
