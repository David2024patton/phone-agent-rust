package ghdoors

// Pull request review intake (TODO T-H.22, wave 5a): the
// signed GitHub webhook also carries pull_request and push
// events. A handled pull_request delivery (opened,
// synchronize, reopened) becomes a pending review record in
// internal/prpending; a push is recorded the same way with
// number 0. The webhook starts NO panel run in this wave: it
// is authenticated intake plus the pending record, and the
// diff run engine consumes the records next.
//
// The tenant wall is the same one repo fetches use, in the
// same order: the delivery must verify under the app's
// webhook secret (the signed handler in ghapp_api.go checks
// it before this code ever runs), the installation must be
// bound to a workbench account as a CODE (read app) record,
// the record must be active, and the repo must be inside the
// installation's covered set. Unknown installations, results
// app installations, suspended records, and uncovered repos
// are all answered 200 and ignored: GitHub retries non-200
// answers, and none of those states is an error.

import (
	"context"
	"encoding/json"
	"strings"
	"time"

	"criticworkbench/internal/ghinstall"
	"criticworkbench/internal/prpending"
)

// prWebhookEnvelope is the slice of a pull_request or push
// delivery the intake acts on. The existing webhookEnvelope
// in ghapp_api.go still verifies the installation id before
// dispatch; this envelope reads the event's own fields.
type prWebhookEnvelope struct {
	Action      string `json:"action"`
	Number      int    `json:"number"`
	Ref         string `json:"ref"`
	Before      string `json:"before"`
	After       string `json:"after"`
	PullRequest *struct {
		Number int `json:"number"`
		Head   struct {
			SHA string `json:"sha"`
			Ref string `json:"ref"`
		} `json:"head"`
		Base struct {
			SHA string `json:"sha"`
			Ref string `json:"ref"`
		} `json:"base"`
	} `json:"pull_request"`
	Repository struct {
		FullName string `json:"full_name"`
	} `json:"repository"`
	Installation struct {
		ID int64 `json:"id"`
	} `json:"installation"`
	HeadCommit *struct {
		ID string `json:"id"`
	} `json:"head_commit"`
}

// ghReviewRepoCovered is the coverage seam for webhook
// intake; tests replace it. The default asks GitHub, with the
// installation's own token, which repos the installation can
// reach (the ghinstall model: membership is resolved live,
// never cached on the record). With no app minter wired there
// is no live answer, so the check falls back to the record's
// GitHub account: a repo under the installation's own account
// login is covered, anything else is not. A failed live check
// answers not covered (fail closed): an intake we cannot
// verify coverage for starts nothing.
var GHReviewRepoCovered = ghReviewCoverageDefault

// ghReviewCoverageDefault is the production coverage check
// behind the seam above.
func ghReviewCoverageDefault(s *Service, ctx context.Context, rec ghinstall.Record, repoKey string) bool {
	if s.host.GHApp() != nil {
		repos, err := s.host.GHApp().Repositories(ctx, rec.InstallationID)
		if err != nil {
			s.host.Log().Warn("ghapp", "webhook_coverage_unchecked", "webhook coverage check failed; the delivery is ignored", "installation", rec.InstallationID, "repo", repoKey, "error", err.Error())
			return false
		}
		for _, full := range repos {
			if strings.EqualFold(full, repoKey) {
				return true
			}
		}
		return false
	}
	return DefaultCoverageLoginFallback(s, rec, repoKey)
}

// defaultCoverageLoginFallback is the no-minter coverage
// rule: a repo under the installation's own GitHub account
// login is covered, anything else is not.
func DefaultCoverageLoginFallback(s *Service, rec ghinstall.Record, repoKey string) bool {
	ownerPart, _, ok := strings.Cut(repoKey, "/")
	return ok && ownerPart != "" && strings.EqualFold(ownerPart, rec.GitHubLogin)
}

