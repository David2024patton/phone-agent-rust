package main

// Run results email (David's order 2026-11-07): when a run
// finishes, the workbench emails the results to the run's
// owner. The finish paths (done and failed alike, panel runs
// and single-critic runs alike) call emailRunResult after the
// terminal state is stored. The send rides the same mailer
// the sign-in codes use, goes only to the account email of
// the run's owner, and is stamped on the run record so a run
// earns exactly one results email even if a finish path is
// retried or re-entered. A failed send is a diag line, never
// a failed run: the run's own state is already final before
// this is called, and nothing here touches it.

import (
	"context"
	"fmt"
	"sort"
	"strings"
	"time"

	"criticworkbench/internal/auth"
	"criticworkbench/internal/export"
	"criticworkbench/internal/judgeroute"
	"criticworkbench/internal/mailer"
	"criticworkbench/internal/store"
)

// resultRunBaseURL is the public run page the email links to.
// The web app serves its shell at run paths, so the link lands
// on the run itself.
const resultRunBaseURL = "https://critic.alphaflux.net/runs/"

// emailRunResult sends the one results email for a terminal
// run. Every failure mode is logged and swallowed: this
// function cannot fail the run it reports on.
func (a *app) emailRunResult(owner, runID string) {
	run, err := a.runs.GetRun(owner, runID)
	if err != nil {
		a.log.Refuse("runs", "result_email_run_missing", "results email skipped: the run could not be read back", "owner", owner, "run_id", runID, "error", err.Error())
		return
	}
	if !run.ResultEmailedAt.IsZero() {
		a.log.Info("runs", "result_email_skipped", "results email already sent for this run", "owner", owner, "run_id", runID)
		return
	}
	if a.auth == nil {
		a.log.Refuse("runs", "result_email_no_recipient", "results email skipped: no account directory is wired", "owner", owner, "run_id", runID)
		return
	}
	user, err := a.auth.UserByOwner(auth.Owner(owner))
	if err != nil || strings.TrimSpace(user.Email) == "" {
		a.log.Refuse("runs", "result_email_no_recipient", "results email skipped: no account email on file for the run owner", "owner", owner, "run_id", runID)
		return
	}
	msg := a.composeResultEmail(run)
	subject, textBody, htmlBody := mailer.RenderResultEmail(msg)
	ctx, cancel := context.WithTimeout(context.Background(), 30*time.Second)
	defer cancel()
	if err := a.codeMailer().Send(ctx, user.Email, subject, textBody, htmlBody); err != nil {
		a.log.Refuse("runs", "result_email_failed", "results email could not be sent; the run itself is unaffected", "owner", owner, "run_id", runID, "error", err.Error())
		return
	}
	if _, err := a.runs.MarkResultEmailed(owner, runID); err != nil {
		a.log.Refuse("runs", "result_email_mark_failed", "results email sent but the sent stamp was not stored", "owner", owner, "run_id", runID, "error", err.Error())
	}
	// Extra recipients (David's order 2026-11-14): the same
	// rendered email goes to each address on the stored
	// server list, in its own send, after the owner's. The
	// list is read now, at send time, so a list change needs
	// no restart. Best effort by design: a failed copy is a
	// diag refusal, never a failed run, and the stamp above
	// already guarantees the owner is never emailed twice
	// for this run.
	for _, extra := range resolveResultRecipients(user.Email, a.extraResultRecipients(context.Background()))[1:] {
		ectx, ecancel := context.WithTimeout(context.Background(), 30*time.Second)
		err := a.codeMailer().Send(ectx, extra, subject, textBody, htmlBody)
		ecancel()
		if err != nil {
			a.log.Refuse("runs", "result_email_extra_failed", "extra results email copy could not be sent; the run and the owner email are unaffected", "owner", owner, "run_id", runID, "recipient", extra, "error", err.Error())
			continue
		}
		a.log.Info("runs", "result_email_extra_sent", "results email copy sent to an extra recipient", "owner", owner, "run_id", runID, "recipient", extra)
	}
	a.log.Verdict("runs", "result_email_sent", "results email sent to the run owner", "owner", owner, "run_id", runID, "headline", msg.Headline, "failed", msg.Failed)
}

