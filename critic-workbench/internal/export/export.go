// Package export renders panel findings into downloadable reports.
//
// Module: export
// Owns TXT, Markdown, and PDF rendering only. It has no store and
// no network. Callers assemble a Report (see Assemble) from a run's
// stored findings; every format then renders the same Critic
// output contract (PLAN S13, TODO T-E.3): a header with the
// rulebook stamp, a live walk section when the run's page was
// captured (T-E.4), a consensus verdict, findings grouped by
// category, a defect ledger by severity, the unproven bucket of
// gate drops, a not-tested section, and the consensus checklist.
package export

import (
	"bytes"
	"fmt"
	"sort"
	"strconv"
	"strings"
	"time"

	"criticworkbench/internal/depth"
	"criticworkbench/internal/panel"
	"criticworkbench/internal/rulebook"
)

// FormatVersion is the version of the export document format.
// It is written into every header, in every format. Version 2 is
// the category report contract of PLAN S13; version 1 was the
// heading and per-critic layout it replaced.
const FormatVersion = "2"

// ReportTitle is the title written into every report header.
const ReportTitle = "Cortex Critic Workbench Report"

// Supported formats for Export.
const (
	FormatJSON = "json"
	FormatTXT  = "txt"
	FormatMD   = "md"
	FormatPDF  = "pdf"
)

// PublicOrigin is where the workbench serves publicly. Screenshot
// links in a report point at the run's own screenshot endpoints
// on this origin; they answer only for the signed-in owner.
const PublicOrigin = "https://critic.alphaflux.net"

// WalkShot is one captured viewport of a completed live walk: its
// name in the walker vocabulary (desktop, tablet, phone) and its
// pixel size.
type WalkShot struct {
	Name   string
	Width  int
	Height int
}

// WalkFacts is a run's live walk, prepared for export by the call
// sites from the stored walk record (PLAN S13, TODO T-E.4). Only
// a completed walk (Status "done") earns a report section; any
// other status, an empty shot list, and a nil WalkFacts all render
// exactly the report the run had before walks existed.
type WalkFacts struct {
	Status    string
	FinalURL  string
	PageTitle string
	Shots     []WalkShot
}

// ScreenshotURL is the public link to one of a run's screenshots.
func ScreenshotURL(runID, name string) string {
	return PublicOrigin + "/api/runs/" + runID + "/screenshots/" + name
}

// ExportFinding is one stored critic finding prepared for export.
//
// Critic is the display name ("Critic 1"); CriticID is the same
// critic as a number and is what consensus counting uses. Category
// is the finding's normalized panel lens (one of panel.AllLenses)
// and ChecklistID the rulebook item it cites; both are empty on
// findings stored before the rulebook wave. File and Line are the
// evidence location when one is known; Line is zero when unknown.
type ExportFinding struct {
	Title       string `json:"title"`
	Critic      string `json:"critic"`
	CriticID    int    `json:"critic_id"`
	Severity    string `json:"severity"`
	Confidence  int    `json:"confidence"`
	Evidence    string `json:"evidence"`
	File        string `json:"file"`
	Line        int    `json:"line"`
	Category    string `json:"category"`
	ChecklistID string `json:"checklist_id"`
	// EngineRuleID is the deterministic engine rule that
	// produced this finding, or empty for critic findings.
	EngineRuleID string `json:"engine_rule_id,omitempty"`
	// The pack provenance block (Lane D, pack-fed program,
	// 2026-12-09), added fields only: the audit pack facts
	// the finding's material came from. PackBundleID is the
	// bundle the run dispatched; PackSlices the slice file
	// or files the finding's material came from (one slice
	// when tied to a single dispatched section, the run's
	// full slice set when it cannot be tied to one);
	// PackSourceCommit the judged commit; JudgeFitID the
	// judgefit record the run dispatched under;
	// CalibrationVerdict and CalibrationFactor the
	// calibration decision applied; CountingLabel the token
	// counting label in force. All empty on findings from
	// legacy runs, so pack-fed and legacy exports stay
	// distinguishable field for field.
	PackBundleID       string   `json:"pack_bundle_id,omitempty"`
	PackSlices         []string `json:"pack_slices,omitempty"`
	PackSourceCommit   string   `json:"pack_source_commit,omitempty"`
	JudgeFitID         string   `json:"judge_fit_id,omitempty"`
	CalibrationVerdict string   `json:"calibration_verdict,omitempty"`
	CalibrationFactor  float64  `json:"calibration_factor,omitempty"`
	CountingLabel      string   `json:"counting_label,omitempty"`
}

// PackFacts is the run-level pack provenance a report
// header carries (Lane D, 2026-12-09): the export-side copy
// of the run record's pack stamp, so the JSON report can
// carry it without the export package depending on the
// store. Path is "pack" or "legacy"; a legacy run carries
// only Path and Reason. Nil on a run the pack pipeline
// never evaluated.
type PackFacts struct {
	Path               string   `json:"path"`
	Reason             string   `json:"reason,omitempty"`
	Mode               string   `json:"mode,omitempty"`
	BundleID           string   `json:"bundle_id,omitempty"`
	SourceCommit       string   `json:"source_commit,omitempty"`
	SourceStamp        string   `json:"source_stamp,omitempty"`
	SliceIDs           []string `json:"slice_ids,omitempty"`
	SliceBudget        int      `json:"slice_budget,omitempty"`
	JudgeFitID         string   `json:"judge_fit_id,omitempty"`
	CalibrationVerdict string   `json:"calibration_verdict,omitempty"`
	CalibrationFactor  float64  `json:"calibration_factor,omitempty"`
	CountingLabel      string   `json:"counting_label,omitempty"`
	SandboxGateRunID   string   `json:"sandbox_gate_run_id,omitempty"`
	SandboxState       string   `json:"sandbox_state,omitempty"`
	SandboxOutcome     string   `json:"sandbox_outcome,omitempty"`
}

