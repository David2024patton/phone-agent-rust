package packbuild

// Recon: the facts the build truth and the rubric are
// generated from. Everything here is read from the checkout
// itself (its git, its manifests, its files) or probed from
// the tools on PATH; nothing is invented. A probe that
// cannot run says so (SKIPPED, TIMEOUT, version unavailable)
// instead of guessing, per the skill's honesty rules.

import (
	"context"
	"fmt"
	"os"
	"path/filepath"
	"regexp"
	"sort"
	"strings"
	"time"

	"criticworkbench/internal/config"
	"criticworkbench/internal/diag"
)

// prober carries the build's tool dependencies: the config
// (caps and command names), the exec seam, and the diag
// logger. The Builder owns one.
type prober struct {
	cfg config.Config
	run CommandRunner
	log *diag.Logger
}

// toolchainFact is one detected toolchain and the version
// its own version command reported (empty when the tool is
// not on PATH; the truth file says so).
type toolchainFact struct {
	Name    string
	Version string
}

// checkFact is one fast static check and its honest outcome:
// PASS, FAIL (with the first useful output line), SKIPPED
// (the tool is not available), or TIMEOUT (the cap hit).
type checkFact struct {
	Name   string
	Status string
	Detail string
}

// reconFacts is everything recon learned about a checkout.
type reconFacts struct {
	HasGit         bool
	Commit         string
	ShortCommit    string
	Branch         string
	DirtyCount     int
	Submodules     []string
	Manifests      []string
	Stacks         []string
	Toolchains     []toolchainFact
	Checks         []checkFact
	EnvKeys        []string
	RepomixVersion string
	TopDirs        []string
	// ConfigConflict names a root Repomix config from the
	// shadowing family (see findRepomixConfigConflict), or
	// "" when the root carries none.
	ConfigConflict string
}

// manifestNames is the skill's manifest scan list.
var manifestNames = map[string]bool{
	"go.mod": true, "Cargo.toml": true, "pubspec.yaml": true,
	"package.json": true, "pixi.toml": true, "mojoproject.toml": true,
	"pyproject.toml": true, "CMakeLists.txt": true, "Makefile": true,
	"justfile": true, "Dockerfile": true, "docker-compose.yml": true,
	"index.html": true,
}

// recon gathers the facts for one checkout. Git failures
// degrade to the NO_GIT shape the skill names; they never
// fail the build by themselves.
func (p *prober) recon(ctx context.Context, dir string) reconFacts {
	f := reconFacts{Branch: "unknown"}
	if out, ok := p.gitLine(ctx, dir, "rev-parse", "HEAD"); ok {
		f.HasGit = true
		f.Commit = out
		if short, ok := p.gitLine(ctx, dir, "rev-parse", "--short", "HEAD"); ok {
			f.ShortCommit = short
		}
		if branch, ok := p.gitLine(ctx, dir, "branch", "--show-current"); ok && branch != "" {
			f.Branch = branch
		} else {
			f.Branch = "detached"
		}
		if res, err := p.run.Run(ctx, dir, "git", "status", "--porcelain"); err == nil {
			for _, line := range strings.Split(string(res.Stdout), "\n") {
				if strings.TrimSpace(line) != "" {
					f.DirtyCount++
				}
			}
		}
		f.Submodules = parseSubmodulePaths(filepath.Join(dir, ".gitmodules"))
	}
	f.Manifests, f.Stacks, f.TopDirs = scanCheckoutTree(dir)
	f.ConfigConflict = findRepomixConfigConflict(dir)
	f.Toolchains = p.probeToolchains(ctx, dir, f.Stacks)
	f.Checks = p.runStaticChecks(ctx, dir, f)
	f.EnvKeys = scanEnvKeys(dir)
	f.RepomixVersion = p.probeRepomixVersion(ctx, dir)
	return f
}

// repomixConflictExts are the Repomix config extensions in
// the shadowing family: the skill's config priority
// conflict check. Repomix loads TS/JS configs before JSON,
// so a root repomix.config.<ext> for one of these would
// silently govern a FULL_REPO pack this module believes
// its own repomix.config.json governs.
var repomixConflictExts = []string{"ts", "mts", "cts", "js", "mjs", "cjs", "json5", "jsonc"}

