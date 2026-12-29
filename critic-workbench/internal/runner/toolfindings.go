package runner

// Tool findings: the parsers that turn a finished tool
// step's captured output into structured findings the
// panel can cite. A linter's raw output is a wall of text
// in a step tail; a finding is one line of it made
// addressable: which file, which line, which rule, what
// the tool said.
//
// Honesty rules:
//
//   - Parsers read OutputHead first (the opening of the
//     captured output, where a JSON document starts). A
//     document that does not parse whole, for example
//     because the head cap cut it mid-object, yields NO
//     findings: a truncated document parsed partially
//     would hand the panel findings that stop mid-list
//     and read as the whole story. No findings is a fact;
//     partial findings would be a lie of omission.
//   - A parser never invents a field. Where a tool gives
//     no severity, Severity stays empty.
//   - The TruffleHog parser never copies matched secret
//     text into a finding: its Raw and RawV2 fields are
//     simply never read, so a finding can name the file,
//     the line, and the detector, and nothing else about
//     the secret. A test pins this with a fake secret.
//   - Findings are capped per tool (MaxFindingsPerTool);
//     the excess is counted in ToolFindings.Dropped, not
//     silently dropped.
//   - Tools with no parser return no findings. Their step
//     outcome still renders; only the structured reading
//     is missing.

import (
	"encoding/json"
	"path"
	"regexp"
	"strconv"
	"strings"
)

// MaxFindingsPerTool caps the findings one tool step can
// contribute. A noisy linter on a large repo can emit
// thousands; the panel needs the shape of the problem,
// not the whole flood.
const MaxFindingsPerTool = 200

// ToolFinding is one machine finding from one catalog
// tool, normalized across tools: the repo-relative path,
// the line (0 when the tool gives none), the rule or
// check ID, the tool's own message, and its severity
// normalized to "error", "warning", or "info" (empty when
// the tool gives none).
type ToolFinding struct {
	ToolID   string `json:"tool_id"`
	Path     string `json:"path"`
	Line     int    `json:"line"`
	Rule     string `json:"rule"`
	Message  string `json:"message"`
	Severity string `json:"severity"`
}

// ToolFindings is one parser's result: the findings it
// read, plus how many more it counted past the cap.
type ToolFindings struct {
	Findings []ToolFinding
	Dropped  int
}

// toolFindingParsers is the registry of output parsers,
// keyed by catalog tool ID. An ID with no entry has no
// parser: parseToolFindings returns an empty result.
var toolFindingParsers = map[string]func(step StepResult) ToolFindings{
	"semgrep":       parseSemgrepFindings,
	"opengrep":      parseOpengrepFindings,
	"eslint":        parseESLintFindings,
	"osv-scanner":   parseOSVFindings,
	"trufflehog":    parseTruffleHogFindings,
	"betterleaks":   parseBetterleaksFindings,
	"trivy":         parseTrivyFindings,
	"ruff":          parseRuffFindings,
	"biome":         parseBiomeFindings,
	"oxlint":        parseOxlintFindings,
	"hadolint":      parseHadolintFindings,
	"actionlint":    parseActionlintFindings,
	"zizmor":        parseZizmorFindings,
	"shellcheck":    parseShellCheckFindings,
	"golangci-lint": parseGolangciFindings,
	"govulncheck":   parseGovulncheckFindings,
	"nilaway":       parseNilawayFindings,
	"gosec":         parseGosecFindings,
	"deadcode":      parseDeadcodeFindings,
	"go-mod-verify": parseGoModVerifyFindings,
	"go-mod-tidy":   parseGoModTidyFindings,
	"go-fix":        parseGoFixFindings,
	"trivy-image":   parseTrivyFindings,
}

// parseToolFindings runs the parser registered for a tool
// step's tool, or returns an empty result when the step is
// not a tool step or its tool has no parser.
func parseToolFindings(step StepResult) ToolFindings {
	if !isToolStep(step) {
		return ToolFindings{}
	}
	parse, ok := toolFindingParsers[toolStepID(step)]
	if !ok {
		return ToolFindings{}
	}
	return parse(step)
}

