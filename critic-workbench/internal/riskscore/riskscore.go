// Package riskscore implements deterministic, intake-time material risk
// scoring for TODO T-H.41 ("Risk Lanes for the Critic").
//
// Same material always produces the same score and band, with every
// contributing factor recorded so any lane decision is auditable. No
// LLM calls and no model self-confidence scores appear here.
package riskscore

import (
	"path/filepath"
	"regexp"
	"sort"
	"strings"

	"criticworkbench/internal/diag"
)

// FormatVersion is stamped on every Result.
const FormatVersion = 1

// Band classifies a run's deterministic risk score.
type Band string

const (
	BandLow    Band = "low"
	BandMedium Band = "medium"
	BandHigh   Band = "high"
)

// Thresholds holds configurable band boundaries and surface weights.
type Thresholds struct {
	LowMax           int
	MediumMax        int
	SecretsWeight    int
	AuthWeight       int
	BillingWeight    int
	MigrationsWeight int
	DeployWeight     int
	PublicAPIWeight  int
}

// DefaultThresholds returns conservative starting thresholds for v1.
func DefaultThresholds() Thresholds {
	return Thresholds{
		LowMax:           20,
		MediumMax:        55,
		SecretsWeight:    40,
		AuthWeight:       35,
		BillingWeight:    35,
		MigrationsWeight: 30,
		DeployWeight:     25,
		PublicAPIWeight:  20,
	}
}

// Input describes the material submitted for intake scoring.
type Input struct {
	Material             string
	SourceType           string
	Source               string
	Files                []string
	ChangedLines         int
	DeclaredSafeCategory string // optional: "docs_only", "tests_only", "logging_only", "dead_code"
}

// Factor is one named contributor to the final risk score.
type Factor struct {
	Name   string `json:"Name"`
	Weight int    `json:"Weight"`
	Detail string `json:"Detail"`
}

// Result is the deterministic intake risk score and audit trail.
type Result struct {
	Score                int      `json:"Score"`
	Band                 Band     `json:"Band"`
	Surfaces             []string `json:"Surfaces,omitempty"`
	SafeCategory         string   `json:"SafeCategory,omitempty"`
	SafeCategoryVerified bool     `json:"SafeCategoryVerified,omitempty"`
	FileCount            int      `json:"FileCount"`
	ChangedLines         int      `json:"ChangedLines"`
	MaterialBytes        int      `json:"MaterialBytes"`
	Factors              []Factor `json:"Factors,omitempty"`
	FormatVersion        int      `json:"FormatVersion"`
}

var (
	reSectionFile = regexp.MustCompile(`(?m)^###\s+([^\s#][^\r\n]*)$`)
	reDiffGitFile = regexp.MustCompile(`(?m)^diff --git a/\S+ b/(\S+)`)
	rePlusFile    = regexp.MustCompile(`(?m)^\+\+\+ b/(\S+)`)
)

