package ruleengine

import (
	"context"
	"crypto/sha256"
	"encoding/hex"
	"encoding/json"
	"fmt"
	"path"
	"regexp"
	"strings"
	"time"
)

// This file is the Always-On Self-Learning Loop (spec
// section 6, TODO T-I.10). When a run completes, its
// surviving critic findings are compared against what the
// engine already caught; an uncovered finding is distilled
// into a declarative candidate rule by deterministic shape
// matching over the finding's own evidence, the candidate
// is auto-verified by running it through the real WASM
// engine against that run's saved snapshot, and a candidate
// that reproduces its source finding without flooding the
// snapshot is promoted into the rule store as an active
// learned rule. Distillation never invents: the finding's
// evidence quote must appear verbatim in the saved snapshot
// file before any matcher runs, and every abstention or
// rejection names its reason through diag
// (engine_learn_rejected), per spec 6.3.

// LearnFinding is one finding handed to the learning loop.
// EngineRuleID is set on findings the engine itself
// produced; those are the coverage source and are never
// candidates. Evidence is the finding's evidence quote with
// any host-side location prefix already stripped.
type LearnFinding struct {
	ID           string
	Title        string
	Severity     string
	Lens         string
	ChecklistID  string
	File         string
	Line         int
	Evidence     string
	Scenario     string
	EngineRuleID string
}

// LearnOutcome reports what the loop did with one candidate
// finding. Status is one of covered, promoted, duplicate,
// rejected (distillation abstained or a verify gate failed;
// Reason always says which).
type LearnOutcome struct {
	FindingID string
	RuleID    string
	Primitive string
	Status    string
	Reason    string
	Matches   int
}

// LearnFromRun runs the loop over one completed run's
// findings against that run's saved snapshot. It is
// best-effort by contract: it returns outcomes, never an
// error that could fail the run, and every refusal is
// logged through diag with its reason.
func (b *Bridge) LearnFromRun(ctx context.Context, owner, runID string, snap Snapshot, findings []LearnFinding) []LearnOutcome {
	var outcomes []LearnOutcome
	for _, f := range findings {
		if f.EngineRuleID != "" {
			continue // engine findings are coverage, not candidates
		}
		if coveredByEngine(f, findings) {
			outcomes = append(outcomes, LearnOutcome{FindingID: f.ID, Status: "covered"})
			continue
		}
		outcomes = append(outcomes, b.learnOne(ctx, owner, runID, snap, f))
	}
	return outcomes
}