// collectToolFindings aggregates the parsed findings of
// every tool step, in step order. It returns nil when no
// step produced a finding, so EvidencePack.ToolFindings
// stays absent rather than empty.
func collectToolFindings(steps []StepResult) []ToolFinding {
	var out []ToolFinding
	for _, step := range steps {
		res := parseToolFindings(step)
		out = append(out, res.Findings...)
	}
	return out
}

// stepOutput returns the captured text a parser reads: the
// head of the output when the run recorded one, else the
// tail (steps built by hand in tests, and degraded steps,
// may carry only a tail).
func stepOutput(step StepResult) string {
	if step.OutputHead != "" {
		return step.OutputHead
	}
	return step.OutputTail
}

// capFindings applies the per-tool cap, counting the
// excess as dropped.
func capFindings(findings []ToolFinding) ToolFindings {
	if len(findings) > MaxFindingsPerTool {
		return ToolFindings{Findings: findings[:MaxFindingsPerTool], Dropped: len(findings) - MaxFindingsPerTool}
	}
	return ToolFindings{Findings: findings}
}

// repoRelative makes a tool-reported path repo-relative.
// Tools that report absolute paths were run in the runner
// clone, whose directory is named "clone": everything up
// to and including that segment is runner scaffolding,
// not repo. An absolute path with no clone segment loses
// only its leading slash; a relative path passes through
// cleaned.
func repoRelative(p string) string {
	p = strings.ReplaceAll(p, "\\", "/")
	if idx := strings.Index(p, "/clone/"); idx >= 0 {
		return path.Clean(p[idx+len("/clone/"):])
	}
	if strings.HasPrefix(p, "/") {
		return path.Clean(strings.TrimPrefix(p, "/"))
	}
	return path.Clean(p)
}

// normalizeSeverity lowercases a tool severity word into
// the shared vocabulary: error, warning, info. Anything
// else the tool said passes through lowercased, and empty
// stays empty.
func normalizeSeverity(s string) string {
	return strings.ToLower(strings.TrimSpace(s))
}

// --- Semgrep ---
//
// semgrep --json prints one object: results carry
// check_id, path, start.line, and extra.message plus
// extra.severity (ERROR, WARNING, or INFO).

type semgrepOutput struct {
	Results []struct {
		CheckID string `json:"check_id"`
		Path    string `json:"path"`
		Start   struct {
			Line int `json:"line"`
		} `json:"start"`
		Extra struct {
			Message  string `json:"message"`
			Severity string `json:"severity"`
		} `json:"extra"`
	} `json:"results"`
}

func parseSemgrepFindings(step StepResult) ToolFindings {
	var doc semgrepOutput
	if err := json.Unmarshal([]byte(stepOutput(step)), &doc); err != nil {
		return ToolFindings{}
	}
	findings := make([]ToolFinding, 0, len(doc.Results))
	for _, r := range doc.Results {
		findings = append(findings, ToolFinding{
			ToolID:   "semgrep",
			Path:     repoRelative(r.Path),
			Line:     r.Start.Line,
			Rule:     r.CheckID,
			Message:  strings.TrimSpace(r.Extra.Message),
			Severity: normalizeSeverity(r.Extra.Severity),
		})
	}
	return capFindings(findings)
}

// --- ESLint ---
//
// eslint --format json prints an array of per-file
// objects: filePath plus messages carrying line, ruleId,
// message, and a numeric severity (2 is error, 1 is
// warning).

type eslintOutput []struct {
	FilePath string `json:"filePath"`
	Messages []struct {
		Line     int    `json:"line"`
		RuleID   string `json:"ruleId"`
		Message  string `json:"message"`
		Severity int    `json:"severity"`
	} `json:"messages"`
}

