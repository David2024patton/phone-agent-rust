package packbuild

// Repomix configuration and the per-mode include sets. The
// isolated modes (KERNEL, DIFF, SLICE, and the FULL_REPO
// overflow path) NEVER run against the root config: they
// write .audit-packs/mode.config.json in the skill's exact
// schema. FULL_REPO's main path writes the root
// repomix.config.json. Every config carries the security
// check on and .audit-packs/** in its ignore patterns, so a
// pack can never pack the pack area itself.

import (
	"context"
	"encoding/json"
	"fmt"
	"os"
	"path/filepath"
	"regexp"
	"sort"
	"strings"
)

// repomixConfig mirrors the skill's config schema.
type repomixConfig struct {
	Schema   string          `json:"$schema,omitempty"`
	Include  []string        `json:"include,omitempty"`
	Ignore   repomixIgnore   `json:"ignore"`
	Security repomixSecurity `json:"security"`
	Output   repomixOutput   `json:"output"`
}

type repomixIgnore struct {
	UseGitignore       bool     `json:"useGitignore"`
	UseDefaultPatterns bool     `json:"useDefaultPatterns"`
	CustomPatterns     []string `json:"customPatterns"`
}

type repomixSecurity struct {
	EnableSecurityCheck bool `json:"enableSecurityCheck"`
}

type repomixOutput struct {
	FilePath                      string           `json:"filePath"`
	Style                         string           `json:"style"`
	Compress                      bool             `json:"compress"`
	Patterns                      []repomixPattern `json:"patterns,omitempty"`
	ShowLineNumbers               bool             `json:"showLineNumbers"`
	TruncateBase64                bool             `json:"truncateBase64"`
	IncludeFullDirectoryStructure bool             `json:"includeFullDirectoryStructure"`
	InstructionFilePath           string           `json:"instructionFilePath,omitempty"`
	TokenBudget                   int              `json:"tokenBudget"`
	Git                           *repomixGit      `json:"git,omitempty"`
}

// repomixPattern is one output pattern entry. The skill's
// schema text shows patterns as an object map, but the
// Repomix the skill itself fetches (@latest) validates
// patterns as an ARRAY of these entries and refuses the map
// shape ("Expected Array but received Object", proven
// against the real tool 2026-12-09); the array is what the
// module writes. Recorded as a skill gap in the lane record.
type repomixPattern struct {
	Pattern                string `json:"pattern"`
	Compress               *bool  `json:"compress,omitempty"`
	DirectoryStructureOnly *bool  `json:"directoryStructureOnly,omitempty"`
}

type repomixGit struct {
	SortByChanges    bool `json:"sortByChanges,omitempty"`
	IncludeLogs      bool `json:"includeLogs"`
	IncludeLogsCount int  `json:"includeLogsCount"`
}

func boolPtr(v bool) *bool { return &v }

// isolatedConfig builds the skill's isolated mode config:
// the shape KERNEL, DIFF, SLICE, and the FULL_REPO overflow
// path all share.
func isolatedConfig(filePath string, budget int, compress, fullStructure bool, include []string) repomixConfig {
	return repomixConfig{
		Schema:  "https://repomix.com/schemas/latest/schema.json",
		Include: include,
		Ignore: repomixIgnore{
			UseGitignore:       true,
			UseDefaultPatterns: true,
			CustomPatterns:     []string{".audit-packs/**"},
		},
		Security: repomixSecurity{EnableSecurityCheck: true},
		Output: repomixOutput{
			FilePath:                      filePath,
			Style:                         "xml",
			Compress:                      compress,
			ShowLineNumbers:               true,
			TruncateBase64:                true,
			IncludeFullDirectoryStructure: fullStructure,
			InstructionFilePath:           ".audit-packs/COMBINED_INSTRUCTIONS.md",
			TokenBudget:                   budget,
		},
	}
}