// learnOne distills, dedupes, verifies, and promotes one
// candidate finding.
func (b *Bridge) learnOne(ctx context.Context, owner, runID string, snap Snapshot, f LearnFinding) LearnOutcome {
	out := LearnOutcome{FindingID: f.ID}
	if b.settings.MaxTotalMatches < 1 {
		out.Status = "rejected"
		out.Reason = "auto-verify noise cap is not configured (CRITIC_ENGINE_MAX_TOTAL_MATCHES)"
		b.log.Refuse("ruleengine", "engine_learn_rejected",
			"learning candidate rejected", "run_id", runID, "finding_id", f.ID, "reason", out.Reason)
		return out
	}
	cand, reason := distill(f, snap, b.settings.MaxMatchesPerRule)
	if cand == nil {
		out.Status = "rejected"
		out.Reason = reason
		b.log.Refuse("ruleengine", "engine_learn_rejected",
			"learning candidate rejected at distillation", "run_id", runID, "finding_id", f.ID, "reason", reason)
		return out
	}
	out.RuleID = cand.rule.ID
	out.Primitive = cand.rule.Primitive
	b.log.Info("ruleengine", "engine_learn_distilled",
		"learning candidate distilled from a surviving finding",
		"run_id", runID, "finding_id", f.ID, "rule_id", cand.rule.ID, "primitive", cand.rule.Primitive)

	if dup := b.store.FindBySignature(cand.signature); dup != "" {
		out.Status = "duplicate"
		out.Reason = "an identical rule shape is already stored as " + dup
		b.log.Info("ruleengine", "engine_learn_duplicate",
			"learning candidate duplicates a stored rule and was not re-promoted",
			"run_id", runID, "finding_id", f.ID, "rule_id", cand.rule.ID, "existing_rule_id", dup)
		return out
	}

	res, err := b.evalCandidate(ctx, snap, cand.rule)
	if err != nil {
		out.Status = "rejected"
		out.Reason = "auto-verify eval failed: " + err.Error()
		b.log.Refuse("ruleengine", "engine_learn_rejected",
			"learning candidate rejected: auto-verify could not run", "run_id", runID, "finding_id", f.ID, "rule_id", cand.rule.ID, "reason", out.Reason)
		return out
	}
	if res.Error != "" {
		out.Status = "rejected"
		out.Reason = "auto-verify engine error: " + res.Error
		b.log.Refuse("ruleengine", "engine_learn_rejected",
			"learning candidate rejected: engine error at auto-verify", "run_id", runID, "finding_id", f.ID, "rule_id", cand.rule.ID, "reason", out.Reason)
		return out
	}
	for _, ref := range res.Refusals {
		if ref.RuleID == cand.rule.ID {
			out.Status = "rejected"
			out.Reason = "auto-verify refused the candidate: " + ref.Reason
			b.log.Refuse("ruleengine", "engine_learn_rejected",
				"learning candidate rejected: engine refused it at auto-verify", "run_id", runID, "finding_id", f.ID, "rule_id", cand.rule.ID, "reason", out.Reason)
			return out
		}
	}
	matched := ""
	for _, ef := range res.Findings {
		if ef.RuleID == cand.rule.ID && ef.Path == f.File && quotesMatch(ef.Quote, cand.quote) {
			matched = ef.Quote
			break
		}
	}
	if matched == "" {
		out.Status = "rejected"
		out.Reason = "auto-verify recall failed: the candidate did not reproduce the source finding on its own snapshot"
		b.log.Refuse("ruleengine", "engine_learn_rejected",
			"learning candidate rejected: recall gate", "run_id", runID, "finding_id", f.ID, "rule_id", cand.rule.ID, "reason", out.Reason)
		return out
	}
	out.Matches = len(res.Findings)
	if len(res.Findings) > b.settings.MaxTotalMatches {
		out.Status = "rejected"
		out.Reason = fmt.Sprintf("auto-verify noise cap: the candidate produced %d matches on the source snapshot, over the cap of %d", len(res.Findings), b.settings.MaxTotalMatches)
		b.log.Refuse("ruleengine", "engine_learn_rejected",
			"learning candidate rejected: noise cap", "run_id", runID, "finding_id", f.ID, "rule_id", cand.rule.ID, "reason", out.Reason)
		return out
	}
	b.log.Verdict("ruleengine", "engine_learn_verified",
		"learning candidate passed the auto-verify gate",
		"run_id", runID, "finding_id", f.ID, "rule_id", cand.rule.ID,
		"verified_run_id", runID, "matched_quote", matched, "total_matches", len(res.Findings))

	ruleJSON, err := learnedRuleJSON(cand.rule, runID, matched, len(res.Findings))
	if err != nil {
		out.Status = "rejected"
		out.Reason = "promote failed: rule does not serialize: " + err.Error()
		b.log.Refuse("ruleengine", "engine_learn_rejected",
			"learning candidate rejected at promotion", "run_id", runID, "finding_id", f.ID, "rule_id", cand.rule.ID, "reason", out.Reason)
		return out
	}
	now := time.Now().UTC()
	rec := Record{
		ID:            cand.rule.ID,
		OwnerID:       owner,
		SchemaVersion: SchemaVersion,
		RuleJSON:      ruleJSON,
		Origin:        "learned",
		Status:        "active",
		VerifiedRunID: runID,
		CreatedAt:     now,
		UpdatedAt:     now,
		FormatVersion: 1,
	}
	if !b.store.Promote(rec) {
		out.Status = "duplicate"
		out.Reason = "a rule with this id was stored concurrently"
		return out
	}
	out.Status = "promoted"
	b.log.Verdict("ruleengine", "engine_rule_promoted",
		"learned rule promoted to active",
		"run_id", runID, "finding_id", f.ID, "rule_id", cand.rule.ID, "primitive", cand.rule.Primitive)
	return out
}