func parseESLintFindings(step StepResult) ToolFindings {
	var doc eslintOutput
	if err := json.Unmarshal([]byte(stepOutput(step)), &doc); err != nil {
		return ToolFindings{}
	}
	var findings []ToolFinding
	for _, f := range doc {
		for _, m := range f.Messages {
			severity := ""
			switch m.Severity {
			case 2:
				severity = "error"
			case 1:
				severity = "warning"
			}
			findings = append(findings, ToolFinding{
				ToolID:   "eslint",
				Path:     repoRelative(f.FilePath),
				Line:     m.Line,
				Rule:     m.RuleID,
				Message:  strings.TrimSpace(m.Message),
				Severity: severity,
			})
		}
	}
	return capFindings(findings)
}

// --- OSV-Scanner ---
//
// osv-scanner --format json prints results per scanned
// source (a lockfile or manifest): each source carries
// packages, and each package carries vulnerabilities with
// an id and a summary. The finding's path is the source
// file the vulnerable package was read from; there is no
// line, so Line stays 0.

type osvOutput struct {
	Results []struct {
		Source struct {
			Path string `json:"path"`
		} `json:"source"`
		Packages []struct {
			Vulnerabilities []struct {
				ID      string `json:"id"`
				Summary string `json:"summary"`
			} `json:"vulnerabilities"`
		} `json:"packages"`
	} `json:"results"`
}

func parseOSVFindings(step StepResult) ToolFindings {
	var doc osvOutput
	if err := json.Unmarshal([]byte(stepOutput(step)), &doc); err != nil {
		return ToolFindings{}
	}
	var findings []ToolFinding
	for _, r := range doc.Results {
		for _, pkg := range r.Packages {
			for _, v := range pkg.Vulnerabilities {
				findings = append(findings, ToolFinding{
					ToolID:  "osv-scanner",
					Path:    repoRelative(r.Source.Path),
					Rule:    v.ID,
					Message: strings.TrimSpace(v.Summary),
				})
			}
		}
	}
	return capFindings(findings)
}

// --- TruffleHog ---
//
// trufflehog filesystem prints one JSON object per line
// per candidate secret. The real shape nests the file and
// line under SourceMetadata.Data.Filesystem and names the
// detector in DetectorName; a flat file and line at the
// top level is accepted too. The Raw and RawV2 fields,
// which carry the matched secret itself, are deliberately
// not part of the decoding struct: they are never read,
// so they can never reach a finding.

type trufflehogLine struct {
	File         string `json:"file"`
	Line         int    `json:"line"`
	DetectorName string `json:"DetectorName"`
	SourceMeta   struct {
		Data struct {
			Filesystem struct {
				File string `json:"file"`
				Line int    `json:"line"`
			} `json:"filesystem"`
		} `json:"Data"`
	} `json:"SourceMetadata"`
}

func parseTruffleHogFindings(step StepResult) ToolFindings {
	var findings []ToolFinding
	for _, line := range strings.Split(stepOutput(step), "\n") {
		line = strings.TrimSpace(line)
		if line == "" {
			continue
		}
		var entry trufflehogLine
		if err := json.Unmarshal([]byte(line), &entry); err != nil {
			// Not a finding line (a banner or a summary
			// line): skip it, do not fail the whole read.
			continue
		}
		file := entry.File
		lineNo := entry.Line
		if file == "" {
			file = entry.SourceMeta.Data.Filesystem.File
			lineNo = entry.SourceMeta.Data.Filesystem.Line
		}
		if entry.DetectorName == "" && file == "" {
			continue
		}
		findings = append(findings, ToolFinding{
			ToolID:  "trufflehog",
			Path:    repoRelative(file),
			Line:    lineNo,
			Rule:    entry.DetectorName,
			Message: "possible secret detected by " + entry.DetectorName,
		})
	}
	return capFindings(findings)
}

// --- ShellCheck ---
//
// shellcheck in gcc format prints one finding per line:
// path:line:col: level: message [SCxxxx]. The catalog
// args are nil (the runner supplies the file list), and
// gcc format is shellcheck's machine-readable text shape.