// Meta is the run identity a report header carries.
type Meta struct {
	Title string
	RunID string
	Owner string
	// Date is the report date (YYYY-MM-DD). Empty means today,
	// UTC, filled in by the renderer.
	Date string
	// Verdict is an explicit verdict line. Empty means the
	// renderer derives the consensus verdict from the groups,
	// using the same rules the gate uses (see consensusVerdict).
	Verdict string
	// StoredVerdict and StoredVerdictBasis are the verdict
	// stored on the run record at completion (data integrity
	// lane item 6, Critic 3, 2026-12-06; store.Run.Verdict
	// and VerdictBasis, carried here by the shared Meta
	// builders). When both are set, VerdictFor returns them
	// verbatim: the stored pair WAS computed through
	// VerdictFor at completion, under the completeness gate,
	// and re-deriving at read time could disagree with it
	// after a restart. Empty on runs completed before the
	// lane and on direct Meta construction: those derive
	// exactly as before.
	StoredVerdict      string
	StoredVerdictBasis string
	// Depth is the run's depth tier (TODO T-H.26 pattern 8):
	// "quick", "standard", or "full". Empty reads as full.
	// It caps what the report may conclude: see VerdictFor.
	Depth string
	// Completeness is the run's panel completeness state
	// (Critic 1 fix, 2026-12-04), stamped by the one shared
	// Meta builder from the run record's PanelComplete
	// predicate: CompletenessComplete or
	// CompletenessIncomplete. Empty means the builder did
	// not record it (direct Meta construction in tests and
	// tools), and the verdict machinery then behaves exactly
	// as it did before the field existed. Production
	// surfaces never leave it empty: every run report is
	// built through the shared builder.
	Completeness string
	// PanelGap names, in plain words, what an incomplete
	// panel is missing (the run record's PanelGaps, joined).
	// Empty for a complete panel. VerdictFor and the
	// renderers print it inside the no-verdict line so a
	// reader sees exactly which critics never finished.
	PanelGap string
	// Mode is the run's critic mode (single-critic mode,
	// release 1.8.0): "single" for a run judged by critic 1
	// alone, anything else (including empty) for a panel run.
	// A single-mode report carries a stance, never a verdict:
	// VerdictFor and the renderers branch on it so no surface
	// can present one critic's findings as panel consensus.
	Mode string
	// JudgeRoute is the judge route switch position the
	// run's server route resolved through (store.Run.
	// JudgeRoute): "local", "mimo_paygo", or "mimo_plan".
	// Empty on profile-route runs and older records.
	JudgeRoute string
	// Fallback is the run's fallback stamp (store.Run.
	// FallbackStamp(), the display read over the split
	// FallbackRoute and FallbackModel stamps since the
	// data integrity lane split the old single field):
	// what actually judged when a fallback fired mid-run.
	// For the server-route quota failover (release 1.9.0)
	// it names the fallback model (by default
	// gpt-oss-20b); for the account capacity chain it
	// names the route ("local"). Empty means no
	// fallback fired, and the renderers print no fallback
	// line at all: a run that never failed over carries
	// no fallback labeling.
	Fallback string
	// RulebookHash is the registry hash of the rulebook the run
	// was judged against (store.Run.RulebookHash). Empty means
	// the run was not judged against the imported rulebook.
	RulebookHash string
	// Dropped counts gate drops by reason (store.Run.Drops).
	// Nil means drops were never recorded for this run, which
	// the unproven bucket states as "not recorded" rather than
	// reporting a zero it cannot back.
	Dropped map[string]int
	// DropDetails holds the dropped findings themselves
	// beside the counts (store.Run.DropDetails), so the
	// unproven bucket can name what fell and where it
	// pointed. Empty on runs recorded before drop content
	// existed, and for drops that carry no finding (a
	// coverage gap count).
	DropDetails []DropDetail
	// Pack is the run's pack provenance (Lane D, 2026-12-09),
	// carried from the run record's pack stamp by the shared
	// Meta builders. Nil means the pack pipeline never
	// evaluated the run; the JSON report then carries no pack
	// block, exactly as before this lane.
	Pack *PackFacts
	// PanelSize is the number of critics the run's panel
	// seated (Wave 2 Lane H, 2026-12-09), carried from the
	// run record by the shared Meta builders. Consensus
	// bands, the verdict sentences, and the "Critics: N of M"
	// group lines all read the size through PanelSeats, so a
	// report on a larger panel never describes it in
	// five-critic words. Zero means the builder did not
	// record it (direct Meta construction) and reads as the
	// historical five.
	PanelSize int
	// Walk is the run's live walk, when one was recorded. Only a
	// completed walk renders a section; see WalkFacts.
	Walk *WalkFacts
	// Profile is the judging profile the run was judged under
	// (TODO T-H.16). Empty means the run predates profiles.
	Profile string
	// Sources names what the run inspected: SourceType and
	// Source for the primary, CompanionType and CompanionSource
	// for a linked pair's second source. Empty on reports that
	// were assembled without run context.
	SourceType      string
	Source          string
	CompanionType   string
	CompanionSource string
	// Model and Thinking are the panel model settings the
	// run was judged under (thinking switch, 2026-11-08):
	// the MiMo model id and the deep thinking mode. Empty
	// on reports assembled without run context or for runs
	// recorded before the switch existed.
	Model    string
	Thinking string
	// Verification is the pair run's cross-check list (TODO
	// T-H.16): nil means the cross-check never ran for this
	// run, which renders as its own statement, never as an
	// empty list. VerificationDrops counts the entries the
	// cross-check evidence gate dropped.
	Verification      []VerificationEntry
	VerificationDrops int
	// Diagram is the rendered Mermaid relationship diagram and
	// wiring census built during repo precheck. Empty when absent.
	Diagram string
	// DurationSec is the run's elapsed wall-clock duration in seconds.
	// Zero means not recorded; renderers omit the duration line then.
	DurationSec int
}

// VerificationEntry is one row of a pair run's verification
// list, mirrored from the run record so the export package
// stays free of the store.
type VerificationEntry struct {
	Claim     string
	Status    string
	FaceQuote string
	CodeQuote string
	Note      string
}

// Group is one consensus group prepared for rendering: findings
// the panel raised under one normalized title, with the group's
// distinct-critic count and band from panel.ConsensusSort. The
// remaining fields describe the group as a whole: Severity is the
// most severe severity among its findings, Evidence and the
// location come from the first finding that carries them,
// Category and ChecklistID from the first finding that carries
// them (a group's findings agree on both in practice; the gate
// derived them per finding from the same title's lens).
type Group struct {
	Title       string
	Critics     int
	CriticIDs   []int
	Instances   int
	Band        panel.Band
	Severity    string
	Category    string
	ChecklistID string
	Evidence    string
	File        string
	Line        int
	Confidence  int
	// EngineRuleID is the first non-empty engine rule id
	// among the group's findings, or empty.
	EngineRuleID string
}

// DropCount is one unproven bucket line: a gate drop reason and
// how many findings it dropped.
type DropCount struct {
	Reason string
	Count  int
}

// DropDetail is one dropped finding in the unproven bucket:
// the critic that raised it, the reason it fell, its title,
// the file and line it pointed at, and a short quote of its
// evidence. Mirrored from the run record so the export
// package stays free of the store.
type DropDetail struct {
	Critic  int
	Reason  string
	Title   string
	File    string
	Line    int
	Quote   string
	Section int
}

// CitedItem is one rulebook checklist item cited by surviving
// findings, resolved against the loaded bundle. Resolved is false
// when no bundle was loaded at assembly time, or the ID is not in
// it (possible only for findings stored before citations were
// validated); the renderer then shows the ID and count without a
// title rather than inventing one.
type CitedItem struct {
	ID       string
	Title    string
	Lens     string
	Critics  int
	Resolved bool
}

// LensTotal is the bundle's item count for one checklist lens.
type LensTotal struct {
	Lens  string
	Items int
}

// EngineFinding is one deterministic rule engine catch
// prepared for the export telemetry section (TODO T-I.12):
// the rule that caught it, its severity, where it points,
// and the evidence quote the engine matched. Engine
// findings cost zero LLM tokens; the section that lists
// them says so on its face.
type EngineFinding struct {
	RuleID   string
	Title    string
	Severity string
	File     string
	Line     int
	Quote    string
}