// findRepomixConfigConflict names the root Repomix config
// from the shadowing family, or "" when the root carries
// none of them. The module's own repomix.config.json is not
// a conflict (JSON does not shadow JSON).
func findRepomixConfigConflict(dir string) string {
	for _, ext := range repomixConflictExts {
		name := "repomix.config." + ext
		if info, err := os.Stat(filepath.Join(dir, name)); err == nil && !info.IsDir() {
			return name
		}
	}
	return ""
}

// gitLine runs one git command and returns its trimmed
// stdout, or false when git refused.
func (p *prober) gitLine(ctx context.Context, dir string, args ...string) (string, bool) {
	res, err := p.run.Run(ctx, dir, "git", args...)
	if err != nil || res.ExitCode != 0 {
		return "", false
	}
	return strings.TrimSpace(string(res.Stdout)), true
}

// gitTrackedFiles returns the checkout's tracked files
// (git ls-files), repo-relative, or nil without git. The
// slicer's roots and several mode include lists derive from
// this list because the slicer does not honor .gitignore
// when it walks (see the lane record's script gaps).
func (p *prober) gitTrackedFiles(ctx context.Context, dir string) []string {
	res, err := p.run.Run(ctx, dir, "git", "ls-files")
	if err != nil || res.ExitCode != 0 {
		return nil
	}
	var out []string
	for _, line := range strings.Split(string(res.Stdout), "\n") {
		if line = strings.TrimSpace(line); line != "" {
			out = append(out, line)
		}
	}
	return out
}

// gitUntrackedFiles returns the checkout's untracked files
// (git ls-files --others --exclude-standard): the files a
// fresh clone would not have but a dirty checkout carries,
// which the FULL_REPO slice roots must still cover.
func (p *prober) gitUntrackedFiles(ctx context.Context, dir string) []string {
	res, err := p.run.Run(ctx, dir, "git", "ls-files", "--others", "--exclude-standard")
	if err != nil || res.ExitCode != 0 {
		return nil
	}
	var out []string
	for _, line := range strings.Split(string(res.Stdout), "\n") {
		if line = strings.TrimSpace(line); line != "" {
			out = append(out, line)
		}
	}
	return out
}

// parseSubmodulePaths reads the submodule paths out of a
// .gitmodules file; a missing file means no submodules.
func parseSubmodulePaths(path string) []string {
	raw, err := os.ReadFile(path)
	if err != nil {
		return nil
	}
	var out []string
	for _, line := range strings.Split(string(raw), "\n") {
		line = strings.TrimSpace(line)
		if strings.HasPrefix(line, "path = ") {
			out = append(out, strings.TrimSpace(strings.TrimPrefix(line, "path = ")))
		}
	}
	sort.Strings(out)
	return out
}

// scanCheckoutTree walks the checkout to depth 2 collecting
// manifest paths, detected stacks, and top-level directory
// names. It never enters .git, .audit-packs, or the standard
// heavy dependency and build directories.
func scanCheckoutTree(dir string) (manifests, stacks, topDirs []string) {
	stackSet := map[string]bool{}
	dirSet := map[string]bool{}
	skip := map[string]bool{
		".git": true, ".audit-packs": true, "node_modules": true,
		"vendor": true, "target": true, ".dart_tool": true,
	}
	root := filepath.Clean(dir)
	_ = filepath.WalkDir(root, func(path string, d os.DirEntry, err error) error {
		if err != nil {
			return nil
		}
		rel, rerr := filepath.Rel(root, path)
		if rerr != nil || rel == "." {
			return nil
		}
		depth := strings.Count(rel, string(filepath.Separator)) + 1
		if d.IsDir() {
			if skip[d.Name()] {
				return filepath.SkipDir
			}
			if depth == 1 {
				dirSet[d.Name()] = true
			}
			if depth > 2 {
				return filepath.SkipDir
			}
			return nil
		}
		if depth <= 2 && manifestNames[d.Name()] {
			manifests = append(manifests, filepath.ToSlash(rel))
		}
		switch {
		case d.Name() == "go.mod":
			stackSet["go"] = true
		case d.Name() == "Cargo.toml":
			stackSet["rust"] = true
		case d.Name() == "pubspec.yaml":
			stackSet["flutter"] = true
		case d.Name() == "package.json":
			stackSet["node"] = true
		case d.Name() == "pyproject.toml" || d.Name() == "pixi.toml":
			stackSet["python"] = true
		case d.Name() == "mojoproject.toml" || strings.HasSuffix(d.Name(), ".mojo"):
			stackSet["mojo"] = true
		case d.Name() == "CMakeLists.txt":
			stackSet["cpp"] = true
		}
		return nil
	})
	sort.Strings(manifests)
	for s := range stackSet {
		stacks = append(stacks, s)
	}
	sort.Strings(stacks)
	for d := range dirSet {
		topDirs = append(topDirs, d)
	}
	sort.Strings(topDirs)
	return manifests, stacks, topDirs
}

