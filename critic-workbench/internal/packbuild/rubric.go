package packbuild

// The rubric, the kernel context, and the combined
// instructions assembly. The rubric is generated per build
// from the recon facts and tailored to the detected stack,
// with one hard rule from the skill: existing human
// Intentional Design and Do Not Flag notes are preserved
// VERBATIM. The generator refreshes the stamp and the facts
// around them; it never rewrites a preserved block.

import (
	"fmt"
	"os"
	"path/filepath"
	"regexp"
	"strings"
	"time"
)

// extractPreservedSections returns the human sections of an
// existing rubric whose headings name Intentional Design or
// Do Not Flag, verbatim (heading line included), in file
// order. A section runs from its ## heading to the next ##
// heading or the end of the file.
func extractPreservedSections(existing string) []string {
	lines := strings.Split(existing, "\n")
	var out []string
	var cur []string
	keep := false
	flush := func() {
		if keep && len(cur) > 0 {
			out = append(out, strings.TrimRight(strings.Join(cur, "\n"), "\n"))
		}
		cur = nil
		keep = false
	}
	for _, line := range lines {
		if strings.HasPrefix(line, "## ") {
			flush()
			heading := strings.ToLower(line)
			keep = strings.Contains(heading, "intentional design") || strings.Contains(heading, "do not flag")
		}
		if keep {
			cur = append(cur, line)
		}
	}
	flush()
	return out
}

// rubricLineCap is the skill's rubric line cap in force:
// the rendered rubric stays at or under it whenever the
// generated sections can shrink to fit.
const rubricLineCap = 94

// buildRubric renders AUDIT_RUBRIC.md for one build: the
// fresh stamp and facts, the threat model with the preserved
// human blocks spliced in (or the empty-section marker when
// the repo has none yet), stack-tailored invariants and
// failure modes, and the reviewer contract. It reports
// whether human notes were preserved, and the line overage
// when the preserved blocks alone push past the cap.
//
// The cap is enforced against the GENERATED sections only:
// when the render runs over, generated bullets are dropped
// (failure modes first, then invariants, then the overview)
// until it fits. A preserved block is never cut: if the
// preserved blocks alone exceed the cap, they are kept whole
// and the overage is reported so the caller can record it on
// the manifest, because a manifest that claims verbatim
// preservation over a truncated block would be lying.
func buildRubric(dir string, f reconFacts, mode Mode, at time.Time) (string, bool, int) {
	var preserved []string
	if raw, err := os.ReadFile(filepath.Join(dir, "AUDIT_RUBRIC.md")); err == nil {
		preserved = extractPreservedSections(string(raw))
	}
	overview := overviewBullets(dir, f)
	invariants := invariantsFor(f.Stacks)
	failures := failureModesFor(f.Stacks)
	render := func() string {
		var b strings.Builder
		b.WriteString("# Audit rubric\n\n")
		b.WriteString(stampLine(f, at) + "\n")
		if len(f.Stacks) > 0 {
			fmt.Fprintf(&b, "- Stack: %s\n", strings.Join(f.Stacks, ", "))
		} else {
			b.WriteString("- Stack: not detected\n")
		}
		if len(f.Toolchains) > 0 {
			var parts []string
			for _, t := range f.Toolchains {
				if t.Version != "" {
					parts = append(parts, t.Name+" "+t.Version)
				} else {
					parts = append(parts, t.Name+" (version unavailable)")
				}
			}
			fmt.Fprintf(&b, "- Toolchains: %s\n", strings.Join(parts, ", "))
		}
		b.WriteString("\n## System overview and threat model\n\n")
		for _, bullet := range overview {
			b.WriteString("- " + bullet + "\n")
		}
		b.WriteString("\n")
		if len(preserved) > 0 {
			for _, block := range preserved {
				b.WriteString(block + "\n\n")
			}
		} else {
			b.WriteString("## Intentional Design / Do Not Flag\n\n- None recorded yet. Human notes under a heading naming Intentional Design or Do Not Flag are preserved verbatim by the pack builder.\n\n")
		}
		b.WriteString("## Critical Invariants\n\n")
		for _, inv := range invariants {
			b.WriteString("- " + inv + "\n")
		}
		b.WriteString("\n## Target failure modes\n\n")
		for _, fm := range failures {
			b.WriteString("- " + fm + "\n")
		}
		b.WriteString("\n## Required Reviewer Contract\n\n")
		b.WriteString("- Report ONLY verified issues: exact file:line, severity (CRITICAL, HIGH, or MEDIUM), a concrete failing input or exploit path, and a minimal fix.\n")
		b.WriteString("- No style findings, no speculation, no issue without a failing path.\n")
		if mode == ModeFullRepo {
			b.WriteString("- For FULL_REPO mode, also return a ranked list of the compressed folders that need an uncompressed follow-up slice.\n")
		}
		return b.String()
	}
	text := render()
	countLines := func(s string) int {
		return len(strings.Split(strings.TrimRight(s, "\n"), "\n"))
	}
	for countLines(text) > rubricLineCap {
		switch {
		case len(failures) > 0:
			failures = failures[:len(failures)-1]
		case len(invariants) > 0:
			invariants = invariants[:len(invariants)-1]
		case len(overview) > 0:
			overview = overview[:len(overview)-1]
		default:
			// Only fixed and preserved lines remain over
			// the cap: preservation outranks the cap, so
			// the text stands whole and the overage is
			// the caller's manifest fact.
			return text, len(preserved) > 0, countLines(text) - rubricLineCap
		}
		text = render()
	}
	return text, len(preserved) > 0, 0
}

