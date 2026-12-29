// Package inventory classifies a list of file paths into a
// language and kind inventory for a route or source.
//
// Classification is pure path work: no file is opened, so an
// inventory can be built from any path list a fetcher produced.
// Binary and vendor paths are excluded by Build, reusing the
// flatten package exclusion for binary formats so the two
// packages never disagree on what counts as text.
package inventory

import (
	"fmt"
	"sort"
	"strings"

	"criticworkbench/internal/flatten"
	"criticworkbench/internal/store"
)

// segmentsOf returns the lowercased slash separated parts of p.
func segmentsOf(p string) []string {
	lower := strings.ToLower(strings.ReplaceAll(p, "\\", "/"))
	return strings.Split(lower, "/")
}

// extOf returns the extension of a basename: the suffix from the
// last dot, including the dot. A leading dot file such as
// ".gitignore" has no extension: its leading dot is part of the
// name, not an extension separator.
func extOf(basename string) string {
	idx := strings.LastIndex(basename, ".")
	if idx <= 0 {
		return ""
	}
	return basename[idx:]
}

// docLanguage is the README family language rule: markdown when
// the extension is a markdown extension, other otherwise.
func docLanguage(ext string) string {
	if ext == ".md" || ext == ".markdown" {
		return "markdown"
	}
	return "other"
}

// languageByExtension maps an extension to a language key.
func languageByExtension(ext string) string {
	switch ext {
	case ".go":
		return "go"
	case ".rs":
		return "rust"
	case ".mojo":
		return "mojo"
	case ".dart":
		return "dart"
	case ".js", ".mjs", ".cjs", ".jsx":
		return "javascript"
	case ".ts", ".tsx", ".mts", ".cts":
		return "typescript"
	case ".py", ".pyi":
		return "python"
	case ".html", ".htm":
		return "html"
	case ".css", ".scss", ".less":
		return "css"
	case ".md", ".markdown":
		return "markdown"
	case ".json", ".jsonl":
		return "json"
	default:
		return "other"
	}
}

// isTestPath reports whether the test kind rule matches: a test
// segment anywhere in the path, or a test marker in the basename.
func isTestPath(segments []string, basename string) bool {
	for _, seg := range segments {
		switch seg {
		case "test", "tests", "__tests__", "testdata", "spec":
			return true
		}
	}
	if strings.Contains(basename, "_test.") ||
		strings.Contains(basename, ".test.") ||
		strings.Contains(basename, ".spec.") {
		return true
	}
	return strings.HasPrefix(basename, "test_")
}

// Detect classifies one path into a language key and a kind key.
//
// Matching runs on the lowercased path. Basename rules run first
// and set the language plus a kind hint. The language then falls
// back to the extension when no basename rule set it. The kind is
// decided in a fixed order: the test rule first (it outranks even
// a basename hint), then a basename hint, then the doc, config and
// data rules, and source as the fallback.
func Detect(p string) (language, kind string) {
	segments := segmentsOf(p)
	basename := segments[len(segments)-1]
	ext := extOf(basename)

	// Step 1: basename rules, first hit wins.
	kindHint := ""
	switch {
	case basename == "dockerfile" || strings.HasPrefix(basename, "dockerfile."):
		language, kindHint = "other", "config"
	case basename == "makefile" || basename == "gnumakefile":
		language, kindHint = "other", "config"
	case basename == "go.mod" || basename == "go.sum":
		language, kindHint = "go", "config"
	case basename == "cargo.toml" || basename == "cargo.lock":
		language, kindHint = "rust", "config"
	case basename == "pubspec.yaml" || basename == "pubspec.yml" || basename == "pubspec.lock":
		language, kindHint = "dart", "config"
	case basename == "package.json":
		language, kindHint = "javascript", "config"
	case basename == "tsconfig.json" ||
		(strings.HasPrefix(basename, "tsconfig.") && strings.HasSuffix(basename, ".json")):
		language, kindHint = "typescript", "config"
	case basename == "readme" || strings.HasPrefix(basename, "readme."):
		language, kindHint = docLanguage(ext), "doc"
	case basename == "changelog" || strings.HasPrefix(basename, "changelog.") ||
		basename == "license" || strings.HasPrefix(basename, "license.") ||
		basename == "licence" || strings.HasPrefix(basename, "licence."):
		language, kindHint = docLanguage(ext), "doc"
	case basename == ".gitignore" || basename == ".gitattributes" ||
		basename == ".env" || strings.HasPrefix(basename, ".env."):
		language, kindHint = "other", "config"
	}

	// Step 2: language by extension when step 1 did not set it.
	if language == "" {
		language = languageByExtension(ext)
	}

	// Step 3: kind, in order. The test rule outranks a step 1
	// hint; no other rule does.
	switch {
	case isTestPath(segments, basename):
		kind = "test"
	case kindHint != "":
		kind = kindHint
	case hasSegment(segments, "docs", "doc") || ext == ".md" || ext == ".markdown":
		kind = "doc"
	case isConfigPath(basename, ext):
		kind = "config"
	case ext == ".json" || ext == ".jsonl" || ext == ".csv" || ext == ".xml" || ext == ".svg":
		kind = "data"
	default:
		kind = "source"
	}
	return language, kind
}