// probeToolchains runs the version command for each detected
// stack's toolchain, under the check cap. A tool that is not
// on PATH records an empty version, never a guess.
func (p *prober) probeToolchains(ctx context.Context, dir string, stacks []string) []toolchainFact {
	type probe struct {
		name string
		cmd  string
		args []string
		pick func(string) string
	}
	firstLine := func(out string) string {
		line, _, _ := strings.Cut(strings.TrimSpace(out), "\n")
		return strings.TrimSpace(line)
	}
	byStack := map[string][]probe{
		"go": {{name: "go", cmd: "go", args: []string{"version"}, pick: func(out string) string {
			f := strings.Fields(out)
			if len(f) >= 3 {
				return f[2]
			}
			return firstLine(out)
		}}},
		"rust":    {{name: "rustc", cmd: "rustc", args: []string{"--version"}, pick: firstLine}, {name: "cargo", cmd: "cargo", args: []string{"--version"}, pick: firstLine}},
		"flutter": {{name: "flutter", cmd: "flutter", args: []string{"--version"}, pick: firstLine}},
		"node":    {{name: "node", cmd: "node", args: []string{"--version"}, pick: firstLine}},
		"python":  {{name: "python", cmd: p.cfg.PackPythonCmd, args: []string{"--version"}, pick: firstLine}},
		"mojo":    {{name: "mojo", cmd: "mojo", args: []string{"--version"}, pick: firstLine}},
		"cpp":     {{name: "cmake", cmd: "cmake", args: []string{"--version"}, pick: func(out string) string { return strings.TrimSpace(strings.TrimPrefix(firstLine(out), "cmake version")) }}},
	}
	var out []toolchainFact
	for _, stack := range stacks {
		for _, pr := range byStack[stack] {
			fact := toolchainFact{Name: pr.name}
			cctx, cancel := context.WithTimeout(ctx, p.cfg.PackCheckTimeout())
			res, err := p.run.Run(cctx, dir, pr.cmd, pr.args...)
			cancel()
			if err == nil && res.ExitCode == 0 {
				text := strings.TrimSpace(string(res.Stdout))
				if text == "" {
					text = strings.TrimSpace(string(res.Stderr))
				}
				fact.Version = pr.pick(text)
			}
			out = append(out, fact)
		}
	}
	return out
}

// probeRepomixVersion runs the skill's own availability
// check: the Repomix command with --version.
func (p *prober) probeRepomixVersion(ctx context.Context, dir string) string {
	argv := repomixArgv(p.cfg)
	if len(argv) == 0 {
		return ""
	}
	cctx, cancel := context.WithTimeout(ctx, p.cfg.PackCheckTimeout())
	defer cancel()
	res, err := p.run.Run(cctx, dir, argv[0], append(append([]string{}, argv[1:]...), "--version")...)
	if err != nil || res.ExitCode != 0 {
		return ""
	}
	line, _, _ := strings.Cut(strings.TrimSpace(string(res.Stdout)), "\n")
	return strings.TrimSpace(line)
}

// repomixArgv resolves the configured Repomix command line
// to argv: the CRITIC_REPOMIX_CMD override split on spaces,
// or the module default npx -y repomix@latest.
func repomixArgv(cfg config.Config) []string {
	if fields := strings.Fields(cfg.RepomixCmd); len(fields) > 0 {
		return fields
	}
	return []string{"npx", "-y", "repomix@latest"}
}