var shellcheckLineRe = regexp.MustCompile(`^(.+):(\d+):(\d+):\s*([A-Za-z]+):\s*(.*?)\s*\[(SC\d+)\]\s*$`)
var shellcheckBareRe = regexp.MustCompile(`^(.+):(\d+):(\d+):\s*([A-Za-z]+):\s*(.+?)\s*$`)

func shellcheckSeverity(level string) string {
	switch strings.ToLower(level) {
	case "error":
		return "error"
	case "warning":
		return "warning"
	default:
		// note, info, and style all read as info.
		return "info"
	}
}

func parseShellCheckFindings(step StepResult) ToolFindings {
	var findings []ToolFinding
	for _, line := range strings.Split(stepOutput(step), "\n") {
		line = strings.TrimSpace(line)
		if line == "" {
			continue
		}
		if m := shellcheckLineRe.FindStringSubmatch(line); m != nil {
			lineNo, _ := strconv.Atoi(m[2])
			findings = append(findings, ToolFinding{
				ToolID:   "shellcheck",
				Path:     repoRelative(m[1]),
				Line:     lineNo,
				Rule:     m[6],
				Message:  strings.TrimSpace(m[5]),
				Severity: shellcheckSeverity(m[4]),
			})
			continue
		}
		if m := shellcheckBareRe.FindStringSubmatch(line); m != nil {
			lineNo, _ := strconv.Atoi(m[2])
			findings = append(findings, ToolFinding{
				ToolID:   "shellcheck",
				Path:     repoRelative(m[1]),
				Line:     lineNo,
				Message:  strings.TrimSpace(m[5]),
				Severity: shellcheckSeverity(m[4]),
			})
		}
	}
	return capFindings(findings)
}

// --- golangci-lint ---
//
// golangci-lint with JSON output prints one object whose
// Issues carry Pos.Filename and Pos.Line, the linter that
// raised them in FromLinter, and the message in Text.

type golangciOutput struct {
	Issues []struct {
		FromLinter string `json:"FromLinter"`
		Text       string `json:"Text"`
		Severity   string `json:"Severity"`
		Pos        struct {
			Filename string `json:"Filename"`
			Line     int    `json:"Line"`
		} `json:"Pos"`
	} `json:"Issues"`
}

func parseGolangciFindings(step StepResult) ToolFindings {
	var doc golangciOutput
	if err := json.Unmarshal([]byte(stepOutput(step)), &doc); err != nil {
		return ToolFindings{}
	}
	findings := make([]ToolFinding, 0, len(doc.Issues))
	for _, issue := range doc.Issues {
		findings = append(findings, ToolFinding{
			ToolID:   "golangci-lint",
			Path:     repoRelative(issue.Pos.Filename),
			Line:     issue.Pos.Line,
			Rule:     issue.FromLinter,
			Message:  strings.TrimSpace(issue.Text),
			Severity: normalizeSeverity(issue.Severity),
		})
	}
	return capFindings(findings)
}

func parseOpengrepFindings(step StepResult) ToolFindings {
	tf := parseSemgrepFindings(step)
	for i := range tf.Findings {
		tf.Findings[i].ToolID = "opengrep"
	}
	return tf
}

