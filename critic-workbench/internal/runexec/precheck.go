package runexec

// precheck.go runs a repo run's mechanical checks ONCE, before
// the panel starts, and folds their results into the material
// every critic reads (Chris and Vivienne's rule, adopted
// 2026-11-09: everything that can be done before the agents
// should be done by scripts, and run once, not once per critic).
//
// The checks run in the throwaway runner (internal/runner): a
// pinned clone in a scrubbed environment, gate discovery
// (scripts/check.sh, then a Makefile test or check target, then
// go test), and an EvidencePack recording each step's command,
// exit code, duration, and output hash. The pack renders into a
// short section appended to the run's material, so all five
// critics judge with the same gate results in front of them
// instead of each guessing or re-deriving them.
//
// The clone needs the same auth the bundle fetch resolved: the
// GitHub App token when the repo is installed for the calling
// account, else the user's stored GitHub token. The credential
// rides only in the clone URL, which is never logged.
//
// A pre-check failure never fails the run: the section says
// plainly what could not be run, and the panel judges the code
// as before. A repo with no discoverable gates says so too:
// no gates is a fact for the critics, not a silent pass.

import (
	"context"
	"fmt"
	"os"
	"os/exec"
	"path/filepath"
	"sort"
	"strings"

	"criticworkbench/internal/config"
	"criticworkbench/internal/diag"
	"criticworkbench/internal/idgen"
	"criticworkbench/internal/relmap"
	"criticworkbench/internal/runner"
	"criticworkbench/internal/store"
	"criticworkbench/internal/surveysvc"
	"criticworkbench/internal/toolcat"
)

// runnerToolchainDir resolves the toolchain directory the
// runner pins into its scrubbed environment (Lane 5 item 4):
// the configured directory wins; otherwise the directory of
// the go binary on this process's own PATH; otherwise empty,
// which leaves runner children on the plain system PATH
// exactly as before the pin existed.
func runnerToolchainDir(cfg config.Config) string {
	if cfg.RunnerToolchainDir != "" {
		return cfg.RunnerToolchainDir
	}
	if goBin, err := exec.LookPath("go"); err == nil {
		return filepath.Dir(goBin)
	}
	return ""
}

// runnerExtraToolchainDirs resolves the additional
// toolchain directories the runner pins into its scrubbed
// environment beside the Go toolchain directory (Lane 5
// fix round 1, gate critic finding 1c): the cargo bin
// directory and the Flutter SDK bin directory, in that
// order, each resolved the same way as the Go pin (the
// configured directory wins, otherwise the binary on this
// process's own PATH; cargo also falls back to
// $HOME/.cargo/bin, its standard install home). A
// directory that resolves nowhere is omitted, so the pin
// carries only toolchains this host actually has; a gate
// inside the clone then finds cargo and flutter on the
// scrubbed PATH exactly as it finds go.
func runnerExtraToolchainDirs(cfg config.Config) []string {
	var dirs []string
	if dir := runnerCargoBinDir(cfg); dir != "" {
		dirs = append(dirs, dir)
	}
	if dir := runnerFlutterBinDir(cfg); dir != "" {
		dirs = append(dirs, dir)
	}
	return dirs
}

func runnerCargoBinDir(cfg config.Config) string {
	if cfg.RunnerCargoBinDir != "" {
		return cfg.RunnerCargoBinDir
	}
	if cargoBin, err := exec.LookPath("cargo"); err == nil {
		return filepath.Dir(cargoBin)
	}
	if home, err := os.UserHomeDir(); err == nil {
		binDir := filepath.Join(home, ".cargo", "bin")
		if _, err := os.Stat(filepath.Join(binDir, "cargo")); err == nil {
			return binDir
		}
	}
	return ""
}

func runnerFlutterBinDir(cfg config.Config) string {
	if cfg.RunnerFlutterBinDir != "" {
		return cfg.RunnerFlutterBinDir
	}
	if flutterBin, err := exec.LookPath("flutter"); err == nil {
		return filepath.Dir(flutterBin)
	}
	return ""
}

type precheckArtifacts struct {
	relmap         *relmap.RelMap
	diagram        string
	toolFindings   []runner.ToolFinding
	wiringFindings []relmap.WiringFinding
}