// Report is one assembled report: everything the three renderers
// print, in contract order. Build it with Assemble.
type Report struct {
	Meta
	// RulebookSource is the source head of the bundle whose
	// registry hash equals Meta.RulebookHash, when that bundle
	// is the one loaded at assembly time. Empty otherwise: the
	// hash alone is the stamp then.
	RulebookSource string
	Groups         []Group
	// EngineFindings is the run's deterministic engine
	// catches, flat from the findings (never regrouped), in
	// rule id order. Empty when the engine caught nothing,
	// and every renderer then omits the telemetry section
	// entirely, so a run without engine findings exports
	// exactly as it did before the section existed.
	EngineFindings []EngineFinding
	// Surviving is the flat count of surviving findings the
	// groups were built from.
	Surviving    int
	Dropped      []DropCount
	DroppedTotal int
	// DropsRecorded mirrors Meta.Dropped != nil for the
	// renderers, so they never re-derive it.
	DropsRecorded bool
	Checklist     []CitedItem
	LensTotals    []LensTotal
	// Verification mirrors Meta.Verification for the
	// renderers, beside the other assembled sections.
	Verification      []VerificationEntry
	VerificationDrops int
}

// dropReasonOrder is the display order of the unproven bucket:
// category gate reasons first (that gate runs first), then the
// evidence gate reasons in RunPanel's own logging order. Reasons
// outside the list sort after it, alphabetically.
var dropReasonOrder = []string{
	string(panel.DropReasonUnknownCategory),
	string(panel.DropReasonUnknownChecklistID),
	string(panel.DropReasonChecklistLensMismatch),
	string(panel.DropReasonChecklistIDNotAllowed),
	string(panel.DropReasonNoEvidence),
	string(panel.DropReasonBadConfidence),
	string(panel.DropReasonEvidenceNotInSource),
}

// accountingDropKey reports whether a Drops key is a
// run-record accounting counter rather than a gate drop
// reason (gate fix round 4, 2026-12-05): the coverage,
// finding-store, and drop-record families, including their
// per-critic share keys. Assemble excludes them from the
// dropped-findings accounting. coverage_reduced joined the
// list in gate fix round 5 (2026-12-05): the pipeline lane
// itself introduced that key (it counts units judged by a
// reduced critic set under risk routing, not findings any
// gate dropped), and round 4's exclusion missed it, so
// reports still rendered reduced-coverage units as
// findings "Dropped at the gates".
func accountingDropKey(key string) bool {
	switch key {
	case "coverage_gap", "coverage_reduced", "finding_store_failed", "drop_record_failed":
		return true
	}
	return strings.HasPrefix(key, "finding_store_failed#") ||
		strings.HasPrefix(key, "drop_record_failed#")
}

// PanelSeats is the panel size this report's run ran with:
// the stamped PanelSize, with zero (a Meta built directly,
// or a run recorded before the stamp) reading as the
// historical five. Every size denominator in this package
// reads through here.
func (m Meta) PanelSeats() int {
	if m.PanelSize > 0 {
		return m.PanelSize
	}
	return panel.PanelSize
}

// Assemble builds a Report from a run's stored findings. Consensus
// counts come from panel.ConsensusSort over the findings regrouped
// by critic, never from counting raw findings, so a critic
// repeating itself cannot inflate a group. rb is the loaded
// rulebook (nil when none is loaded): it resolves cited checklist
// items and the per-lens totals, and stamps the source head when
// its registry hash is the one the run was judged against.
func Assemble(meta Meta, findings []ExportFinding, rb *rulebook.Rulebook) Report {
	rep := Report{Meta: meta, Surviving: len(findings), Verification: meta.Verification, VerificationDrops: meta.VerificationDrops}

	// Regroup by critic for ConsensusSort, whose bucket index is
	// the critic ID. Critic IDs are the panel slots, 1..N for
	// the run's own panel size.
	byCritic := map[int][]panel.Finding{}
	maxCritic := 0
	for _, f := range findings {
		id := criticIndex(f)
		byCritic[id] = append(byCritic[id], panel.Finding{
			Title: f.Title, Severity: f.Severity, Lens: f.Category,
			Evidence: f.Evidence, Location: locationOf(f),
			Confidence: f.Confidence, Category: f.Category,
			ChecklistID:  f.ChecklistID,
			EngineRuleID: f.EngineRuleID,
		})
		if id > maxCritic {
			maxCritic = id
		}
	}
	perCritic := make([][]panel.Finding, maxCritic)
	for id, list := range byCritic {
		perCritic[id-1] = list
	}
	for _, g := range panel.ConsensusSortSized(perCritic, meta.PanelSeats()) {
		rep.Groups = append(rep.Groups, groupFromPanel(g))
	}

	// Engine telemetry: the flat engine catches, in rule
	// id then location order, for the "Caught by Rule
	// Engine" section. Built from the findings themselves,
	// not the groups, so every catch is listed once with
	// its own location and quote.
	for _, f := range findings {
		if strings.TrimSpace(f.EngineRuleID) == "" {
			continue
		}
		rep.EngineFindings = append(rep.EngineFindings, EngineFinding{
			RuleID:   f.EngineRuleID,
			Title:    f.Title,
			Severity: f.Severity,
			File:     f.File,
			Line:     f.Line,
			Quote:    f.Evidence,
		})
	}
	sort.Slice(rep.EngineFindings, func(i, j int) bool {
		a, b := rep.EngineFindings[i], rep.EngineFindings[j]
		if a.RuleID != b.RuleID {
			return a.RuleID < b.RuleID
		}
		if a.File != b.File {
			return a.File < b.File
		}
		return a.Line < b.Line
	})

	// Drops, in display order, positive counts only. The
	// run-record accounting keys are NOT gate drops and
	// never render as dropped findings (gate fix round 4,
	// 2026-12-05): coverage_gap counts units never judged,
	// finding_store_failed counts panel findings the store
	// refused, and drop_record_failed counts drop counts
	// whose recording failed; none of them is a finding the
	// gates dropped. Their per-critic share keys
	// (finding_store_failed#<critic>,
	// drop_record_failed#<critic>) are excluded by prefix
	// for the same reason. Those losses surface under their
	// own labels on the run record and in the completeness
	// predicate, never inside "Dropped at the gates".
	if meta.Dropped != nil {
		rep.DropsRecorded = true
		seen := map[string]bool{}
		for _, reason := range dropReasonOrder {
			if n := meta.Dropped[reason]; n > 0 && !accountingDropKey(reason) {
				rep.Dropped = append(rep.Dropped, DropCount{Reason: reason, Count: n})
				rep.DroppedTotal += n
				seen[reason] = true
			}
		}
		var extra []string
		for reason, n := range meta.Dropped {
			if n > 0 && !seen[reason] && !accountingDropKey(reason) {
				extra = append(extra, reason)
			}
		}
		sort.Strings(extra)
		for _, reason := range extra {
			rep.Dropped = append(rep.Dropped, DropCount{Reason: reason, Count: meta.Dropped[reason]})
			rep.DroppedTotal += meta.Dropped[reason]
		}
	}

	// Cited checklist items: distinct critics per item ID, from
	// the flat findings (exact, unlike summing group counts,
	// which could count one critic twice across two titles).
	citedBy := map[string]map[int]bool{}
	for _, f := range findings {
		id := strings.TrimSpace(f.ChecklistID)
		if id == "" {
			continue
		}
		if citedBy[id] == nil {
			citedBy[id] = map[int]bool{}
		}
		citedBy[id][criticIndex(f)] = true
	}
	var citedIDs []string
	for id := range citedBy {
		citedIDs = append(citedIDs, id)
	}
	sort.Strings(citedIDs)
	for _, id := range citedIDs {
		item := CitedItem{ID: id, Critics: len(citedBy[id])}
		if rb != nil {
			if it, ok := rb.ItemByID(id); ok {
				item.Title = it.Title
				item.Lens = it.Lens
				item.Resolved = true
			}
		}
		rep.Checklist = append(rep.Checklist, item)
	}

	if rb != nil {
		for _, lens := range rb.Lenses() {
			rep.LensTotals = append(rep.LensTotals, LensTotal{Lens: lens, Items: len(rb.Items(lens))})
		}
		if meta.RulebookHash != "" && rb.Stamp().RegistryHash == meta.RulebookHash {
			rep.RulebookSource = rb.Stamp().SourceHead
		}
	}
	// Depth cap (TODO T-H.26 pattern 8): a quick run's
	// report carries the unverified line as its verdict,
	// so no renderer can print an approve or reject word
	// the tier never earned.
	if depth.Of(meta.Depth) == depth.Quick {
		rep.Verdict = "unverified: findings only at quick depth; this run issues no verdict"
	}

	// Completeness cap (Critic 1 fix, 2026-12-04): a panel
	// that did not complete carries the no-verdict line as
	// its verdict, so no renderer can print a ship word the
	// missing critics never earned. It outranks the depth
	// cap: a quick AND partial run is partial first.
	if meta.Completeness == CompletenessIncomplete {
		rep.Verdict = incompleteVerdictLine(meta.PanelGap)
	}

	// Stored verdict (data integrity lane item 6, Critic 3,
	// 2026-12-06): a run carrying its completion verdict
	// prints that verdict's basis sentence as its verdict
	// line, outranking both caps: the stored pair was minted
	// through VerdictFor at completion with the caps already
	// applied, so this restores exactly the line the run
	// completed under instead of re-deriving one that could
	// differ after a restart.
	if meta.StoredVerdict != "" && meta.StoredVerdictBasis != "" {
		rep.Verdict = meta.StoredVerdictBasis
	}

	return rep
}