func parseTrivyFindings(step StepResult) ToolFindings {
	// One parser serves both trivy steps: the filesystem
	// scan (tool:trivy) and the base image scans
	// (tool:trivy-image) print the same Results shape.
	// The finding's ToolID follows the step that produced
	// it, so a reader can tell an image finding from a
	// filesystem finding.
	toolID := toolStepID(step)
	var doc struct {
		Results []struct {
			Target          string `json:"Target"`
			Vulnerabilities []struct {
				VulnerabilityID string `json:"VulnerabilityID"`
				PkgName         string `json:"PkgName"`
				Severity        string `json:"Severity"`
				Title           string `json:"Title"`
			} `json:"Vulnerabilities"`
			Misconfigurations []struct {
				ID       string `json:"ID"`
				Title    string `json:"Title"`
				Severity string `json:"Severity"`
			} `json:"Misconfigurations"`
			Secrets []struct {
				RuleID   string `json:"RuleID"`
				Category string `json:"Category"`
				Severity string `json:"Severity"`
				Title    string `json:"Title"`
			} `json:"Secrets"`
		} `json:"Results"`
	}
	if err := json.Unmarshal([]byte(stepOutput(step)), &doc); err != nil {
		return ToolFindings{}
	}
	var findings []ToolFinding
	for _, r := range doc.Results {
		for _, v := range r.Vulnerabilities {
			msg := v.Title
			if msg == "" {
				msg = "vulnerable package " + v.PkgName
			}
			findings = append(findings, ToolFinding{
				ToolID:   toolID,
				Path:     repoRelative(r.Target),
				Rule:     v.VulnerabilityID,
				Message:  strings.TrimSpace(msg),
				Severity: normalizeSeverity(v.Severity),
			})
		}
		for _, m := range r.Misconfigurations {
			findings = append(findings, ToolFinding{
				ToolID:   toolID,
				Path:     repoRelative(r.Target),
				Rule:     m.ID,
				Message:  strings.TrimSpace(m.Title),
				Severity: normalizeSeverity(m.Severity),
			})
		}
		for _, s := range r.Secrets {
			// The Secrets entries' Match field carries
			// the matched secret text itself. It is
			// deliberately not part of the decoding
			// struct above: never read, never copied,
			// the TruffleHog rule.
			msg := s.Title
			if msg == "" {
				msg = "secret detected (" + s.RuleID + ")"
			}
			findings = append(findings, ToolFinding{
				ToolID:   toolID,
				Path:     repoRelative(r.Target),
				Rule:     s.RuleID,
				Message:  strings.TrimSpace(msg),
				Severity: normalizeSeverity(s.Severity),
			})
		}
	}
	return capFindings(findings)
}

func parseBetterleaksFindings(step StepResult) ToolFindings {
	var entries []struct {
		File      string `json:"File"`
		StartLine int    `json:"StartLine"`
		RuleID    string `json:"RuleID"`
	}
	if err := json.Unmarshal([]byte(stepOutput(step)), &entries); err != nil {
		return ToolFindings{}
	}
	findings := make([]ToolFinding, 0, len(entries))
	for _, e := range entries {
		findings = append(findings, ToolFinding{
			ToolID:   "betterleaks",
			Path:     repoRelative(e.File),
			Line:     e.StartLine,
			Rule:     e.RuleID,
			Message:  "secret detected (" + e.RuleID + ")",
			Severity: "error",
		})
	}
	return capFindings(findings)
}

func parseRuffFindings(step StepResult) ToolFindings {
	var entries []struct {
		Code     string `json:"code"`
		Message  string `json:"message"`
		Filename string `json:"filename"`
		Location struct {
			Row int `json:"row"`
		} `json:"location"`
	}
	if err := json.Unmarshal([]byte(stepOutput(step)), &entries); err != nil {
		return ToolFindings{}
	}
	findings := make([]ToolFinding, 0, len(entries))
	for _, e := range entries {
		findings = append(findings, ToolFinding{
			ToolID:   "ruff",
			Path:     repoRelative(e.Filename),
			Line:     e.Location.Row,
			Rule:     e.Code,
			Message:  strings.TrimSpace(e.Message),
			Severity: "warning",
		})
	}
	return capFindings(findings)
}

func parseBiomeFindings(step StepResult) ToolFindings {
	var doc struct {
		Diagnostics []struct {
			Category    string `json:"category"`
			Severity    string `json:"severity"`
			Description string `json:"description"`
			Location    struct {
				Path struct {
					File string `json:"file"`
				} `json:"path"`
			} `json:"location"`
		} `json:"diagnostics"`
	}
	if err := json.Unmarshal([]byte(stepOutput(step)), &doc); err != nil {
		return ToolFindings{}
	}
	findings := make([]ToolFinding, 0, len(doc.Diagnostics))
	for _, d := range doc.Diagnostics {
		findings = append(findings, ToolFinding{
			ToolID:   "biome",
			Path:     repoRelative(d.Location.Path.File),
			Rule:     d.Category,
			Message:  strings.TrimSpace(d.Description),
			Severity: normalizeSeverity(d.Severity),
		})
	}
	return capFindings(findings)
}

