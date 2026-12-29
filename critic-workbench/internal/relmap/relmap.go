// Package relmap builds a repo's relation map: for every
// file in a clone, the imports it declares, the route paths
// and table names its text names, and the edges between repo
// files those imports resolve to (TODO T-H.22).
//
// The map is the context engine for the diff run wave: a
// change in one file lights up everything that imports it,
// and the survey cache (cmd/workbench/survey.go) stores one
// map per repo commit so later runs never re-survey from
// zero. Findings stay cold-start; only this survey is cached,
// which is Chris and Vivienne's rule 4 as adopted 2026-11-09.
//
// Honesty rules:
//
//   - Extraction is heuristic and says so. Go imports come
//     from the real parser (go/parser, imports only). The
//     other languages use line scanners over import-shaped
//     lines. Routes are string literals with the common
//     /api/ or /v1/ prefixes plus Go http.Handle first
//     arguments. Tables are FROM, JOIN, INTO, and UPDATE
//     names in .sql files and in Go file text (where SQL
//     lives in string literals; the scan reads the file
//     text, so a comment naming a table counts too: the map
//     is a hint layer, never evidence).
//   - Every file in the clone gets an entry, scanned or not,
//     so a later dead-file analysis has the full census.
//   - Caps are hard: at most MaxFiles files and MaxEdges
//     edges. Crossing one stops the build at the cap and
//     marks the map Truncated rather than failing, so a huge
//     repo yields a partial map that says it is partial.
//   - Output is deterministic: files sorted by path, every
//     list sorted and deduped, edges sorted by from then to.
package relmap

import (
	"errors"
	"go/parser"
	"go/token"
	"io/fs"
	"os"
	"path"
	"path/filepath"
	"regexp"
	"sort"
	"strconv"
	"strings"
	"time"

	"criticworkbench/internal/store"
)

// FormatVersion is stamped on every RelMap and Survey.
const FormatVersion = 1

// Default caps for Build. Options overrides them, which is
// also the test seam: a test injects small caps instead of
// building a twenty-thousand-file fixture.
const (
	DefaultMaxFiles = 20000
	DefaultMaxEdges = 100000
)

// maxScanBytes bounds one file's scanned text. A larger file
// still gets its census entry; it is simply not scanned, the
// same treatment as a binary or an unknown extension.
const maxScanBytes = 2 << 20

// FileRelations is one file's relations: the import
// specifiers it declares (raw, exactly as written), the
// route path literals its text names, and the table names
// its text names. Empty lists mean the scan found none (or
// the file's kind is not scanned): presence is the census,
// never a claim about content.
type FileRelations struct {
	Path    string
	Imports []string
	Routes  []string
	Tables  []string
}

// ResolvedEdge is one import that resolves inside the repo:
// the importing file and what it resolves to. A file target
// is the file's repo-relative path. A Go package target is
// the package's directory in trailing-slash form (for
// example "internal/store/"), because a Go import names a
// package, not a file.
type ResolvedEdge struct {
	From string
	To   string
}

// RelMap is one clone's whole relation map.
type RelMap struct {
	Files         []FileRelations
	Resolved      []ResolvedEdge
	Truncated     bool
	FormatVersion int
}

// Survey is one repo commit's cached survey: the router's
// inventory plus the relation map, keyed by repo and commit
// in the survey store. It lives here, not in internal/store,
// because the run record never carries it: a run references
// its survey only by the pinned commit (store.Run.SurveySHA),
// and the survey store (ccw_survey) holds the body.
type Survey struct {
	Repo          string
	CommitSHA     string
	BuiltAt       time.Time
	Inventory     *store.RouteInventory
	Relations     *RelMap
	FormatVersion int
}

// Options tunes one Build. Zero values take the defaults.
type Options struct {
	MaxFiles int
	MaxEdges int
}

// skipSegments are directory names whose trees the walk
// never enters: vendored and generated trees are not the
// repo author's own code. The set mirrors the runner packs'
// skip set (internal/runner packSkipSegments) on purpose;
// the two walks must agree on what counts as the repo.
var skipSegments = map[string]bool{
	"vendor":       true,
	"node_modules": true,
	"third_party":  true,
	"Pods":         true,
}

var errStopWalk = errors.New("relmap: file cap reached")

// Build walks cloneDir and builds its relation map under
// the default caps.
func Build(cloneDir string) (*RelMap, error) {
	return BuildWithOptions(cloneDir, Options{})
}

