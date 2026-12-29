package runexec

// Review posting tail (TODO T-H.22 wave 5b): when a diff
// run reaches done with a complete verdict, its review goes
// back into the pull request it judged, through the wave 5a
// posting seam (ghreview_post.go). The hook is called from
// the run completion tail in runs_api.go, ahead of the
// finish-panel resume early return, because a resume
// completes a diff run through the same tail and the first
// pass had no verdict, so its review was never posted.
//
// The rules, in the order the hook applies them:
//
//   - Only a pull request diff run posts. Ordinary runs
//     return silently (they are nearly every run); a commit
//     range diff run has no pull request and logs its skip.
//   - Only a complete verdict posts: the same gate
//     critic_get_verdict applies (all five critics reported,
//     none failed). An incomplete panel has no verdict, and
//     no verdict means no review; the refusal is logged.
//   - The run posts against the webhook's pending record
//     for its pull request (matched by repo and number,
//     preferring the record whose head is the head the run
//     judged). A diff run started by hand has no pending
//     record: posting is skipped with a named log line and
//     no record is ever invented.
//   - The pending record is CLAIMED with the run's id
//     before any GitHub call (see prpending.ClaimReview):
//     a duplicate tail for the same run reads its own claim
//     and stops, and a second run can take the claim over
//     only once the holding run is finished.
//   - Inline comments anchor to the run's own change: the
//     diff is re-read through the diff fetch path and every
//     candidate is anchor-filtered (ghreview.FilterAnchored)
//     before the seam is called, because GitHub refuses a
//     whole review over one bad anchor. A failed re-read
//     posts the summary alone and logs why. Findings that do
//     not sit on a changed line stay in the summary text.
//   - A posting failure is logged as review_post_failed and
//     changes nothing else: the run is already done, the
//     filing and email tails run as they always did, and
//     the hook makes exactly one attempt per completion.

import (
	"context"
	"fmt"
	"sort"
	"strings"

	"criticworkbench/internal/export"
	"criticworkbench/internal/ghreview"
	"criticworkbench/internal/panel"
	"criticworkbench/internal/prpending"
	"criticworkbench/internal/store"
)

// postRunReview is the completion hook. It never returns an
// error and never touches the run's state: every outcome is
// a diag line, mirroring emailRunResult's contract.
func (e *Engine) postRunReview(owner, runID, userID string) {
	run, err := e.runs.GetRun(owner, runID)
	if err != nil {
		e.log.Refuse("runs", "review_post_run_missing", "review post skipped: the run could not be read back", "owner", owner, "run_id", runID, "error", err.Error())
		return
	}
	if !run.IsDiff() {
		return
	}
	if run.DiffPR <= 0 {
		e.log.Info("runs", "review_post_skipped", "review post skipped: a commit range diff run has no pull request to post a review on", "owner", owner, "run_id", runID)
		return
	}
	if e.h().PRPending() == nil {
		e.log.Refuse("runs", "review_post_skipped", "review post skipped: the pending review registry is not wired on this server", "owner", owner, "run_id", runID)
		return
	}
	// The verdict gate, the same completeness rules
	// critic_get_verdict applies: every critic reported and
	// none failed, or there is no verdict to post.
	// The gate is the one completeness predicate every
	// surface shares (Critic 1 fix, 2026-12-04); this check
	// previously hand-counted states and could not see a
	// recorded coverage gap.
	if !run.PanelComplete() {
		e.log.Refuse("runs", "review_post_no_verdict", "review post refused: the panel is incomplete, so this run has no verdict to post", "owner", owner, "run_id", runID, "critics", len(run.Critics), "gaps", strings.Join(run.PanelGaps(), "; "))
		return
	}
	ghOwner, repo, _, ok := ParseGitHubRepoRef(run.Source)
	if !ok {
		e.log.Refuse("runs", "review_post_bad_source", "review post refused: the diff run's source is not a GitHub repo address", "owner", owner, "run_id", runID, "source", run.Source)
		return
	}
	repoKey := strings.ToLower(ghOwner + "/" + repo)
	var pendings []prpending.Record
	for _, rec := range e.h().PRPending().ForPR(repoKey, run.DiffPR) {
		if rec.Owner == owner {
			pendings = append(pendings, rec)
		}
	}
	if len(pendings) == 0 {
		e.log.Info("runs", "review_post_no_pending", "review post skipped: no webhook pending record names this pull request, so the run was started directly and its review stays in the workbench", "owner", owner, "run_id", runID, "repo", repoKey, "number", run.DiffPR)
		return
	}
	// The record for the head this run judged, when the
	// registry holds it; the newest record otherwise (the
	// run was started from the queue's latest head).
	target := pendings[0]
	if run.DiffHead != "" {
		for _, rec := range pendings {
			if rec.HeadSHA == run.DiffHead {
				target = rec
				break
			}
		}
	}
	target, proceed := e.claimReviewTarget(owner, run, target)
	if !proceed {
		return
	}
	rep := e.h().AssembleReport(run)
	word, basis := export.VerdictFor(rep)
	summary, comments := e.buildRunReview(context.Background(), owner, userID, run, rep, word, basis, ghOwner, repo)
	if err := e.h().PostReviewForPendingRun(context.Background(), target.ID, run.ID, summary, comments); err != nil {
		e.log.Error("runs", "review_post_failed", "the pull request review could not be posted; the run itself is unaffected", "owner", owner, "run_id", runID, "repo", repoKey, "number", run.DiffPR, "pending", target.ID, "error", err.Error())
		return
	}
}