// incompleteVerdictLine is the verdict line a report for an
// incomplete panel prints in place of any ship word. The
// gap sentence (from the run record's PanelGaps) rides
// inside it when the builder supplied one, so a reader sees
// exactly which critics are missing.
func incompleteVerdictLine(gap string) string {
	if gap = strings.TrimSpace(gap); gap != "" {
		return "no verdict: the panel did not complete (" + gap + "); the findings below are what the finished critics reported"
	}
	return "no verdict: the panel did not complete; the findings below are what the finished critics reported"
}

// criticIndex resolves a finding's critic slot: the numeric ID
// when set, else the number in the display name, else slot 1.
func criticIndex(f ExportFinding) int {
	if f.CriticID >= 1 {
		return f.CriticID
	}
	name := strings.TrimSpace(f.Critic)
	if i := strings.LastIndexByte(name, ' '); i >= 0 {
		if n, err := strconv.Atoi(name[i+1:]); err == nil && n >= 1 {
			return n
		}
	}
	return 1
}

// locationOf renders a finding's file and line the way panel
// findings carry a location, the inverse of the split the run
// paths apply when storing a panel finding.
func locationOf(f ExportFinding) string {
	if strings.TrimSpace(f.File) == "" {
		return ""
	}
	if f.Line > 0 {
		return fmt.Sprintf("%s:%d", f.File, f.Line)
	}
	return f.File
}

// SplitLocation parses a panel location back into file and line:
// a trailing colon plus digits is the line, anything else is all
// file. It is the one home for this parse; the run paths and the
// export paths both call it (Lane 8, Critic 8, record 68).
func SplitLocation(location string) (string, int) {
	location = strings.TrimSpace(location)
	if location == "" {
		return "", 0
	}
	idx := strings.LastIndex(location, ":")
	if idx <= 0 || idx == len(location)-1 {
		return location, 0
	}
	n, err := strconv.Atoi(location[idx+1:])
	if err != nil {
		return location, 0
	}
	return location[:idx], n
}

// SeverityRank orders severities for representative picks and
// sorting: critical above high above medium above low, anything
// else below all four.
func SeverityRank(s string) int {
	switch strings.ToLower(strings.TrimSpace(s)) {
	case "critical":
		return 4
	case "high":
		return 3
	case "medium":
		return 2
	case "low":
		return 1
	}
	return 0
}

func groupFromPanel(g panel.Group) Group {
	out := Group{Title: g.Title, Critics: g.Count, CriticIDs: g.CriticIDs, Instances: len(g.Findings), Band: g.Band}
	bestRank := -1
	for _, f := range g.Findings {
		if rank := SeverityRank(f.Severity); rank > bestRank {
			bestRank = rank
			out.Severity = panel.NormalizeSeverity(f.Severity)
		}
		if out.Category == "" {
			out.Category = f.Category
		}
		if out.ChecklistID == "" {
			out.ChecklistID = f.ChecklistID
		}
		if out.EngineRuleID == "" {
			out.EngineRuleID = f.EngineRuleID
		}
		if out.Evidence == "" {
			out.Evidence = f.Evidence
		}
		if out.File == "" && strings.TrimSpace(f.Location) != "" {
			out.File, out.Line = SplitLocation(f.Location)
		}
		if f.Confidence > out.Confidence {
			out.Confidence = f.Confidence
		}
	}
	return out
}

// consensusVerdict derives the verdict sentence from the groups,
// applying the gate's own consensus rules (see consensusFor in
// the workbench wiring): reject when any group is unanimous, or
// a majority group carries a critical finding; accept when no
// findings survived; mixed otherwise.
func consensusVerdict(groups []Group, seats int) string {
	if len(groups) == 0 {
		return "accept: no findings survived the gates"
	}
	for _, g := range groups {
		if g.Band == panel.BandUnanimous {
			return fmt.Sprintf("reject: a finding is unanimous across all %d critics", seats)
		}
	}
	for _, g := range groups {
		if g.Band == panel.BandMajority && SeverityRank(g.Severity) >= SeverityRank("critical") {
			return "reject: a majority of the panel raised a critical finding"
		}
	}
	return "mixed: findings survived, but none reached rejection strength"
}

func (r Report) verdict() string {
	if strings.TrimSpace(r.Verdict) != "" {
		return strings.TrimSpace(r.Verdict)
	}
	if r.Mode == storeModeSingle {
		_, sentence := SingleCriticStance(r)
		return sentence
	}
	return consensusVerdict(r.Groups, r.Meta.PanelSeats())
}

// storeModeSingle is the single-critic mode value, mirrored
// from store.RunModeSingle so this package keeps its freedom
// from the store (the same reason Meta mirrors run fields at
// all). Callers copy the run record's mode into Meta.Mode.
const storeModeSingle = "single"

// SingleCriticStance computes a single-critic run's outcome
// from its surviving groups alone (single-critic mode,
// release 1.8.0): no findings survived means the critic
// passes the work; a critical finding that survived the
// gates blocks it; anything else is fixes first. There is
// deliberately no consensus input: one critic cannot agree
// with itself, and the basis sentences say "single critic"
// so the stance can never be mistaken for the panel's
// verdict word on the strength of consensus. The depth caps
// apply exactly as they do to a panel verdict.
func SingleCriticStance(rep Report) (ShipVerdict, string) {
	tier := depth.Of(rep.Depth)
	if !tier.IssuesVerdict() {
		return VerdictUnverified, "findings only: a quick-depth run issues no stance"
	}
	var word ShipVerdict
	var sentence string
	switch {
	case len(rep.Groups) == 0:
		word, sentence = ShipClean, "single critic: no findings survived the gates"
	default:
		critical := false
		for _, g := range rep.Groups {
			if SeverityRank(g.Severity) >= SeverityRank("critical") {
				critical = true
			}
		}
		if critical {
			word, sentence = FixFirst, "single critic: the critic raised a critical finding that survived the gates"
		} else {
			word, sentence = ShipAfterFixes, "single critic: findings survived the gates, none of them critical"
		}
	}
	if word == ShipClean && !tier.CanApprove() {
		return ShipAfterFixes, "capped by run depth: a " + string(tier) + " run cannot approve; only a full-depth run can"
	}
	return word, sentence
}

