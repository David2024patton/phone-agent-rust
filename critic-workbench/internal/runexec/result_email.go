package runexec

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
func (e *Engine) EmailRunResult(owner, runID string) {
	run, err := e.runs.GetRun(owner, runID)
	if err != nil {
		e.log.Refuse("runs", "result_email_run_missing", "results email skipped: the run could not be read back", "owner", owner, "run_id", runID, "error", err.Error())
		return
	}
	if !run.ResultEmailedAt.IsZero() {
		e.log.Info("runs", "result_email_skipped", "results email already sent for this run", "owner", owner, "run_id", runID)
		return
	}
	if e.h().Auth() == nil {
		e.log.Refuse("runs", "result_email_no_recipient", "results email skipped: no account directory is wired", "owner", owner, "run_id", runID)
		return
	}
	user, err := e.h().Auth().UserByOwner(auth.Owner(owner))
	if err != nil || strings.TrimSpace(user.Email) == "" {
		e.log.Refuse("runs", "result_email_no_recipient", "results email skipped: no account email on file for the run owner", "owner", owner, "run_id", runID)
		return
	}
	msg := e.composeResultEmail(run)
	subject, textBody, htmlBody := mailer.RenderResultEmail(msg)
	ctx, cancel := context.WithTimeout(context.Background(), 30*time.Second)
	defer cancel()
	if err := e.h().CodeMailer().Send(ctx, user.Email, subject, textBody, htmlBody); err != nil {
		e.log.Refuse("runs", "result_email_failed", "results email could not be sent; the run itself is unaffected", "owner", owner, "run_id", runID, "error", err.Error())
		return
	}
	if _, err := e.runs.MarkResultEmailed(owner, runID); err != nil {
		e.log.Refuse("runs", "result_email_mark_failed", "results email sent but the sent stamp was not stored", "owner", owner, "run_id", runID, "error", err.Error())
	}
	// Extra recipients (David's order 2026-11-14): the same
	// rendered email goes to each address on the stored
	// server list, in its own send, after the owner's. The
	// list is read now, at send time, so a list change needs
	// no restart. Best effort by design: a failed copy is a
	// diag refusal, never a failed run, and the stamp above
	// already guarantees the owner is never emailed twice
	// for this run.
	for _, extra := range resolveResultRecipients(user.Email, e.ExtraResultRecipients(context.Background()))[1:] {
		ectx, ecancel := context.WithTimeout(context.Background(), 30*time.Second)
		err := e.h().CodeMailer().Send(ectx, extra, subject, textBody, htmlBody)
		ecancel()
		if err != nil {
			e.log.Refuse("runs", "result_email_extra_failed", "extra results email copy could not be sent; the run and the owner email are unaffected", "owner", owner, "run_id", runID, "recipient", extra, "error", err.Error())
			continue
		}
		e.log.Info("runs", "result_email_extra_sent", "results email copy sent to an extra recipient", "owner", owner, "run_id", runID, "recipient", extra)
	}
	e.log.Verdict("runs", "result_email_sent", "results email sent to the run owner", "owner", owner, "run_id", runID, "headline", msg.Headline, "failed", msg.Failed)
}

// composeResultEmail builds the plain-words content for a
// terminal run: verdict word and basis for a panel, the
// re-check line for a single critic, merged counts, the top
// findings with their rulebook ids, and the run link. A
// failed run carries its plain failure reason instead.
func (e *Engine) composeResultEmail(run store.Run) mailer.ResultEmail {
	msg := e.composeResultEmailBody(run)
	// Judge failover label (release 1.9.0): a run whose
	// MiMo judge route ran out of credits mid-run says so
	// in its results email too, naming the fallback judge
	// that produced the findings below. Failed runs skip
	// this: their failure reason already names both
	// failures when the fallback could not answer either.
	if !msg.Failed && run.FallbackModel != "" &&
		(run.JudgeRoute == string(judgeroute.MiMoPayGo) || run.JudgeRoute == string(judgeroute.MiMoPlan)) {
		msg.BasisLine += fmt.Sprintf(" Judge note: the %s judge route ran out of credits mid-run, so the remaining calls were judged by the local fallback judge (%s).", run.JudgeRoute, run.FallbackModel)
	}
	return msg
}

// anyCriticDone reports whether at least one of the run's
// critics finished: the line between a run that failed
// before producing anything and a partial panel whose
// finished critics' findings are worth emailing.
func anyCriticDone(run store.Run) bool {
	for _, c := range run.Critics {
		if c.Status == store.CriticDone {
			return true
		}
	}
	return false
}