// writeRepomixConfig writes one config as indented JSON.
func writeRepomixConfig(path string, cfg repomixConfig) error {
	raw, err := json.MarshalIndent(cfg, "", "  ")
	if err != nil {
		return fmt.Errorf("packbuild: encoding repomix config: %w", err)
	}
	if err := os.WriteFile(path, append(raw, '\n'), 0o644); err != nil {
		return fmt.Errorf("packbuild: writing repomix config: %w", err)
	}
	return nil
}

// kernelSlug sanitizes a kernel name into the slug the
// skill's output file uses: slashes and non-alphanumerics
// become underscores.
var nonSlugRe = regexp.MustCompile(`[^A-Za-z0-9]+`)

func kernelSlug(name string) string {
	return strings.Trim(nonSlugRe.ReplaceAllString(name, "_"), "_")
}

// kernelImplExts are the implementation extensions KERNEL
// mode packs.
var kernelImplExts = map[string]bool{
	".mojo": true, ".cu": true, ".cuh": true, ".hip": true,
	".wgsl": true, ".metal": true, ".rs": true, ".c": true,
	".h": true, ".cc": true, ".cpp": true, ".hpp": true,
}

// findKernelFiles builds the KERNEL include set from the
// tracked file list: the kernel implementation, its host
// dispatch or launcher, build configs, tensor layout and
// quant structs, its unit tests, and a naive CPU reference.
// It also names the pieces it could NOT find, which the
// kernel context records as missing instead of hiding.
func findKernelFiles(tracked []string, kernelName string) (included, missing []string) {
	slug := kernelSlug(kernelName)
	nameHit := func(path string) bool {
		base := strings.TrimSuffix(filepath.Base(path), filepath.Ext(path))
		return base == kernelName || base == slug || strings.Contains(base, kernelName) || strings.Contains(base, slug)
	}
	set := map[string]bool{}
	var implDirs []string
	dirSeen := map[string]bool{}
	for _, path := range tracked {
		if kernelImplExts[strings.ToLower(filepath.Ext(path))] && nameHit(path) {
			set[path] = true
			if d := filepath.Dir(path); !dirSeen[d] {
				dirSeen[d] = true
				implDirs = append(implDirs, d)
			}
		}
	}
	inImplDir := func(path string) bool {
		d := filepath.Dir(path)
		for _, id := range implDirs {
			if d == id {
				return true
			}
		}
		return false
	}
	foundHost, foundTest, foundRef := false, false, false
	for _, path := range tracked {
		base := strings.ToLower(filepath.Base(path))
		switch {
		case base == "mojoproject.toml" || base == "cmakelists.txt" || base == "makefile" || base == "meson.build":
			if inImplDir(path) || filepath.Dir(path) == "." {
				set[path] = true
			}
		case strings.Contains(base, "layout") || strings.Contains(base, "quant"):
			if kernelImplExts[strings.ToLower(filepath.Ext(path))] {
				set[path] = true
			}
		case strings.Contains(base, "host") || strings.Contains(base, "launch") || strings.Contains(base, "dispatch"):
			if inImplDir(path) || nameHit(path) {
				set[path] = true
				foundHost = true
			}
		case strings.Contains(base, "reference") || strings.Contains(base, "naive"):
			if inImplDir(path) || nameHit(path) {
				set[path] = true
				foundRef = true
			}
		case strings.Contains(base, "test"):
			if inImplDir(path) || nameHit(path) {
				set[path] = true
				foundTest = true
			}
		}
	}
	for path := range set {
		included = append(included, path)
	}
	sort.Strings(included)
	if len(included) == 0 || !foundHost {
		missing = append(missing, "host dispatch / launcher")
	}
	if !foundTest {
		missing = append(missing, "unit test for the kernel")
	}
	if !foundRef {
		missing = append(missing, "naive CPU / FP32 reference")
	}
	return included, missing
}

// diffFacts is DIFF mode's computed change set.
type diffFacts struct {
	Base      string
	Files     []string
	DiffText  string
	Truncated bool
}