// Score computes a deterministic 0..100 risk score for in under th.
func Score(in Input, th Thresholds, log *diag.Logger) Result {
	if log == nil {
		log = diag.Discard("riskscore")
	}
	if th.LowMax <= 0 && th.MediumMax <= 0 {
		th = DefaultThresholds()
	}

	files := collectFiles(in)
	changedLines := in.ChangedLines
	if changedLines <= 0 {
		changedLines = estimateChangedLines(in.Material)
	}
	matBytes := len(in.Material)

	var factors []Factor
	total := 0
	addFactor := func(name string, weight int, detail string) {
		if weight == 0 {
			return
		}
		total += weight
		factors = append(factors, Factor{Name: name, Weight: weight, Detail: detail})
	}

	// 1. Surfaces touched (files + material content signals).
	surfaces := detectSurfaces(files, in.Material)
	for _, s := range surfaces {
		switch s {
		case "secrets":
			addFactor("surface:secrets", th.SecretsWeight, "touches secrets, keys, tokens, or env handling")
		case "auth":
			addFactor("surface:auth", th.AuthWeight, "touches authentication, sessions, or access control")
		case "billing":
			addFactor("surface:billing", th.BillingWeight, "touches payments, billing, or subscriptions")
		case "migrations":
			addFactor("surface:migrations", th.MigrationsWeight, "touches database schema or migrations")
		case "deploy":
			addFactor("surface:deploy", th.DeployWeight, "touches Docker, CI workflows, or deployment config")
		case "public_api":
			addFactor("surface:public_api", th.PublicAPIWeight, "touches public HTTP/API routes or handlers")
		}
	}

	// 2. Size weight.
	sizeWeight := 0
	switch {
	case matBytes > 250000 || len(files) > 30 || changedLines > 800:
		sizeWeight = 25
	case matBytes > 60000 || len(files) > 10 || changedLines > 200:
		sizeWeight = 15
	case matBytes > 12000 || len(files) > 3 || changedLines > 40:
		sizeWeight = 8
	case matBytes > 0:
		sizeWeight = 4
	}
	addFactor("size", sizeWeight, "material size, file count, and changed line footprint")

	// 3. File classes: docs/tests/generated/vendored discount vs thin-coverage languages.
	if len(files) > 0 {
		if allDocsOrTests(files) {
			addFactor("file_class:docs_or_tests", -6, "only documentation or test files touched")
		} else if hasThinCoverageLanguage(files) {
			addFactor("file_class:thin_coverage_lang", 8, "includes language with thinner rulebook coverage")
		}
	}

	// 4. Declared safe category: verified by pattern, never trusted on claim alone.
	declared := strings.ToLower(strings.TrimSpace(in.DeclaredSafeCategory))
	safeVerified := false
	if declared != "" {
		safeVerified = verifySafeCategory(declared, files, in.Material, surfaces)
		if safeVerified {
			addFactor("safe_category:"+declared, -8, "declared safe category verified by deterministic pattern")
		} else {
			log.Warn("riskscore", "safe_category_rejected", "declared safe category failed deterministic verification; scoring as ordinary material",
				"declared", declared, "source", in.Source)
			addFactor("safe_category_rejected", 5, "declared safe category "+declared+" did not match material patterns")
		}
	}

	if total < 0 {
		total = 0
	}
	if total > 100 {
		total = 100
	}

	band := BandHigh
	if total <= th.LowMax {
		band = BandLow
	} else if total <= th.MediumMax {
		band = BandMedium
	}

	res := Result{
		Score:                total,
		Band:                 band,
		Surfaces:             surfaces,
		SafeCategory:         declared,
		SafeCategoryVerified: safeVerified,
		FileCount:            len(files),
		ChangedLines:         changedLines,
		MaterialBytes:        matBytes,
		Factors:              factors,
		FormatVersion:        FormatVersion,
	}

	log.Info("riskscore", "risk_scored", "computed deterministic intake risk score",
		"source_type", in.SourceType, "source", in.Source,
		"score", res.Score, "band", string(res.Band),
		"surfaces", strings.Join(res.Surfaces, ","),
		"files", res.FileCount, "changed_lines", res.ChangedLines, "bytes", res.MaterialBytes,
		"safe_category_verified", res.SafeCategoryVerified)

	return res
}

func collectFiles(in Input) []string {
	seen := make(map[string]bool)
	var out []string
	add := func(p string) {
		p = strings.TrimSpace(strings.ReplaceAll(p, "\\", "/"))
		if p == "" || p == "/dev/null" {
			return
		}
		if !seen[p] {
			seen[p] = true
			out = append(out, p)
		}
	}
	for _, f := range in.Files {
		add(f)
	}
	for _, re := range []*regexp.Regexp{reSectionFile, reDiffGitFile, rePlusFile} {
		for _, m := range re.FindAllStringSubmatch(in.Material, -1) {
			add(m[1])
		}
	}
	sort.Strings(out)
	return out
}

func estimateChangedLines(material string) int {
	if material == "" {
		return 0
	}
	diffLines := 0
	totalLines := 0
	for _, line := range strings.Split(material, "\n") {
		totalLines++
		if (strings.HasPrefix(line, "+") && !strings.HasPrefix(line, "+++")) ||
			(strings.HasPrefix(line, "-") && !strings.HasPrefix(line, "---")) {
			diffLines++
		}
	}
	if diffLines > 0 {
		return diffLines
	}
	return totalLines
}