// runStaticChecks runs the skill's fast read-only checks for
// the detected stacks, each under the configured cap (the
// skill's 30 seconds by default). Outcomes are honest:
// PASS, FAIL with the first useful line, SKIPPED when the
// tool is not available, TIMEOUT when the cap hits. A check
// that fails never fails the build; it is a truth fact.
func (p *prober) runStaticChecks(ctx context.Context, dir string, f reconFacts) []checkFact {
	type check struct {
		name string
		cmd  string
		args []string
	}
	var checks []check
	for _, stack := range f.Stacks {
		switch stack {
		case "go":
			checks = append(checks, check{"go vet ./...", "go", []string{"vet", "./..."}})
		case "rust":
			checks = append(checks, check{"cargo check", "cargo", []string{"check"}})
		case "flutter":
			checks = append(checks, check{"flutter analyze", "flutter", []string{"analyze"}})
		case "node":
			if _, err := os.Stat(filepath.Join(dir, "tsconfig.json")); err == nil {
				checks = append(checks, check{"npx tsc --noEmit", "npx", []string{"tsc", "--noEmit"}})
			}
		case "python":
			if files := pythonFilesForCompile(dir); len(files) > 0 {
				args := append([]string{"-m", "py_compile"}, files...)
				checks = append(checks, check{"python -m py_compile", p.cfg.PackPythonCmd, args})
			}
		}
	}
	var out []checkFact
	for _, c := range checks {
		fact := checkFact{Name: c.name}
		cctx, cancel := context.WithTimeout(ctx, p.cfg.PackCheckTimeout())
		res, err := p.run.Run(cctx, dir, c.cmd, c.args...)
		timedOut := cctx.Err() == context.DeadlineExceeded
		cancel()
		switch {
		case timedOut:
			fact.Status = "TIMEOUT"
			fact.Detail = fmt.Sprintf("exceeded the %ds cap", p.cfg.PackCheckTimeoutSec)
		case err != nil:
			fact.Status = "SKIPPED"
			fact.Detail = "tool not available"
		case res.ExitCode == 0:
			fact.Status = "PASS"
		default:
			fact.Status = "FAIL"
			fact.Detail = firstUsefulLine(combinedText(res))
		}
		out = append(out, fact)
	}
	return out
}

// pythonFilesForCompile lists the checkout's Python files to
// depth 3 for the py_compile check, capped so the check
// stays fast.
func pythonFilesForCompile(dir string) []string {
	var out []string
	root := filepath.Clean(dir)
	_ = filepath.WalkDir(root, func(path string, d os.DirEntry, err error) error {
		if err != nil {
			return nil
		}
		rel, rerr := filepath.Rel(root, path)
		if rerr != nil || rel == "." {
			return nil
		}
		if d.IsDir() {
			switch d.Name() {
			case ".git", ".audit-packs", "node_modules", "vendor", "__pycache__":
				return filepath.SkipDir
			}
			if strings.Count(rel, string(filepath.Separator))+1 > 3 {
				return filepath.SkipDir
			}
			return nil
		}
		if strings.HasSuffix(d.Name(), ".py") && len(out) < 50 {
			out = append(out, filepath.ToSlash(rel))
		}
		return nil
	})
	sort.Strings(out)
	return out
}

// firstUsefulLine returns the first non-empty line of tool
// output, capped, for a FAIL detail.
func firstUsefulLine(text string) string {
	for _, line := range strings.Split(text, "\n") {
		line = strings.TrimSpace(line)
		if line == "" {
			continue
		}
		if len(line) > 120 {
			line = line[:120]
		}
		return line
	}
	return ""
}