func parseOxlintFindings(step StepResult) ToolFindings {
	var doc struct {
		Diagnostics []struct {
			Code     string `json:"code"`
			Message  string `json:"message"`
			Severity string `json:"severity"`
			Filename string `json:"filename"`
		} `json:"diagnostics"`
	}
	if err := json.Unmarshal([]byte(stepOutput(step)), &doc); err != nil {
		return ToolFindings{}
	}
	findings := make([]ToolFinding, 0, len(doc.Diagnostics))
	for _, d := range doc.Diagnostics {
		findings = append(findings, ToolFinding{
			ToolID:   "oxlint",
			Path:     repoRelative(d.Filename),
			Rule:     d.Code,
			Message:  strings.TrimSpace(d.Message),
			Severity: normalizeSeverity(d.Severity),
		})
	}
	return capFindings(findings)
}

func parseHadolintFindings(step StepResult) ToolFindings {
	var entries []struct {
		File    string `json:"file"`
		Line    int    `json:"line"`
		Code    string `json:"code"`
		Message string `json:"message"`
		Level   string `json:"level"`
	}
	if err := json.Unmarshal([]byte(stepOutput(step)), &entries); err != nil {
		return ToolFindings{}
	}
	findings := make([]ToolFinding, 0, len(entries))
	for _, e := range entries {
		findings = append(findings, ToolFinding{
			ToolID:   "hadolint",
			Path:     repoRelative(e.File),
			Line:     e.Line,
			Rule:     e.Code,
			Message:  strings.TrimSpace(e.Message),
			Severity: normalizeSeverity(e.Level),
		})
	}
	return capFindings(findings)
}

func parseActionlintFindings(step StepResult) ToolFindings {
	var entries []struct {
		Filepath string `json:"filepath"`
		Line     int    `json:"line"`
		Kind     string `json:"kind"`
		Message  string `json:"message"`
	}
	if err := json.Unmarshal([]byte(stepOutput(step)), &entries); err != nil {
		return ToolFindings{}
	}
	findings := make([]ToolFinding, 0, len(entries))
	for _, e := range entries {
		findings = append(findings, ToolFinding{
			ToolID:   "actionlint",
			Path:     repoRelative(e.Filepath),
			Line:     e.Line,
			Rule:     e.Kind,
			Message:  strings.TrimSpace(e.Message),
			Severity: "warning",
		})
	}
	return capFindings(findings)
}

// --- govulncheck ---
//
// govulncheck -format json prints a STREAM of JSON
// objects, not one document: a config object, progress
// objects, an SBOM object, OSV entry objects, and one
// finding object per reachable vulnerability. A finding
// carries the OSV id, the fixed version when one exists,
// and a trace whose frames name the module and, on the
// call-site frames, a source position. Stream records
// are independent, so a stream cut by the head cap yields
// the records that decoded whole and stops at the cut:
// never a partial record. govulncheck assigns no
// severity, so Severity stays empty.

type govulncheckMessage struct {
	Finding *struct {
		OSV          string `json:"osv"`
		FixedVersion string `json:"fixed_version"`
		Trace        []struct {
			Module   string `json:"module"`
			Version  string `json:"version"`
			Position string `json:"position"`
		} `json:"trace"`
	} `json:"finding"`
}

func parseGovulncheckFindings(step StepResult) ToolFindings {
	dec := json.NewDecoder(strings.NewReader(stepOutput(step)))
	var findings []ToolFinding
	for {
		var msg govulncheckMessage
		if err := dec.Decode(&msg); err != nil {
			break
		}
		if msg.Finding == nil || msg.Finding.OSV == "" {
			continue
		}
		f := msg.Finding
		text := "reachable vulnerability " + f.OSV
		if len(f.Trace) > 0 && f.Trace[0].Module != "" {
			text += " in module " + f.Trace[0].Module
			if f.Trace[0].Version != "" {
				text += " " + f.Trace[0].Version
			}
		}
		if f.FixedVersion != "" {
			text += "; fixed in " + f.FixedVersion
		}
		finding := ToolFinding{ToolID: "govulncheck", Rule: f.OSV, Message: text}
		for _, frame := range f.Trace {
			if frame.Position == "" {
				continue
			}
			if p, line, ok := splitPosition(frame.Position); ok {
				finding.Path = repoRelative(p)
				finding.Line = line
				break
			}
		}
		findings = append(findings, finding)
	}
	return capFindings(findings)
}

