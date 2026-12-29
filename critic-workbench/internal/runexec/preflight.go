package runexec

import (
	"context"
	"strings"
	"time"

	"criticworkbench/internal/ghapp"
)

// Preflight guard (TODO T-H.17e, the govctl guard and
// doctor pattern): a run whose repo the owner's GitHub
// App installation does not cover is refused AT CREATION
// with the same plain reason the fetch would have died
// with seconds later, before a record exists and before
// any panel time is spent. Three outcomes per repo:
// covered (an installation exists and is bound active
// for the owner), refused (an installation exists but is
// not the owner's, or GitHub states the app is not
// installed on the repo), or unchecked (no app configured,
// or the coverage check itself failed: the fetch path's
// own refusal still guards the run, and preflight must
// never invent a refusal the fetch would not make).
// Walker and model health are warnings on the diag
// channel only, for the same reason.

// repoCoverageCheck is the preflight seam; tests replace it.
// RepoCoverageCheck is the repo coverage seam.
var RepoCoverageCheck = func(e *Engine, owner, repoOwner, repo string) (covered bool, refuse bool) {
	if e.h().GHApp() == nil {
		return false, false
	}
	ctx, cancel := context.WithTimeout(context.Background(), 10*time.Second)
	defer cancel()
	id, err := e.h().GHApp().InstallationID(ctx, repoOwner, repo)
	if err != nil {
		if ghapp.IsNotInstalled(err) {
			return false, true
		}
		e.log.Warn("runs", "preflight_coverage_unchecked", "GitHub App coverage check failed; the fetch guard still applies", "owner", owner, "repo", repoOwner+"/"+repo, "error", err.Error())
		return false, false
	}
	if e.h().GHInstall() != nil && !e.h().GHInstall().HasActive(owner, id) {
		return false, true
	}
	return true, false
}

// preflightRun refuses run creation when a repo source
// (primary or companion) fails the coverage guard. The
// error returned is the fetch path's own NotInstalledError,
// so handleCreateRun and the MCP path word it exactly like
// the fetch refusal.
func (e *Engine) PreflightRun(owner, sourceType, source, companionType, companionSource string) error {
	for _, pair := range [][2]string{{sourceType, source}, {companionType, companionSource}} {
		if pair[0] != "repo" {
			continue
		}
		repoOwner, repo, _, ok := ParseGitHubRepoRef(strings.TrimSpace(pair[1]))
		if !ok {
			// A bare owner/repo slug names the same repo;
			// run creation normalizes slugs to addresses
			// before this point, but the guard accepts both
			// shapes so it can never be dodged by form.
			parts := strings.Split(strings.Trim(strings.TrimSpace(pair[1]), "/"), "/")
			if len(parts) == 2 && parts[0] != "" && parts[1] != "" && !strings.Contains(parts[0], ".") && !strings.Contains(parts[1], " ") {
				repoOwner, repo, ok = parts[0], strings.TrimSuffix(parts[1], ".git"), true
				if i := strings.Index(repo, "@"); i >= 0 {
					repo = repo[:i]
				}
			}
		}
		if !ok {
			continue
		}
		if _, refuse := RepoCoverageCheck(e, owner, repoOwner, repo); refuse {
			e.log.Refuse("runs", "run_preflight_refused", "run create refused at preflight: the GitHub App does not cover this repo for the calling account", "owner", owner, "repo", repoOwner+"/"+repo)
			return &ghapp.NotInstalledError{Owner: repoOwner, Repo: repo}
		}
	}
	return nil
}