// Panel completeness states carried on Meta.Completeness
// (Critic 1 fix, 2026-12-04). The values are the export
// package's own spelling of the run record's PanelComplete
// predicate answer; the shared Meta builders translate.
const (
	// CompletenessComplete: the panel completed; verdicts
	// may be computed from its findings.
	CompletenessComplete = "complete"
	// CompletenessIncomplete: the panel did not complete;
	// VerdictFor returns VerdictIncomplete and no renderer
	// may print a ship word for the run.
	CompletenessIncomplete = "incomplete"
)

// ShipVerdict is the three-way ship call the MCP critic_get_verdict
// tool reports (David's MCP front door, 2026-11-07). It is derived
// from the same merged groups and the same gate rules as
// consensusVerdict, so the word an agent acts on can never drift
// from the sentence the exported report prints.
type ShipVerdict string

const (
	// ShipClean: no findings survived the gates.
	ShipClean ShipVerdict = "SHIP"
	// ShipAfterFixes: findings survived but none reached rejection
	// strength (no unanimous group, no majority critical).
	ShipAfterFixes ShipVerdict = "SHIP AFTER FIXES"
	// FixFirst: a finding is unanimous across the whole panel, or
	// a majority of the panel raised a critical finding.
	FixFirst ShipVerdict = "FIX FIRST"
	// VerdictUnverified: the run's depth tier issues no
	// verdict at all (TODO T-H.26 pattern 8, quick tier).
	// The findings stand; the ship call does not.
	VerdictUnverified ShipVerdict = "UNVERIFIED"
	// VerdictIncomplete: the panel never completed, so no
	// verdict exists to report (Critic 1 fix, 2026-12-04).
	// Distinct from VerdictUnverified: the run's depth may
	// well issue verdicts, but THIS panel's missing critics
	// mean its findings were never judged by the full panel.
	VerdictIncomplete ShipVerdict = "NO VERDICT"
)

// VerdictFor maps an assembled report to its ShipVerdict and the
// gate's own consensus sentence, so a caller can show both the
// call and the reason it was made. A single-critic report never
// reaches the consensus rules: it returns the one critic's
// stance from SingleCriticStance, labeled as such in its basis.
func VerdictFor(rep Report) (ShipVerdict, string) {
	// Stored verdict (data integrity lane item 6, Critic 3,
	// 2026-12-06): a run that completed under the lane
	// carries the verdict its completion computed, and every
	// surface returns it verbatim. The stored pair was
	// itself minted through this function at completion,
	// completeness gate included, so preferring it can never
	// mint a verdict an incomplete panel could not have
	// earned; it only stops a later re-derivation (after a
	// restart, over a record whose completeness inputs
	// shifted) from disagreeing with the verdict the run
	// actually completed under.
	if rep.StoredVerdict != "" && rep.StoredVerdictBasis != "" {
		return ShipVerdict(rep.StoredVerdict), rep.StoredVerdictBasis
	}
	// Completeness gate (Critic 1 fix, 2026-12-04): an
	// incomplete panel has no verdict, whatever mode or
	// depth the run carried. This check runs before every
	// other branch so no surface that routes through
	// VerdictFor can mint a ship word from a partial panel.
	if rep.Completeness == CompletenessIncomplete {
		return VerdictIncomplete, incompleteVerdictLine(rep.PanelGap)
	}
	if rep.Mode == storeModeSingle {
		return SingleCriticStance(rep)
	}
	tier := depth.Of(rep.Depth)
	if !tier.IssuesVerdict() {
		return VerdictUnverified, "findings only: a quick-depth run issues no verdict"
	}
	sentence := rep.verdict()
	word, basis := verdictWord(rep, sentence)
	if word == ShipClean && !tier.CanApprove() {
		return ShipAfterFixes, "capped by run depth: a " + string(tier) + " run cannot approve; only a full-depth run can"
	}
	return word, basis
}

func verdictWord(rep Report, sentence string) (ShipVerdict, string) {
	switch {
	case len(rep.Groups) == 0:
		return ShipClean, sentence
	case strings.HasPrefix(sentence, "reject"):
		return FixFirst, sentence
	default:
		return ShipAfterFixes, sentence
	}
}

func (r Report) date() string {
	if strings.TrimSpace(r.Date) != "" {
		return strings.TrimSpace(r.Date)
	}
	return time.Now().UTC().Format("2006-01-02")
}

// FormatDuration formats a duration in whole seconds as a compact human string
// (for example "45s", "14m 22s", or "1h 26m 59s"). Returns "" for sec <= 0.
func FormatDuration(sec int) string {
	if sec <= 0 {
		return ""
	}
	h := sec / 3600
	m := (sec % 3600) / 60
	s := sec % 60
	switch {
	case h > 0:
		if s == 0 && m == 0 {
			return fmt.Sprintf("%dh", h)
		}
		if s == 0 {
			return fmt.Sprintf("%dh %dm", h, m)
		}
		return fmt.Sprintf("%dh %dm %ds", h, m, s)
	case m > 0:
		if s == 0 {
			return fmt.Sprintf("%dm", m)
		}
		return fmt.Sprintf("%dm %ds", m, s)
	default:
		return fmt.Sprintf("%ds", s)
	}
}

// Export renders an assembled report in the requested format.
//
// format is one of "json", "txt", "md", or "pdf". Any other
// value is refused with an error and no output.
func Export(report Report, format string) ([]byte, error) {
	switch strings.ToLower(strings.TrimSpace(format)) {
	case FormatJSON:
		return renderJSON(report)
	case FormatTXT:
		return []byte(renderText(report, false)), nil
	case FormatMD:
		return []byte(renderText(report, true)), nil
	case FormatPDF:
		return renderPDF(report), nil
	default:
		return nil, fmt.Errorf("export: unsupported format %q: want json, txt, md, or pdf", format)
	}
}

// section writes a level-1 section header in the active markup.
func section(b *strings.Builder, md bool, title string) {
	if md {
		b.WriteString("## " + title + "\n\n")
	} else {
		fmt.Fprintf(b, "%s\n%s\n\n", title, strings.Repeat("-", len(title)))
	}
}

// subsection writes a level-2 header (a category, a severity, a
// lens) in the active markup.
func subsection(b *strings.Builder, md bool, title string) {
	if md {
		b.WriteString("### " + title + "\n\n")
	} else {
		fmt.Fprintf(b, "%s\n%s\n\n", title, strings.Repeat("-", len(title)))
	}
}