// hasSegment reports whether any segment equals one of the names.
func hasSegment(segments []string, names ...string) bool {
	for _, seg := range segments {
		for _, name := range names {
			if seg == name {
				return true
			}
		}
	}
	return false
}

// isConfigPath is the config kind rule: a config extension, or a
// basename ending in ".config.json". The suffix check belongs to
// the config rule, so it is settled before the plain ".json" data
// claim in Detect.
func isConfigPath(basename, ext string) bool {
	switch ext {
	case ".yaml", ".yml", ".toml", ".ini", ".cfg":
		return true
	}
	return strings.HasSuffix(basename, ".config.json")
}

// skipSegments are directory names whose trees never count in an
// inventory: vendored, generated or version control content.
var skipSegments = map[string]bool{
	"vendor":       true,
	"node_modules": true,
	".git":         true,
	"third_party":  true,
	"pods":         true,
}

// Build counts paths into a RouteInventory. A path is skipped
// when any of its segments names a vendored tree or when
// flatten.IgnorePath refuses it as binary or non-text. The rest
// are counted with Detect. Both groupings sort by file count
// descending, then key ascending. Empty input returns an
// inventory with zero files, never a nil pointer.
func Build(paths []string) *store.RouteInventory {
	byLanguage := map[string]int{}
	byKind := map[string]int{}
	total := 0
	for _, p := range paths {
		skipped := false
		for _, seg := range segmentsOf(p) {
			if skipSegments[seg] {
				skipped = true
				break
			}
		}
		if skipped || flatten.IgnorePath(p) {
			continue
		}
		language, kind := Detect(p)
		byLanguage[language]++
		byKind[kind]++
		total++
	}
	return &store.RouteInventory{
		TotalFiles:    total,
		ByLanguage:    sortedCounts(byLanguage),
		ByKind:        sortedCounts(byKind),
		FormatVersion: store.FormatVersion,
	}
}

// sortedCounts flattens a count map into RouteCount entries
// sorted by files descending, then key ascending.
func sortedCounts(counts map[string]int) []store.RouteCount {
	if len(counts) == 0 {
		return nil
	}
	out := make([]store.RouteCount, 0, len(counts))
	for key, files := range counts {
		out = append(out, store.RouteCount{Key: key, Files: files})
	}
	sort.Slice(out, func(i, j int) bool {
		if out[i].Files != out[j].Files {
			return out[i].Files > out[j].Files
		}
		return out[i].Key < out[j].Key
	})
	return out
}

// displayNames maps language keys to their display names.
var displayNames = map[string]string{
	"go":         "Go",
	"rust":       "Rust",
	"dart":       "Dart",
	"javascript": "JavaScript",
	"typescript": "TypeScript",
	"python":     "Python",
	"html":       "HTML",
	"css":        "CSS",
	"markdown":   "Markdown",
	"json":       "JSON",
	"mojo":       "Mojo",
	"other":      "Other",
}

// Summary renders a short inventory line for UI details and
// material sections: the top two languages with their file
// counts, plus a "+N more" tail when more languages exist. A nil
// or empty inventory reads "no files".
func Summary(inv *store.RouteInventory) string {
	if inv == nil || inv.TotalFiles == 0 {
		return "no files"
	}
	top := inv.ByLanguage
	if len(top) > 2 {
		top = top[:2]
	}
	parts := make([]string, 0, len(top)+1)
	for _, entry := range top {
		name, ok := displayNames[entry.Key]
		if !ok {
			name = entry.Key
		}
		if entry.Files == 1 {
			parts = append(parts, fmt.Sprintf("%s 1 file", name))
		} else {
			parts = append(parts, fmt.Sprintf("%s %d files", name, entry.Files))
		}
	}
	if len(inv.ByLanguage) > 2 {
		parts = append(parts, fmt.Sprintf("+%d more", len(inv.ByLanguage)-2))
	}
	return strings.Join(parts, ", ")
}