// overviewBullets derives the threat model bullets from the
// recon facts: detected entry points, the standard trust
// boundary statement, and the deployment exposure the
// checkout's own files show.
func overviewBullets(dir string, f reconFacts) []string {
	var out []string
	var entries []string
	for _, s := range f.Stacks {
		switch s {
		case "go":
			entries = append(entries, "Go packages and any cmd/ entry points")
		case "node":
			entries = append(entries, "package.json scripts and web entry points")
		case "flutter":
			entries = append(entries, "the Dart app entry under lib/")
		case "python":
			entries = append(entries, "Python modules and console entry points")
		case "rust":
			entries = append(entries, "Rust crates and their binary entry points")
		case "mojo", "cpp":
			entries = append(entries, "kernel and native entry points")
		}
	}
	if len(entries) > 0 {
		out = append(out, "Entry points: "+strings.Join(entries, "; ")+".")
	}
	if len(f.TopDirs) > 0 {
		out = append(out, "Top-level areas: "+strings.Join(f.TopDirs, ", ")+".")
	}
	out = append(out, "Trust boundaries: process inputs (command line, HTTP requests, files, environment) are untrusted until validated; credentials and tokens are never logged, printed, or packed.")
	if _, err := os.Stat(filepath.Join(dir, "Dockerfile")); err == nil {
		out = append(out, "Deployment exposure: ships as a container (Dockerfile present at the root); whatever the image serves is the exposed surface.")
	} else if _, err := os.Stat(filepath.Join(dir, "docker-compose.yml")); err == nil {
		out = append(out, "Deployment exposure: runs under docker-compose; the composed services are the exposed surface.")
	} else {
		out = append(out, "Deployment exposure: no container files detected; exposure follows the host process and its listeners.")
	}
	return out
}

// invariantsFor returns the critical invariants for the
// detected stacks: the shared set plus the stack's own.
func invariantsFor(stacks []string) []string {
	out := []string{
		"Secrets never appear in logs, packs, error messages, or stored artifacts.",
		"Every refusal names its reason in plain language; no silent fallbacks and no swallowed errors on write paths.",
	}
	for _, s := range stacks {
		switch s {
		case "go":
			out = append(out, "Errors are wrapped with context and checked; a failed write is never reported as success.")
		case "rust":
			out = append(out, "No unwrap or expect on a value the environment or an attacker controls.")
		case "flutter":
			out = append(out, "Tokens and credentials are never kept in plain local storage or written to logs.")
		case "node":
			out = append(out, "Every request path validates and authorizes input before it reaches a store, a shell, or another service.")
		case "python":
			out = append(out, "No eval, exec, or shell execution on data that crossed a trust boundary.")
		case "mojo", "cpp":
			out = append(out, "Kernel math matches the FP32 reference within the stated tolerance, including prime shapes (M=1, N=13, K=129, seq_len=17).")
			out = append(out, "No out-of-bounds global or shared memory access for any shape; index math cannot overflow.")
		}
	}
	if len(out) > 7 {
		out = out[:7]
	}
	return out
}

