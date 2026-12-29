package packbuild

// Parsers for the two tool outputs the bundle facts are read
// from: slice_pack.py's SLICE_MANIFEST.md and verify_pack.py's
// verdict output. The formats are the scripts' own (pinned
// against the canonical scripts, not guessed): the manifest's
// per-slice sections and oversize list, and verify's
// per-pack token lines plus its VERDICT line. verify's counts
// are the bundle's per-slice token facts, because verify
// counts the real packed XML while the slicer counts source
// files it walked.

import (
	"fmt"
	"regexp"
	"strconv"
	"strings"
)

// sliceManifestSlice is one slice as the slicer's manifest
// states it.
type sliceManifestSlice struct {
	Index      int
	Config     string
	PackOutput string
	Header     string
	Files      int
	Tokens     int
}

// sliceManifestData is the parsed SLICE_MANIFEST.md.
type sliceManifestData struct {
	Counting string
	Budget   int
	Slices   []sliceManifestSlice
	Oversize []OversizeFact
}

var (
	sliceSectionRe = regexp.MustCompile(`^## Slice (\d+)\s*$`)
	oversizeLineRe = regexp.MustCompile(`^- (.+) \((\d+) tokens; budget after the slim header is \d+\)$`)
)

// parseSliceManifest parses SLICE_MANIFEST.md. A manifest
// with no slice sections parses to zero slices; the caller
// decides what that means (the build fails: no files
// matched, or everything was oversize).
func parseSliceManifest(text string) sliceManifestData {
	out := sliceManifestData{}
	var cur *sliceManifestSlice
	inOversize := false
	for _, line := range strings.Split(text, "\n") {
		if m := sliceSectionRe.FindStringSubmatch(line); m != nil {
			n, _ := strconv.Atoi(m[1])
			out.Slices = append(out.Slices, sliceManifestSlice{Index: n})
			cur = &out.Slices[len(out.Slices)-1]
			inOversize = false
			continue
		}
		if strings.HasPrefix(line, "## Oversize files") {
			inOversize = true
			cur = nil
			continue
		}
		if strings.HasPrefix(line, "## ") {
			inOversize = false
			cur = nil
			continue
		}
		trimmed := strings.TrimSpace(line)
		if inOversize {
			if m := oversizeLineRe.FindStringSubmatch(trimmed); m != nil {
				tokens, _ := strconv.Atoi(m[2])
				out.Oversize = append(out.Oversize, OversizeFact{Path: m[1], Tokens: tokens})
			}
			continue
		}
		if cur == nil {
			switch {
			case strings.HasPrefix(trimmed, "- Counting:"):
				out.Counting = strings.TrimSpace(strings.TrimPrefix(trimmed, "- Counting:"))
			case strings.HasPrefix(trimmed, "- Budget per slice:"):
				fmt.Sscanf(trimmed, "- Budget per slice: %d tokens", &out.Budget)
			}
			continue
		}
		switch {
		case strings.HasPrefix(trimmed, "- Config:"):
			cur.Config = strings.TrimSpace(strings.TrimPrefix(trimmed, "- Config:"))
		case strings.HasPrefix(trimmed, "- Pack output:"):
			cur.PackOutput = strings.TrimSpace(strings.TrimPrefix(trimmed, "- Pack output:"))
		case strings.HasPrefix(trimmed, "- Header:"):
			value := strings.TrimSpace(strings.TrimPrefix(trimmed, "- Header:"))
			if strings.HasPrefix(value, "slim") {
				cur.Header = "slim"
			} else {
				cur.Header = "full"
			}
		case strings.HasPrefix(trimmed, "- Files:"):
			fmt.Sscanf(trimmed, "- Files: %d", &cur.Files)
		case strings.HasPrefix(trimmed, "- Counted tokens (header included):"):
			fmt.Sscanf(trimmed, "- Counted tokens (header included): %d", &cur.Tokens)
		}
	}
	return out
}

// verifyFileFact is one pack's line in verify_pack's output.
type verifyFileFact struct {
	Path   string
	Tokens int
	Passed bool
}

// verifyOutcome is the parsed verify_pack run.
type verifyOutcome struct {
	Verdict  string
	Counting string
	Files    []verifyFileFact
}

var (
	verifyCountingRe = regexp.MustCompile(`^Token counting: (\w+)`)
	verifyFileRe     = regexp.MustCompile(`^(.+): (\d+) tokens, budget (\d+), (PASS|FAIL)$`)
	verifyVerdictRe  = regexp.MustCompile(`^VERDICT: (PASS|FAIL|ERROR)`)
)

// parseVerifyOutput parses verify_pack.py's stdout.
func parseVerifyOutput(text string) verifyOutcome {
	out := verifyOutcome{}
	for _, line := range strings.Split(text, "\n") {
		line = strings.TrimSpace(line)
		if m := verifyCountingRe.FindStringSubmatch(line); m != nil {
			out.Counting = m[1]
			continue
		}
		if m := verifyFileRe.FindStringSubmatch(line); m != nil {
			tokens, _ := strconv.Atoi(m[2])
			out.Files = append(out.Files, verifyFileFact{Path: m[1], Tokens: tokens, Passed: m[4] == "PASS"})
			continue
		}
		if m := verifyVerdictRe.FindStringSubmatch(line); m != nil {
			out.Verdict = m[1]
		}
	}
	return out
}

// totalTokensRe reads Repomix's own summary total when a run
// prints one.
var totalTokensRe = regexp.MustCompile(`Total Tokens:\s*([0-9][0-9,]*)`)

// repomixTotalTokens extracts the total token count from a
// Repomix run's combined output, or -1 when the run printed
// no readable total.
func repomixTotalTokens(text string) int {
	m := totalTokensRe.FindStringSubmatch(text)
	if m == nil {
		return -1
	}
	n, err := strconv.Atoi(strings.ReplaceAll(m[1], ",", ""))
	if err != nil {
		return -1
	}
	return n
}