// evalCandidate runs one candidate rule against the
// snapshot through the real engine, with the candidate's
// own caps raised to the noise cap plus one (design: an
// over-matching candidate must be visible as cap+1 findings
// instead of being silently truncated at the cap by the
// engine itself).
func (b *Bridge) evalCandidate(ctx context.Context, snap Snapshot, rule Rule) (EvalResult, error) {
	probe := rule
	raised := b.settings.MaxTotalMatches + 1
	probe.Limits = RuleLimits{MaxMatchesPerFile: &raised, MaxTotalMatches: &raised}
	req := EvalRequest{
		SchemaVersion: SchemaVersion,
		Snapshot:      snap,
		Rules:         []Rule{probe},
		Config: &EngineConfig{
			RegexSizeLimitBytes: b.settings.RegexSizeLimitKB * 1024,
			MaxMatchesPerRule:   raised,
			MaxMatchesPerFile:   raised,
		},
	}
	reqJSON, err := json.Marshal(req)
	if err != nil {
		return EvalResult{}, fmt.Errorf("ruleengine: marshal verify request: %w", err)
	}
	out, err := b.engine.Eval(ctx, reqJSON)
	if err != nil {
		return EvalResult{}, err
	}
	var result EvalResult
	if err := json.Unmarshal(out, &result); err != nil {
		return EvalResult{}, fmt.Errorf("ruleengine: parse verify result: %w", err)
	}
	return result, nil
}

// coveredByEngine reports whether an engine finding on the
// same run already covers this candidate: same file, and
// either the same line or a quote containment either way.
func coveredByEngine(f LearnFinding, all []LearnFinding) bool {
	quote := strings.TrimSpace(f.Evidence)
	for _, ef := range all {
		if ef.EngineRuleID == "" || ef.File != f.File {
			continue
		}
		if f.Line > 0 && ef.Line == f.Line {
			return true
		}
		eq := strings.TrimSpace(ef.Evidence)
		if quote != "" && eq != "" && (strings.Contains(eq, quote) || strings.Contains(quote, eq)) {
			return true
		}
	}
	return false
}

// quotesMatch compares an engine finding quote (the trimmed
// line the engine matched) with the candidate's source
// quote: equal after trimming, or one contains the other.
func quotesMatch(engineQuote, sourceQuote string) bool {
	a := strings.TrimSpace(engineQuote)
	b := strings.TrimSpace(sourceQuote)
	if a == "" || b == "" {
		return false
	}
	return a == b || strings.Contains(a, b) || strings.Contains(b, a)
}

// candidate is one distilled rule plus its dedupe signature
// and the verbatim source quote it must reproduce.
type candidate struct {
	rule      Rule
	signature string
	quote     string
}

// ruleSignature is the dedupe identity of a rule shape:
// primitive plus the canonical spec JSON (keys sorted by
// the encoding/json map marshal), per the lane design.
func ruleSignature(primitive string, spec json.RawMessage) string {
	var v any
	if err := json.Unmarshal(spec, &v); err != nil {
		return primitive + "\n" + string(spec)
	}
	canon, err := json.Marshal(v)
	if err != nil {
		return primitive + "\n" + string(spec)
	}
	return primitive + "\n" + string(canon)
}

// learnedRuleID derives the deterministic candidate id:
// LEARN-<PRIMITIVE>-<first 10 hex of sha256(signature)>.
func learnedRuleID(primitive, signature string) string {
	sum := sha256.Sum256([]byte(signature))
	return "LEARN-" + strings.ToUpper(primitive) + "-" + strings.ToUpper(hex.EncodeToString(sum[:])[:10])
}