// precheckGateRunner runs the mechanical checks for one repo
// source and returns the rendered material section. It is a
// package variable so tests can substitute a canned section.
// PrecheckGateRunner is the precheck gate seam.
var PrecheckGateRunner = func(e *Engine, wbOwner, userID, source string) (string, bool) {
	owner, repo, ref, ok := ParseGitHubRepoRef(source)
	if !ok {
		return "", false
	}
	ctx := context.Background()
	cloneURL := "https://github.com/" + owner + "/" + repo + ".git"
	if auth := e.AppAuthForRepo(ctx, wbOwner, owner, repo); auth != "" {
		token := strings.TrimPrefix(auth, "Bearer ")
		cloneURL = "https://x-access-token:" + token + "@github.com/" + owner + "/" + repo + ".git"
	} else if token, ok := e.h().GitHubTokenFor(ctx, userID); ok {
		cloneURL = "https://x-access-token:" + token + "@github.com/" + owner + "/" + repo + ".git"
	}
	pack, err := runner.Run(ctx, runner.Source{URL: cloneURL, Ref: ref}, runner.Options{Log: e.log, KeepWork: true, GoRace: true, ToolchainDir: runnerToolchainDir(e.cfg), ToolchainDirs: runnerExtraToolchainDirs(e.cfg)})
	if err != nil {
		e.log.Warn("runs", "precheck_failed", "the pre-panel gate run could not complete; the panel judges without it", "owner", wbOwner, "repo", owner+"/"+repo, "error", err.Error())
		return "\n\n===== MECHANICAL CHECKS (run once before the panel) =====\nThe gate runner could not complete for this repo, so no test or lint results are in front of you. Judge the code as submitted.\n", true
	}
	var rm *relmap.RelMap
	diagramSection := ""
	wiringSection := ""
	var wiringFindings []relmap.WiringFinding
	if pack.WorkDir != "" {
		defer os.RemoveAll(filepath.Dir(pack.WorkDir))
		if built, rmErr := relmap.Build(pack.WorkDir); rmErr == nil {
			rm = built
			var stats relmap.DiagramStats
			diagramSection, stats = relmap.RenderDiagramWithStats(rm, owner+"/"+repo)
			e.log.Info("relmap", "relmap_diagram_built", "built repo relationship diagram",
				"owner", wbOwner, "repo", owner+"/"+repo,
				"files", stats.Files, "edges", stats.Edges, "routes", stats.Routes,
				"tables", stats.Tables, "orphans", stats.Orphans, "truncated", stats.Truncated, "bytes", stats.Bytes)
			var wStats relmap.WiringStats
			wiringFindings, wStats = relmap.AuditWiring(pack.WorkDir, rm)
			wiringSection = relmap.RenderWiringAudit(wiringFindings, wStats)
			e.log.Info("relmap", "relmap_wiring_audited", "audited cross-layer repo wiring",
				"owner", wbOwner, "repo", owner+"/"+repo,
				"route_mismatches", wStats.RouteMismatches, "env_drift", wStats.EnvDrift, "orphans", wStats.Orphans, "total", wStats.Total)
		} else {
			e.log.Warn("runs", "relmap_diagram_failed", "building relationship diagram failed; continuing without it", "owner", wbOwner, "repo", owner+"/"+repo, "error", rmErr.Error())
		}
	}
	e.precheckArtifactsByRepo.Store(source, precheckArtifacts{
		relmap:         rm,
		diagram:        diagramSection,
		toolFindings:   pack.ToolFindings,
		wiringFindings: wiringFindings,
	})
	return renderEvidencePack(owner+"/"+repo, pack) + renderRoutedSection(pack) + renderToolSection(pack) + diagramSection + wiringSection, true
}

func mapToolSeverity(s string) string {
	switch strings.ToLower(strings.TrimSpace(s)) {
	case "error", "critical", "high":
		return "high"
	case "warning", "warn", "medium":
		return "medium"
	default:
		return "low"
	}
}