// renderText renders the TXT and Markdown shapes from the one
// report model, so the two can never drift apart: header, live
// walk (completed walks only), consensus verdict, findings by
// category, defect ledger, unproven bucket, not tested,
// consensus checklist.
func renderText(rep Report, md bool) string {
	var b strings.Builder
	if md {
		b.WriteString("# " + ReportTitle + "\n\n")
	} else {
		b.WriteString(ReportTitle + "\n")
		b.WriteString(strings.Repeat("=", len(ReportTitle)) + "\n\n")
	}
	if strings.TrimSpace(rep.Title) != "" {
		fmt.Fprintf(&b, "Title: %s\n", strings.TrimSpace(rep.Title))
	}
	if strings.TrimSpace(rep.RunID) != "" {
		fmt.Fprintf(&b, "Run: %s\n", strings.TrimSpace(rep.RunID))
	}
	if strings.TrimSpace(rep.Owner) != "" {
		fmt.Fprintf(&b, "Owner: %s\n", strings.TrimSpace(rep.Owner))
	}
	fmt.Fprintf(&b, "Date: %s\n", rep.date())
	if dur := FormatDuration(rep.DurationSec); dur != "" {
		fmt.Fprintf(&b, "Duration: %s\n", dur)
	}
	fmt.Fprintf(&b, "Format version: %s\n", FormatVersion)
	if rep.RulebookHash != "" {
		if rep.RulebookSource != "" {
			fmt.Fprintf(&b, "Rulebook: registry hash %s (source %s)\n", rep.RulebookHash, rep.RulebookSource)
		} else {
			fmt.Fprintf(&b, "Rulebook: registry hash %s\n", rep.RulebookHash)
		}
	} else {
		b.WriteString("Rulebook: this run was not judged against the imported Critic rulebook (no rulebook stamp on the run).\n")
	}
	if rep.Profile != "" {
		fmt.Fprintf(&b, "Judging profile: %s\n", rep.Profile)
	}
	if rep.Mode == storeModeSingle {
		b.WriteString("Mode: single critic (critic 1 only; not a panel verdict)\n")
	}
	if rep.Model != "" {
		fmt.Fprintf(&b, "Panel model: %s (thinking %s)\n", rep.Model, rep.Thinking)
	}
	if rep.Fallback != "" {
		// The failover line (release 1.9.0): a run that
		// fell back says so beside the model line, with
		// the original route and the judge that took
		// over both named. A server-route stamp names
		// the fallback model; the account capacity
		// chain's stamp names the route it moved to.
		if rep.JudgeRoute == "mimo_paygo" || rep.JudgeRoute == "mimo_plan" {
			fmt.Fprintf(&b, "Judge failover: the %s judge route ran out of credits mid-run; the remaining calls were judged by the local fallback judge (%s)\n", rep.JudgeRoute, rep.Fallback)
		} else {
			fmt.Fprintf(&b, "Judge failover: the run's calls fell back to %s\n", rep.Fallback)
		}
	}
	if rep.Mode == storeModeSingle {
		fmt.Fprintf(&b, "Stance: %s\n", rep.verdict())
		fmt.Fprintf(&b, "Surviving findings: %d (%d finding groups)\n", rep.Surviving, len(rep.Groups))
	} else {
		fmt.Fprintf(&b, "Verdict: %s\n", rep.verdict())
		fmt.Fprintf(&b, "Surviving findings: %d (%d consensus groups)\n", rep.Surviving, len(rep.Groups))
	}
	if rep.DropsRecorded {
		fmt.Fprintf(&b, "Dropped at the gates: %d\n", rep.DroppedTotal)
	} else {
		b.WriteString("Dropped at the gates: not recorded for this run\n")
	}
	b.WriteString("\n")

	renderLiveWalk(&b, rep, md)
	renderVerification(&b, rep, md)
	renderDiagram(&b, rep, md)
	renderConsensusVerdict(&b, rep, md)
	renderEngineFindings(&b, rep, md)
	renderCategories(&b, rep, md)
	renderLedger(&b, rep, md)
	renderUnproven(&b, rep, md)
	renderNotTested(&b, rep, md)
	renderChecklist(&b, rep, md)
	return b.String()
}

// renderEngineFindings writes the engine telemetry section
// (TODO T-I.12): the deterministic catches the rule engine
// promoted onto the run before the panel, at zero LLM
// tokens, one line per catch with its rule id, severity,
// location, and matched quote. It renders only when the
// run has engine findings; a run without any exports
// byte-identically to before. The PDF carries the section
// as text through plainLines, like every other section.
func renderEngineFindings(b *strings.Builder, rep Report, md bool) {
	if len(rep.EngineFindings) == 0 {
		return
	}
	section(b, md, "Caught by Rule Engine (0 LLM tokens)")
	fmt.Fprintf(b, "The deterministic rule engine caught %d defect(s) on this run before the panel, at zero LLM tokens. The panel was told not to re-report them.\n\n", len(rep.EngineFindings))
	for _, ef := range rep.EngineFindings {
		loc := strings.TrimSpace(ef.File)
		if ef.Line > 0 {
			if loc != "" {
				loc = fmt.Sprintf("%s:%d", loc, ef.Line)
			} else {
				loc = fmt.Sprintf("line %d", ef.Line)
			}
		}
		if loc == "" {
			loc = "location not recorded"
		}
		fmt.Fprintf(b, "- [%s] %s (%s) at %s\n", ef.RuleID, ef.Title, ef.Severity, loc)
		if strings.TrimSpace(ef.Quote) != "" {
			fmt.Fprintf(b, "  Quote: \"%s\"\n", strings.TrimSpace(ef.Quote))
		}
	}
	b.WriteString("\n")
}

// renderLiveWalk writes the Live walk section: where the walker
// actually landed, the page title it read, and one link per
// captured viewport. It renders only for a completed walk with
// shots; anything else leaves the report byte-identical to the
// report the run had before walks existed. The links are the
// run's own screenshot endpoints and answer only for the
// signed-in owner, which the section states in one line. The PDF
// carries this section as text through plainLines, link strings
// included; the hand-rolled PDF writer has no image support, so
// no screenshot bytes are embedded.
func renderDiagram(b *strings.Builder, rep Report, md bool) {
	body := strings.TrimSpace(rep.Diagram)
	if body == "" {
		return
	}
	body = strings.TrimSpace(strings.TrimPrefix(body, "===== RELATIONSHIP DIAGRAM ====="))
	if md {
		b.WriteString("## Relationship Diagram\n\n")
		b.WriteString(body + "\n\n")
		return
	}
	b.WriteString("RELATIONSHIP DIAGRAM\n")
	b.WriteString(body + "\n\n")
}

func renderLiveWalk(b *strings.Builder, rep Report, md bool) {
	walk := rep.Walk
	if walk == nil || walk.Status != "done" || len(walk.Shots) == 0 {
		return
	}
	section(b, md, "Live walk")
	if strings.TrimSpace(walk.FinalURL) != "" {
		fmt.Fprintf(b, "Final URL: %s\n", strings.TrimSpace(walk.FinalURL))
	}
	if strings.TrimSpace(walk.PageTitle) != "" {
		fmt.Fprintf(b, "Page title: %s\n", strings.TrimSpace(walk.PageTitle))
	}
	for _, shot := range walk.Shots {
		label := fmt.Sprintf("%s (%dx%d)", viewportLabel(shot.Name), shot.Width, shot.Height)
		url := ScreenshotURL(strings.TrimSpace(rep.RunID), shot.Name)
		if md {
			fmt.Fprintf(b, "- [%s](%s)\n", label, url)
		} else {
			fmt.Fprintf(b, "%s: %s\n", label, url)
		}
	}
	b.WriteString("\nThese screenshot links answer only for the signed-in owner of this run.\n\n")
}