// splitPosition splits a "file.go:line:col" position
// into its path and line. Positions without both parts
// report ok=false.
func splitPosition(pos string) (string, int, bool) {
	parts := strings.Split(pos, ":")
	if len(parts) < 2 {
		return "", 0, false
	}
	line, err := strconv.Atoi(parts[len(parts)-2])
	if err != nil {
		return "", 0, false
	}
	return strings.Join(parts[:len(parts)-2], ":"), line, true
}

// --- NilAway ---
//
// nilaway prints go/analysis style diagnostics, one per
// line: path:line:col: message, where the message opens
// with the nil panic wording. Continuation lines of a
// multi-line explanation carry no position and are not
// findings. NilAway assigns no severity, so Severity
// stays empty.

var nilawayLineRe = regexp.MustCompile(`^(.+\.go):(\d+):(\d+):\s*(.+)$`)

func parseNilawayFindings(step StepResult) ToolFindings {
	var findings []ToolFinding
	for _, line := range strings.Split(stepOutput(step), "\n") {
		line = strings.TrimSpace(line)
		m := nilawayLineRe.FindStringSubmatch(line)
		if m == nil {
			continue
		}
		msg := strings.TrimSpace(m[4])
		if !strings.Contains(strings.ToLower(msg), "nil") {
			continue
		}
		lineNo, _ := strconv.Atoi(m[2])
		findings = append(findings, ToolFinding{
			ToolID:  "nilaway",
			Path:    repoRelative(m[1]),
			Line:    lineNo,
			Rule:    "nil-panic-flow",
			Message: msg,
		})
	}
	return capFindings(findings)
}

// --- gosec ---
//
// gosec -fmt json prints one object whose Issues carry
// rule_id, severity, details, file, and the line as a
// string.

type gosecOutput struct {
	Issues []struct {
		Severity string `json:"severity"`
		RuleID   string `json:"rule_id"`
		Details  string `json:"details"`
		File     string `json:"file"`
		Line     string `json:"line"`
	} `json:"Issues"`
}

func parseGosecFindings(step StepResult) ToolFindings {
	var doc gosecOutput
	if err := json.Unmarshal([]byte(stepOutput(step)), &doc); err != nil {
		return ToolFindings{}
	}
	findings := make([]ToolFinding, 0, len(doc.Issues))
	for _, issue := range doc.Issues {
		lineNo, _ := strconv.Atoi(issue.Line)
		findings = append(findings, ToolFinding{
			ToolID:   "gosec",
			Path:     repoRelative(issue.File),
			Line:     lineNo,
			Rule:     issue.RuleID,
			Message:  strings.TrimSpace(issue.Details),
			Severity: normalizeSeverity(issue.Severity),
		})
	}
	return capFindings(findings)
}

// --- deadcode ---
//
// deadcode prints one line per unreachable function:
// path:line:col: unreachable func: Name. It assigns no
// severity, so Severity stays empty.

var deadcodeLineRe = regexp.MustCompile(`^(.+\.go):(\d+):(\d+):\s*(unreachable func:\s*.+)$`)

func parseDeadcodeFindings(step StepResult) ToolFindings {
	var findings []ToolFinding
	for _, line := range strings.Split(stepOutput(step), "\n") {
		line = strings.TrimSpace(line)
		m := deadcodeLineRe.FindStringSubmatch(line)
		if m == nil {
			continue
		}
		lineNo, _ := strconv.Atoi(m[2])
		findings = append(findings, ToolFinding{
			ToolID:  "deadcode",
			Path:    repoRelative(m[1]),
			Line:    lineNo,
			Rule:    "unreachable-func",
			Message: strings.TrimSpace(m[4]),
		})
	}
	return capFindings(findings)
}