// Env key extraction: KEY NAMES ONLY, from .env.example
// style files, docker-compose environment blocks, and config
// loader call sites. Values are never read into the record:
// the regexes capture the name group only.
var (
	envExampleKeyRe = regexp.MustCompile(`^\s*(?:export\s+)?([A-Z][A-Z0-9_]{1,})\s*=`)
	composeEnvKeyRe = regexp.MustCompile(`^\s*-\s*([A-Z][A-Z0-9_]{1,})\s*(=|$)`)
	loaderKeyRes    = []*regexp.Regexp{
		regexp.MustCompile(`os\.Getenv\("([A-Za-z][A-Za-z0-9_]*)"\)`),
		regexp.MustCompile(`os\.LookupEnv\("([A-Za-z][A-Za-z0-9_]*)"\)`),
		regexp.MustCompile(`getenv\("([A-Za-z][A-Za-z0-9_]*)"\)`),
		regexp.MustCompile(`environ\.get\("([A-Za-z][A-Za-z0-9_]*)"`),
		regexp.MustCompile(`process\.env\.([A-Za-z][A-Za-z0-9_]*)`),
	}
)

// scanEnvKeys collects the checkout's config surface as key
// names, sorted and capped.
func scanEnvKeys(dir string) []string {
	set := map[string]bool{}
	add := func(name string) {
		if name != "" {
			set[name] = true
		}
	}
	for _, name := range []string{".env.example", ".env.sample", ".env.template", ".env.defaults"} {
		raw, err := os.ReadFile(filepath.Join(dir, name))
		if err != nil {
			continue
		}
		for _, line := range strings.Split(string(raw), "\n") {
			if m := envExampleKeyRe.FindStringSubmatch(line); m != nil {
				add(m[1])
			}
		}
	}
	for _, name := range []string{"docker-compose.yml", "docker-compose.yaml", "compose.yml", "compose.yaml"} {
		raw, err := os.ReadFile(filepath.Join(dir, name))
		if err != nil {
			continue
		}
		inEnv := false
		envIndent := 0
		for _, line := range strings.Split(string(raw), "\n") {
			trimmed := strings.TrimRight(line, " \t")
			indent := len(trimmed) - len(strings.TrimLeft(trimmed, " "))
			if strings.HasSuffix(strings.TrimSpace(trimmed), "environment:") {
				inEnv = true
				envIndent = indent
				continue
			}
			if inEnv {
				if strings.TrimSpace(trimmed) != "" && indent <= envIndent {
					inEnv = false
				} else if m := composeEnvKeyRe.FindStringSubmatch(trimmed); m != nil {
					add(m[1])
				} else if m := envExampleKeyRe.FindStringSubmatch(strings.TrimSpace(trimmed)); m != nil {
					add(m[1])
				}
			}
		}
	}
	root := filepath.Clean(dir)
	_ = filepath.WalkDir(root, func(path string, d os.DirEntry, err error) error {
		if err != nil || len(set) >= 200 {
			return nil
		}
		rel, rerr := filepath.Rel(root, path)
		if rerr != nil || rel == "." {
			return nil
		}
		if d.IsDir() {
			switch d.Name() {
			case ".git", ".audit-packs", "node_modules", "vendor", "target":
				return filepath.SkipDir
			}
			if strings.Count(rel, string(filepath.Separator))+1 > 3 {
				return filepath.SkipDir
			}
			return nil
		}
		switch filepath.Ext(d.Name()) {
		case ".go", ".py", ".ts", ".js", ".rs":
		default:
			return nil
		}
		raw, rerr := os.ReadFile(path)
		if rerr != nil || len(raw) > 512*1024 {
			return nil
		}
		for _, re := range loaderKeyRes {
			for _, m := range re.FindAllSubmatch(raw, -1) {
				add(string(m[1]))
			}
		}
		return nil
	})
	out := make([]string, 0, len(set))
	for k := range set {
		out = append(out, k)
	}
	sort.Strings(out)
	if len(out) > 200 {
		out = out[:200]
	}
	return out
}

// stampLine is the one-line repo stamp the combined
// instructions and every slice header carry (the slicer
// finds its stamp line by the word "stamped").
func stampLine(f reconFacts, at time.Time) string {
	if !f.HasGit {
		return fmt.Sprintf("- Commit: NO_GIT (branch %s), stamped %s", f.Branch, at.UTC().Format(time.RFC3339))
	}
	return fmt.Sprintf("- Commit: %s (branch %s), stamped %s", f.ShortCommit, f.Branch, at.UTC().Format(time.RFC3339))
}