// claimReviewTarget settles whether this run may post the
// review for one pending record, stamping the claim before
// any posting happens. It returns the record to post
// against and whether to proceed; every refusal is logged
// here. The cases:
//
//   - Unclaimed: claim it. Losing a race against another
//     run's tail is a skip, not an error.
//   - Claimed by this run: an earlier pass through the tail
//     (a duplicate completion, or a crash between the claim
//     and the post). A posted stamp means the review already
//     stands, so stop; no stamp means the attempt never
//     landed, so post now.
//   - Claimed by another run: take the claim over only when
//     that run is finished (done or failed), because its
//     one posting attempt has then already run. A live
//     holder's post may still be in flight, and two posts
//     for one head is exactly what the claim prevents.
func (e *Engine) claimReviewTarget(owner string, run store.Run, target prpending.Record) (prpending.Record, bool) {
	switch holder := target.ReviewRunID; {
	case holder == run.ID:
		if target.PostedReviewID > 0 || target.PostedCommentID > 0 {
			e.log.Info("runs", "review_post_already_posted", "review post skipped: this run already posted the review for this pull request", "owner", owner, "run_id", run.ID, "pending", target.ID)
			return target, false
		}
		return target, true
	case holder == "":
		claimed, ok := e.h().PRPending().ClaimReview(target.ID, run.ID)
		if !ok {
			e.log.Refuse("runs", "review_post_claim_failed", "review post refused: the pending record vanished before its claim was stamped", "owner", owner, "run_id", run.ID, "pending", target.ID)
			return target, false
		}
		if claimed.ReviewRunID != run.ID {
			e.log.Warn("runs", "review_post_claim_held", "review post skipped: another run claimed this pull request first", "owner", owner, "run_id", run.ID, "pending", target.ID, "claimed_by", claimed.ReviewRunID)
			return claimed, false
		}
		return claimed, true
	default:
		holderRun, herr := e.runs.GetRun(owner, holder)
		if herr != nil || (holderRun.Status != store.StatusDone && holderRun.Status != store.StatusFailed) {
			e.log.Warn("runs", "review_post_claim_held", "review post skipped: the review claim for this pull request is held by a run that has not finished", "owner", owner, "run_id", run.ID, "pending", target.ID, "claimed_by", holder)
			return target, false
		}
		claimed, ok := e.h().PRPending().ReassignReviewClaim(target.ID, holder, run.ID)
		if !ok {
			e.log.Warn("runs", "review_post_claim_held", "review post skipped: the review claim for this pull request moved before the takeover landed", "owner", owner, "run_id", run.ID, "pending", target.ID, "claimed_by", holder)
			return target, false
		}
		e.log.Info("runs", "review_post_claim_taken_over", "review claim taken over from a finished run whose posting never landed", "owner", owner, "run_id", run.ID, "pending", target.ID, "claimed_by", holder)
		return claimed, true
	}
}