// viewportLabel names a walk viewport for readers: the walker
// vocabulary (desktop, tablet, phone) in display form.
func viewportLabel(name string) string {
	switch strings.ToLower(strings.TrimSpace(name)) {
	case "desktop":
		return "Desktop"
	case "tablet":
		return "Tablet"
	case "phone":
		return "Phone"
	}
	name = strings.TrimSpace(name)
	if name == "" {
		return "Viewport"
	}
	return strings.ToUpper(name[:1]) + name[1:]
}

func renderConsensusVerdict(b *strings.Builder, rep Report, md bool) {
	if rep.Mode == storeModeSingle {
		section(b, md, "Single critic stance")
		fmt.Fprintf(b, "%s\n\n", rep.verdict())
		b.WriteString("Judged by one critic (critic 1) alone. This is not a panel verdict: no consensus was taken, and the stance above comes from that critic's surviving findings alone.\n\n")
		return
	}
	section(b, md, "Consensus verdict")
	fmt.Fprintf(b, "%s\n\n", rep.verdict())
	var unanimous, majority, lone int
	for _, g := range rep.Groups {
		switch g.Band {
		case panel.BandUnanimous:
			unanimous++
		case panel.BandMajority:
			majority++
		default:
			lone++
		}
	}
	seats := rep.Meta.PanelSeats()
	fmt.Fprintf(b, "Unanimous groups (%d critics): %d\n", seats, unanimous)
	fmt.Fprintf(b, "Majority groups (%d to %d critics): %d\n", seats/2+1, seats-1, majority)
	fmt.Fprintf(b, "Single-critic groups (1 to %d critics): %d\n\n", seats/2, lone)
}

// sortGroups orders groups for a section: consensus count first,
// then severity, then title, so the strongest material leads.
func sortGroups(groups []Group) []Group {
	out := make([]Group, len(groups))
	copy(out, groups)
	sort.SliceStable(out, func(i, j int) bool {
		if out[i].Critics != out[j].Critics {
			return out[i].Critics > out[j].Critics
		}
		if ri, rj := SeverityRank(out[i].Severity), SeverityRank(out[j].Severity); ri != rj {
			return ri > rj
		}
		return out[i].Title < out[j].Title
	})
	return out
}

func renderCategories(b *strings.Builder, rep Report, md bool) {
	section(b, md, "Findings by category")
	byCategory := map[string][]Group{}
	var uncategorized []Group
	for _, g := range rep.Groups {
		if strings.TrimSpace(g.Category) == "" {
			uncategorized = append(uncategorized, g)
		} else {
			byCategory[g.Category] = append(byCategory[g.Category], g)
		}
	}
	for _, category := range panel.AllLenses {
		subsection(b, md, category)
		groups := sortGroups(byCategory[category])
		if len(groups) == 0 {
			b.WriteString("No findings.\n\n")
			continue
		}
		for _, g := range groups {
			writeGroup(b, g, md, rep.Meta.PanelSeats())
		}
	}
	if len(uncategorized) > 0 {
		subsection(b, md, "uncategorized")
		b.WriteString("These findings were stored before findings carried categories. They are shown here rather than assigned a category they never had.\n\n")
		for _, g := range sortGroups(uncategorized) {
			writeGroup(b, g, md, rep.Meta.PanelSeats())
		}
	}
}

// writeGroup writes one consensus group inside a category section.
// seats is the panel size the run ran with, for the
// "Critics: N of M" line.
func writeGroup(b *strings.Builder, g Group, md bool, seats int) {
	title := strings.TrimSpace(g.Title)
	if title == "" {
		title = "Untitled finding"
	}
	if md {
		fmt.Fprintf(b, "#### %s\n\n", title)
	} else {
		fmt.Fprintf(b, "%s\n", title)
	}
	var parts []string
	parts = append(parts, fmt.Sprintf("Critics: %d of %d", g.Critics, seats))
	if g.Band != "" {
		parts = append(parts, "Band: "+string(g.Band))
	}
	if strings.TrimSpace(g.Severity) != "" {
		parts = append(parts, "Severity: "+strings.TrimSpace(g.Severity))
	}
	if g.Confidence > 0 {
		parts = append(parts, fmt.Sprintf("Confidence: %d", g.Confidence))
	}
	meta := strings.Join(parts, " | ")
	if md {
		fmt.Fprintf(b, "- %s\n", meta)
	} else {
		fmt.Fprintf(b, "  %s\n", meta)
	}
	if strings.TrimSpace(g.Evidence) != "" {
		fmt.Fprintf(b, "Evidence: %s\n", strings.TrimSpace(g.Evidence))
	}
	if strings.TrimSpace(g.File) != "" {
		if g.Line > 0 {
			fmt.Fprintf(b, "Source: %s:%d\n", g.File, g.Line)
		} else {
			fmt.Fprintf(b, "Source: %s\n", g.File)
		}
	}
	if strings.TrimSpace(g.ChecklistID) != "" {
		fmt.Fprintf(b, "Checklist: %s\n", strings.TrimSpace(g.ChecklistID))
	}
	b.WriteString("\n")
}

func renderLedger(b *strings.Builder, rep Report, md bool) {
	section(b, md, "Defect ledger")
	if len(rep.Groups) == 0 {
		b.WriteString("No defects survived the gates.\n\n")
		return
	}
	bySeverity := map[string][]Group{}
	var order []string
	for _, g := range rep.Groups {
		key := strings.ToLower(strings.TrimSpace(g.Severity))
		if key == "" {
			key = "unspecified"
		}
		if _, ok := bySeverity[key]; !ok {
			order = append(order, key)
		}
		bySeverity[key] = append(bySeverity[key], g)
	}
	sort.SliceStable(order, func(i, j int) bool {
		if ri, rj := SeverityRank(order[i]), SeverityRank(order[j]); ri != rj {
			return ri > rj
		}
		return order[i] < order[j]
	})
	for _, key := range order {
		subsection(b, md, key)
		for _, g := range sortGroups(bySeverity[key]) {
			writeLedgerEntry(b, g, md)
		}
	}
}

// writeLedgerEntry writes one defect as a single ledger line: the
// title, its category, its consensus strength, and its checklist
// citation when it carries one.
func writeLedgerEntry(b *strings.Builder, g Group, md bool) {
	title := strings.TrimSpace(g.Title)
	if title == "" {
		title = "Untitled finding"
	}
	var parts []string
	if strings.TrimSpace(g.Category) != "" {
		parts = append(parts, "category: "+strings.TrimSpace(g.Category))
	} else {
		parts = append(parts, "category: uncategorized")
	}
	parts = append(parts, fmt.Sprintf("critics: %d", g.Critics))
	if strings.TrimSpace(g.ChecklistID) != "" {
		parts = append(parts, "checklist: "+strings.TrimSpace(g.ChecklistID))
	}
	if md {
		fmt.Fprintf(b, "- %s (%s)\n", title, strings.Join(parts, "; "))
	} else {
		// Ledger entries are long single lines; in the plain
		// text and PDF renderings they wrap, so a blank line
		// between entries is the only visible separation.
		fmt.Fprintf(b, "%s (%s)\n\n", title, strings.Join(parts, "; "))
	}
}

