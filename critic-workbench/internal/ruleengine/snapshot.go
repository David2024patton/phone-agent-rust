package ruleengine

import (
	"path"
	"strings"
)

// BuildSnapshot turns run material into a TargetSnapshot
// (spec 2.2). The material is the flattened run content: it
// splits back into files on the same seams the flatten
// package writes ("===== FILE: path =====" and the "---"
// variant). Content before the first seam, and material with
// no seams at all, becomes a single file named for the run
// kind (a pasted text run is one file; a URL run's fetched
// material rides as one file too, since the structured DOM
// capture for URL targets is a later item). A URL run's
// captured response headers ride separately, through
// BuildSnapshotWithHTTP.
//
// maxBytes caps the summed file contents: files past the cap
// are dropped whole, in order, and truncated reports true. A
// first file larger than the cap on its own is cut to the
// cap so a text run still gets a partial precheck rather
// than none.
func BuildSnapshot(runID, kind, material string, maxBytes int) (Snapshot, bool) {
	snap := Snapshot{SchemaVersion: SchemaVersion, RunID: runID, TargetKind: kind}
	type rawFile struct {
		name    string
		content string
	}
	var raws []rawFile
	curName := headName(kind)
	var cur strings.Builder
	flush := func() {
		raws = append(raws, rawFile{name: curName, content: cur.String()})
		cur.Reset()
	}
	for _, line := range strings.SplitAfter(material, "\n") {
		if p, ok := seamPath(strings.TrimRight(line, "\n")); ok {
			flush()
			curName = p
			continue
		}
		cur.WriteString(line)
	}
	flush()

	truncated := false
	total := 0
	for _, rf := range raws {
		content := rf.content
		if len(snap.Files) == 0 && strings.TrimSpace(content) == "" && len(raws) > 1 {
			continue // leading blank head before the first seam
		}
		if maxBytes > 0 && total+len(content) > maxBytes {
			if len(snap.Files) == 0 && len(content) > maxBytes {
				content = content[:maxBytes]
				truncated = true
			} else {
				truncated = true
				break
			}
		}
		total += len(content)
		snap.Files = append(snap.Files, SnapFile{
			Path:      rf.name,
			Language:  languageFor(rf.name),
			SizeBytes: len(content),
			Content:   content,
		})
	}
	if snap.Files == nil {
		snap.Files = []SnapFile{}
	}
	return snap, truncated
}

// BuildSnapshotWithHTTP is BuildSnapshot plus the target's
// captured HTTP response (the spec 2.2 http block), recorded
// by the site crawl for a URL run. The http_header primitive
// reads only this block; a nil capture is exactly
// BuildSnapshot, so repo and text runs, which never crawl,
// carry no http block and header rules evaluate to nothing
// on them, honestly. The capture is copied so the caller's
// value is never aliased into the snapshot.
func BuildSnapshotWithHTTP(runID, kind, material string, maxBytes int, httpCap *HTTPCapture) (Snapshot, bool) {
	snap, truncated := BuildSnapshot(runID, kind, material, maxBytes)
	if httpCap != nil {
		cp := *httpCap
		// Normalize the nullable collections: the engine's
		// wire types read set_cookies and headers as
		// sequences, and a nil Go slice or map marshals as
		// JSON null, which the engine refuses as an invalid
		// request (the whole precheck dies, not just the
		// header rules). A cookie-less page must evaluate
		// with empty collections, not fail to evaluate.
		if cp.Headers == nil {
			cp.Headers = map[string][]string{}
		}
		if cp.SetCookies == nil {
			cp.SetCookies = []string{}
		}
		snap.HTTP = &cp
	}
	return snap, truncated
}

// headName names the seam-less head of the material.
func headName(kind string) string {
	switch kind {
	case "url":
		return "fetched-content"
	case "repo":
		return "repo-content"
	default:
		return "inline-text"
	}
}

// seamPath extracts a path from a file seam line, mirroring
// internal/flatten's seam rule: the line must open with
// "=====" or "---" and carry a "FILE:" marker.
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

// languageFor names a language from a file extension, for
// the snapshot's informational language field.
func languageFor(name string) string {
	switch strings.ToLower(path.Ext(name)) {
	case ".go":
		return "go"
	case ".js", ".mjs":
		return "javascript"
	case ".ts":
		return "typescript"
	case ".tsx":
		return "tsx"
	case ".jsx":
		return "jsx"
	case ".html", ".htm":
		return "html"
	case ".css":
		return "css"
	case ".json":
		return "json"
	case ".md":
		return "markdown"
	case ".rs":
		return "rust"
	default:
		return ""
	}
}