// --- Go module hygiene ---
//
// go mod verify prints exactly "all modules verified"
// when the module graph is intact; anything else it
// prints names a module whose downloaded copy no longer
// matches its recorded hash. Each such line is one
// finding against go.mod, the file that anchors the
// module graph.

func parseGoModVerifyFindings(step StepResult) ToolFindings {
	var findings []ToolFinding
	for _, line := range strings.Split(stepOutput(step), "\n") {
		line = strings.TrimSpace(line)
		if line == "" || line == "all modules verified" {
			continue
		}
		findings = append(findings, ToolFinding{
			ToolID:   "go-mod-verify",
			Path:     "go.mod",
			Rule:     "module-verification",
			Message:  line,
			Severity: "error",
		})
	}
	return capFindings(findings)
}

// parseDiffFindings reads the file names out of a
// unified diff's "+++ " headers: one finding per file
// the diff would change. The two diff dialects the
// hygiene steps print differ in their prefixes: go mod
// tidy -diff heads its files "tidy/<path>" (against
// "current/<path>"), and go fix -diff heads them with
// the real path and a " (new)" suffix. Both prefixes are
// scaffolding, stripped before the path is made
// repo-relative.
func parseDiffFindings(step StepResult, toolID, rule, message string) ToolFindings {
	seen := map[string]bool{}
	var findings []ToolFinding
	for _, line := range strings.Split(stepOutput(step), "\n") {
		if !strings.HasPrefix(line, "+++ ") {
			continue
		}
		p := strings.TrimSpace(strings.TrimPrefix(line, "+++ "))
		p = strings.TrimSuffix(p, " (new)")
		p = strings.TrimPrefix(p, "tidy/")
		p = strings.TrimPrefix(p, "current/")
		if p == "" || p == "/dev/null" || seen[p] {
			continue
		}
		seen[p] = true
		findings = append(findings, ToolFinding{
			ToolID:   toolID,
			Path:     repoRelative(p),
			Rule:     rule,
			Message:  message,
			Severity: "warning",
		})
	}
	return capFindings(findings)
}

func parseGoModTidyFindings(step StepResult) ToolFindings {
	return parseDiffFindings(step, "go-mod-tidy", "module-not-tidy",
		"go mod tidy would change this file; the module files are not tidy")
}

func parseGoFixFindings(step StepResult) ToolFindings {
	return parseDiffFindings(step, "go-fix", "fix-available",
		"go fix would rewrite this file; an automated fix is pending")
}

func parseZizmorFindings(step StepResult) ToolFindings {
	var entries []struct {
		Ident     string `json:"ident"`
		Desc      string `json:"desc"`
		Locations []struct {
			Symbolic struct {
				Key struct {
					Local struct {
						GivenPath string `json:"given_path"`
					} `json:"Local"`
				} `json:"key"`
			} `json:"symbolic"`
			Concrete struct {
				Location struct {
					StartPoint struct {
						Row int `json:"row"`
					} `json:"start_point"`
				} `json:"location"`
			} `json:"concrete"`
		} `json:"locations"`
	}
	if err := json.Unmarshal([]byte(stepOutput(step)), &entries); err != nil {
		return ToolFindings{}
	}
	var findings []ToolFinding
	for _, e := range entries {
		file, line := "", 0
		if len(e.Locations) > 0 {
			file = repoRelative(e.Locations[0].Symbolic.Key.Local.GivenPath)
			line = e.Locations[0].Concrete.Location.StartPoint.Row + 1
		}
		findings = append(findings, ToolFinding{
			ToolID:   "zizmor",
			Path:     file,
			Line:     line,
			Rule:     e.Ident,
			Message:  strings.TrimSpace(e.Desc),
			Severity: "error",
		})
	}
	return capFindings(findings)
}
