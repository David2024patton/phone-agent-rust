// Package toolcat is the catalog of external code checking
// tools the Critic can run against a repo inside the runner
// sandbox. The list follows CodeRabbit's published tool
// catalog (docs.coderabbit.ai/tools/list, read 2026-11-09):
// the same open source linters, pattern scanners, secret
// scanners, and security analyzers their review pipeline
// runs, recorded here as data the workbench routes by the
// repo inventory exactly the way the T-H.21 runner packs
// route.
//
// Design rules:
//
//   - This package is catalog data only. Nothing here
//     executes a tool; the execution wave looks a tool up,
//     resolves its Binary in the scrubbed runner
//     environment, and runs it as one recorded step in the
//     precheck stage, ahead of the panel.
//   - Every entry records the tool's license, in SPDX form,
//     before the tool ships in the runner image. An entry
//     whose license could not be confirmed at catalog time
//     carries License "unknown" and a source comment saying
//     it must be verified before the tool ships; an unknown
//     license never reads as an open one. Tools invoked as
//     separate binaries (TruffleHog, AGPL-3.0-only) are
//     never linked into workbench code.
//   - A tool with an empty Binary has no single command
//     line binary in this shape (a library, a service, a
//     module for another shell). The runner treats an empty
//     Binary as not runnable and degrades the tool to a
//     named skip: "skipped, not passed", never a silent
//     pass and never a failure of the run.
//   - Tools never fail the run, with one named
//     exception (Lane 5 item 5, Critic 7, 2026-12-07):
//     a tool marked Required that is missing, cannot
//     start, or times out records its step as skipped
//     AND not passed, so the evidence pack's verdict is
//     not-pass until the required scanner actually runs.
//     Every other tool follows the standing rule:
//     missing, cannot start, times out, or exits
//     non-zero is evidence for the panel, recorded like
//     the runner packs record it, and the panel's
//     evidence gate decides what survives. A required
//     tool that runs and exits non-zero is a real
//     failure step, exactly like any other tool.
//   - Args are conservative and read-only: no autofix, no
//     writes, no network flags. Where a tool needs a file
//     list, a ruleset, or a build command rather than a
//     directory, Args stays nil and the entry's source
//     comment says the execution wave's pack glue supplies
//     it; a placeholder argument would be fake precision.
//   - Languages are the inventory package's language keys
//     (internal/inventory). Cross-cutting tools that apply
//     to a whole repo carry the single pseudo key "all".
//     Languages the inventory has no key for (PHP, Ruby,
//     Java, shell, SQL, and the rest) land in "other",
//     which is honest routing today; refinements land with
//     the inventory if it ever grows those keys.
package toolcat

import "time"

// Category names the one job a catalog tool does. Every
// entry carries exactly one.
const (
	CategoryMultipurpose   = "multipurpose"
	CategorySecrets        = "secrets"
	CategoryVulnerability  = "vulnerability"
	CategoryPrivacy        = "privacy"
	CategoryInfrastructure = "infrastructure"
	CategoryLanguage       = "language"
)

// AllLanguages is the pseudo language key cross-cutting
// tools carry: the tool applies to the whole repo, whatever
// languages the inventory finds in it.
const AllLanguages = "all"

// Tool is one catalog entry: a checking tool, the languages
// it applies to, and how the runner will invoke it.
type Tool struct {
	// ID is the tool's slug in CodeRabbit's published
	// catalog. It is the stable key other code looks the
	// tool up by.
	ID string
	// Name is the human display name.
	Name string
	// Category is exactly one of the Category constants.
	Category string
	// License is the tool's license as an SPDX identifier,
	// or "unknown" when it could not be confirmed at
	// catalog time; see the package rules above.
	License string
	// Languages are the inventory language keys the tool
	// applies to, or the single pseudo key "all" for a
	// repo-wide tool.
	Languages []string
	// Binary is the executable name the runner looks up in
	// its scrubbed environment. Empty means the tool has
	// no single command line binary in this shape and
	// degrades to a named skip at run time.
	Binary string
	// Args are the analysis arguments to run against the
	// clone root: minimal, read-only, no autofix, no
	// network. Nil means the execution wave's pack glue
	// supplies what the tool needs (a file list, a
	// ruleset, a build command); see the entry's comment.
	Args []string
	// Timeout is the per-tool budget in the runner: fast
	// linters get two minutes, heavy analyzers up to five.
	Timeout time.Duration
	// Version is the pinned version string the runner
	// image will install, or
	// "latest-pinned-at-image-build" where the catalog
	// does not pin a number it can stand behind.
	Version string
	// Required marks a tool the evidence pack cannot
	// honestly pass without (Lane 5 item 5, Critic 7,
	// 2026-12-07): the cross-cutting security scanners
	// (multipurpose static analysis, secrets, dependency
	// vulnerabilities, infrastructure and image scans).
	// For a required tool the runner's degraded skip
	// counts as not passed, so a pack produced on a
	// machine missing a required scanner says so in its
	// verdict instead of recording the skip as a pass.
	// Optional tools keep the standing rule: a skip is
	// recorded, never a failure.
	Required bool
}

// catalogByID indexes Catalog once for Lookup.
var catalogByID = func() map[string]Tool {
	m := make(map[string]Tool, len(Catalog))
	for _, t := range Catalog {
		m[t.ID] = t
	}
	return m
}()

// Lookup returns the catalog entry for a tool ID.
func Lookup(id string) (Tool, bool) {
	t, ok := catalogByID[id]
	return t, ok
}

// ToolsForLanguage returns every tool that applies to the
// inventory language key: tools naming the key, plus every
// repo-wide tool carrying "all", in catalog order.
func ToolsForLanguage(key string) []Tool {
	var out []Tool
	for _, t := range Catalog {
		for _, lang := range t.Languages {
			if lang == key || lang == AllLanguages {
				out = append(out, t)
				break
			}
		}
	}
	return out
}

// Runnable returns the tools that carry a command line
// binary the runner can look up, in catalog order. Tools
// with an empty Binary are excluded: they degrade to named
// skips at run time instead.
func Runnable() []Tool {
	var out []Tool
	for _, t := range Catalog {
		if t.Binary != "" {
			out = append(out, t)
		}
	}
	return out
}

// Categories returns the category names present in the
// catalog, in first-seen (catalog) order.
func Categories() []string {
	var out []string
	seen := map[string]bool{}
	for _, t := range Catalog {
		if !seen[t.Category] {
			seen[t.Category] = true
			out = append(out, t.Category)
		}
	}
	return out
}