// BuildWithOptions is Build with explicit caps.
func BuildWithOptions(cloneDir string, opts Options) (*RelMap, error) {
	maxFiles := opts.MaxFiles
	if maxFiles <= 0 {
		maxFiles = DefaultMaxFiles
	}
	maxEdges := opts.MaxEdges
	if maxEdges <= 0 {
		maxEdges = DefaultMaxEdges
	}

	truncated := false
	var paths []string
	walkErr := filepath.WalkDir(cloneDir, func(p string, d fs.DirEntry, err error) error {
		if err != nil {
			if d != nil && d.IsDir() {
				return filepath.SkipDir
			}
			return nil
		}
		if d.IsDir() {
			if p != cloneDir && (d.Name() == ".git" || skipSegments[d.Name()]) {
				return filepath.SkipDir
			}
			return nil
		}
		rel, relErr := filepath.Rel(cloneDir, p)
		if relErr != nil {
			return nil
		}
		rel = filepath.ToSlash(rel)
		for _, seg := range strings.Split(rel, "/") {
			if seg == ".git" || skipSegments[seg] {
				return nil
			}
		}
		paths = append(paths, rel)
		if len(paths) >= maxFiles {
			truncated = true
			return errStopWalk
		}
		return nil
	})
	if walkErr != nil && !errors.Is(walkErr, errStopWalk) {
		return nil, walkErr
	}
	sort.Strings(paths)

	fileSet := make(map[string]bool, len(paths))
	goDirs := make(map[string]bool)
	for _, rel := range paths {
		fileSet[rel] = true
		if strings.HasSuffix(rel, ".go") {
			goDirs[path.Dir(rel)] = true
		}
	}
	modulePath := readGoModule(cloneDir)

	out := &RelMap{FormatVersion: FormatVersion, Truncated: truncated}
	for _, rel := range paths {
		out.Files = append(out.Files, scanFile(cloneDir, rel))
	}

	edgeSet := map[ResolvedEdge]bool{}
	addEdge := func(from, to string) {
		if from == to || to == "" {
			return
		}
		e := ResolvedEdge{From: from, To: to}
		if edgeSet[e] {
			return
		}
		if len(edgeSet) >= maxEdges {
			out.Truncated = true
			return
		}
		edgeSet[e] = true
	}
	for _, fr := range out.Files {
		for _, spec := range fr.Imports {
			if to, ok := resolveImport(fr.Path, spec, fileSet, goDirs, modulePath); ok {
				addEdge(fr.Path, to)
			}
		}
	}
	for e := range edgeSet {
		out.Resolved = append(out.Resolved, e)
	}
	sort.Slice(out.Resolved, func(i, j int) bool {
		if out.Resolved[i].From != out.Resolved[j].From {
			return out.Resolved[i].From < out.Resolved[j].From
		}
		return out.Resolved[i].To < out.Resolved[j].To
	})
	return out, nil
}

// readGoModule returns the module path declared in the
// clone's root go.mod, or "" when there is none. It lets Go
// imports that carry the module prefix resolve exactly
// instead of by tail matching.
func readGoModule(cloneDir string) string {
	raw, err := os.ReadFile(filepath.Join(cloneDir, "go.mod"))
	if err != nil {
		return ""
	}
	for _, line := range strings.Split(string(raw), "\n") {
		line = strings.TrimSpace(line)
		if strings.HasPrefix(line, "module ") {
			fields := strings.Fields(line)
			if len(fields) == 2 {
				return fields[1]
			}
			return ""
		}
	}
	return ""
}