func renderUnproven(b *strings.Builder, rep Report, md bool) {
	section(b, md, "Unproven bucket")
	b.WriteString("Findings the category and evidence gates dropped before storage, counted by reason.\n\n")
	switch {
	case !rep.DropsRecorded:
		b.WriteString("Gate drops were not recorded for this run.\n\n")
	case rep.DroppedTotal == 0:
		b.WriteString("No findings were dropped at the gates.\n\n")
	default:
		for _, d := range rep.Dropped {
			fmt.Fprintf(b, "%s: %d\n", d.Reason, d.Count)
		}
		b.WriteString("\n")
	}
	if len(rep.DropDetails) > 0 {
		b.WriteString("Dropped findings, kept so a near-miss stays inspectable:\n\n")
		for _, d := range rep.DropDetails {
			loc := d.File
			if d.Line > 0 {
				loc = fmt.Sprintf("%s:%d", d.File, d.Line)
			}
			fmt.Fprintf(b, "- [%s] %s (%s, critic %d)\n", d.Reason, d.Title, loc, d.Critic)
			if d.Quote != "" {
				fmt.Fprintf(b, "  Quote: %s\n", d.Quote)
			}
		}
		b.WriteString("\n")
	}
}

func renderNotTested(b *strings.Builder, rep Report, md bool) {
	section(b, md, "Not tested")
	if rep.RulebookHash == "" {
		b.WriteString("This run was not judged against the imported Critic rulebook, so no category was tested against the bundle.\n\n")
		for _, category := range panel.AllLenses {
			fmt.Fprintf(b, "%s: not tested\n", category)
		}
		b.WriteString("\n")
		return
	}
	fmt.Fprintf(b, "All eight categories were evaluated against rulebook registry hash %s.\n\n", rep.RulebookHash)
}

func renderChecklist(b *strings.Builder, rep Report, md bool) {
	section(b, md, "Consensus checklist")
	if len(rep.Checklist) == 0 {
		b.WriteString("No checklist items were cited by surviving findings.\n\n")
	} else {
		b.WriteString("Checklist items cited by surviving findings:\n\n")
		for _, item := range rep.Checklist {
			switch {
			case item.Resolved:
				fmt.Fprintf(b, "%s: %s (%s), cited by %d critics\n", item.ID, item.Title, item.Lens, item.Critics)
			case item.Title != "":
				fmt.Fprintf(b, "%s: %s, cited by %d critics\n", item.ID, item.Title, item.Critics)
			default:
				fmt.Fprintf(b, "%s: cited by %d critics (item not resolved against the loaded rulebook)\n", item.ID, item.Critics)
			}
		}
		b.WriteString("\n")
	}
	if len(rep.LensTotals) > 0 {
		var parts []string
		total := 0
		for _, lt := range rep.LensTotals {
			parts = append(parts, fmt.Sprintf("%s %d items", lt.Lens, lt.Items))
			total += lt.Items
		}
		fmt.Fprintf(b, "Rulebook checklist size: %s; %d total.\n\n", strings.Join(parts, ", "), total)
	}
}

// plainLines flattens the text report into wrapped lines for the
// PDF renderer. Wrapping is by rune count, which is close enough
// for the built in Helvetica font metrics used here.
func plainLines(rep Report) []string {
	text := renderText(rep, false)
	var lines []string
	for _, raw := range strings.Split(text, "\n") {
		lines = append(lines, wrapLine(raw, 95)...)
	}
	return lines
}

func wrapLine(s string, width int) []string {
	if len([]rune(s)) <= width {
		return []string{s}
	}
	var out []string
	words := strings.Fields(s)
	if len(words) == 0 {
		return []string{""}
	}
	cur := words[0]
	for _, w := range words[1:] {
		if len([]rune(cur))+1+len([]rune(w)) > width {
			out = append(out, cur)
			cur = w
		} else {
			cur += " " + w
		}
	}
	return append(out, cur)
}

// renderPDF builds a minimal valid PDF by hand with the standard
// library only. Lines are paginated, each page gets its own
// content stream, and the cross reference table holds byte
// accurate offsets.
func renderPDF(rep Report) []byte {
	const linesPerPage = 45
	lines := plainLines(rep)
	var pages [][]string
	for i := 0; i < len(lines); i += linesPerPage {
		end := i + linesPerPage
		if end > len(lines) {
			end = len(lines)
		}
		pages = append(pages, lines[i:end])
	}
	if len(pages) == 0 {
		pages = [][]string{{""}}
	}

	// Object layout: 1 catalog, 2 pages, then per page a page
	// object and a content object, then one font object last.
	fontObj := 3 + 2*len(pages)
	var kids []string
	for i := range pages {
		kids = append(kids, fmt.Sprintf("%d 0 R", 3+2*i))
	}

	var buf bytes.Buffer
	offsets := []int{0} // object 0 is the free entry
	writeObj := func(num int, body string) {
		offsets = append(offsets, buf.Len())
		_ = num
		fmt.Fprintf(&buf, "%d 0 obj\n%s\nendobj\n", len(offsets)-1, body)
	}

	buf.WriteString("%PDF-1.4\n")
	writeObj(1, "<< /Type /Catalog /Pages 2 0 R >>")
	writeObj(2, fmt.Sprintf("<< /Type /Pages /Kids [%s] /Count %d >>", strings.Join(kids, " "), len(pages)))
	for i, pageLines := range pages {
		contentObj := 4 + 2*i
		writeObj(3+2*i, fmt.Sprintf("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents %d 0 R /Resources << /Font << /F1 %d 0 R >> >> >>", contentObj, fontObj))
		stream := contentStream(pageLines)
		writeObj(contentObj, fmt.Sprintf("<< /Length %d >>\nstream\n%s\nendstream", len(stream), stream))
	}
	writeObj(fontObj, "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>")

	xrefStart := buf.Len()
	fmt.Fprintf(&buf, "xref\n0 %d\n", len(offsets))
	buf.WriteString("0000000000 65535 f \n")
	// Offsets were recorded in object order, starting at object 1.
	for _, off := range offsets[1:] {
		fmt.Fprintf(&buf, "%010d 00000 n \n", off)
	}
	fmt.Fprintf(&buf, "trailer\n<< /Size %d /Root 1 0 R >>\nstartxref\n%d\n%%%%EOF\n", len(offsets), xrefStart)
	return buf.Bytes()
}

// contentStream draws one page of text lines, top down.
func contentStream(lines []string) string {
	var b strings.Builder
	b.WriteString("BT /F1 10 Tf 14 TL 50 742 Td\n")
	for i, line := range lines {
		if i > 0 {
			b.WriteString("T* ")
		}
		fmt.Fprintf(&b, "(%s) Tj\n", escapePDFString(line))
	}
	b.WriteString("ET")
	return b.String()
}

// escapePDFString makes a string safe inside a PDF literal string.
// Non ASCII bytes are replaced with a question mark; the report
// text is plain ASCII by construction in this module.
func escapePDFString(s string) string {
	var b strings.Builder
	for _, r := range s {
		switch {
		case r == '(' || r == ')' || r == '\\':
			b.WriteByte('\\')
			b.WriteRune(r)
		case r >= 32 && r < 127:
			b.WriteRune(r)
		default:
			b.WriteByte('?')
		}
	}
	return b.String()
}