// computeDiff computes the DIFF change set per the skill:
// with a base ref, the merge-base (falling back to the ref
// itself on shallow clones); without one, the changes
// against HEAD; untracked source files ride along either
// way. The diff text is capped at the configured token
// figure and truncates with a warning, and the include list
// drops lockfiles and generated files and adds direct
// schema, interface, and test files.
func (p *prober) computeDiff(ctx context.Context, dir, baseRef string, tracked []string) (diffFacts, error) {
	var out diffFacts
	diffArgs := []string{"diff"}
	if baseRef != "" {
		base := baseRef
		if mb, ok := p.gitLine(ctx, dir, "merge-base", baseRef, "HEAD"); ok && mb != "" {
			base = mb
		}
		out.Base = base
		diffArgs = append(diffArgs, base)
	} else {
		out.Base = "HEAD"
	}
	nameOnly := func(args ...string) []string {
		res, err := p.run.Run(ctx, dir, "git", args...)
		if err != nil || res.ExitCode != 0 {
			return nil
		}
		var files []string
		for _, line := range strings.Split(string(res.Stdout), "\n") {
			if line = strings.TrimSpace(line); line != "" {
				files = append(files, line)
			}
		}
		return files
	}
	seen := map[string]bool{}
	var touched []string
	addTouched := func(files []string) {
		for _, f := range files {
			if !seen[f] {
				seen[f] = true
				touched = append(touched, f)
			}
		}
	}
	if baseRef != "" {
		addTouched(nameOnly(append(append([]string{}, diffArgs...), "--name-only", "--diff-filter=ACMR")...))
	} else {
		addTouched(nameOnly("diff", "--staged", "--name-only", "--diff-filter=ACMR"))
		addTouched(nameOnly("diff", "HEAD", "--name-only", "--diff-filter=ACMR"))
	}
	addTouched(nameOnly("ls-files", "--others", "--exclude-standard"))

	var diffText strings.Builder
	if baseRef == "" {
		// One diff, never two concatenated: git diff HEAD by
		// definition carries BOTH the staged and the working
		// changes, so writing git diff --staged in front of
		// it would embed every staged hunk twice and burn
		// the token cap on duplicates. (The name-only lists
		// above still union both variants; the seen map
		// deduplicates them.)
		res, err := p.run.Run(ctx, dir, "git", "diff", "HEAD")
		if err != nil {
			return out, toolFailedf("git diff HEAD: %v", err)
		}
		diffText.Write(res.Stdout)
	} else {
		res, err := p.run.Run(ctx, dir, "git", diffArgs...)
		if err != nil {
			return out, toolFailedf("git diff %s: %v", out.Base, err)
		}
		diffText.Write(res.Stdout)
	}
	out.DiffText = diffText.String()
	maxChars := p.cfg.PackDiffMaxTokens * 4
	if len(out.DiffText) > maxChars {
		out.DiffText = out.DiffText[:maxChars] + "\n[DIFF TRUNCATED at the configured token cap]\n"
		out.Truncated = true
	}
	out.Files = filterDiffInclude(touched, tracked)
	return out, nil
}

// lockfileNames are the lockfiles the DIFF include filter
// drops, per the skill.
var lockfileNames = map[string]bool{
	"package-lock.json": true, "yarn.lock": true,
	"pnpm-lock.yaml": true, "Cargo.lock": true, "go.sum": true,
	"poetry.lock": true, "Pipfile.lock": true, "composer.lock": true,
}

