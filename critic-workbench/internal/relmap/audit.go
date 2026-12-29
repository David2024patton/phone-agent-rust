package relmap

import (
	"fmt"
	"os"
	"path"
	"path/filepath"
	"regexp"
	"sort"
	"strings"
)

const (
	maxOrphanFindings = 25
	maxDriftFindings  = 25
	maxRouteFindings  = 25
)

// WiringFinding is one deterministic cross-layer wiring defect
// discovered without LLM tokens (frontend-to-backend route mismatch,
// env/config drift, or unlinked source file).
type WiringFinding struct {
	Kind     string
	Severity string
	Category string
	File     string
	Line     int
	Title    string
	Evidence string
	Scenario string
}

// WiringStats summarizes AuditWiring counts for diag logging.
type WiringStats struct {
	RouteMismatches int
	EnvDrift        int
	Orphans         int
	Total           int
}

var (
	reEnvGo     = regexp.MustCompile(`os\.(?:Getenv|LookupEnv)\(\s*"([A-Z][A-Z0-9_]{2,})"\s*\)`)
	reEnvNode   = regexp.MustCompile(`process\.env\.([A-Z][A-Z0-9_]{2,})`)
	reEnvPy     = regexp.MustCompile(`os\.environ(?:\.get\(\s*|\[)["']([A-Z][A-Z0-9_]{2,})["']`)
	reEnvKeyDef = regexp.MustCompile(`(?m)^([A-Z][A-Z0-9_]{2,})\s*=`)
	reCompose   = regexp.MustCompile(`\b([A-Z][A-Z0-9_]{2,})\b`)
	reAPILit    = regexp.MustCompile(`["'](/api/[a-zA-Z0-9_/{}:.-]+)["']`)
)

var standardEnvVars = map[string]bool{
	"PATH": true, "HOME": true, "USER": true, "LANG": true, "TZ": true,
	"PORT": true, "HOST": true, "PWD": true, "TERM": true, "SHELL": true,
	"CI": true, "NODE_ENV": true, "GOPATH": true, "GOROOT": true,
	"GOOS": true, "GOARCH": true, "TMPDIR": true, "TEMP": true, "TMP": true,
	"XDG_CONFIG_HOME": true, "LD_LIBRARY_PATH": true, "HTTP_PROXY": true, "HTTPS_PROXY": true,
}

// AuditWiring inspects a repo clone and its RelMap for deterministic
// cross-layer wiring defects at zero LLM tokens.
func AuditWiring(cloneDir string, m *RelMap) ([]WiringFinding, WiringStats) {
	if m == nil {
		return nil, WiringStats{}
	}
	var findings []WiringFinding
	var stats WiringStats

	// 1. Frontend-to-backend /api/... route matching.
	backendRoutes := map[string]bool{}
	type feCall struct {
		file string
		path string
	}
	var feCalls []feCall
	for _, f := range m.Files {
		ext := strings.ToLower(path.Ext(f.Path))
		isFE := ext == ".ts" || ext == ".tsx" || ext == ".js" || ext == ".jsx" || ext == ".dart" || ext == ".html" || ext == ".svelte" || ext == ".vue"
		isBE := ext == ".go" || ext == ".py" || ext == ".rs"
		if isBE {
			for _, r := range f.Routes {
				if strings.HasPrefix(r, "/api/") {
					backendRoutes[normalizeRoutePrefix(r)] = true
				}
			}
		}
		if isFE && cloneDir != "" && !strings.Contains(f.Path, "_test.") && !strings.Contains(f.Path, ".test.") && !strings.Contains(f.Path, ".spec.") {
			raw, err := os.ReadFile(filepath.Join(cloneDir, filepath.FromSlash(f.Path)))
			if err != nil || int64(len(raw)) > maxScanBytes {
				continue
			}
			for _, match := range reAPILit.FindAllStringSubmatch(string(raw), -1) {
				feCalls = append(feCalls, feCall{file: f.Path, path: match[1]})
			}
		}
	}
	if len(backendRoutes) > 0 && len(feCalls) > 0 {
		seen := map[string]bool{}
		for _, c := range feCalls {
			norm := normalizeRoutePrefix(c.path)
			if backendRoutes[norm] || matchesPrefix(norm, backendRoutes) {
				continue
			}
			key := c.file + "|" + norm
			if seen[key] {
				continue
			}
			seen[key] = true
			findings = append(findings, WiringFinding{
				Kind:     "route_mismatch",
				Severity: "high",
				Category: "code",
				File:     c.file,
				Title:    fmt.Sprintf("Frontend API call %s has no matching backend route", c.path),
				Evidence: c.path + " in " + c.file,
				Scenario: "Calling " + c.path + " from " + c.file + " hits 404 because no backend handler registers that /api/ path",
			})
			stats.RouteMismatches++
			if stats.RouteMismatches >= maxRouteFindings {
				break
			}
		}
	}

	// 2. Env var & config drift against .env.example / docker-compose.yml.
	if cloneDir != "" {
		declared, hasConfig := collectDeclaredEnv(cloneDir)
		if hasConfig {
			seenEnv := map[string]bool{}
			for _, f := range m.Files {
				if !isCodeExt(f.Path) || isTestOrToolPath(f.Path) {
					continue
				}
				raw, err := os.ReadFile(filepath.Join(cloneDir, filepath.FromSlash(f.Path)))
				if err != nil || int64(len(raw)) > maxScanBytes {
					continue
				}
				text := string(raw)
				for _, re := range []*regexp.Regexp{reEnvGo, reEnvNode, reEnvPy} {
					for _, match := range re.FindAllStringSubmatch(text, -1) {
						name := match[1]
						if standardEnvVars[name] || declared[name] || seenEnv[name] {
							continue
						}
						seenEnv[name] = true
						findings = append(findings, WiringFinding{
							Kind:     "env_drift",
							Severity: "medium",
							Category: "code",
							File:     f.Path,
							Title:    fmt.Sprintf("Environment variable %s is read in code but missing from .env.example and docker-compose", name),
							Evidence: match[0] + " in " + f.Path,
							Scenario: "Deploying from .env.example or docker-compose omits " + name + ", leaving the feature unconfigured",
						})
						stats.EnvDrift++
						if stats.EnvDrift >= maxDriftFindings {
							break
						}
					}
					if stats.EnvDrift >= maxDriftFindings {
						break
					}
				}
				if stats.EnvDrift >= maxDriftFindings {
					break
				}
			}
		}
	}

	// 3. Unlinked / orphan source files (0 incoming and 0 outgoing resolved edges).
	inDegree := make(map[string]int, len(m.Files))
	outDegree := make(map[string]int, len(m.Files))
	for _, e := range m.Resolved {
		outDegree[e.From]++
		inDegree[e.To]++
	}
	var orphans []string
	for _, f := range m.Files {
		if !isCodeExt(f.Path) || isTestOrToolPath(f.Path) || isEntrypointPath(f.Path) {
			continue
		}
		dir := path.Dir(f.Path) + "/"
		if outDegree[f.Path] == 0 && inDegree[f.Path] == 0 && inDegree[dir] == 0 {
			orphans = append(orphans, f.Path)
		}
	}
	sort.Strings(orphans)
	for _, p := range orphans {
		findings = append(findings, WiringFinding{
			Kind:     "orphan_file",
			Severity: "low",
			Category: "code",
			File:     p,
			Title:    fmt.Sprintf("Unlinked source file %s has no resolved import edges", p),
			Evidence: p + " (0 incoming and 0 outgoing resolved edges)",
			Scenario: p + " is disconnected from the module graph and may be dead code or missing its entrypoint wiring",
		})
		stats.Orphans++
		if stats.Orphans >= maxOrphanFindings {
			break
		}
	}

	stats.Total = len(findings)
	return findings, stats
}