// failureModesFor returns the skill's per-stack target
// failure modes, merged across the detected stacks and
// capped at seven.
func failureModesFor(stacks []string) []string {
	web := []string{
		"Authorization bypass and IDOR: one account reaching another account's objects by id.",
		"Server-side request forgery through a user-supplied URL the server fetches.",
		"Injection: SQL, command, or template input reaching an interpreter unescaped.",
		"Webhook and callback signature verification missing or checked after the action.",
		"Secrets or personal data written to logs, errors, or analytics.",
	}
	mobile := []string{
		"Tokens in insecure local storage, deep link hijacking, and WebView bridges exposed to page content.",
		"Certificate validation disabled or hostname checks bypassed on any network path.",
		"Exported components and URL handlers accepting actions from other apps without a check.",
	}
	kernel := []string{
		"Race conditions in parallel loops and missing barriers around shared memory reuse.",
		"Integer overflow in index and offset math on large or prime shapes.",
		"NaN or Inf propagation and silent accuracy loss against the FP32 reference.",
		"Missing bounds checks on tensor dimensions an attacker or a bad config controls.",
	}
	var out []string
	seen := map[string]bool{}
	add := func(list []string) {
		for _, item := range list {
			if !seen[item] {
				seen[item] = true
				out = append(out, item)
			}
		}
	}
	for _, s := range stacks {
		switch s {
		case "go", "node", "python":
			add(web)
		case "flutter":
			add(mobile)
		case "mojo", "cpp", "rust":
			add(kernel)
		}
	}
	if len(out) == 0 {
		add(web)
	}
	if len(out) > 7 {
		out = out[:7]
	}
	return out
}

// assembleCombined concatenates the combined instructions in
// the skill's order: rubric, truth, then the mode context
// (kernel context or the change diff) when there is one.
func assembleCombined(rubric, truth, modeContext string) string {
	parts := []string{strings.TrimRight(rubric, "\n"), strings.TrimRight(truth, "\n")}
	if strings.TrimSpace(modeContext) != "" {
		parts = append(parts, strings.TrimRight(modeContext, "\n"))
	}
	return strings.Join(parts, "\n\n") + "\n"
}

// gpuArchRe finds GPU architecture tokens in build configs
// and sources (NVIDIA sm_XX and compute_XX, AMD gfxXXX).
var gpuArchRe = regexp.MustCompile(`\b(sm|compute|gfx)[_]?(\d{2,4}[a-z]?)\b`)

// renderKernelContext renders KERNEL_CONTEXT.md for KERNEL
// mode with ONLY verified facts: anything the checkout does
// not state is MISSING or TBD, never invented, per the
// skill. It stays under 60 lines.
func renderKernelContext(kernelName string, f reconFacts, included, missing []string, scannedText string, at time.Time) string {
	var b strings.Builder
	fmt.Fprintf(&b, "# Kernel context: %s\n\n", kernelName)
	b.WriteString(stampLine(f, at) + "\n")
	b.WriteString("\n## Toolchains\n\n")
	wrote := false
	for _, t := range f.Toolchains {
		if t.Version != "" {
			fmt.Fprintf(&b, "- %s: %s\n", t.Name, t.Version)
			wrote = true
		}
	}
	if !wrote {
		b.WriteString("- MISSING (no toolchain version probed)\n")
	}
	b.WriteString("\n## GPU target\n\n")
	archs := map[string]bool{}
	for _, m := range gpuArchRe.FindAllStringSubmatch(scannedText, -1) {
		archs[m[1]+m[2]] = true
	}
	if len(archs) == 0 {
		b.WriteString("- GPU arch: MISSING (no arch token in the build config or sources)\n")
		b.WriteString("- Warp / wavefront width: MISSING\n")
	} else {
		var names []string
		width := ""
		for a := range archs {
			names = append(names, a)
			if strings.HasPrefix(a, "gfx") {
				width = "64 (AMD wavefront)"
			} else if width == "" {
				width = "32 (NVIDIA warp)"
			}
		}
		fmt.Fprintf(&b, "- GPU arch: %s\n", strings.Join(names, ", "))
		fmt.Fprintf(&b, "- Warp / wavefront width: %s\n", width)
	}
	b.WriteString("- Shared-memory limits: MISSING (not stated in the packed files)\n")
	b.WriteString("\n## Math contract\n\n")
	hasReference := false
	for _, path := range included {
		lower := strings.ToLower(path)
		if strings.Contains(lower, "reference") || strings.Contains(lower, "naive") {
			hasReference = true
			fmt.Fprintf(&b, "- Naive CPU / FP32 reference included: %s\n", path)
		}
	}
	if !hasReference {
		b.WriteString("- Naive CPU / FP32 reference: MISSING\n")
	}
	b.WriteString("- Numerical accuracy on prime shapes (M=1, N=13, K=129, seq_len=17) vs FP32: MISSING\n")
	b.WriteString("- Measured throughput (tok/s or GB/s): TBD\n")
	b.WriteString("\n## Packed files\n\n")
	for _, path := range included {
		b.WriteString("- " + path + "\n")
	}
	if len(missing) > 0 {
		b.WriteString("\n## Missing pieces\n\n")
		for _, m := range missing {
			b.WriteString("- " + m + "\n")
		}
	}
	text := b.String()
	lines := strings.Split(strings.TrimRight(text, "\n"), "\n")
	if len(lines) > 59 {
		lines = lines[:59]
		text = strings.Join(lines, "\n") + "\n"
	}
	return text
}