// filterDiffInclude drops lockfiles and generated files from
// the touched list and adds direct schema files from the
// touched directories plus test counterparts, per the skill.
func filterDiffInclude(touched, tracked []string) []string {
	set := map[string]bool{}
	dirSeen := map[string]bool{}
	for _, f := range touched {
		base := filepath.Base(f)
		if lockfileNames[base] || strings.HasSuffix(base, ".lock") {
			continue
		}
		if strings.HasSuffix(f, ".pb.go") || strings.HasSuffix(f, "_generated.go") ||
			strings.HasSuffix(f, ".min.js") || strings.HasSuffix(f, ".min.css") ||
			strings.HasPrefix(f, "dist/") {
			continue
		}
		set[f] = true
		dirSeen[filepath.Dir(f)] = true
	}
	trackedSet := map[string]bool{}
	for _, f := range tracked {
		trackedSet[f] = true
	}
	// Direct schema files in the touched directories.
	for _, f := range tracked {
		switch strings.ToLower(filepath.Ext(f)) {
		case ".proto", ".graphql", ".gql", ".sql":
			if dirSeen[filepath.Dir(f)] {
				set[f] = true
			}
		}
	}
	// Test counterparts both ways.
	for f := range set {
		for _, counterpart := range testCounterparts(f) {
			if trackedSet[counterpart] {
				set[counterpart] = true
			}
		}
	}
	out := make([]string, 0, len(set))
	for f := range set {
		out = append(out, f)
	}
	sort.Strings(out)
	return out
}

// testCounterparts names the likely test or source
// counterpart of one file across the common conventions.
func testCounterparts(path string) []string {
	dir, base := filepath.Dir(path), filepath.Base(path)
	ext := filepath.Ext(base)
	stem := strings.TrimSuffix(base, ext)
	join := func(name string) string {
		if dir == "." {
			return name
		}
		return dir + "/" + name
	}
	switch {
	case strings.HasSuffix(stem, "_test"):
		return []string{join(strings.TrimSuffix(stem, "_test") + ext)}
	case strings.HasSuffix(stem, ".test"):
		return []string{join(strings.TrimSuffix(stem, ".test") + ext)}
	case strings.HasPrefix(base, "test_"):
		return []string{join(strings.TrimPrefix(base, "test_"))}
	default:
		return []string{
			join(stem + "_test" + ext),
			join(stem + ".test" + ext),
			join("test_" + base),
		}
	}
}

// validateSlicePath refuses a SLICE path that is not
// contained in the checkout: absolute paths, paths whose
// cleaned join escapes lexically, and paths whose static
// prefix resolves through a symlink to outside the checkout.
// The slicer walks whatever it is handed, so an unchecked
// path would cut slices from trees outside the repo under
// review and pack them into the bundle with no record of
// where they came from. Build calls this for every requested
// path, and normalizeSliceInclude calls it again as a second
// wall.
func validateSlicePath(dir, raw string) error {
	p := strings.TrimSpace(raw)
	if p == "" {
		return nil
	}
	if filepath.IsAbs(p) {
		return badRequestf("SLICE path %q is absolute; slice paths are checkout-relative", raw)
	}
	clean := filepath.Clean(p)
	rel, err := filepath.Rel(dir, filepath.Join(dir, clean))
	if err != nil || rel == ".." || strings.HasPrefix(rel, ".."+string(filepath.Separator)) {
		return badRequestf("SLICE path %q escapes the checkout", raw)
	}
	// Symlink wall over the static prefix (the segments
	// before the first wildcard segment): a link planted
	// inside the checkout can point outside it, and the
	// slicer follows links when it walks.
	if !pathInsideRoot(dir, filepath.Join(dir, staticSlicePrefix(clean))) {
		return badRequestf("SLICE path %q resolves outside the checkout", raw)
	}
	return nil
}

// staticSlicePrefix returns the leading segments of a
// cleaned (possibly glob) path up to the first segment
// carrying a wildcard: the part that names real directories
// today.
func staticSlicePrefix(clean string) string {
	segs := strings.Split(filepath.ToSlash(clean), "/")
	out := make([]string, 0, len(segs))
	for _, s := range segs {
		if strings.ContainsAny(s, "*?[") {
			break
		}
		out = append(out, s)
	}
	if len(out) == 0 {
		return "."
	}
	return filepath.Join(out...)
}