// composeResultEmail builds the plain-words content for a
// terminal run: verdict word and basis for a panel, the
// re-check line for a single critic, merged counts, the top
// findings with their rulebook ids, and the run link. A
// failed run carries its plain failure reason instead.
func (a *app) composeResultEmail(run store.Run) mailer.ResultEmail {
	msg := a.composeResultEmailBody(run)
	// Judge failover label (release 1.9.0): a run whose
	// MiMo judge route ran out of credits mid-run says so
	// in its results email too, naming the fallback judge
	// that produced the findings below. Failed runs skip
	// this: their failure reason already names both
	// failures when the fallback could not answer either.
	if !msg.Failed && run.Fallback != "" &&
		(run.JudgeRoute == string(judgeroute.MiMoPayGo) || run.JudgeRoute == string(judgeroute.MiMoPlan)) {
		msg.BasisLine += fmt.Sprintf(" Judge note: the %s judge route ran out of credits mid-run, so the remaining calls were judged by the local fallback judge (%s).", run.JudgeRoute, run.Fallback)
	}
	return msg
}

func (a *app) composeResultEmailBody(run store.Run) mailer.ResultEmail {
	msg := mailer.ResultEmail{
		TitleLine: strings.TrimSpace(run.Title),
		RunURL:    resultRunBaseURL + run.ID,
	}
	if run.ResultsCommit != "" && run.ResultsRepo != "" && run.ResultsPath != "" {
		// Filed first, emailed second (T-H.14): when the
		// report sits in the owner's results repo, the main
		// link goes there and the workbench link rides along.
		msg.RunURL = "https://github.com/" + run.ResultsRepo + "/tree/HEAD/" + run.ResultsPath
		msg.AltLine = "The same results are in your workbench: " + resultRunBaseURL + run.ID
	}
	if msg.TitleLine == "" {
		msg.TitleLine = "your review"
	}
	if run.SourceType == "repo" || run.SourceType == "url" {
		msg.SourceLine = strings.TrimSpace(run.Source)
	}
	if run.Status == store.StatusFailed {
		msg.Failed = true
		msg.FailureReason = strings.TrimSpace(run.FailureReason)
		if msg.FailureReason == "" {
			msg.FailureReason = "The run failed before any results were produced."
		}
		return msg
	}
	findings := a.runs.ListFindings(run.Owner, run.ID)
	out := make([]export.ExportFinding, 0, len(findings))
	for _, f := range findings {
		out = append(out, export.ExportFinding{
			Title: f.Title, Critic: fmt.Sprintf("Critic %d", f.Critic), CriticID: f.Critic,
			Severity: f.Severity, Confidence: f.Confidence,
			Evidence: f.Evidence, File: f.File, Line: f.Line,
			Category: f.Category, ChecklistID: f.ChecklistID,
		})
	}
	rep := export.Assemble(export.Meta{
		Title: run.Title, RunID: run.ID, Owner: run.Owner,
		Date: run.CreatedAt.UTC().Format("2006-01-02"), RulebookHash: run.RulebookHash,
		Mode: run.Mode, Fallback: run.Fallback, JudgeRoute: run.JudgeRoute,
	}, out, a.rulebook)

	counts := map[string]int{}
	for _, g := range rep.Groups {
		counts[strings.ToLower(g.Severity)]++
	}
	msg.CountsLine = fmt.Sprintf("Problems found: %d in total. Critical: %d. High: %d. Medium: %d. Low: %d.",
		len(rep.Groups), counts["critical"], counts["high"], counts["medium"], counts["low"])

	sorted := append([]export.Group(nil), rep.Groups...)
	sort.SliceStable(sorted, func(i, j int) bool {
		ri, rj := resultSeverityRank(sorted[i].Severity), resultSeverityRank(sorted[j].Severity)
		if ri != rj {
			return ri > rj
		}
		if sorted[i].Critics != sorted[j].Critics {
			return sorted[i].Critics > sorted[j].Critics
		}
		return sorted[i].Confidence > sorted[j].Confidence
	})
	for _, g := range sorted {
		if len(msg.TopFindings) == 3 {
			break
		}
		msg.TopFindings = append(msg.TopFindings, mailer.ResultTopFinding{
			Severity: g.Severity, Title: g.Title, ChecklistID: g.ChecklistID,
		})
	}

	if run.IsSingle() {
		// Single-critic mode (release 1.8.0): the email
		// carries the one critic's stance, labeled as a
		// single-critic run in the headline itself, never a
		// bare verdict word. A critic that did not finish
		// earns no stance, the same honesty the panel gate
		// applies below.
		failed := 0
		for _, c := range run.Critics {
			if c.Status == store.CriticFailed {
				failed++
			}
		}
		if failed > 0 || len(run.Critics) != 1 {
			msg.Headline = "Single-critic run finished incomplete: no stance"
			msg.BasisLine = "The single critic did not finish, so no stance was issued. The findings below are what was recorded; run it again for a stance."
			return msg
		}
		word, _ := export.VerdictFor(rep)
		msg.Headline = "Single-critic run: " + string(word)
		msg.BasisLine = plainSingleBasisLine(word)
		return msg
	}
	if len(run.Critics) == 1 {
		msg.Headline = "Single critic re-check finished"
		msg.BasisLine = "One critic reviewed this on its own. A single check is a re-check, not a panel verdict."
		return msg
	}
	// The email carries a verdict only when the verdict gate
	// would certify one (TODO T-H.16e): a panel that finished
	// with a failed critic, or with critics missing, has no
	// verdict, and the email says so instead of printing a
	// word the gate would refuse. (Before this, David's site
	// run emailed FIX FIRST while the verdict tool honestly
	// answered no verdict.)
	if len(run.Critics) > 0 {
		failed := 0
		for _, c := range run.Critics {
			if c.Status == store.CriticFailed {
				failed++
			}
		}
		if failed > 0 || len(run.Critics) != 5 {
			msg.Headline = "Panel finished incomplete: no verdict"
			msg.BasisLine = "At least one critic did not finish, so no verdict was issued. The findings below are what the finished critics found; run the panel again for a verdict."
			if run.IsDiff() {
				msg.Headline = "Diff review: panel finished incomplete: no verdict"
				msg.BasisLine += " This was a diff review: it covered only the change named in the title, not the whole repo."
			}
			return msg
		}
	}
	word, basis := export.VerdictFor(rep)
	msg.Headline = string(word)
	msg.BasisLine = plainBasisLine(basis)
	if run.IsDiff() {
		// A diff run's verdict is about one change, never
		// the whole repo: the headline and basis say so, so
		// the email cannot read as a repo-wide verdict.
		msg.Headline = "Diff review: " + string(word)
		msg.BasisLine += " This review covered only the change named in the title, not the whole repo."
	}
	return msg
}