// scanFile extracts one file's relations. Files whose kind
// is not scanned, files that cannot be read, and files over
// the scan cap return the bare census entry.
func scanFile(cloneDir, rel string) FileRelations {
	fr := FileRelations{Path: rel}
	ext := strings.ToLower(path.Ext(rel))
	kind := ""
	switch ext {
	case ".go":
		kind = "go"
	case ".js", ".mjs", ".cjs", ".jsx", ".ts", ".tsx", ".mts", ".cts":
		kind = "js"
	case ".dart":
		kind = "dart"
	case ".py":
		kind = "py"
	case ".sql":
		kind = "sql"
	default:
		return fr
	}
	raw, err := os.ReadFile(filepath.Join(cloneDir, filepath.FromSlash(rel)))
	if err != nil || len(raw) > maxScanBytes {
		return fr
	}
	content := string(raw)
	imports := map[string]bool{}
	switch kind {
	case "go":
		for _, spec := range goImports(rel, raw) {
			imports[spec] = true
		}
	case "js":
		scanLines(content, func(line string) {
			if m := jsImportFromRe.FindStringSubmatch(line); m != nil {
				imports[m[1]] = true
			}
			if m := jsImportSideRe.FindStringSubmatch(line); m != nil {
				imports[m[1]] = true
			}
			for _, m := range jsRequireRe.FindAllStringSubmatch(line, -1) {
				imports[m[1]] = true
			}
		})
	case "dart":
		scanLines(content, func(line string) {
			if m := dartImportRe.FindStringSubmatch(line); m != nil {
				imports[m[1]] = true
			}
		})
	case "py":
		scanLines(content, func(line string) {
			if m := pyFromRe.FindStringSubmatch(line); m != nil {
				imports[m[1]] = true
				return
			}
			if m := pyImportRe.FindStringSubmatch(line); m != nil {
				for _, part := range strings.Split(m[1], ",") {
					fields := strings.Fields(part)
					if len(fields) > 0 && moduleNameShape(fields[0]) {
						imports[fields[0]] = true
					}
				}
			}
		})
	}
	fr.Imports = sortedKeys(imports)

	routes := map[string]bool{}
	for _, m := range routeLiteralRe.FindAllStringSubmatch(content, -1) {
		routes[m[1]] = true
	}
	if kind == "go" {
		for _, m := range goHandleRe.FindAllStringSubmatch(content, -1) {
			routes[m[1]] = true
		}
	}
	fr.Routes = sortedKeys(routes)

	if kind == "go" || kind == "sql" {
		tables := map[string]bool{}
		for _, m := range tableRe.FindAllStringSubmatch(content, -1) {
			tables[strings.ToLower(m[1])] = true
		}
		fr.Tables = sortedKeys(tables)
	}
	return fr
}

// goImports parses one Go file with the standard parser,
// imports only, and returns the import path strings. A file
// that does not parse yields no imports: the census entry
// stands, and a parse failure is never invented into data.
func goImports(rel string, raw []byte) []string {
	fset := token.NewFileSet()
	f, err := parser.ParseFile(fset, rel, raw, parser.ImportsOnly)
	if err != nil {
		return nil
	}
	out := make([]string, 0, len(f.Imports))
	for _, imp := range f.Imports {
		spec, err := strconv.Unquote(imp.Path.Value)
		if err != nil {
			continue
		}
		out = append(out, spec)
	}
	return out
}

var (
	jsImportFromRe = regexp.MustCompile(`^\s*import\s+[^"']*?\bfrom\s*["']([^"']+)["']`)
	jsImportSideRe = regexp.MustCompile(`^\s*import\s*["']([^"']+)["']`)
	jsRequireRe    = regexp.MustCompile(`\brequire\(\s*["']([^"']+)["']\s*\)`)
	dartImportRe   = regexp.MustCompile(`^\s*(?:import|export)\s*["']([^"']+)["']`)
	pyImportRe     = regexp.MustCompile(`^\s*import\s+(.+)$`)
	pyFromRe       = regexp.MustCompile(`^\s*from\s+([A-Za-z_.][\w.]*)\s+import\b`)
	// routeLiteralRe matches quoted /api/ and /v1/ path
	// literals. The closing quote class does not have to
	// match the opening one; this is a heuristic scan, and
	// a mismatched pair still names a route-shaped string.
	routeLiteralRe = regexp.MustCompile(`["'](/api/[^"'\s]*|/v1/[^"'\s]*)["']`)
	goHandleRe     = regexp.MustCompile(`http\.Handle(?:Func)?\(\s*"([^"]+)"`)
	// tableRe matches the table name after a SQL keyword.
	// Documented heuristic: it reads file text, not an AST,
	// so keywords inside comments or prose count too.
	tableRe = regexp.MustCompile(`(?i)\b(?:FROM|JOIN|INTO|UPDATE)\s+([A-Za-z_][A-Za-z0-9_]*)`)
)

func scanLines(content string, fn func(line string)) {
	for _, line := range strings.Split(content, "\n") {
		fn(line)
	}
}