// verificationBlock is the proof stamped inside a learned
// rule's own JSON, the same shape the seed pack carries.
type verificationBlock struct {
	VerifiedOnRunID        string `json:"verified_on_run_id"`
	MatchedQuote           string `json:"matched_quote,omitempty"`
	TotalMatchesInSnapshot int    `json:"total_matches_in_snapshot"`
}

type ruleWithVerification struct {
	Rule
	Verification verificationBlock `json:"verification"`
}

func learnedRuleJSON(rule Rule, runID, matchedQuote string, totalMatches int) (json.RawMessage, error) {
	return json.Marshal(ruleWithVerification{
		Rule: rule,
		Verification: verificationBlock{
			VerifiedOnRunID:        runID,
			MatchedQuote:           matchedQuote,
			TotalMatchesInSnapshot: totalMatches,
		},
	})
}

// distill maps one candidate finding to a rule candidate by
// deterministic shape matching, or returns a named
// abstention reason. The finding's evidence quote must
// appear verbatim in the named snapshot file before any
// matcher runs.
func distill(f LearnFinding, snap Snapshot, maxPerRule int) (*candidate, string) {
	quote := strings.TrimSpace(f.Evidence)
	if quote == "" {
		return nil, "finding carries no evidence quote to distill"
	}
	var file *SnapFile
	for i := range snap.Files {
		if snap.Files[i].Path == f.File {
			file = &snap.Files[i]
			break
		}
	}
	if file == nil {
		if mentionsHeader(f) {
			return nil, "http_header abstention: the finding concerns a response header, and a file quote cannot determine a header policy"
		}
		return nil, "finding names no file in the saved snapshot, so its quote cannot be located"
	}
	lines := strings.Split(file.Content, "\n")
	lineIdx := -1
	for i, line := range lines {
		if strings.Contains(line, quote) {
			lineIdx = i
			break
		}
	}
	if lineIdx < 0 {
		if mentionsHeader(f) {
			return nil, "http_header abstention: the finding concerns a response header, and a file quote cannot determine a header policy"
		}
		return nil, "evidence quote does not appear verbatim in the saved snapshot file"
	}
	quoteLine := strings.TrimSpace(lines[lineIdx])

	if c, ok := distillSequenceOrder(f, file, lines, lineIdx, quoteLine, maxPerRule); ok {
		return c, ""
	}
	if c, ok := distillCIWorkflow(f, file, quoteLine, maxPerRule); ok {
		return c, ""
	}
	if c, ok := distillSupplyChain(f, file, quoteLine, maxPerRule); ok {
		return c, ""
	}
	if c, ok := distillHTMLDom(f, file, quoteLine, maxPerRule); ok {
		return c, ""
	}
	if c, reason := distillPattern(f, file, quoteLine, maxPerRule); c != nil {
		return c, ""
	} else if reason != "" {
		return nil, reason
	}
	return nil, "no deterministic shape matched the evidence line"
}

// mentionsHeader reports whether the finding's own words
// concern an HTTP response header.
func mentionsHeader(f LearnFinding) bool {
	text := strings.ToLower(f.Title + " " + f.Scenario + " " + f.Evidence)
	if strings.Contains(text, "header") {
		return true
	}
	for _, name := range []string{
		"strict-transport-security", "content-security-policy",
		"x-frame-options", "x-content-type-options", "referrer-policy",
		"permissions-policy", "set-cookie",
	} {
		if strings.Contains(text, name) {
			return true
		}
	}
	return false
}

// finishCandidate stamps the shared envelope (id, limits,
// lens, severity) onto a matcher-built rule body.
func finishCandidate(f LearnFinding, primitive string, spec map[string]any, title string, maxPerRule int) *candidate {
	specJSON, err := json.Marshal(spec)
	if err != nil {
		return nil
	}
	sig := ruleSignature(primitive, specJSON)
	rule := Rule{
		SchemaVersion: SchemaVersion,
		ID:            learnedRuleID(primitive, sig),
		Title:         title,
		Lens:          learnLens(f.Lens),
		Severity:      learnSeverity(f.Severity),
		ChecklistID:   f.ChecklistID,
		Primitive:     primitive,
		Origin:        "learned",
		Status:        "active",
		Spec:          specJSON,
	}
	if maxPerRule >= 1 {
		per := maxPerRule
		rule.Limits = RuleLimits{MaxMatchesPerFile: &per, MaxTotalMatches: &per}
	}
	return &candidate{rule: rule, signature: sig, quote: strings.TrimSpace(f.Evidence)}
}