func storeToolFindingsForRun(runs *store.Memory, log *diag.Logger, owner, runID string, findings []runner.ToolFinding) int {
	if runs == nil || len(findings) == 0 {
		return 0
	}
	stored := 0
	seen := make(map[string]bool, len(findings))
	for _, tf := range findings {
		key := fmt.Sprintf("%s|%s|%d|%s|%s", tf.ToolID, tf.Path, tf.Line, tf.Rule, tf.Message)
		if seen[key] {
			continue
		}
		seen[key] = true
		title := fmt.Sprintf("[%s] %s: %s", tf.ToolID, tf.Rule, tf.Message)
		if tf.Rule == "" {
			title = fmt.Sprintf("[%s] %s", tf.ToolID, tf.Message)
		}
		ev := fmt.Sprintf("%s:%d (%s %s): %s", tf.Path, tf.Line, tf.ToolID, tf.Rule, tf.Message)
		if _, err := runs.AddFinding(store.Finding{
			ID:         idgen.NewPrefixedID("finding-tool"),
			RunID:      runID,
			Owner:      owner,
			Critic:     1,
			Severity:   mapToolSeverity(tf.Severity),
			Title:      title,
			Evidence:   ev,
			File:       tf.Path,
			Line:       tf.Line,
			Confidence: 10,
			Category:   "code",
			Scenario:   "Detected deterministically by static analyzer " + tf.ToolID,
		}); err == nil {
			stored++
		} else if log != nil {
			log.Refuse("runs", "tool_finding_store_failed", "static analyzer finding was not stored", "owner", owner, "run_id", runID, "tool", tf.ToolID, "error", err.Error())
		}
	}
	return stored
}

func storeWiringFindingsForRun(runs *store.Memory, log *diag.Logger, owner, runID string, findings []relmap.WiringFinding) int {
	if runs == nil || len(findings) == 0 {
		return 0
	}
	stored := 0
	for _, wf := range findings {
		if _, err := runs.AddFinding(store.Finding{
			ID:         idgen.NewPrefixedID("finding-wire"),
			RunID:      runID,
			Owner:      owner,
			Critic:     1,
			Severity:   wf.Severity,
			Title:      wf.Title,
			Evidence:   wf.Evidence,
			File:       wf.File,
			Line:       wf.Line,
			Confidence: 9,
			Category:   wf.Category,
			Scenario:   wf.Scenario,
		}); err == nil {
			stored++
		} else if log != nil {
			log.Refuse("relmap", "wiring_finding_store_failed", "cross-layer wiring finding was not stored", "owner", owner, "run_id", runID, "kind", wf.Kind, "error", err.Error())
		}
	}
	return stored
}

// renderEvidencePack renders one EvidencePack as the material
// section the critics read: one line per step with the command,
// the verdict, and how long it took, plus the gates step's
// output tail when it carries one (a failing gate's last lines
// are the evidence the critics need). A step that could not
// produce an exit code says its plain reason instead.
func renderEvidencePack(repoName string, pack runner.EvidencePack) string {
	var b strings.Builder
	b.WriteString("\n\n===== MECHANICAL CHECKS (run once before the panel) =====\n")
	fmt.Fprintf(&b, "Repo %s at commit %s. These checks ran once, before the panel, in a clean clone with a scrubbed environment. Every critic reads the same results; do not assume a check passed unless it says so here.\n", repoName, pack.CommitSHA)
	verdict := "ALL CHECKS PASSED"
	if !pack.OK {
		verdict = "CHECKS DID NOT ALL PASS"
	}
	fmt.Fprintf(&b, "Overall: %s\n", verdict)
	for _, step := range pack.Steps {
		switch {
		case step.Err != "":
			fmt.Fprintf(&b, "- %s: could not run: %s\n", step.Name, step.Err)
		case step.Passed:
			fmt.Fprintf(&b, "- %s: PASSED (command: %s, exit 0, %s)\n", step.Name, step.Command, step.Duration.Round(100_000_000))
		default:
			fmt.Fprintf(&b, "- %s: FAILED (command: %s, exit %d, %s)\n", step.Name, step.Command, step.ExitCode, step.Duration.Round(100_000_000))
		}
		if step.OutputTail != "" {
			label := ""
			switch {
			case step.Name == runner.StepGates:
				label = "Gate output, last lines:"
			case strings.HasPrefix(step.Name, "pack:") && !step.Passed && step.Err == "":
				// A routed pack that ran and failed: its tail is
				// the evidence for the failure, the same standing
				// the gates step's tail has.
				label = "Check output, last lines:"
			}
			if label != "" {
				fmt.Fprintf(&b, "%s\n%s\n", label, strings.TrimSpace(step.OutputTail))
			}
		}
	}
	return b.String()
}

// routedLanguageNames maps the router's language keys to the
// display names the routed section prints. It mirrors the
// inventory package's display map (internal/inventory); the
// two must agree, and both sides' tests pin their own copy.
var routedLanguageNames = map[string]string{
	"go": "Go", "rust": "Rust", "dart": "Dart",
	"javascript": "JavaScript", "typescript": "TypeScript",
	"python": "Python", "html": "HTML", "css": "CSS",
	"markdown": "Markdown", "json": "JSON", "mojo": "Mojo",
	"other": "Other",
}