// pathInsideRoot reports whether target sits inside root
// after both are symlink-resolved as far as they exist (the
// deepest existing ancestor is resolved and the remaining
// segments re-joined lexically, so a not-yet-existing leaf
// under a symlinked parent is still judged by where it
// would land).
func pathInsideRoot(root, target string) bool {
	resolvedRoot := resolveDeepest(root)
	resolved := resolveDeepest(target)
	rel, err := filepath.Rel(resolvedRoot, resolved)
	if err != nil {
		return false
	}
	return rel == "." || (rel != ".." && !strings.HasPrefix(rel, ".."+string(filepath.Separator)))
}

// resolveDeepest symlink-resolves the deepest existing
// ancestor of target and re-joins the remaining segments.
func resolveDeepest(target string) string {
	p := target
	var rest []string
	for {
		if _, err := os.Lstat(p); err == nil {
			break
		}
		parent := filepath.Dir(p)
		if parent == p {
			break
		}
		rest = append([]string{filepath.Base(p)}, rest...)
		p = parent
	}
	if resolved, err := filepath.EvalSymlinks(p); err == nil {
		p = resolved
	}
	for _, seg := range rest {
		p = filepath.Join(p, seg)
	}
	return p
}

// normalizeSliceInclude normalizes SLICE mode's requested
// paths per the skill: a directory without glob wildcards
// becomes dir/** for the Repomix include list. Every path
// is containment-checked first (see validateSlicePath);
// Build checks them too, this is the second wall.
func normalizeSliceInclude(dir string, paths []string) ([]string, error) {
	out := make([]string, 0, len(paths))
	for _, path := range paths {
		path = strings.TrimSpace(path)
		if path == "" {
			continue
		}
		if err := validateSlicePath(dir, path); err != nil {
			return nil, err
		}
		if strings.ContainsAny(path, "*?[") {
			out = append(out, path)
			continue
		}
		info, err := os.Stat(filepath.Join(dir, path))
		if err == nil && info.IsDir() {
			out = append(out, strings.TrimSuffix(path, "/")+"/**")
			continue
		}
		out = append(out, path)
	}
	return out, nil
}

// bloatDirNames are the directories FULL_REPO treats as
// detected bloat when they exist at the root: dependency,
// build output, and coverage trees.
var bloatDirNames = []string{"node_modules", ".next", "coverage", "dist", "build", "target"}

// dataExts are the extensions the single-file bomb guard
// treats as data (ignored outright) rather than code
// (structure only).
var dataExts = map[string]bool{
	".json": true, ".jsonl": true, ".csv": true, ".tsv": true,
	".xml": true, ".lock": true, ".svg": true, ".txt": true,
}

