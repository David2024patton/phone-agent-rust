package ghdoors

// Review posting seam (TODO T-H.22, wave 5a): postReviewForPending
// posts one pending record's review to its pull request and
// stamps the record with what was created. Wave 5b added the
// caller: the run completion tail (review_post.go) calls
// postReviewForPendingRun with the finished diff run's id, so
// the summary marker names the run that produced the review.
// postReviewForPending remains as the wave 5a entry point
// (its marker names the pending record) for the seam's own
// proofs. The posting rules are:
//
//   - The token is the READ app's installation token
//     (s.host.GHApp()), minted for the pending record's own
//     installation only after the installation record is
//     re-checked: code kind, same workbench owner, active.
//     The results app's minter is never referenced here.
//   - The first head of a pull request posts a review
//     (summary plus inline comments) and stamps
//     PostedReviewID.
//   - A later head (or a repost of the same head) updates
//     the standing summary comment through UpdateSummary
//     and stamps PostedCommentID; it posts a fresh review
//     ONLY when the new head carries inline comments of its
//     own, and stamps that review too.

import (
	"context"
	"errors"
	"fmt"
	"strings"

	"criticworkbench/internal/ghapp"
	"criticworkbench/internal/ghinstall"
	"criticworkbench/internal/ghreview"
)

// GHReviewAPIBase is a var so tests can point the review
// client at a local GitHub stub, mirroring ResultsAPIBase
// and repoAPIBase on the other GitHub paths.
var GHReviewAPIBase = ghapp.DefaultBaseURL

// ghReviewClientFor is the client seam, mirroring
// precheckGateRunner: production builds the client over the
// read app's minter (ghapp.Minter is already parameterized
// per app at construction, one instance per app config, so
// the read app's instance is used as-is and no third
// credential path exists); tests substitute a client over a
// fake token source and a local server. A nil app minter
// yields a nil client and the seam refuses plainly.
var GHReviewClientFor = func(s *Service) *ghreview.Client {
	if s.host.GHApp() == nil {
		return nil
	}
	return ghreview.NewClient(GHReviewAPIBase, s.host.GHApp().TokenForInstallation)
}

// postReviewForPending posts the review for one pending
// record with the summary marker naming the pending record
// itself (the wave 5a shape). The diff run engine calls
// postReviewForPendingRun so the marker names the run.
func (s *Service) PostReviewForPending(ctx context.Context, pendingID string, summary string, comments []ghreview.ReviewComment) error {
	return s.PostReviewForPendingRun(ctx, pendingID, pendingID, summary, comments)
}

// postReviewForPendingRun posts the review for one pending
// record: summary is the walkthrough text, comments the
// already anchor-filtered inline comments (see
// ghreview.FilterAnchored; unanchored findings belong in the
// summary text the caller builds, never in comments). runID
// feeds the summary marker (see ghreview.Marker): the run
// that produced the review, so a later pass can find and
// update its own standing summary.
func (s *Service) PostReviewForPendingRun(ctx context.Context, pendingID string, runID string, summary string, comments []ghreview.ReviewComment) error {
	if s == nil {
		return errors.New("ghreview post: the github doors are not wired on this server")
	}
	if s.host.PRPending() == nil {
		return errors.New("ghreview post: the pending review store is not wired on this server")
	}
	pending, ok := s.host.PRPending().Get(pendingID)
	if !ok {
		return fmt.Errorf("ghreview post: no pending review record %s", pendingID)
	}
	if pending.Number <= 0 {
		return fmt.Errorf("ghreview post: pending record %s is not a pull request (push records carry no number)", pendingID)
	}
	if s.host.GHInstall() == nil {
		return errors.New("ghreview post: the installation registry is not wired on this server")
	}
	rec, ok := s.host.GHInstall().Get(pending.InstallationID)
	if !ok {
		return fmt.Errorf("ghreview post: installation %d is not connected to any workbench account", pending.InstallationID)
	}
	if rec.KindOf() != ghinstall.KindCode {
		return fmt.Errorf("ghreview post: installation %d belongs to the results app; review posting uses the read app only", pending.InstallationID)
	}
	if rec.Owner != pending.Owner {
		return fmt.Errorf("ghreview post: installation %d belongs to another workbench account than pending record %s", pending.InstallationID, pendingID)
	}
	if rec.Status != ghinstall.StatusActive {
		return fmt.Errorf("ghreview post: installation %d is not active (status %s)", pending.InstallationID, rec.Status)
	}
	ghOwner, repo, ok := strings.Cut(pending.RepoKey, "/")
	if !ok || ghOwner == "" || repo == "" || strings.Contains(repo, "/") {
		return fmt.Errorf("ghreview post: pending record %s carries a malformed repo key %q", pendingID, pending.RepoKey)
	}
	client := GHReviewClientFor(s)
	if client == nil {
		return errors.New("ghreview post: the GitHub App is not configured on this server")
	}

	// The incremental rule: any posted stamp on any head of
	// this pull request (this record included) means a
	// summary already stands on the PR, so this pass updates
	// it instead of posting a second standing summary.
	postedBefore := pending.PostedReviewID > 0 || pending.PostedCommentID > 0
	if !postedBefore {
		for _, other := range s.host.PRPending().ForPR(pending.RepoKey, pending.Number) {
			if other.PostedReviewID > 0 || other.PostedCommentID > 0 {
				postedBefore = true
				break
			}
		}
	}

	if !postedBefore {
		reviewID, err := client.PostReview(ctx, pending.InstallationID, ghreview.ReviewRequest{
			Owner: ghOwner, Repo: repo, Number: pending.Number, CommitSHA: pending.HeadSHA,
			Summary: summary, Comments: comments, RunID: runID,
		})
		if err != nil {
			return err
		}
		if _, ok := s.host.PRPending().MarkPosted(pendingID, reviewID, 0); !ok {
			return fmt.Errorf("ghreview post: pending record %s vanished while its review was posting", pendingID)
		}
		s.host.Log().Verdict("ghapp", "review_posted", "pull request review posted", "repo", pending.RepoKey, "number", pending.Number, "head", pending.HeadSHA, "review", reviewID, "pending", pendingID)
		return nil
	}

	commentID, _, err := client.UpdateSummary(ctx, pending.InstallationID, ghOwner, repo, pending.Number, runID, summary)
	if err != nil {
		return err
	}
	reviewID := int64(0)
	if len(comments) > 0 {
		reviewID, err = client.PostReview(ctx, pending.InstallationID, ghreview.ReviewRequest{
			Owner: ghOwner, Repo: repo, Number: pending.Number, CommitSHA: pending.HeadSHA,
			Summary: summary, Comments: comments, RunID: runID,
		})
		if err != nil {
			return err
		}
	}
	if _, ok := s.host.PRPending().MarkPosted(pendingID, reviewID, commentID); !ok {
		return fmt.Errorf("ghreview post: pending record %s vanished while its summary was updating", pendingID)
	}
	s.host.Log().Verdict("ghapp", "review_summary_updated", "pull request summary updated for a new head", "repo", pending.RepoKey, "number", pending.Number, "head", pending.HeadSHA, "comment", commentID, "review", reviewID, "pending", pendingID)
	return nil
}