// renderTruth renders BUILD_AND_TEST_TRUTH.md from the recon
// facts, capped at the skill's 60 lines.
func renderTruth(f reconFacts, at time.Time, checkCapSec int) string {
	var b strings.Builder
	b.WriteString("# Build and test truth\n\n")
	b.WriteString(stampLine(f, at) + "\n")
	if f.HasGit {
		fmt.Fprintf(&b, "- Full commit: %s\n", f.Commit)
	} else {
		b.WriteString("- Full commit: NO_GIT\n")
	}
	fmt.Fprintf(&b, "- Dirty files: %d\n", f.DirtyCount)
	if len(f.Submodules) > 0 {
		fmt.Fprintf(&b, "- Submodules: %s\n", strings.Join(f.Submodules, ", "))
	} else {
		b.WriteString("- Submodules: none\n")
	}
	if f.RepomixVersion != "" {
		fmt.Fprintf(&b, "- Repomix: %s\n", f.RepomixVersion)
	} else {
		b.WriteString("- Repomix: unavailable (version probe failed)\n")
	}
	b.WriteString("\n## Toolchains detected\n\n")
	if len(f.Toolchains) == 0 {
		b.WriteString("- none detected\n")
	}
	for _, t := range f.Toolchains {
		if t.Version != "" {
			fmt.Fprintf(&b, "- %s: %s\n", t.Name, t.Version)
		} else {
			fmt.Fprintf(&b, "- %s: detected, version unavailable (tool not on PATH)\n", t.Name)
		}
	}
	b.WriteString("\n## Manifests found\n\n")
	if len(f.Manifests) == 0 {
		b.WriteString("- none at root or depth 2\n")
	} else {
		b.WriteString(wrapList(f.Manifests, 6) + "\n")
	}
	fmt.Fprintf(&b, "\n## Fast static checks (each capped at %ds)\n\n", checkCapSec)
	if len(f.Checks) == 0 {
		b.WriteString("- none for the detected stacks\n")
	}
	for _, c := range f.Checks {
		if c.Detail != "" {
			fmt.Fprintf(&b, "- %s: %s (%s)\n", c.Name, c.Status, c.Detail)
		} else {
			fmt.Fprintf(&b, "- %s: %s\n", c.Name, c.Status)
		}
	}
	b.WriteString("\n## Config surface (key names only; values are never recorded)\n\n")
	if len(f.EnvKeys) == 0 {
		b.WriteString("- none found\n")
	} else {
		b.WriteString(wrapList(f.EnvKeys, 8) + "\n")
	}
	text := b.String()
	lines := strings.Split(strings.TrimRight(text, "\n"), "\n")
	if len(lines) > 60 {
		lines = append(lines[:59], "- (truncated at the 60 line cap)")
		text = strings.Join(lines, "\n") + "\n"
	}
	return text
}

// wrapList renders items as dash lines, perLine items per
// line, for the truth file's compact lists.
func wrapList(items []string, perLine int) string {
	var lines []string
	for i := 0; i < len(items); i += perLine {
		end := i + perLine
		if end > len(items) {
			end = len(items)
		}
		lines = append(lines, "- "+strings.Join(items[i:end], ", "))
	}
	return strings.Join(lines, "\n")
}

// ensureAuditPacksIgnored makes sure .audit-packs/ is in the
// checkout's .gitignore BEFORE any git listing runs over the
// tree, per the skill's hygiene rule. It reports whether it
// changed the file.
func ensureAuditPacksIgnored(dir string) (bool, error) {
	path := filepath.Join(dir, ".gitignore")
	raw, err := os.ReadFile(path)
	if err != nil && !os.IsNotExist(err) {
		return false, fmt.Errorf("packbuild: reading .gitignore: %w", err)
	}
	for _, line := range strings.Split(string(raw), "\n") {
		switch strings.TrimSpace(line) {
		case ".audit-packs/", ".audit-packs", ".audit-packs/**":
			return false, nil
		}
	}
	next := string(raw)
	if next != "" && !strings.HasSuffix(next, "\n") {
		next += "\n"
	}
	next += ".audit-packs/\n"
	if err := os.WriteFile(path, []byte(next), 0o644); err != nil {
		return false, fmt.Errorf("packbuild: writing .gitignore: %w", err)
	}
	return true, nil
}