func (e *Engine) composeResultEmailBody(run store.Run) mailer.ResultEmail {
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
	if run.Status == store.StatusFailed && !anyCriticDone(run) {
		msg.Failed = true
		msg.FailureReason = strings.TrimSpace(run.FailureReason)
		if msg.FailureReason == "" {
			msg.FailureReason = "The run failed before any results were produced."
		}
		return msg
	}
	// A failed run with finished critics is a partial panel
	// (Critic 1 fix, 2026-12-04): it lands failed so the
	// finish-panel door can complete it, and its results
	// email is the report below, whose headline states the
	// panel is incomplete and no verdict was issued, instead
	// of a bare failure note that hides the findings the
	// finished critics did produce.
	findings := e.runs.ListFindings(run.Owner, run.ID)
	rep := export.Assemble(e.MetaForRun(run), exportFindings(findings), e.h().Rulebook())

	counts := map[string]int{}
	for _, g := range rep.Groups {
		counts[strings.ToLower(g.Severity)]++
	}
	msg.CountsLine = fmt.Sprintf("Problems found: %d in total. Critical: %d. High: %d. Medium: %d. Low: %d.",
		len(rep.Groups), counts["critical"], counts["high"], counts["medium"], counts["low"])

	sorted := append([]export.Group(nil), rep.Groups...)
	sort.SliceStable(sorted, func(i, j int) bool {
		ri, rj := export.SeverityRank(sorted[i].Severity), export.SeverityRank(sorted[j].Severity)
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
		// bare verdict word. An incomplete run earns no
		// stance, judged by the one completeness predicate
		// every surface shares (Critic 1 fix, 2026-12-04).
		if !run.PanelComplete() {
			msg.Headline = "Single-critic run finished incomplete: no stance"
			msg.BasisLine = "No stance was issued: " + strings.Join(run.PanelGaps(), "; ") + ". The findings below are what was recorded; run it again for a stance."
			return msg
		}
		word, _ := export.VerdictFor(rep)
		msg.Headline = "Single-critic run: " + string(word)
		msg.BasisLine = plainSingleBasisLine(word)
		return msg
	}
	// The legacy one-critic branch (gate fix round,
	// 2026-12-04): it fires only for a run the completeness
	// predicate certifies. It used to fire on the state
	// count alone, ahead of the predicate gate below, and
	// the partial-panel landing routes a FAILED panel-mode
	// run with exactly one finished critic into it, so the
	// email announced a finished re-check for a panel that
	// never completed. Single-mode runs are handled by the
	// branch above; a one-state record that is not complete
	// falls through to the incomplete headline.
	if len(run.Critics) == 1 && run.PanelComplete() {
		msg.Headline = "Single critic re-check finished"
		msg.BasisLine = "One critic reviewed this on its own. A single check is a re-check, not a panel verdict."
		return msg
	}
	// The email carries a verdict only when the one
	// completeness predicate certifies the panel (Critic 1
	// fix, 2026-12-04; the predicate replaced this surface's
	// own hand-rolled count, which could not see coverage
	// gaps or a panel-mode record with too few critics).
	// (Before the original gate, David's site run emailed
	// FIX FIRST while the verdict tool honestly answered no
	// verdict.)
	if !run.PanelComplete() {
		msg.Headline = "Panel finished incomplete: no verdict"
		msg.BasisLine = "No verdict was issued: " + strings.Join(run.PanelGaps(), "; ") + ". The findings below are what the finished critics found; finish the panel from the run page, or run it again, for a verdict."
		if run.IsDiff() {
			msg.Headline = "Diff review: panel finished incomplete: no verdict"
			msg.BasisLine += " This was a diff review: it covered only the change named in the title, not the whole repo."
		}
		return msg
	}
	word, basis := export.VerdictFor(rep)
	msg.Headline = string(word)
	msg.BasisLine = plainBasisLine(basis, run.PanelSeats())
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
// one plain sentence the email carries. seats is the panel
// size the run ran with (the run's PanelSeats), so the
// unanimous sentence names the panel that actually judged,
// never a hard-coded five.
func plainBasisLine(basis string, seats int) string {
	switch {
	case strings.HasPrefix(basis, "accept"):
		return "No problems survived the review gates."
	case strings.Contains(basis, "unanimous"):
		return fmt.Sprintf("All %d critics agreed on at least one problem.", seats)
	case strings.Contains(basis, "majority") && strings.Contains(basis, "critical"):
		return "Most of the panel raised a critical problem."
	default:
		return "Problems survived, but none were strong enough to block."
	}
}