func learnLens(lens string) string {
	switch strings.ToLower(strings.TrimSpace(lens)) {
	case "claims", "code", "compliance", "growth", "ux":
		return strings.ToLower(strings.TrimSpace(lens))
	default:
		return "code"
	}
}

func learnSeverity(sev string) string {
	switch strings.ToLower(strings.TrimSpace(sev)) {
	case "critical", "high", "medium", "low", "info":
		return strings.ToLower(strings.TrimSpace(sev))
	default:
		return "medium"
	}
}

var routeRegistrationRe = regexp.MustCompile(`Handle(Func)?\("([^"]+)"`)

// distillSequenceOrder matches a Go route registration line
// that a finding says was registered in the wrong order
// relative to middleware: the registration becomes
// first_pattern, and a middleware token from an earlier
// line of the same file becomes must_precede_pattern (the
// engine fires when the registration lands after it).
func distillSequenceOrder(f LearnFinding, file *SnapFile, lines []string, lineIdx int, quoteLine string, maxPerRule int) (*candidate, bool) {
	if !strings.EqualFold(path.Ext(file.Path), ".go") {
		return nil, false
	}
	m := routeRegistrationRe.FindStringSubmatch(quoteLine)
	if m == nil {
		return nil, false
	}
	hint := strings.ToLower(f.Title + " " + f.Scenario)
	hinted := false
	for _, word := range []string{"middleware", "order", "precede", "after", "before", "registered"} {
		if strings.Contains(hint, word) {
			hinted = true
			break
		}
	}
	if !hinted {
		return nil, false
	}
	token := ""
	for i := 0; i < lineIdx; i++ {
		if t := middlewareToken(lines[i]); t != "" {
			token = t
			break
		}
	}
	if token == "" {
		return nil, false
	}
	routePath := m[2]
	spec := map[string]any{
		"file_globs":           []string{"**/*.go"},
		"first_pattern":        `Handle(Func)?\("` + regexp.QuoteMeta(routePath) + `"`,
		"must_precede_pattern": regexp.QuoteMeta(token),
		"message":              "Route " + routePath + " is registered after " + token + "; registration order decides which middleware wraps a route, so this route runs without the handling registered before it or fails behind it. Register the route before that middleware.",
	}
	return finishCandidate(f, "sequence_order", spec,
		"Route registered after middleware: "+routePath, maxPerRule), true
}

var middlewareIdentRe = regexp.MustCompile(`[A-Za-z0-9_.]*Middleware[A-Za-z0-9_]*`)
var useCallRe = regexp.MustCompile(`\.Use\(\s*([A-Za-z0-9_.]+)`)

// middlewareToken extracts a distinctive middleware token
// from one source line: the argument of a .Use(...) call,
// or any identifier carrying "Middleware".
func middlewareToken(line string) string {
	if m := useCallRe.FindStringSubmatch(line); m != nil {
		return m[1]
	}
	if m := middlewareIdentRe.FindString(line); m != "" {
		return m
	}
	return ""
}

// isWorkflowPath mirrors the engine's ci_workflow source
// selection.
func isWorkflowPath(p string) bool {
	base := path.Base(p)
	return base == ".gitlab-ci.yml" ||
		(strings.Contains(p, ".github/workflows/") && (strings.HasSuffix(base, ".yml") || strings.HasSuffix(base, ".yaml")))
}

var usesRefRe = regexp.MustCompile(`uses:\s*"?([^"\s]+)`)

