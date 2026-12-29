package relmap

import (
	"path"
	"strings"
)

// RiskLevel classifies a file's judging depth for risk-based critic
// allocation.
type RiskLevel string

const (
	RiskHigh     RiskLevel = "high"
	RiskStandard RiskLevel = "standard"
	RiskLow      RiskLevel = "low"
)

// RiskAssessment records why a file received its RiskLevel.
type RiskAssessment struct {
	File    string
	Level   RiskLevel
	Score   int
	Reasons []string
}

var highRiskKeywords = []string{
	"auth", "login", "session", "token", "secret", "password",
	"crypto", "jwt", "oauth", "rbac", "permission", "exec.command",
	"billing", "stripe", "webhook", "sql", "admin",
}

// ScoreFileRisk scores a file's risk from its RelMap links (routes,
// SQL tables, fan-in) and content/path signals so high-risk files
// keep the full 5-critic panel while docs/tests/data can use 1 critic.
func ScoreFileRisk(m *RelMap, filePath, content string) RiskAssessment {
	out := RiskAssessment{File: filePath, Level: RiskStandard}
	lowerPath := strings.ToLower(filePath)
	lowerContent := strings.ToLower(content)

	if isLowRiskPath(lowerPath) {
		out.Level = RiskLow
		out.Reasons = append(out.Reasons, "doc_or_test_file")
		return out
	}

	if isInfraPath(lowerPath) {
		out.Score += 3
		out.Reasons = append(out.Reasons, "infra_or_ci_config")
	}

	if m != nil {
		dir := path.Dir(filePath) + "/"
		inCount := 0
		for _, e := range m.Resolved {
			if e.To == filePath || e.To == dir {
				inCount++
			}
		}
		if inCount >= 3 {
			out.Score += 2
			out.Reasons = append(out.Reasons, "high_fan_in")
		}
		for _, f := range m.Files {
			if f.Path != filePath {
				continue
			}
			for _, r := range f.Routes {
				if strings.HasPrefix(r, "/api/") || strings.HasPrefix(r, "/admin") {
					out.Score += 3
					out.Reasons = append(out.Reasons, "exposes_api_or_admin_route")
					break
				}
			}
			if len(f.Tables) > 0 {
				out.Score += 2
				out.Reasons = append(out.Reasons, "touches_sql_tables")
			}
			break
		}
	}

	for _, kw := range highRiskKeywords {
		if strings.Contains(lowerPath, kw) || strings.Contains(lowerContent, kw) {
			out.Score += 2
			out.Reasons = append(out.Reasons, "keyword:"+kw)
			if len(out.Reasons) >= 4 {
				break
			}
		}
	}

	if out.Score >= 3 {
		out.Level = RiskHigh
	} else if out.Score == 0 && isDataExt(lowerPath) {
		out.Level = RiskLow
		out.Reasons = append(out.Reasons, "static_data_file")
	}
	return out
}

func isLowRiskPath(lowerPath string) bool {
	base := path.Base(lowerPath)
	if strings.HasSuffix(base, "_test.go") || strings.Contains(base, ".test.") || strings.Contains(base, ".spec.") {
		return true
	}
	ext := path.Ext(lowerPath)
	switch ext {
	case ".md", ".txt", ".csv", ".lock", ".sum", ".svg":
		return true
	}
	return false
}

func isDataExt(lowerPath string) bool {
	switch path.Ext(lowerPath) {
	case ".json", ".yaml", ".yml", ".toml", ".ini":
		return true
	}
	return false
}

func isInfraPath(lowerPath string) bool {
	base := path.Base(lowerPath)
	return base == "dockerfile" ||
		strings.HasPrefix(base, "docker-compose") ||
		strings.Contains(lowerPath, ".github/workflows/")
}
