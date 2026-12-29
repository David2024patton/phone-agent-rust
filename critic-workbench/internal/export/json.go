package export

// The JSON report format (TODO T-H.16, David's order
// 2026-11-07: "a Json format coming out"). The document is
// versioned on its face (schema + version fields, the house
// rule for data formats) so a reader can branch on the shape
// instead of guessing. It carries the same content as the
// text renderers: the run and its sources, the judging
// profile, the verdict, the consensus groups, the gate drop
// counts, and, for pair runs, the verification list.

import (
	"encoding/json"
	"strconv"
	"strings"
)

// JSONSchema names the document shape; JSONSchemaVersion is
// its version. Both ride on every document.
const (
	JSONSchema        = "ccw-report"
	JSONSchemaVersion = 1
)

type jsonReport struct {
	Schema  string `json:"schema"`
	Version int    `json:"version"`
	Run     struct {
		ID              string     `json:"id"`
		Title           string     `json:"title"`
		Owner           string     `json:"owner"`
		Date            string     `json:"date"`
		DurationSeconds int        `json:"duration_seconds,omitempty"`
		Duration        string     `json:"duration,omitempty"`
		Profile         string     `json:"profile,omitempty"`
		Mode            string     `json:"mode,omitempty"`
		SourceType      string     `json:"source_type,omitempty"`
		Source          string     `json:"source,omitempty"`
		CompanionType   string     `json:"companion_source_type,omitempty"`
		CompanionSource string     `json:"companion_source,omitempty"`
		RulebookHash    string     `json:"rulebook_hash,omitempty"`
		Model           string     `json:"model,omitempty"`
		Thinking        string     `json:"thinking,omitempty"`
		JudgeRoute      string     `json:"judge_route,omitempty"`
		Fallback        string     `json:"fallback,omitempty"`
		Diagram         string     `json:"diagram,omitempty"`
		Pack            *PackFacts `json:"pack,omitempty"`
	} `json:"run"`
	Verdict struct {
		Word  string `json:"word"`
		Basis string `json:"basis"`
	} `json:"verdict"`
	Findings struct {
		Surviving int         `json:"surviving"`
		Groups    []jsonGroup `json:"groups"`
		// EngineFindings is the export telemetry block
		// (TODO T-I.12): the run's deterministic engine
		// catches at zero LLM tokens. Absent entirely when
		// the engine caught nothing, so a run without
		// engine findings exports exactly as before.
		EngineFindings []jsonEngineFinding `json:"engine_findings,omitempty"`
		Dropped        map[string]int      `json:"dropped_by_reason,omitempty"`
		// DroppedFindings is the dropped findings' content
		// beside the counts: critic, reason, title, file,
		// line, and a short evidence quote per drop.
		DroppedFindings []jsonDroppedFinding `json:"dropped_findings,omitempty"`
	} `json:"findings"`
	Verification *jsonVerification `json:"verification"`
}

type jsonGroup struct {
	Title       string `json:"title"`
	Severity    string `json:"severity"`
	Category    string `json:"category,omitempty"`
	ChecklistID string `json:"checklist_id,omitempty"`
	Critics     int    `json:"critics"`
	CriticIDs   []int  `json:"critic_ids"`
	Band        string `json:"band"`
	Evidence    string `json:"evidence,omitempty"`
	File        string `json:"file,omitempty"`
	Line        int    `json:"line,omitempty"`
	Confidence  int    `json:"confidence"`
}

type jsonEngineFinding struct {
	RuleID   string `json:"rule_id"`
	Title    string `json:"title,omitempty"`
	Severity string `json:"severity"`
	File     string `json:"file,omitempty"`
	Line     int    `json:"line,omitempty"`
	Quote    string `json:"quote,omitempty"`
}

type jsonDroppedFinding struct {
	Critic  int    `json:"critic"`
	Reason  string `json:"reason"`
	Title   string `json:"title"`
	File    string `json:"file,omitempty"`
	Line    int    `json:"line,omitempty"`
	Quote   string `json:"quote,omitempty"`
	Section int    `json:"section,omitempty"`
}

type jsonVerification struct {
	DroppedByGate int                 `json:"dropped_by_gate"`
	Entries       []jsonVerifiedEntry `json:"entries"`
}

type jsonVerifiedEntry struct {
	Claim     string `json:"claim"`
	Status    string `json:"status"`
	FaceQuote string `json:"face_quote"`
	CodeQuote string `json:"code_quote,omitempty"`
	Note      string `json:"note,omitempty"`
}