// distillCIWorkflow matches workflow line shapes: an
// unpinned action ref, a write-all permissions line, a
// pull_request_target trigger, or a github.event expression
// reaching a run command. The rule scopes to the source
// workflow file by exact path.
func distillCIWorkflow(f LearnFinding, file *SnapFile, quoteLine string, maxPerRule int) (*candidate, bool) {
	if !isWorkflowPath(file.Path) {
		return nil, false
	}
	check := ""
	title := ""
	switch {
	case strings.Contains(quoteLine, "uses:"):
		m := usesRefRe.FindStringSubmatch(quoteLine)
		if m == nil {
			return nil, false
		}
		ref := m[1]
		at := strings.LastIndex(ref, "@")
		if at < 0 || isCommitSHA(ref[at+1:]) {
			return nil, false
		}
		check = "unpinned_action"
		title = "CI action not pinned to a commit SHA: " + ref
	case strings.Contains(quoteLine, "permissions:") && strings.Contains(quoteLine, "write-all"):
		check = "write_all_perms"
		title = "CI workflow grants write-all permissions"
	case strings.Contains(quoteLine, "pull_request_target"):
		check = "unsafe_pr_target"
		title = "CI workflow triggers on pull_request_target"
	case strings.Contains(quoteLine, "${{") && strings.Contains(quoteLine, "github.event"):
		check = "expr_injection"
		title = "CI run command interpolates event text"
	default:
		return nil, false
	}
	spec := map[string]any{
		"check":      check,
		"file_globs": []string{file.Path},
		"message":    "Learned from a confirmed finding in " + file.Path + ": this workflow shape (" + check + ") was judged a defect there and is checked deterministically here.",
	}
	return finishCandidate(f, "ci_workflow", spec, title, maxPerRule), true
}

func isCommitSHA(s string) bool {
	if len(s) != 40 {
		return false
	}
	for _, r := range s {
		if !(r >= '0' && r <= '9' || r >= 'a' && r <= 'f') {
			return false
		}
	}
	return true
}

var depLineRe = regexp.MustCompile(`"([^"]+)"\s*:\s*"([^"]*)"`)

// distillSupplyChain matches a package.json dependency
// line: a floating version spec becomes a floating_dep
// rule, an exact pinned version becomes a blocklist rule
// for that exact name and version. Local specs (file:,
// link:, workspace:, portal:) abstain by falling through:
// they can never be a supply chain defect of either shape.
func distillSupplyChain(f LearnFinding, file *SnapFile, quoteLine string, maxPerRule int) (*candidate, bool) {
	if path.Base(file.Path) != "package.json" {
		return nil, false
	}
	m := depLineRe.FindStringSubmatch(quoteLine)
	if m == nil {
		return nil, false
	}
	name, specText := m[1], strings.TrimSpace(m[2])
	for _, prefix := range []string{"file:", "link:", "workspace:", "portal:"} {
		if strings.HasPrefix(specText, prefix) {
			return nil, false
		}
	}
	if isFloatingSpec(specText) {
		spec := map[string]any{
			"check":      "floating_dep",
			"file_globs": []string{file.Path},
			"message":    "Dependency " + name + " is declared with a floating version spec (" + specText + ") in " + file.Path + ", so installs do not reproduce. Pin an exact version and commit the lockfile.",
		}
		return finishCandidate(f, "supply_chain", spec,
			"Floating dependency spec: "+name+" "+specText, maxPerRule), true
	}
	version := strings.TrimPrefix(strings.TrimPrefix(specText, "^"), "~")
	if version == "" || strings.ContainsAny(version, " \t<>=*|") {
		return nil, false
	}
	spec := map[string]any{
		"check":      "blocklist",
		"file_globs": []string{file.Path},
		"blocked":    []map[string]string{{"name": name, "version": version}},
		"message":    "Dependency " + name + "@" + version + " in " + file.Path + " was judged compromised or forbidden by a confirmed finding. Remove it or move to a clean version.",
	}
	return finishCandidate(f, "supply_chain", spec,
		"Blocked dependency version: "+name+"@"+version, maxPerRule), true
}