func routedLanguageName(key string) string {
	if name, ok := routedLanguageNames[key]; ok {
		return name
	}
	return key
}

// routedPackLanguages are the language keys the runner can
// run a standard check pack for, in board order.
var routedPackLanguages = []string{"go", "rust", "dart", "python"}

// renderRoutedSection renders the router's census of the
// repo and the per-language check decisions (TODO T-H.21)
// as the material section that follows the mechanical
// checks section: what is actually in the repo, counted by
// language and by kind, and for each language present, what
// the router did about it (a pack ran and passed, ran and
// failed, was skipped and why, or the repo's own gate
// already covers it). A pack with no inventory renders
// nothing: the section never invents a census.
func renderRoutedSection(pack runner.EvidencePack) string {
	inv := pack.Inventory
	if inv == nil {
		return ""
	}
	var b strings.Builder
	b.WriteString("\n\n===== ROUTED CHECKS (by what is actually in the repo) =====\n")
	kindCounts := make(map[string]int, len(inv.ByKind))
	for _, kc := range inv.ByKind {
		kindCounts[kc.Key] = kc.Files
	}
	var kindParts []string
	for _, kind := range []string{"source", "test", "config", "doc", "data"} {
		if n := kindCounts[kind]; n > 0 {
			kindParts = append(kindParts, fmt.Sprintf("%d %s", n, kind))
		}
	}
	fmt.Fprintf(&b, "Files routed: %d (%s).\n", inv.TotalFiles, strings.Join(kindParts, ", "))
	langCounts := make(map[string]int, len(inv.ByLanguage))
	var langParts []string
	for _, lc := range inv.ByLanguage {
		langCounts[lc.Key] = lc.Files
		noun := "files"
		if lc.Files == 1 {
			noun = "file"
		}
		langParts = append(langParts, fmt.Sprintf("%s %d %s", routedLanguageName(lc.Key), lc.Files, noun))
	}
	fmt.Fprintf(&b, "Languages: %s.\n", strings.Join(langParts, ", "))

	steps := make(map[string]runner.StepResult, len(pack.Steps))
	gatesCommand := ""
	for _, step := range pack.Steps {
		steps[step.Name] = step
		if step.Name == runner.StepGates {
			gatesCommand = step.Command
		}
	}
	coveredByOwnGate := gatesCommand == "sh scripts/check.sh"

	for _, lc := range inv.ByLanguage {
		key := lc.Key
		name := routedLanguageName(key)
		switch key {
		case "go", "rust", "dart", "python":
			step, ran := steps["pack:"+key]
			switch {
			case ran && step.Err != "":
				fmt.Fprintf(&b, "- %s: skipped: %s\n", name, step.Err)
			case ran && step.Passed:
				fmt.Fprintf(&b, "- %s: the standard check ran and passed (%s).\n", name, step.Command)
			case ran:
				fmt.Fprintf(&b, "- %s: the standard check ran and FAILED (%s, exit %d).\n", name, step.Command, step.ExitCode)
			case coveredByOwnGate:
				fmt.Fprintf(&b, "- %s: covered by the repo's own gate (scripts/check.sh); no separate pack ran.\n", name)
			case key == "go" && gatesCommand == "go test ./...":
				fmt.Fprintf(&b, "- %s: covered by the repo's gates step (go test ./...); no separate pack ran.\n", name)
			case key == "dart":
				fmt.Fprintf(&b, "- %s: no standard check ran: no pubspec.yaml at the repo root.\n", name)
			default:
				fmt.Fprintf(&b, "- %s: no separate pack ran.\n", name)
			}
		default:
			if (key == "javascript" || key == "typescript") && len(catalogToolNamesForLanguage(pack, key)) > 0 {
				fmt.Fprintf(&b, "- %s: catalog tool checks ran before the panel: %s (see the tool findings section below).\n", name, strings.Join(catalogToolNamesForLanguage(pack, key), ", "))
			} else {
				fmt.Fprintf(&b, "- %s: no standard check for %s runs in the scrubbed clone (project dependencies are not installed there).\n", name, name)
			}
		}
	}
	if !coveredByOwnGate {
		for _, key := range routedPackLanguages {
			if langCounts[key] == 0 {
				fmt.Fprintf(&b, "- %s: not present in this repo; no check ran.\n", routedLanguageName(key))
			}
		}
	}
	return b.String()
}

