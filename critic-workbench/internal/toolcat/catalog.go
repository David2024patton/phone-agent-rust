package toolcat

import "time"

// catalog.go is the tool catalog data: every open source
// tool on CodeRabbit's published catalog that can run in
// the runner sandbox, in their catalog order: multipurpose
// and cross-cutting tools first, then the per-language
// tools grouped by language family.
//
// Relation to the T-H.21 runner packs (internal/runner):
// the catalog is additive data and changes nothing about
// the packs that run today. Today's pack:go runs
// "go vet ./..." and the catalog's golangci-lint entry
// below is its catalog successor; pack:rust's cargo check
// sits beside the catalog's clippy entry (clippy rides the
// cargo binary). CodeRabbit's list has no Dart entry, so
// there is deliberately no Dart tool here: pack:dart stays
// a runner built-in, and pack:python's compileall step
// stays a runner built-in beside the catalog's Python
// linters (ruff, pylint, flake8).
//
// Versions: a number appears only where the catalog can
// stand behind it as a real, recent release line. Every
// other entry pins "latest-pinned-at-image-build": the
// runner image build resolves and records the exact
// version then, rather than this file inventing one.

// Catalog is the full tool list, in CodeRabbit catalog
// order.
var Catalog = []Tool{
	// Multipurpose: pattern and structural scanning that
	// applies to every language in the repo.
	{
		// No --config flag on purpose: "auto" would phone
		// home for rule packs, which the scrubbed sandbox
		// forbids. Rule packs are a later wave; until the
		// image bundles them, semgrep runs with no remote
		// configuration and says so in its output.
		ID: "semgrep", Name: "Semgrep", Category: CategoryMultipurpose,
		License:   "LGPL-2.1-only",
		Languages: []string{AllLanguages},
		Binary:    "semgrep",
		Args:      []string{"--json", "."},
		Timeout:   4 * time.Minute,
		Version:   "latest-pinned-at-image-build",
		Required:  true,
	},
	{
		// OpenGrep is the community fork of Semgrep and
		// keeps its LGPL license and scan shape.
		ID: "opengrep", Name: "OpenGrep", Category: CategoryMultipurpose,
		License:   "LGPL-2.1-only",
		Languages: []string{AllLanguages},
		Binary:    "opengrep",
		Args:      []string{"scan", "--json", "."},
		Timeout:   4 * time.Minute,
		Version:   "latest-pinned-at-image-build",
		Required:  true,
	},
	{
		ID: "ast-grep", Name: "ast-grep", Category: CategoryMultipurpose,
		License:   "MIT",
		Languages: []string{AllLanguages},
		Binary:    "ast-grep",
		Args:      []string{"scan", "."},
		Timeout:   3 * time.Minute,
		Version:   "latest-pinned-at-image-build",
		Required:  true,
	},

	// Secrets: leaked credential scanning over the whole
	// repo.
	{
		ID: "betterleaks", Name: "Betterleaks", Category: CategorySecrets,
		License:   "MIT",
		Languages: []string{AllLanguages},
		Binary:    "betterleaks",
		Args:      []string{"dir", "--redact", "."},
		Timeout:   3 * time.Minute,
		Version:   "latest-pinned-at-image-build",
		Required:  true,
	},
	{
		// AGPL-3.0-only: invoked as a separate binary,
		// never linked. --no-verification keeps the scan
		// offline: found credentials are reported, never
		// tried against their services from the sandbox.
		ID: "trufflehog", Name: "TruffleHog", Category: CategorySecrets,
		License:   "AGPL-3.0-only",
		Languages: []string{AllLanguages},
		Binary:    "trufflehog",
		Args:      []string{"filesystem", "--no-verification", "."},
		Timeout:   4 * time.Minute,
		Version:   "latest-pinned-at-image-build",
		Required:  true,
	},

	// Vulnerability: known-bad package versions.
	{
		// T-I.18 invocation: scan source with call analysis
		// on, so a vulnerable package the code never reaches
		// reads differently from one it calls into. The
		// JSON shape the runner's parser reads is unchanged.
		ID: "osv-scanner", Name: "OSV-Scanner", Category: CategoryVulnerability,
		License:   "Apache-2.0",
		Languages: []string{AllLanguages},
		Binary:    "osv-scanner",
		Args:      []string{"scan", "source", "-r", "--format", "json", "--call-analysis=all", "."},
		Timeout:   3 * time.Minute,
		Version:   "latest-pinned-at-image-build",
		Required:  true,
	},

	// Privacy: personal data detection.
	{
		// Presidio Analyzer is a Python library and NLP
		// service, not a single command line binary, so
		// Binary stays empty and the runner degrades it
		// to a named skip until a service shape lands.
		ID: "presidio-analyzer", Name: "Microsoft Presidio Analyzer", Category: CategoryPrivacy,
		License:   "MIT",
		Languages: []string{AllLanguages},
		Binary:    "",
		Args:      nil,
		Timeout:   3 * time.Minute,
		Version:   "latest-pinned-at-image-build",
	},

	// Infrastructure: infrastructure-as-code and image
	// scanning over the whole repo.
	{
		ID: "checkov", Name: "Checkov", Category: CategoryInfrastructure,
		License:   "Apache-2.0",
		Languages: []string{AllLanguages},
		Binary:    "checkov",
		Args:      []string{"-d", ".", "--quiet", "--output", "json"},
		Timeout:   5 * time.Minute,
		Version:   "latest-pinned-at-image-build",
		Required:  true,
	},
	{
		// T-I.18 invocation: all three filesystem scanners
		// (vulnerabilities, secrets, misconfigurations) in
		// one pass. The base image scan rides beside this
		// entry as runner glue (tool:trivy-image), because
		// its arguments are the repo's own base images,
		// which only the clone knows.
		ID: "trivy", Name: "Trivy", Category: CategoryInfrastructure,
		License:   "Apache-2.0",
		Languages: []string{AllLanguages},
		Binary:    "trivy",
		Args:      []string{"fs", "--scanners", "vuln,secret,misconfig", "--format", "json", "."},
		Timeout:   5 * time.Minute,
		Version:   "latest-pinned-at-image-build",
		Required:  true,
	},

	// Go.
	{
		// Catalog successor to today's pack:go, which
		// runs "go vet ./...": golangci-lint aggregates
		// vet and dozens of other Go linters in one pass.
		ID: "golangci-lint", Name: "golangci-lint", Category: CategoryLanguage,
		License:   "GPL-3.0-only",
		Languages: []string{"go"},
		Binary:    "golangci-lint",
		Args:      []string{"run", "./..."},
		Timeout:   3 * time.Minute,
		Version:   "2.5.0",
	},
	// Go Precheck Toolpack v2 (TODO T-I.19): the four
	// analyzers below plus the runner's own go mod and
	// go fix hygiene steps (toolpacks.go, not catalog
	// entries, because they ride the go binary itself)
	// give a Go repo a zero-token precheck: reachable
	// CVEs, nil panic flows, security rules, and dead
	// code, each with a structured parser in the runner.
	{
		// govulncheck reports only the vulnerabilities
		// the module's own call graph can reach, which is
		// the difference between a CVE list and a finding.
		// Its JSON is a stream of objects; the runner
		// parser decodes the stream.
		ID: "govulncheck", Name: "govulncheck", Category: CategoryLanguage,
		License:   "BSD-3-Clause",
		Languages: []string{"go"},
		Binary:    "govulncheck",
		Args:      []string{"-format", "json", "./..."},
		Timeout:   5 * time.Minute,
		Version:   "latest-pinned-at-image-build",
	},
	{
		// NilAway reasons about nil flows across package
		// boundaries and reports the panics it can prove
		// possible. Test files are excluded: a test's nil
		// flow is the test author's own business.
		ID: "nilaway", Name: "NilAway", Category: CategoryLanguage,
		License:   "Apache-2.0",
		Languages: []string{"go"},
		Binary:    "nilaway",
		Args:      []string{"-exclude-test-files", "./..."},
		Timeout:   4 * time.Minute,
		Version:   "latest-pinned-at-image-build",
	},
	{
		ID: "gosec", Name: "gosec", Category: CategoryLanguage,
		License:   "Apache-2.0",
		Languages: []string{"go"},
		Binary:    "gosec",
		Args:      []string{"-fmt", "json", "./..."},
		Timeout:   3 * time.Minute,
		Version:   "latest-pinned-at-image-build",
	},
	{
		// deadcode -test counts test files as reachers,
		// so a function only a test calls is not dead.
		ID: "deadcode", Name: "deadcode", Category: CategoryLanguage,
		License:   "BSD-3-Clause",
		Languages: []string{"go"},
		Binary:    "deadcode",
		Args:      []string{"-test", "./..."},
		Timeout:   3 * time.Minute,
		Version:   "latest-pinned-at-image-build",
	},

	// Rust. Clippy rides the cargo binary: its Args begin
	// with "clippy" and cargo dispatches to the clippy
	// driver.
	{
		ID: "clippy", Name: "Clippy", Category: CategoryLanguage,
		License:   "MIT OR Apache-2.0",
		Languages: []string{"rust"},
		Binary:    "cargo",
		Args:      []string{"clippy", "--quiet"},
		Timeout:   3 * time.Minute,
		Version:   "latest-pinned-at-image-build",
	},

	// JavaScript and TypeScript.
	{
		ID: "eslint", Name: "ESLint", Category: CategoryLanguage,
		License:   "MIT",
		Languages: []string{"javascript", "typescript"},
		Binary:    "eslint",
		Args:      []string{".", "--format", "json"},
		Timeout:   3 * time.Minute,
		Version:   "9.39.0",
	},
	{
		ID: "biome", Name: "Biome", Category: CategoryLanguage,
		License:   "MIT OR Apache-2.0",
		Languages: []string{"javascript", "typescript"},
		Binary:    "biome",
		Args:      []string{"lint", "."},
		Timeout:   2 * time.Minute,
		Version:   "latest-pinned-at-image-build",
	},
	{
		ID: "oxlint", Name: "Oxlint", Category: CategoryLanguage,
		License:   "MIT",
		Languages: []string{"javascript", "typescript"},
		Binary:    "oxlint",
		Args:      []string{"."},
		Timeout:   2 * time.Minute,
		Version:   "latest-pinned-at-image-build",
	},
	{
		// License unknown: react-doctor's license must be
		// verified before the tool ships in the runner
		// image.
		ID: "react-doctor", Name: "React Doctor", Category: CategoryLanguage,
		License:   "unknown",
		Languages: []string{"javascript", "typescript"},
		Binary:    "react-doctor",
		Args:      []string{"."},
		Timeout:   2 * time.Minute,
		Version:   "latest-pinned-at-image-build",
	},

	// Python. The pack:python compileall step stays a
	// runner built-in beside these three catalog linters.
	{
		ID: "ruff", Name: "Ruff", Category: CategoryLanguage,
		License:   "MIT",
		Languages: []string{"python"},
		Binary:    "ruff",
		Args:      []string{"check", "--output-format", "json", "."},
		Timeout:   2 * time.Minute,
		Version:   "latest-pinned-at-image-build",
	},
	{
		// Args nil: pylint judges modules and packages,
		// not a bare directory; the pack glue supplies the
		// repo's Python file list in the execution wave.
		ID: "pylint", Name: "Pylint", Category: CategoryLanguage,
		License:   "GPL-2.0-or-later",
		Languages: []string{"python"},
		Binary:    "pylint",
		Args:      nil,
		Timeout:   3 * time.Minute,
		Version:   "latest-pinned-at-image-build",
	},
	{
		ID: "flake8", Name: "Flake8", Category: CategoryLanguage,
		License:   "MIT",
		Languages: []string{"python"},
		Binary:    "flake8",
		Args:      []string{"."},
		Timeout:   2 * time.Minute,
		Version:   "latest-pinned-at-image-build",
	},

	// Ruby. The inventory has no ruby key, so these land
	// in "other".
	{
		ID: "rubocop", Name: "RuboCop", Category: CategoryLanguage,
		License:   "MIT",
		Languages: []string{"other"},
		Binary:    "rubocop",
		Args:      []string{"."},
		Timeout:   3 * time.Minute,
		Version:   "latest-pinned-at-image-build",
	},
	{
		// License unknown: Brakeman ships under its own
		// license terms, and they must be verified before
		// the tool ships in the runner image. Args nil:
		// brakeman takes the Rails app path through its
		// own path flag, which the pack glue supplies.
		ID: "brakeman", Name: "Brakeman", Category: CategoryLanguage,
		License:   "unknown",
		Languages: []string{"other"},
		Binary:    "brakeman",
		Args:      nil,
		Timeout:   3 * time.Minute,
		Version:   "latest-pinned-at-image-build",
	},

	// PHP. The inventory has no php key, so these land in
	// "other".
	{
		ID: "phpstan", Name: "PHPStan", Category: CategoryLanguage,
		License:   "MIT",
		Languages: []string{"other"},
		Binary:    "phpstan",
		Args:      []string{"analyse", "."},
		Timeout:   3 * time.Minute,
		Version:   "latest-pinned-at-image-build",
	},
	{
		// License unknown: phpmd's license must be
		// verified before the tool ships in the runner
		// image. Args nil: phpmd needs a ruleset argument
		// beside the path; the pack glue supplies both.
		ID: "phpmd", Name: "PHPMD", Category: CategoryLanguage,
		License:   "unknown",
		Languages: []string{"other"},
		Binary:    "phpmd",
		Args:      nil,
		Timeout:   3 * time.Minute,
		Version:   "latest-pinned-at-image-build",
	},
	{
		ID: "phpcs", Name: "PHP_CodeSniffer", Category: CategoryLanguage,
		License:   "BSD-3-Clause",
		Languages: []string{"other"},
		Binary:    "phpcs",
		Args:      []string{"."},
		Timeout:   3 * time.Minute,
		Version:   "latest-pinned-at-image-build",
	},

	// Java and Kotlin. The inventory has no java or
	// kotlin key, so these land in "other".
	{
		// License unknown: PMD ships under a BSD-style
		// license whose exact SPDX form must be verified
		// before the tool ships in the runner image. Args
		// nil: pmd check needs a ruleset beside the input
		// directory; the pack glue supplies both.
		ID: "pmd", Name: "PMD", Category: CategoryLanguage,
		License:   "unknown",
		Languages: []string{"other"},
		Binary:    "pmd",
		Args:      nil,
		Timeout:   4 * time.Minute,
		Version:   "latest-pinned-at-image-build",
	},
	{
		ID: "detekt", Name: "detekt", Category: CategoryLanguage,
		License:   "Apache-2.0",
		Languages: []string{"other"},
		Binary:    "detekt",
		Args:      []string{"--input", "."},
		Timeout:   3 * time.Minute,
		Version:   "latest-pinned-at-image-build",
	},

	// C, C++, and multi-language native analysis. The
	// inventory has no c or cpp key, so these land in
	// "other".
	{
		// Args nil: clang-tidy judges files against a
		// compilation database; the pack glue supplies
		// the file list and database when one exists.
		ID: "clang-tidy", Name: "Clang-Tidy", Category: CategoryLanguage,
		License:   "Apache-2.0 WITH LLVM-exception",
		Languages: []string{"other"},
		Binary:    "clang-tidy",
		Args:      nil,
		Timeout:   4 * time.Minute,
		Version:   "latest-pinned-at-image-build",
	},
	{
		ID: "cppcheck", Name: "Cppcheck", Category: CategoryLanguage,
		License:   "GPL-3.0-or-later",
		Languages: []string{"other"},
		Binary:    "cppcheck",
		Args:      []string{"--quiet", "."},
		Timeout:   4 * time.Minute,
		Version:   "latest-pinned-at-image-build",
	},
	{
		// Args nil: infer analyzes a build, so it needs
		// the project's build command, which the pack
		// glue supplies per repo; there is no honest
		// directory-only invocation.
		ID: "infer", Name: "Infer", Category: CategoryLanguage,
		License:   "MIT",
		Languages: []string{"other"},
		Binary:    "infer",
		Args:      nil,
		Timeout:   5 * time.Minute,
		Version:   "latest-pinned-at-image-build",
	},
	{
		// Args nil: verilator lints a design from its top
		// module and source file list; the pack glue
		// supplies both.
		ID: "verilator", Name: "Verilator", Category: CategoryLanguage,
		License:   "LGPL-3.0-only OR Artistic-2.0",
		Languages: []string{"other"},
		Binary:    "verilator",
		Args:      nil,
		Timeout:   3 * time.Minute,
		Version:   "latest-pinned-at-image-build",
	},

	// Swift, Lua, Fortran, Rego, PowerShell. None has an
	// inventory key, so all land in "other".
	{
		// Args nil: swiftlint runs against the config and
		// sources at the clone root with no path argument.
		ID: "swiftlint", Name: "SwiftLint", Category: CategoryLanguage,
		License:   "MIT",
		Languages: []string{"other"},
		Binary:    "swiftlint",
		Args:      nil,
		Timeout:   3 * time.Minute,
		Version:   "latest-pinned-at-image-build",
	},
	{
		ID: "luacheck", Name: "Luacheck", Category: CategoryLanguage,
		License:   "MIT",
		Languages: []string{"other"},
		Binary:    "luacheck",
		Args:      []string{"."},
		Timeout:   2 * time.Minute,
		Version:   "latest-pinned-at-image-build",
	},
	{
		// License unknown: fortitude's license must be
		// verified before the tool ships in the runner
		// image.
		ID: "fortitude", Name: "Fortitude", Category: CategoryLanguage,
		License:   "unknown",
		Languages: []string{"other"},
		Binary:    "fortitude",
		Args:      []string{"check", "."},
		Timeout:   2 * time.Minute,
		Version:   "latest-pinned-at-image-build",
	},
	{
		ID: "regal", Name: "Regal", Category: CategoryLanguage,
		License:   "Apache-2.0",
		Languages: []string{"other"},
		Binary:    "regal",
		Args:      []string{"lint", "."},
		Timeout:   2 * time.Minute,
		Version:   "latest-pinned-at-image-build",
	},
	{
		// PSScriptAnalyzer is a PowerShell module, not a
		// single command line binary: it runs through
		// Invoke-ScriptAnalyzer inside a PowerShell host.
		// Binary stays empty and the runner degrades it
		// to a named skip until a host shape lands.
		ID: "psscriptanalyzer", Name: "PSScriptAnalyzer", Category: CategoryLanguage,
		License:   "MIT",
		Languages: []string{"other"},
		Binary:    "",
		Args:      nil,
		Timeout:   3 * time.Minute,
		Version:   "latest-pinned-at-image-build",
	},

	// Shell. Shell scripts land in "other" in the
	// inventory.
	{
		// Args nil: shellcheck takes script files, not a
		// directory; the pack glue supplies the repo's
		// shell script file list in the execution wave.
		ID: "shellcheck", Name: "ShellCheck", Category: CategoryLanguage,
		License:   "GPL-3.0-only",
		Languages: []string{"other"},
		Binary:    "shellcheck",
		Args:      nil,
		Timeout:   2 * time.Minute,
		Version:   "0.11.0",
	},

	// SQL and schema. SQL files land in "other" in the
	// inventory.
	{
		ID: "sqlfluff", Name: "SQLFluff", Category: CategoryLanguage,
		License:   "MIT",
		Languages: []string{"other"},
		Binary:    "sqlfluff",
		Args:      []string{"lint", "--format", "json", "."},
		Timeout:   3 * time.Minute,
		Version:   "latest-pinned-at-image-build",
	},
	{
		// Args nil: squawk lints migration files, not a
		// bare directory; the pack glue supplies the SQL
		// file list.
		ID: "squawk", Name: "Squawk", Category: CategoryLanguage,
		License:   "MIT OR Apache-2.0",
		Languages: []string{"other"},
		Binary:    "squawk",
		Args:      nil,
		Timeout:   2 * time.Minute,
		Version:   "latest-pinned-at-image-build",
	},
	{
		// License unknown: prisma-lint's license must be
		// verified before the tool ships in the runner
		// image. Args nil: prisma-lint reads the schema
		// path from the repo's own configuration; the
		// pack glue supplies it when one is declared.
		ID: "prisma-lint", Name: "Prisma Lint", Category: CategoryLanguage,
		License:   "unknown",
		Languages: []string{"other"},
		Binary:    "prisma-lint",
		Args:      nil,
		Timeout:   2 * time.Minute,
		Version:   "latest-pinned-at-image-build",
	},

	// CSS and HTML.
	{
		// Args nil: stylelint needs a file glob, not a
		// directory; the pack glue supplies the repo's
		// stylesheet glob in the execution wave.
		ID: "stylelint", Name: "Stylelint", Category: CategoryLanguage,
		License:   "MIT",
		Languages: []string{"css"},
		Binary:    "stylelint",
		Args:      nil,
		Timeout:   2 * time.Minute,
		Version:   "latest-pinned-at-image-build",
	},
	{
		// Args nil: htmlhint takes files and globs, not
		// a bare directory; the pack glue supplies the
		// repo's HTML file list.
		ID: "htmlhint", Name: "HTMLHint", Category: CategoryLanguage,
		License:   "MIT",
		Languages: []string{"html"},
		Binary:    "htmlhint",
		Args:      nil,
		Timeout:   2 * time.Minute,
		Version:   "latest-pinned-at-image-build",
	},

	// Templates. Template files land in "other" in the
	// inventory.
	{
		// License unknown: smarty-lint's license must be
		// verified before the tool ships in the runner
		// image. Args nil: it takes template files, which
		// the pack glue supplies.
		ID: "smarty-lint", Name: "Smarty Lint", Category: CategoryLanguage,
		License:   "unknown",
		Languages: []string{"other"},
		Binary:    "smarty-lint",
		Args:      nil,
		Timeout:   2 * time.Minute,
		Version:   "latest-pinned-at-image-build",
	},
	{
		ID: "ember-template-lint", Name: "Ember Template Lint", Category: CategoryLanguage,
		License:   "MIT",
		Languages: []string{"other"},
		Binary:    "ember-template-lint",
		Args:      []string{"."},
		Timeout:   2 * time.Minute,
		Version:   "latest-pinned-at-image-build",
	},
	{
		// The theme-check gem's executable is named
		// theme-check, not the catalog slug.
		ID: "shopify-theme-check", Name: "Shopify Theme Check", Category: CategoryLanguage,
		License:   "MIT",
		Languages: []string{"other"},
		Binary:    "theme-check",
		Args:      []string{"."},
		Timeout:   3 * time.Minute,
		Version:   "latest-pinned-at-image-build",
	},

	// Config, API, and build files. All land in "other"
	// in the inventory.
	{
		ID: "yamllint", Name: "yamllint", Category: CategoryLanguage,
		License:   "GPL-3.0-only",
		Languages: []string{"other"},
		Binary:    "yamllint",
		Args:      []string{"."},
		Timeout:   2 * time.Minute,
		Version:   "latest-pinned-at-image-build",
	},
	{
		ID: "dotenv-linter", Name: "dotenv-linter", Category: CategoryLanguage,
		License:   "MIT",
		Languages: []string{"other"},
		Binary:    "dotenv-linter",
		Args:      []string{"."},
		Timeout:   1 * time.Minute,
		Version:   "latest-pinned-at-image-build",
	},
	{
		// The lint subcommand takes no path argument:
		// buf lints the protobuf module rooted at the
		// clone root.
		ID: "buf", Name: "Buf", Category: CategoryLanguage,
		License:   "Apache-2.0",
		Languages: []string{"other"},
		Binary:    "buf",
		Args:      []string{"lint"},
		Timeout:   2 * time.Minute,
		Version:   "latest-pinned-at-image-build",
	},
	{
		// Args nil: oasdiff diffs two OpenAPI documents,
		// a base and a revision; a whole-repo run has no
		// honest pair, so the pack glue supplies both
		// files or the tool degrades to a named skip.
		ID: "oasdiff", Name: "oasdiff", Category: CategoryLanguage,
		License:   "Apache-2.0",
		Languages: []string{"other"},
		Binary:    "oasdiff",
		Args:      nil,
		Timeout:   2 * time.Minute,
		Version:   "latest-pinned-at-image-build",
	},
	{
		// Args nil: checkmake takes Makefile paths; the
		// pack glue supplies the repo's Makefile list.
		ID: "checkmake", Name: "checkmake", Category: CategoryLanguage,
		License:   "MIT",
		Languages: []string{"other"},
		Binary:    "checkmake",
		Args:      nil,
		Timeout:   2 * time.Minute,
		Version:   "latest-pinned-at-image-build",
	},
	{
		// Args nil: tflint takes no path argument and
		// lints the Terraform module rooted at the clone
		// root, so there is nothing for the glue to add.
		ID: "tflint", Name: "TFLint", Category: CategoryLanguage,
		License:   "MPL-2.0",
		Languages: []string{"other"},
		Binary:    "tflint",
		Args:      nil,
		Timeout:   3 * time.Minute,
		Version:   "latest-pinned-at-image-build",
	},
	{
		// License unknown: hadolint's license must be
		// verified before the tool ships in the runner
		// image (its Haskell codebase has shipped under
		// more than one reading). Args nil: hadolint
		// takes Dockerfile paths; the pack glue supplies
		// the repo's Dockerfile list.
		ID: "hadolint", Name: "Hadolint", Category: CategoryLanguage,
		License:   "unknown",
		Languages: []string{"other"},
		Binary:    "hadolint",
		Args:      nil,
		Timeout:   2 * time.Minute,
		Version:   "latest-pinned-at-image-build",
	},
	{
		// Args nil: actionlint takes no arguments and
		// checks the workflow files under
		// .github/workflows at the clone root.
		ID: "actionlint", Name: "actionlint", Category: CategoryLanguage,
		License:   "MIT",
		Languages: []string{"other"},
		Binary:    "actionlint",
		Args:      nil,
		Timeout:   2 * time.Minute,
		Version:   "latest-pinned-at-image-build",
	},
	{
		ID: "zizmor", Name: "zizmor", Category: CategoryLanguage,
		License:   "MIT",
		Languages: []string{"other"},
		Binary:    "zizmor",
		Args:      []string{"."},
		Timeout:   2 * time.Minute,
		Version:   "latest-pinned-at-image-build",
	},

	// Markdown and prose.
	{
		// Args nil: markdownlint takes files and globs,
		// not a bare directory in every distribution;
		// the pack glue supplies the repo's markdown
		// file list or glob.
		ID: "markdownlint", Name: "markdownlint", Category: CategoryLanguage,
		License:   "MIT",
		Languages: []string{"markdown"},
		Binary:    "markdownlint",
		Args:      nil,
		Timeout:   2 * time.Minute,
		Version:   "latest-pinned-at-image-build",
	},
	{
		// LanguageTool runs as a server or a jar with a
		// document on the command line, not as a repo
		// scanner binary, so Binary stays empty and the
		// runner degrades it to a named skip until a
		// service shape lands.
		ID: "languagetool", Name: "LanguageTool", Category: CategoryLanguage,
		License:   "LGPL-2.1-or-later",
		Languages: []string{"markdown"},
		Binary:    "",
		Args:      nil,
		Timeout:   2 * time.Minute,
		Version:   "latest-pinned-at-image-build",
	},
	{
		// License unknown: vale's license must be
		// verified before the tool ships in the runner
		// image.
		ID: "vale", Name: "Vale", Category: CategoryLanguage,
		License:   "unknown",
		Languages: []string{"markdown"},
		Binary:    "vale",
		Args:      []string{"."},
		Timeout:   2 * time.Minute,
		Version:   "latest-pinned-at-image-build",
	},
	{
		// License unknown: blinter's license must be
		// verified before the tool ships in the runner
		// image. Binary empty: blinter's distribution
		// shape (a linter for Backstage and related
		// catalog files, run through its host tooling)
		// could not be confirmed as a single command
		// line binary at catalog time, so the runner
		// degrades it to a named skip until its shape
		// is verified with its license.
		ID: "blinter", Name: "Blinter", Category: CategoryLanguage,
		License:   "unknown",
		Languages: []string{"other"},
		Binary:    "",
		Args:      nil,
		Timeout:   2 * time.Minute,
		Version:   "latest-pinned-at-image-build",
	},
}