// moduleNameShape reports whether s is shaped like a Python
// module name: letters, digits, dots, and underscores,
// starting with a letter or underscore.
func moduleNameShape(s string) bool {
	if s == "" {
		return false
	}
	for i, r := range s {
		switch {
		case r >= 'a' && r <= 'z', r >= 'A' && r <= 'Z', r == '_', r == '.':
		case r >= '0' && r <= '9' && i > 0:
		default:
			return false
		}
	}
	return true
}

func sortedKeys(set map[string]bool) []string {
	if len(set) == 0 {
		return nil
	}
	out := make([]string, 0, len(set))
	for k := range set {
		out = append(out, k)
	}
	sort.Strings(out)
	return out
}

// resolveImport maps one import specifier from one file to
// its target inside the repo, per language:
//
//   - Go: the module prefix resolves exactly when go.mod
//     declares one; otherwise the import path's tail is
//     matched against directories holding .go files, longest
//     suffix first. The target is the directory in
//     trailing-slash form.
//   - JavaScript and TypeScript: relative specifiers only,
//     resolved against the importing file's directory with
//     the usual extension candidates.
//   - Dart: relative specifiers (anything that is not a
//     package: or dart: URI), same candidates.
//   - Python: dotted module names matched to file paths,
//     with leading-dot relative imports resolved against
//     the importing file's package.
//
// Anything else is an external and earns no edge.
func resolveImport(from, spec string, fileSet, goDirs map[string]bool, modulePath string) (string, bool) {
	ext := strings.ToLower(path.Ext(from))
	switch ext {
	case ".go":
		return resolveGoImport(spec, goDirs, modulePath)
	case ".js", ".mjs", ".cjs", ".jsx", ".ts", ".tsx", ".mts", ".cts":
		if !strings.HasPrefix(spec, "./") && !strings.HasPrefix(spec, "../") {
			return "", false
		}
		return resolveRelativeFile(from, spec, fileSet)
	case ".dart":
		if strings.HasPrefix(spec, "package:") || strings.HasPrefix(spec, "dart:") {
			return "", false
		}
		return resolveRelativeFile(from, spec, fileSet)
	case ".py":
		return resolvePythonImport(from, spec, fileSet)
	}
	return "", false
}

func resolveGoImport(spec string, goDirs map[string]bool, modulePath string) (string, bool) {
	if modulePath != "" {
		if spec == modulePath {
			if goDirs["."] {
				return "./", true
			}
			return "", false
		}
		if strings.HasPrefix(spec, modulePath+"/") {
			dir := strings.TrimPrefix(spec, modulePath+"/")
			if goDirs[dir] {
				return dir + "/", true
			}
			return "", false
		}
	}
	segs := strings.Split(spec, "/")
	for i := 0; i < len(segs); i++ {
		cand := strings.Join(segs[i:], "/")
		if goDirs[cand] {
			return cand + "/", true
		}
	}
	return "", false
}

// resolveRelativeFile resolves a relative file specifier
// against the importing file's directory, trying the
// specifier as written first, then the extension candidates,
// then the index files.
func resolveRelativeFile(from, spec string, fileSet map[string]bool) (string, bool) {
	base := path.Join(path.Dir(from), spec)
	candidates := []string{
		base,
		base + ".ts", base + ".tsx", base + ".js", base + ".jsx", base + ".dart",
		base + "/index.ts", base + "/index.js",
	}
	for _, cand := range candidates {
		if fileSet[cand] {
			return cand, true
		}
	}
	return "", false
}

func resolvePythonImport(from, spec string, fileSet map[string]bool) (string, bool) {
	base := ""
	rest := spec
	if strings.HasPrefix(spec, ".") {
		dots := 0
		for dots < len(spec) && spec[dots] == '.' {
			dots++
		}
		rest = spec[dots:]
		base = path.Dir(from)
		for i := 1; i < dots; i++ {
			base = path.Dir(base)
		}
		if rest == "" {
			return "", false
		}
	}
	rel := strings.ReplaceAll(rest, ".", "/")
	var candidates []string
	if base != "" && base != "." {
		candidates = []string{base + "/" + rel + ".py", base + "/" + rel + "/__init__.py"}
	} else {
		candidates = []string{rel + ".py", rel + "/__init__.py"}
	}
	for _, cand := range candidates {
		if fileSet[cand] {
			return cand, true
		}
	}
	return "", false
}