// catalogToolNamesForLanguage returns the display names, in
// step order, of the catalog tool steps in pack that apply
// to the given inventory language key (directly or as a
// repo-wide "all" tool is NOT counted: a repo-wide tool is
// not a language check, and the routed lines name only the
// tools that cover the language itself).
func catalogToolNamesForLanguage(pack runner.EvidencePack, langKey string) []string {
	var names []string
	for _, step := range pack.Steps {
		if !strings.HasPrefix(step.Name, "tool:") {
			continue
		}
		tool, ok := toolcat.Lookup(strings.TrimPrefix(step.Name, "tool:"))
		if !ok {
			continue
		}
		for _, lang := range tool.Languages {
			if lang == langKey {
				names = append(names, tool.Name)
				break
			}
		}
	}
	return names
}

// renderToolSection renders the catalog tool stage of the
// precheck (TODO T-H.22) as the material section that
// follows the routed section: one outcome line per tool
// step (ran clean, ran with findings, failed, or skipped
// with its reason), then the parsed findings grouped by
// tool, capped so the section stays a survey. When no tool
// steps ran, the section is the header plus exactly one
// line saying so, naming the repo's own gate when
// scripts/check.sh suppression is the reason.
func renderToolSection(pack runner.EvidencePack) string {
	var b strings.Builder
	b.WriteString("\n\n===== TOOL FINDINGS (scripts, run once before the panel) =====\n")

	var toolSteps []runner.StepResult
	gatesCommand := ""
	for _, step := range pack.Steps {
		if strings.HasPrefix(step.Name, "tool:") {
			toolSteps = append(toolSteps, step)
		}
		if step.Name == runner.StepGates {
			gatesCommand = step.Command
		}
	}
	if len(toolSteps) == 0 {
		if gatesCommand == "sh scripts/check.sh" {
			b.WriteString("No catalog tools ran: the repo's own gate (scripts/check.sh) covered the checks.\n")
		} else {
			b.WriteString("No catalog tools ran for this repo.\n")
		}
		return b.String()
	}

	findingsByTool := make(map[string][]runner.ToolFinding)
	for _, f := range pack.ToolFindings {
		findingsByTool[f.ToolID] = append(findingsByTool[f.ToolID], f)
	}
	nameOf := func(id string) string {
		if tool, ok := toolcat.Lookup(id); ok {
			return tool.Name
		}
		return id
	}

	for _, step := range toolSteps {
		id := strings.TrimPrefix(step.Name, "tool:")
		findings := findingsByTool[id]
		switch {
		case step.Err != "":
			fmt.Fprintf(&b, "- %s: skipped: %s\n", nameOf(id), step.Err)
		case len(findings) > 0:
			noun := "findings"
			if len(findings) == 1 {
				noun = "finding"
			}
			fmt.Fprintf(&b, "- %s: ran with %d %s.\n", nameOf(id), len(findings), noun)
		case !step.Passed:
			fmt.Fprintf(&b, "- %s: failed (command: %s, exit %d).\n", nameOf(id), step.Command, step.ExitCode)
		default:
			fmt.Fprintf(&b, "- %s: ran clean.\n", nameOf(id))
		}
	}

	const maxFindingLines = 100
	printed := 0
	for _, step := range toolSteps {
		id := strings.TrimPrefix(step.Name, "tool:")
		findings := findingsByTool[id]
		if len(findings) == 0 {
			continue
		}
		fmt.Fprintf(&b, "Findings from %s:\n", nameOf(id))
		for _, f := range findings {
			if printed >= maxFindingLines {
				break
			}
			printed++
			loc := f.Path
			if f.Line > 0 {
				loc = fmt.Sprintf("%s:%d", f.Path, f.Line)
			}
			if f.Rule != "" {
				fmt.Fprintf(&b, "- %s [%s] %s\n", loc, f.Rule, f.Message)
			} else {
				fmt.Fprintf(&b, "- %s %s\n", loc, f.Message)
			}
		}
		if printed >= maxFindingLines {
			break
		}
	}
	if printed >= maxFindingLines {
		total := 0
		for _, step := range toolSteps {
			total += len(findingsByTool[strings.TrimPrefix(step.Name, "tool:")])
		}
		if total > printed {
			fmt.Fprintf(&b, "(%d more findings not shown; the section caps at %d finding lines.)\n", total-printed, maxFindingLines)
		}
	}
	b.WriteString("These are machine findings from scripts, not verdicts. Judge them like any other evidence; a finding the code disproves is a false positive to name, not to obey.\n")
	return b.String()
}