// recordWebhookPRPush is the signed handler's entry for
// pull_request and push events. It never fails the delivery:
// every outcome is a 200 from the caller, with the decision
// (recorded, deduped, ignored, and why) on the diag channel.
func (s *Service) RecordWebhookPRPush(event string, body []byte) {
	var env prWebhookEnvelope
	if err := json.Unmarshal(body, &env); err != nil {
		s.host.Log().Info("ghapp", "webhook_pr_ignored", "pull request event ignored: unreadable delivery", "event", event)
		return
	}
	repoKey := strings.ToLower(strings.TrimSpace(env.Repository.FullName))
	if repoKey == "" {
		s.host.Log().Info("ghapp", "webhook_pr_ignored", "pull request event ignored: the delivery names no repository", "event", event, "action", env.Action)
		return
	}
	rec, ok := s.GHInstallGetForWebhook(env.Installation.ID)
	if !ok {
		s.host.Log().Info("ghapp", "webhook_pr_ignored", "pull request event ignored: the installation is not connected to any workbench account", "event", event, "installation", env.Installation.ID, "repo", repoKey)
		return
	}
	if rec.KindOf() != ghinstall.KindCode {
		s.host.Log().Info("ghapp", "webhook_pr_ignored", "pull request event ignored: the installation belongs to the results app, not the read app", "event", event, "installation", env.Installation.ID, "repo", repoKey)
		return
	}
	if rec.Status != ghinstall.StatusActive {
		s.host.Log().Info("ghapp", "webhook_pr_ignored", "pull request event ignored: the installation is not active", "event", event, "installation", env.Installation.ID, "repo", repoKey, "status", rec.Status)
		return
	}
	ctx, cancel := context.WithTimeout(context.Background(), 15*time.Second)
	defer cancel()
	if !GHReviewRepoCovered(s, ctx, rec, repoKey) {
		s.host.Log().Info("ghapp", "webhook_pr_ignored", "pull request event ignored: the repo is not in the installation's covered set", "event", event, "installation", env.Installation.ID, "repo", repoKey)
		return
	}

	var pending prpending.Record
	switch event {
	case "pull_request":
		switch env.Action {
		case "opened", "synchronize", "reopened":
		default:
			s.host.Log().Info("ghapp", "webhook_pr_ignored", "pull request action noted, not acted on", "event", event, "action", env.Action, "repo", repoKey)
			return
		}
		if env.PullRequest == nil {
			s.host.Log().Info("ghapp", "webhook_pr_ignored", "pull request event ignored: the delivery carries no pull request", "event", event, "repo", repoKey)
			return
		}
		number := env.PullRequest.Number
		if number <= 0 {
			number = env.Number
		}
		pending = prpending.Record{
			Owner: rec.Owner, InstallationID: rec.InstallationID, RepoKey: repoKey,
			Number: number, HeadSHA: env.PullRequest.Head.SHA, BaseSHA: env.PullRequest.Base.SHA,
			Action: env.Action,
		}
	case "push":
		head := env.After
		if head == "" && env.HeadCommit != nil {
			head = env.HeadCommit.ID
		}
		pending = prpending.Record{
			Owner: rec.Owner, InstallationID: rec.InstallationID, RepoKey: repoKey,
			Number: 0, HeadSHA: head, BaseSHA: env.Before,
			Action: "push",
		}
	default:
		return
	}
	if pending.HeadSHA == "" {
		s.host.Log().Info("ghapp", "webhook_pr_ignored", "pull request event ignored: the delivery names no head commit", "event", event, "action", env.Action, "repo", repoKey, "number", pending.Number)
		return
	}
	if s.host.PRPending() == nil {
		s.host.Log().Refuse("ghapp", "webhook_pr_no_store", "pull request intake refused: the pending review store is not wired on this server", "event", event, "repo", repoKey, "number", pending.Number)
		return
	}
	stored, created, err := s.host.PRPending().Upsert(pending)
	if err != nil {
		s.host.Log().Error("ghapp", "webhook_pr_record_failed", "pending review record could not be stored", "event", event, "repo", repoKey, "number", pending.Number, "error", err.Error())
		return
	}
	if !created {
		s.host.Log().Info("ghapp", "webhook_pr_duplicate", "pull request delivery already recorded; nothing changed", "repo", repoKey, "number", pending.Number, "action", pending.Action, "head", pending.HeadSHA, "pending", stored.ID)
		return
	}
	s.host.Log().Info("ghapp", "webhook_pr_recorded", "pull request review intake recorded", "repo", repoKey, "number", pending.Number, "action", pending.Action, "head", pending.HeadSHA, "pending", stored.ID, "owner", rec.Owner)
}

// ghinstallGetForWebhook reads the installation record for a
// delivery, tolerating an unwired registry in direct test
// constructions (an unwired registry knows no installations,
// so every delivery is unknown and ignored).
func (s *Service) GHInstallGetForWebhook(installationID int64) (ghinstall.Record, bool) {
	if s.host.GHInstall() == nil || installationID <= 0 {
		return ghinstall.Record{}, false
	}
	return s.host.GHInstall().Get(installationID)
}