func detectSurfaces(files []string, material string) []string {
	hits := map[string]bool{}
	lowerMat := strings.ToLower(material)

	for _, f := range files {
		lf := strings.ToLower(f)
		base := filepath.Base(lf)
		switch {
		case strings.Contains(lf, "secret") || strings.Contains(lf, ".env") || strings.Contains(lf, "vault") || strings.Contains(lf, "credential") || strings.Contains(lf, "kms") || strings.Contains(lf, "crypto"):
			hits["secrets"] = true
		case strings.Contains(lf, "auth") || strings.Contains(lf, "login") || strings.Contains(lf, "session") || strings.Contains(lf, "oauth") || strings.Contains(lf, "jwt") || strings.Contains(lf, "rbac") || strings.Contains(lf, "grant") || strings.Contains(lf, "permission") || base == "codeowners":
			hits["auth"] = true
		case strings.Contains(lf, "billing") || strings.Contains(lf, "payment") || strings.Contains(lf, "stripe") || strings.Contains(lf, "invoice") || strings.Contains(lf, "checkout") || strings.Contains(lf, "subscription"):
			hits["billing"] = true
		case strings.Contains(lf, "migrat") || strings.Contains(lf, "schema") || strings.HasSuffix(lf, ".sql"):
			hits["migrations"] = true
		case base == "dockerfile" || strings.HasPrefix(base, "dockerfile.") || strings.Contains(lf, "docker-compose") || strings.Contains(lf, ".github/workflows/") || strings.Contains(lf, "deploy/") || strings.HasSuffix(lf, ".tf"):
			hits["deploy"] = true
		case strings.Contains(lf, "_api.go") || strings.Contains(lf, "/routes") || strings.Contains(lf, "/handlers") || strings.Contains(lf, "openapi") || strings.Contains(lf, "swagger"):
			hits["public_api"] = true
		}
	}

	if strings.Contains(lowerMat, "-----begin") || strings.Contains(lowerMat, "api_key") || strings.Contains(lowerMat, "private_key") {
		hits["secrets"] = true
	}
	if strings.Contains(lowerMat, "passwordhash") || strings.Contains(lowerMat, "authenticateuser") || strings.Contains(lowerMat, "jwt.parse") {
		hits["auth"] = true
	}
	if strings.Contains(lowerMat, "alter table ") || strings.Contains(lowerMat, "drop table ") {
		hits["migrations"] = true
	}

	order := []string{"secrets", "auth", "billing", "migrations", "deploy", "public_api"}
	var out []string
	for _, k := range order {
		if hits[k] {
			out = append(out, k)
		}
	}
	return out
}

func allDocsOrTests(files []string) bool {
	for _, f := range files {
		lf := strings.ToLower(f)
		isDoc := strings.HasSuffix(lf, ".md") || strings.HasSuffix(lf, ".txt") || strings.HasPrefix(lf, "docs/")
		isTest := strings.HasSuffix(lf, "_test.go") || strings.HasSuffix(lf, "_test.dart") ||
			strings.HasSuffix(lf, ".test.ts") || strings.HasSuffix(lf, ".spec.ts") ||
			strings.Contains(lf, "/tests/") || strings.HasPrefix(lf, "tests/")
		if !isDoc && !isTest {
			return false
		}
	}
	return len(files) > 0
}

func hasThinCoverageLanguage(files []string) bool {
	for _, f := range files {
		lf := strings.ToLower(f)
		for _, ext := range []string{".rs", ".c", ".cpp", ".cc", ".h", ".hpp", ".zig", ".mojo", ".sol", ".v", ".sv"} {
			if strings.HasSuffix(lf, ext) {
				return true
			}
		}
	}
	return false
}

func verifySafeCategory(category string, files []string, material string, surfaces []string) bool {
	if len(surfaces) > 0 {
		return false
	}
	switch category {
	case "docs_only":
		if len(files) == 0 {
			return false
		}
		for _, f := range files {
			lf := strings.ToLower(f)
			if !strings.HasSuffix(lf, ".md") && !strings.HasSuffix(lf, ".txt") && !strings.HasPrefix(lf, "docs/") {
				return false
			}
		}
		return true
	case "tests_only":
		if len(files) == 0 {
			return false
		}
		for _, f := range files {
			lf := strings.ToLower(f)
			if !strings.HasSuffix(lf, "_test.go") && !strings.HasSuffix(lf, "_test.dart") &&
				!strings.HasSuffix(lf, ".test.ts") && !strings.HasSuffix(lf, ".spec.ts") &&
				!strings.Contains(lf, "/tests/") && !strings.HasPrefix(lf, "tests/") {
				return false
			}
		}
		return true
	case "logging_only":
		added := extractAddedLines(material)
		if len(added) == 0 {
			return false
		}
		for _, l := range added {
			ll := strings.ToLower(strings.TrimSpace(l))
			if ll == "" || strings.HasPrefix(ll, "//") || strings.HasPrefix(ll, "#") {
				continue
			}
			if !strings.Contains(ll, "log.") && !strings.Contains(ll, "logger.") && !strings.Contains(ll, "diag.") && !strings.Contains(ll, "console.") && !strings.Contains(ll, "print") {
				return false
			}
		}
		return true
	case "dead_code":
		added := extractAddedLines(material)
		removed := extractRemovedLines(material)
		return len(removed) > 0 && len(added) == 0
	default:
		return false
	}
}

func extractAddedLines(material string) []string {
	var out []string
	for _, line := range strings.Split(material, "\n") {
		if strings.HasPrefix(line, "+") && !strings.HasPrefix(line, "+++") {
			out = append(out, strings.TrimPrefix(line, "+"))
		}
	}
	return out
}

func extractRemovedLines(material string) []string {
	var out []string
	for _, line := range strings.Split(material, "\n") {
		if strings.HasPrefix(line, "-") && !strings.HasPrefix(line, "---") {
			out = append(out, strings.TrimPrefix(line, "-"))
		}
	}
	return out
}