// fullRepoConfig builds the FULL_REPO root config: the
// skill's keep-full rules for manifests, configs, schemas,
// and CI; structure-only patterns for noisy folders that
// exist; the single-file bomb guard over tracked files; and
// the ignore list (gitignore plus defaults plus
// .audit-packs/** plus detected bloat). It returns the
// config and the notes the guard and bloat rules produced.
func fullRepoConfig(budget int, f reconFacts, tracked []string, dir string) (repomixConfig, []string) {
	var patterns []repomixPattern
	keepFull := func(pattern string) {
		patterns = append(patterns, repomixPattern{Pattern: pattern, Compress: boolPtr(false)})
	}
	for _, m := range f.Manifests {
		keepFull(m)
	}
	if _, err := os.Stat(filepath.Join(dir, "Dockerfile")); err == nil {
		keepFull("Dockerfile")
	}
	if _, err := os.Stat(filepath.Join(dir, ".github", "workflows")); err == nil {
		keepFull(".github/workflows/**")
	}
	keepFull("**/*.proto")
	keepFull("**/*.graphql")

	var notes []string
	custom := []string{".audit-packs/**"}
	for _, name := range bloatDirNames {
		if info, err := os.Stat(filepath.Join(dir, name)); err == nil && info.IsDir() {
			custom = append(custom, name+"/**")
			notes = append(notes, fmt.Sprintf("FULL_REPO: %s/ treated as detected bloat and ignored (present at the checkout root)", name))
		}
	}
	// The single-file bomb guard: any single non-kernel
	// generated or data file over 25,000 estimated tokens is
	// ignored (data) or structure-only (everything else), and
	// noted either way.
	for _, path := range tracked {
		ext := strings.ToLower(filepath.Ext(path))
		if kernelImplExts[ext] {
			continue
		}
		info, err := os.Stat(filepath.Join(dir, path))
		if err != nil || info.IsDir() {
			continue
		}
		estTokens := info.Size() / 4
		if estTokens <= 25000 {
			continue
		}
		if dataExts[ext] {
			custom = append(custom, path)
			notes = append(notes, fmt.Sprintf("FULL_REPO bomb guard: %s ignored (single data file, about %d tokens)", path, estTokens))
		} else {
			patterns = append(patterns, repomixPattern{Pattern: path, DirectoryStructureOnly: boolPtr(true)})
			notes = append(notes, fmt.Sprintf("FULL_REPO bomb guard: %s packed as directory structure only (single file, about %d tokens)", path, estTokens))
		}
	}
	out := repomixConfig{
		Ignore: repomixIgnore{
			UseGitignore:       true,
			UseDefaultPatterns: true,
			CustomPatterns:     custom,
		},
		Security: repomixSecurity{EnableSecurityCheck: true},
		Output: repomixOutput{
			FilePath:                      ".audit-packs/audit-pack.xml",
			Style:                         "xml",
			Compress:                      true,
			Patterns:                      patterns,
			ShowLineNumbers:               true,
			TruncateBase64:                true,
			IncludeFullDirectoryStructure: true,
			InstructionFilePath:           ".audit-packs/COMBINED_INSTRUCTIONS.md",
			TokenBudget:                   budget,
		},
	}
	if f.HasGit {
		out.Output.Git = &repomixGit{SortByChanges: true, IncludeLogs: true, IncludeLogsCount: 10}
	}
	return out, notes
}

// skeletonConfig builds the FULL_REPO overflow skeleton: an
// isolated config, compressed, the whole tree as directory
// structure except the keep-full manifests.
func skeletonConfig(f reconFacts, budget int) repomixConfig {
	cfg := isolatedConfig(".audit-packs/audit-skeleton.xml", budget, true, true, nil)
	patterns := []repomixPattern{
		{Pattern: "**", DirectoryStructureOnly: boolPtr(true)},
	}
	for _, m := range f.Manifests {
		patterns = append(patterns, repomixPattern{Pattern: m, Compress: boolPtr(false)})
	}
	cfg.Output.Patterns = patterns
	return cfg
}

// subsystemDirs picks up to four top-level directories that
// read as source roots, for the FULL_REPO overflow path's
// uncompressed subsystem slices.
func subsystemDirs(f reconFacts) []string {
	preferred := []string{"src", "internal", "pkg", "lib", "app", "cmd", "web", "api", "server", "crates", "core"}
	have := map[string]bool{}
	for _, d := range f.TopDirs {
		have[d] = true
	}
	var out []string
	for _, name := range preferred {
		if have[name] && len(out) < 4 {
			out = append(out, name)
		}
	}
	return out
}

// readFilesText reads up to capBytes of the named files'
// concatenated contents (for the kernel arch scan).
func readFilesText(dir string, files []string, capBytes int) string {
	var b strings.Builder
	for _, f := range files {
		if b.Len() >= capBytes {
			break
		}
		raw, err := os.ReadFile(filepath.Join(dir, f))
		if err != nil {
			continue
		}
		b.Write(raw)
		b.WriteByte('\n')
	}
	return b.String()
}