// RenderWiringAudit renders a concise text block of AuditWiring results.
func RenderWiringAudit(findings []WiringFinding, stats WiringStats) string {
	if stats.Total == 0 {
		return ""
	}
	var b strings.Builder
	b.WriteString("\n\n===== CROSS-LAYER WIRING AUDIT =====\n")
	fmt.Fprintf(&b, "Findings: %d total (%d route mismatches, %d env/config drift, %d unlinked files)\n",
		stats.Total, stats.RouteMismatches, stats.EnvDrift, stats.Orphans)
	for _, f := range findings {
		fmt.Fprintf(&b, "- [%s] %s (%s)\n", strings.ToUpper(f.Severity), f.Title, f.File)
	}
	return b.String()
}

func collectDeclaredEnv(cloneDir string) (map[string]bool, bool) {
	declared := map[string]bool{}
	found := false
	for _, rel := range []string{".env.example", "deploy/.env.example", "docker-compose.yml", "deploy/docker-compose.yml"} {
		raw, err := os.ReadFile(filepath.Join(cloneDir, filepath.FromSlash(rel)))
		if err != nil {
			continue
		}
		found = true
		text := string(raw)
		for _, m := range reEnvKeyDef.FindAllStringSubmatch(text, -1) {
			declared[m[1]] = true
		}
		if strings.HasSuffix(rel, ".yml") {
			for _, m := range reCompose.FindAllStringSubmatch(text, -1) {
				declared[m[1]] = true
			}
		}
	}
	return declared, found
}

func normalizeRoutePrefix(r string) string {
	r = strings.TrimSpace(r)
	if i := strings.IndexAny(r, "?#"); i >= 0 {
		r = r[:i]
	}
	r = strings.TrimRight(r, "/")
	if r == "" {
		return "/"
	}
	return r
}

func matchesPrefix(fe string, be map[string]bool) bool {
	for b := range be {
		if strings.HasPrefix(fe, b+"/") || strings.HasPrefix(b, fe+"/") {
			return true
		}
	}
	return false
}

func isTestOrToolPath(p string) bool {
	base := path.Base(p)
	return strings.HasSuffix(base, "_test.go") ||
		strings.Contains(p, "/testdata/") ||
		strings.HasPrefix(p, "scripts/") ||
		strings.Contains(base, ".test.") ||
		strings.Contains(base, ".spec.")
}

func isEntrypointPath(p string) bool {
	base := path.Base(p)
	return base == "main.go" || base == "main.rs" || base == "main.dart" || base == "index.ts" || base == "index.js"
}
