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
	// Depth is the run's depth tier (TODO T-H.26 pattern 8):
	// "quick", "standard", or "full". Empty reads as full.
	// It caps what the report may conclude: see VerdictFor.
	Depth string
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
	// Fallback): what actually judged when a fallback
	// fired mid-run. For the server-route quota failover
	// (release 1.9.0) it names the fallback model (by
	// default gpt-oss-20b); for the account capacity chain
	// it names the route ("local"). Empty means no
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
	// the critic ID. Critic IDs are the panel slots 1..5.
	byCritic := map[int][]panel.Finding{}
	maxCritic := 0
	for _, f := range findings {
		id := criticIndex(f)
		byCritic[id] = append(byCritic[id], panel.Finding{
			Title: f.Title, Severity: f.Severity, Lens: f.Category,
			Evidence: f.Evidence, Location: locationOf(f),
			Confidence: f.Confidence, Category: f.Category,
			ChecklistID: f.ChecklistID,
		})
		if id > maxCritic {
			maxCritic = id
		}
	}
	perCritic := make([][]panel.Finding, maxCritic)
	for id, list := range byCritic {
		perCritic[id-1] = list
	}
	for _, g := range panel.ConsensusSort(perCritic) {
		rep.Groups = append(rep.Groups, groupFromPanel(g))
	}

	// Drops, in display order, positive counts only.
	if meta.Dropped != nil {
		rep.DropsRecorded = true
		seen := map[string]bool{}
		for _, reason := range dropReasonOrder {
			if n := meta.Dropped[reason]; n > 0 {
				rep.Dropped = append(rep.Dropped, DropCount{Reason: reason, Count: n})
				rep.DroppedTotal += n
				seen[reason] = true
			}
		}
		var extra []string
		for reason, n := range meta.Dropped {
			if n > 0 && !seen[reason] {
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

	return rep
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

// splitLocation parses a panel location back into file and line,
// mirroring the run paths' split: a trailing colon plus digits is
// the line, anything else is all file.
func splitLocation(location string) (string, int) {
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

// severityRank orders severities for representative picks and
// sorting: critical above high above medium above low, anything
// else below all four.
func severityRank(s string) int {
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
		if rank := severityRank(f.Severity); rank > bestRank {
			bestRank = rank
			out.Severity = panel.NormalizeSeverity(f.Severity)
		}
		if out.Category == "" {
			out.Category = f.Category
		}
		if out.ChecklistID == "" {
			out.ChecklistID = f.ChecklistID
		}
		if out.Evidence == "" {
			out.Evidence = f.Evidence
		}
		if out.File == "" && strings.TrimSpace(f.Location) != "" {
			out.File, out.Line = splitLocation(f.Location)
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
func consensusVerdict(groups []Group) string {
	if len(groups) == 0 {
		return "accept: no findings survived the gates"
	}
	for _, g := range groups {
		if g.Band == panel.BandUnanimous {
			return "reject: a finding is unanimous across all five critics"
		}
	}
	for _, g := range groups {
		if g.Band == panel.BandMajority && severityRank(g.Severity) >= severityRank("critical") {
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
	return consensusVerdict(r.Groups)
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
			if severityRank(g.Severity) >= severityRank("critical") {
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
	// FixFirst: a finding is unanimous across all five critics, or
	// a majority of the panel raised a critical finding.
	FixFirst ShipVerdict = "FIX FIRST"
	// VerdictUnverified: the run's depth tier issues no
	// verdict at all (TODO T-H.26 pattern 8, quick tier).
	// The findings stand; the ship call does not.
	VerdictUnverified ShipVerdict = "UNVERIFIED"
)

// VerdictFor maps an assembled report to its ShipVerdict and the
// gate's own consensus sentence, so a caller can show both the
// call and the reason it was made. A single-critic report never
// reaches the consensus rules: it returns the one critic's
// stance from SingleCriticStance, labeled as such in its basis.
func VerdictFor(rep Report) (ShipVerdict, string) {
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
	renderConsensusVerdict(&b, rep, md)
	renderCategories(&b, rep, md)
	renderLedger(&b, rep, md)
	renderUnproven(&b, rep, md)
	renderNotTested(&b, rep, md)
	renderChecklist(&b, rep, md)
	return b.String()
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
	fmt.Fprintf(b, "Unanimous groups (5 critics): %d\n", unanimous)
	fmt.Fprintf(b, "Majority groups (3 to 4 critics): %d\n", majority)
	fmt.Fprintf(b, "Single-critic groups (1 to 2 critics): %d\n\n", lone)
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
		if ri, rj := severityRank(out[i].Severity), severityRank(out[j].Severity); ri != rj {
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
			writeGroup(b, g, md)
		}
	}
	if len(uncategorized) > 0 {
		subsection(b, md, "uncategorized")
		b.WriteString("These findings were stored before findings carried categories. They are shown here rather than assigned a category they never had.\n\n")
		for _, g := range sortGroups(uncategorized) {
			writeGroup(b, g, md)
		}
	}
}

// writeGroup writes one consensus group inside a category section.
func writeGroup(b *strings.Builder, g Group, md bool) {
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
	parts = append(parts, fmt.Sprintf("Critics: %d of %d", g.Critics, panel.PanelSize))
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
		if ri, rj := severityRank(order[i]), severityRank(order[j]); ri != rj {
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