// plainSingleBasisLine is plainBasisLine for a single-critic
// run's stance word (release 1.8.0): the sentence always
// names the single critic, so the email can never read as a
// panel verdict.
func plainSingleBasisLine(word export.ShipVerdict) string {
	switch word {
	case export.ShipClean:
		return "The single critic found no problems that survived the review gates. One critic is not a panel: this stance is that critic's alone."
	case export.FixFirst:
		return "The single critic raised a critical problem that survived the review gates. One critic is not a panel: this stance is that critic's alone."
	case export.VerdictUnverified:
		return "This run's depth tier issues no stance; the findings stand. One critic is not a panel: no verdict was issued."
	default:
		return "The single critic found problems, none of them critical. One critic is not a panel: this stance is that critic's alone."
	}
}

// plainBasisLine turns the gate's consensus sentence into the
// one plain sentence the email carries.
func plainBasisLine(basis string) string {
	switch {
	case strings.HasPrefix(basis, "accept"):
		return "No problems survived the review gates."
	case strings.Contains(basis, "unanimous"):
		return "All five critics agreed on at least one problem."
	case strings.Contains(basis, "majority") && strings.Contains(basis, "critical"):
		return "Most of the panel raised a critical problem."
	default:
		return "Problems survived, but none were strong enough to block."
	}
}

// resultSeverityRank orders severities for the top findings:
// critical first, then high, medium, low.
func resultSeverityRank(severity string) int {
	switch strings.ToLower(strings.TrimSpace(severity)) {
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