// anchorPair ties one surviving finding group to the inline
// comment candidate it wants to post, so the anchor filter's
// verdict can be read back onto the group (the summary lists
// the groups that did not anchor).
type anchorPair struct {
	groupIndex int
	group      export.Group
	cand       ghreview.AnchorCandidate
}

// buildRunReview renders a diff run's review: the summary
// text in plain words and the anchor-filtered inline
// comments. The diff is re-read through the run's own fetch
// path (diff_fetch.go) so the anchors describe the exact
// change the run judged; a failed re-read posts the summary
// alone, with the reason logged, and never fails anything.
func (e *Engine) buildRunReview(ctx context.Context, owner, userID string, run store.Run, rep export.Report, word export.ShipVerdict, basis, ghOwner, repo string) (string, []ghreview.ReviewComment) {
	groups := append([]export.Group(nil), rep.Groups...)
	sort.SliceStable(groups, func(i, j int) bool {
		ri, rj := export.SeverityRank(groups[i].Severity), export.SeverityRank(groups[j].Severity)
		if ri != rj {
			return ri > rj
		}
		return groups[i].Critics > groups[j].Critics
	})
	counts := map[string]int{}
	for _, g := range groups {
		counts[strings.ToLower(g.Severity)]++
	}
	commentCap := e.cfg.ReviewCommentCap
	if commentCap <= 0 {
		// The config default, for a hand-built config that
		// never went through Validate: an invalid value must
		// not turn into an uncapped review.
		commentCap = 50
	}

	var pairs []anchorPair
	for i, g := range groups {
		if g.File == "" || g.Line <= 0 {
			continue
		}
		pairs = append(pairs, anchorPair{groupIndex: i, group: g, cand: ghreview.AnchorCandidate{Path: g.File, Line: g.Line, Body: reviewCommentBody(g, rep.PanelSeats())}})
	}

	keptIdx := map[int]bool{}
	var comments []ghreview.ReviewComment
	refetchFailed := false
	if len(pairs) > 0 {
		diffText, _, _, ferr := e.fetchPullRequestDiff(ctx, owner, userID, ghOwner, repo, run.DiffPR)
		if ferr != nil {
			refetchFailed = true
			e.log.Warn("runs", "review_post_diff_refetch_failed", "the pull request diff could not be re-read for line anchors; the review posts with a summary only", "owner", owner, "run_id", run.ID, "repo", ghOwner+"/"+repo, "number", run.DiffPR, "error", ferr.Error())
		} else {
			cands := make([]ghreview.AnchorCandidate, len(pairs))
			for i, p := range pairs {
				cands[i] = p.cand
			}
			kept, _ := ghreview.FilterAnchored(cands, ghreview.ParseDiff(diffText))
			// FilterAnchored preserves order, so a merge walk
			// reattaches every kept candidate to its group.
			ki := 0
			for _, p := range pairs {
				if ki < len(kept) && p.cand == kept[ki] {
					keptIdx[p.groupIndex] = true
					ki++
				}
			}
		}
	}
	// The comment cap: the most serious anchored findings
	// post as comments (pairs ride in severity order); the
	// rest join the summary list below.
	anchored := 0
	for _, p := range pairs {
		if !keptIdx[p.groupIndex] {
			continue
		}
		anchored++
		if len(comments) < commentCap {
			comments = append(comments, ghreview.ReviewComment{Path: p.cand.Path, Line: p.cand.Line, Side: "RIGHT", Body: p.cand.Body})
			continue
		}
		delete(keptIdx, p.groupIndex)
	}
	// Everything not attached as a comment is listed in the
	// summary: groups with no location, groups the diff did
	// not anchor, and anchored groups past the cap.
	var listed []export.Group
	for i, g := range groups {
		if !keptIdx[i] {
			listed = append(listed, g)
		}
	}

	var b strings.Builder
	fmt.Fprintf(&b, "Critic Workbench review of pull request #%d in %s/%s (run %s).\n\n", run.DiffPR, ghOwner, repo, run.ID)
	if len(groups) == 0 {
		fmt.Fprintf(&b, "Verdict: %s. No defects survived the review gates.\n", string(word))
	} else {
		fmt.Fprintf(&b, "Verdict: %s. Defects found: %d (critical %d, high %d, medium %d, low %d).\n", string(word), len(groups), counts["critical"], counts["high"], counts["medium"], counts["low"])
		b.WriteString(plainBasisLine(basis, rep.PanelSeats()) + "\n")
	}
	if refetchFailed && len(pairs) > 0 {
		b.WriteString("\nThe change could not be re-read to anchor comments to its lines, so no inline comments are attached; every finding is in the full report.\n")
	}
	if anchored > 0 {
		b.WriteString("\n")
		if anchored == len(comments) {
			if anchored == 1 {
				b.WriteString("1 finding sits on a changed line and is attached as an inline comment.\n")
			} else {
				fmt.Fprintf(&b, "%d findings sit on changed lines and are attached as inline comments.\n", anchored)
			}
		} else {
			fmt.Fprintf(&b, "%d findings sit on changed lines; the cap is %d inline comments per review, so the rest are listed below.\n", anchored, commentCap)
		}
	}
	if len(listed) > 0 {
		b.WriteString("\nFindings not attached to a changed line:\n")
		shown := listed
		if len(shown) > commentCap {
			shown = shown[:commentCap]
		}
		for _, g := range shown {
			loc := "no location recorded"
			if g.File != "" {
				loc = g.File
				if g.Line > 0 {
					loc = fmt.Sprintf("%s:%d", g.File, g.Line)
				}
			}
			fmt.Fprintf(&b, "- [%s] %s (%s)\n", strings.ToUpper(g.Severity), g.Title, loc)
		}
		if len(listed) > len(shown) {
			fmt.Fprintf(&b, "Plus %d more findings, all in the full report.\n", len(listed)-len(shown))
		}
	}
	fmt.Fprintf(&b, "\nFull report: %s%s\n", resultRunBaseURL, run.ID)
	return b.String(), comments
}

// reviewCommentBody renders one finding group as an inline
// review comment: severity and title, the panel strength,
// its rulebook item when it cites one, and its evidence.
// seats is the panel size the run ran with (the report's
// PanelSeats), so the strength line names the panel that
// actually judged, never a hard-coded five.
func reviewCommentBody(g export.Group, seats int) string {
	var b strings.Builder
	fmt.Fprintf(&b, "[%s] %s\n", strings.ToUpper(g.Severity), g.Title)
	fmt.Fprintf(&b, "Raised by %d of %d critics (%s).\n", g.Critics, seats, g.Band)
	if g.ChecklistID != "" {
		fmt.Fprintf(&b, "Rulebook item: %s\n", g.ChecklistID)
	}
	if g.Category != "" {
		fmt.Fprintf(&b, "Category: %s\n", g.Category)
	}
	if ev := strings.TrimSpace(panel.DisplayEvidence(g.Evidence)); ev != "" {
		if len(ev) > 400 {
			ev = ev[:400] + "..."
		}
		fmt.Fprintf(&b, "Evidence: %s\n", ev)
	}
	return strings.TrimSpace(b.String())
}