// renderRelationSection renders a repo survey's relation
// map as the material section that follows the routed checks
// section (TODO T-H.22): the map folded by folder, because a
// full per-file map of a real repo is far too large for the
// material. The critics get the shape (which folders hold
// the files, which folders they link to, and the most
// linked-to targets); the full map lives in the survey
// store. At most the top eight folders by file count are
// named, and the section never exceeds forty lines. A nil
// survey or a survey with no map renders nothing: the
// section never invents relations.
func RenderRelationSection(sv *relmap.Survey) string {
	if sv == nil || sv.Relations == nil {
		return ""
	}
	m := sv.Relations
	folderOfFile := func(p string) string {
		if i := strings.Index(p, "/"); i >= 0 {
			return p[:i]
		}
		return "(root)"
	}
	folderOfTarget := func(p string) string {
		if strings.HasSuffix(p, "/") {
			return strings.Split(strings.TrimSuffix(p, "/"), "/")[0]
		}
		return folderOfFile(p)
	}
	type folderInfo struct {
		files   int
		linksTo map[string]bool
	}
	folders := map[string]*folderInfo{}
	folderFor := func(name string) *folderInfo {
		fi, ok := folders[name]
		if !ok {
			fi = &folderInfo{linksTo: map[string]bool{}}
			folders[name] = fi
		}
		return fi
	}
	for _, f := range m.Files {
		folderFor(folderOfFile(f.Path)).files++
	}
	inbound := map[string]int{}
	for _, e := range m.Resolved {
		inbound[e.To]++
		fromFolder := folderOfFile(e.From)
		toFolder := folderOfTarget(e.To)
		if fromFolder != toFolder {
			folderFor(fromFolder).linksTo[toFolder] = true
		}
	}
	names := make([]string, 0, len(folders))
	for name := range folders {
		names = append(names, name)
	}
	sort.Slice(names, func(i, j int) bool {
		if folders[names[i]].files != folders[names[j]].files {
			return folders[names[i]].files > folders[names[j]].files
		}
		return names[i] < names[j]
	})
	if len(names) > 8 {
		names = names[:8]
	}
	label := func(name string) string {
		if name == "(root)" {
			return name
		}
		return name + "/"
	}

	var b strings.Builder
	lines := 0
	line := func(s string) {
		if lines >= 40 {
			return
		}
		b.WriteString(s)
		lines++
	}
	line("\n\n===== RELATION MAP (how the files connect) =====\n")
	line(fmt.Sprintf("Repo %s at commit %s. Files mapped: %d, links: %d. The map is folded by folder; the full per-file map is stored with the run's survey.\n", sv.Repo, sv.CommitSHA, len(m.Files), len(m.Resolved)))
	for _, name := range names {
		fi := folders[name]
		links := surveysvc.SortedFolderNames(fi.linksTo)
		labels := make([]string, 0, len(links))
		for _, l := range links {
			labels = append(labels, label(l))
		}
		linkText := "no other folder"
		if len(labels) > 0 {
			linkText = strings.Join(labels, ", ")
		}
		noun := "files"
		if fi.files == 1 {
			noun = "file"
		}
		line(fmt.Sprintf("- %s: %d %s, links to %s\n", label(name), fi.files, noun, linkText))
	}
	if len(inbound) > 0 {
		type target struct {
			name  string
			count int
		}
		targets := make([]target, 0, len(inbound))
		for name, count := range inbound {
			targets = append(targets, target{name, count})
		}
		sort.Slice(targets, func(i, j int) bool {
			if targets[i].count != targets[j].count {
				return targets[i].count > targets[j].count
			}
			return targets[i].name < targets[j].name
		})
		if len(targets) > 5 {
			targets = targets[:5]
		}
		parts := make([]string, 0, len(targets))
		for _, tg := range targets {
			noun := "links"
			if tg.count == 1 {
				noun = "link"
			}
			parts = append(parts, fmt.Sprintf("%s (%d %s)", tg.name, tg.count, noun))
		}
		line("Most linked to: " + strings.Join(parts, ", ") + "\n")
	}
	return b.String()
}

// precheckSection returns the mechanical-checks section for a
// run whose primary or companion side is a repo, or "" when
// neither side is one. For a pair, the repo side's checks are
// the ones that run.
func (e *Engine) precheckSection(owner, userID, sourceType, source, companionType, companionSource string) string {
	repoSource := ""
	if sourceType == "repo" {
		repoSource = source
	} else if companionType == "repo" {
		repoSource = companionSource
	}
	if repoSource == "" {
		return ""
	}
	section, _ := PrecheckGateRunner(e, owner, userID, repoSource)
	return section
}