// isFloatingSpec mirrors the engine's floating_dep
// definition for npm specs.
func isFloatingSpec(spec string) bool {
	if spec == "" || spec == "*" || spec == "latest" {
		return true
	}
	if strings.HasPrefix(spec, "^") || strings.HasPrefix(spec, "~") ||
		strings.HasPrefix(spec, ">") || strings.HasPrefix(spec, "<") {
		return true
	}
	if strings.Contains(spec, "://") || strings.HasPrefix(spec, "git") {
		return true
	}
	return false
}

var tagRe = regexp.MustCompile(`<([a-zA-Z][a-zA-Z0-9]*)\b([^>]*)>`)
var attrRe = regexp.MustCompile(`([a-zA-Z][a-zA-Z0-9-]*)(?:\s*=\s*"([^"]*)")?`)

// meaningfulEmptyAttrs are attributes whose explicit empty
// value is a defect shape on their own (an empty alt, href,
// or src is never content).
var meaningfulEmptyAttrs = map[string]bool{
	"alt": true, "href": true, "src": true, "title": true,
	"value": true, "aria-label": true, "action": true, "content": true,
}

// distillHTMLDom matches a tag carrying an explicitly empty
// meaningful attribute: the attribute becomes
// require_attr_nonempty, and the first other non-empty
// attribute scopes the rule via require_attr_present, the
// same shape as the Pack A image rule.
func distillHTMLDom(f LearnFinding, file *SnapFile, quoteLine string, maxPerRule int) (*candidate, bool) {
	m := tagRe.FindStringSubmatch(quoteLine)
	if m == nil {
		return nil, false
	}
	element := strings.ToLower(m[1])
	emptyAttr := ""
	presentAttr := ""
	for _, am := range attrRe.FindAllStringSubmatch(m[2], -1) {
		name := strings.ToLower(am[1])
		if am[2] == "" && meaningfulEmptyAttrs[name] && emptyAttr == "" {
			emptyAttr = name
			continue
		}
		if am[2] != "" && presentAttr == "" && name != emptyAttr {
			presentAttr = name
		}
	}
	if emptyAttr == "" {
		return nil, false
	}
	globs := []string{file.Path}
	if ext := strings.ToLower(path.Ext(file.Path)); ext == ".html" || ext == ".htm" {
		globs = []string{"**/*.html", "**/*.htm"}
	}
	spec := map[string]any{
		"element":               element,
		"require_attr_nonempty": emptyAttr,
		"file_globs":            globs,
		"message":               "A <" + element + "> element carries an explicitly empty " + emptyAttr + " attribute, which was judged a defect by a confirmed finding. Give the attribute a real value or remove the element.",
	}
	if presentAttr != "" {
		spec["require_attr_present"] = presentAttr
	}
	return finishCandidate(f, "html_dom", spec,
		"Empty "+emptyAttr+" attribute on <"+element+">", maxPerRule), true
}

// distillPattern is the fallback matcher: the verbatim
// evidence line becomes an escaped literal pattern with
// whitespace flexed, scoped to the source file. Lines too
// short or too punctuation-heavy to be a repeatable shape
// abstain with a named reason instead of becoming a rule
// that would fire on noise.
func distillPattern(f LearnFinding, file *SnapFile, quoteLine string, maxPerRule int) (*candidate, string) {
	letters := 0
	for _, r := range quoteLine {
		if r >= 'a' && r <= 'z' || r >= 'A' && r <= 'Z' {
			letters++
		}
	}
	if len(quoteLine) < 16 || letters < 8 {
		return nil, "evidence line is too short or generic to distill into a pattern rule"
	}
	fields := strings.Fields(quoteLine)
	parts := make([]string, len(fields))
	for i, field := range fields {
		parts[i] = regexp.QuoteMeta(field)
	}
	spec := map[string]any{
		"file_globs": []string{file.Path},
		"pattern":    strings.Join(parts, `\s+`),
		"message":    "Learned from a confirmed finding in " + file.Path + ": this exact line shape was judged a defect there and is matched verbatim here.",
	}
	return finishCandidate(f, "pattern", spec,
		"Learned pattern in "+file.Path, maxPerRule), ""
}