// renderJSON renders the report as the versioned JSON
// document. The verification key is present with entries for
// a pair run whose cross-check ran, and null when it never
// ran: "no list" stays distinguishable from "empty list".
func renderJSON(rep Report) ([]byte, error) {
	var doc jsonReport
	doc.Schema = JSONSchema
	doc.Version = JSONSchemaVersion
	doc.Run.ID = rep.RunID
	doc.Run.Title = strings.TrimSpace(rep.Title)
	doc.Run.Owner = rep.Owner
	doc.Run.Date = rep.date()
	if rep.DurationSec > 0 {
		doc.Run.DurationSeconds = rep.DurationSec
		doc.Run.Duration = FormatDuration(rep.DurationSec)
	}
	doc.Run.Profile = rep.Profile
	doc.Run.Mode = rep.Mode
	doc.Run.SourceType = rep.SourceType
	doc.Run.Source = rep.Source
	doc.Run.CompanionType = rep.CompanionType
	doc.Run.CompanionSource = rep.CompanionSource
	doc.Run.RulebookHash = rep.RulebookHash
	doc.Run.Model = rep.Model
	doc.Run.Thinking = rep.Thinking
	doc.Run.JudgeRoute = rep.JudgeRoute
	doc.Run.Fallback = rep.Fallback
	doc.Run.Diagram = rep.Diagram
	doc.Run.Pack = rep.Pack
	word, basis := VerdictFor(rep)
	doc.Verdict.Word = string(word)
	doc.Verdict.Basis = basis
	doc.Findings.Surviving = rep.Surviving
	doc.Findings.Groups = make([]jsonGroup, 0, len(rep.Groups))
	for _, g := range rep.Groups {
		doc.Findings.Groups = append(doc.Findings.Groups, jsonGroup{
			Title: g.Title, Severity: g.Severity, Category: g.Category,
			ChecklistID: g.ChecklistID, Critics: g.Critics, CriticIDs: g.CriticIDs,
			Band: string(g.Band), Evidence: g.Evidence, File: g.File,
			Line: g.Line, Confidence: g.Confidence,
		})
	}
	if len(rep.EngineFindings) > 0 {
		doc.Findings.EngineFindings = make([]jsonEngineFinding, 0, len(rep.EngineFindings))
		for _, ef := range rep.EngineFindings {
			doc.Findings.EngineFindings = append(doc.Findings.EngineFindings, jsonEngineFinding{
				RuleID: ef.RuleID, Title: ef.Title, Severity: ef.Severity,
				File: ef.File, Line: ef.Line, Quote: ef.Quote,
			})
		}
	}
	if rep.DropsRecorded {
		doc.Findings.Dropped = make(map[string]int, len(rep.Dropped))
		for _, d := range rep.Dropped {
			doc.Findings.Dropped[d.Reason] = d.Count
		}
	}
	if len(rep.DropDetails) > 0 {
		doc.Findings.DroppedFindings = make([]jsonDroppedFinding, 0, len(rep.DropDetails))
		for _, d := range rep.DropDetails {
			doc.Findings.DroppedFindings = append(doc.Findings.DroppedFindings, jsonDroppedFinding{
				Critic: d.Critic, Reason: d.Reason, Title: d.Title,
				File: d.File, Line: d.Line, Quote: d.Quote, Section: d.Section,
			})
		}
	}
	if rep.Verification != nil {
		v := &jsonVerification{DroppedByGate: rep.VerificationDrops, Entries: make([]jsonVerifiedEntry, 0, len(rep.Verification))}
		for _, e := range rep.Verification {
			v.Entries = append(v.Entries, jsonVerifiedEntry{
				Claim: e.Claim, Status: e.Status, FaceQuote: e.FaceQuote,
				CodeQuote: e.CodeQuote, Note: e.Note,
			})
		}
		doc.Verification = v
	}
	out, err := json.MarshalIndent(doc, "", "  ")
	if err != nil {
		return nil, err
	}
	return append(out, '\n'), nil
}

// renderVerification writes the Verification list section of
// the text and markdown renderers. It renders only when the
// run carries a list; a pair whose cross-check never ran and
// every single-source run stay byte-identical to before.
func renderVerification(b *strings.Builder, rep Report, md bool) {
	if rep.Verification == nil {
		return
	}
	section(b, md, "Verification list: face claims checked against the code")
	counts := map[string]int{}
	for _, e := range rep.Verification {
		counts[e.Status]++
	}
	summary := "Claims checked: " + strconv.Itoa(len(rep.Verification)) +
		". Verified: " + strconv.Itoa(counts["verified"]) +
		". Contradicted: " + strconv.Itoa(counts["contradicted"]) +
		". Not found in the code: " + strconv.Itoa(counts["not_found"]) + "."
	if rep.VerificationDrops > 0 {
		summary += " Dropped by the evidence gate: " + strconv.Itoa(rep.VerificationDrops) + "."
	}
	b.WriteString(summary + "\n\n")
	for _, e := range rep.Verification {
		b.WriteString("- [" + e.Status + "] " + e.Claim + "\n")
		b.WriteString("  Face says: \"" + e.FaceQuote + "\"\n")
		if e.CodeQuote != "" {
			b.WriteString("  Code says: \"" + e.CodeQuote + "\"\n")
		}
		if e.Note != "" {
			b.WriteString("  Note: " + e.Note + "\n")
		}
	}
	b.WriteString("\n")
}
