package runexec

// diff_fetch.go fetches one change from the GitHub API for a
// diff run (TODO T-H.22 wave 3): a pull request's diff, or
// the diff between two commits, plus the changed files'
// contents at the head commit. Auth follows the bundle
// fetch's precedence exactly (repo_fetch.go): the calling
// tenant's GitHub App installation token first, then the
// per-user stored GitHub token, then anonymous. The
// credential rides only in the Authorization header, never
// in a logged value.
//
// Caps are refusals, never silent truncations: a diff over
// the cap fails the fetch with plain words, and a file body
// over the bundle fetcher's per-file cap is left out of the
// material and named as missing by the material builder.

import (
	"context"
	"encoding/json"
	"fmt"
	"io"
	"net/http"
	"net/url"
	"strings"
)

// diffCapBytes caps one fetched diff. A change bigger than
// this is a whole-repo review wearing a diff's clothes; the
// run refuses it in plain words instead of judging a
// silently cut change.
const diffCapBytes = 1 << 20

// githubAPIAuth resolves the Authorization header value for
// one repo's API calls with the bundle fetch's precedence:
// app token for the calling tenant, else the user's stored
// token, else empty (anonymous).
func (e *Engine) githubAPIAuth(ctx context.Context, wbOwner, userID, owner, repo string) string {
	if auth := e.AppAuthForRepo(ctx, wbOwner, owner, repo); auth != "" {
		return auth
	}
	if userID != "" {
		return e.h().GitHubAuthHeader(ctx, userID)
	}
	return ""
}

// githubAPIGet performs one GET against the GitHub API base
// (RepoAPIBase, the same seam the bundle fetcher uses) and
// returns the body, bounded by limit bytes of reading plus
// one, so the caller can tell an at-cap body from an
// over-cap one.
func (e *Engine) githubAPIGet(ctx context.Context, path, accept, auth string, limit int64) ([]byte, int, error) {
	ctx, cancel := context.WithTimeout(ctx, e.cfg.RequestTimeout())
	defer cancel()
	req, err := http.NewRequestWithContext(ctx, http.MethodGet, RepoAPIBase+path, nil)
	if err != nil {
		return nil, 0, err
	}
	req.Header.Set("User-Agent", "cortex-critic-workbench/1")
	req.Header.Set("Accept", accept)
	if auth != "" {
		req.Header.Set("Authorization", auth)
	}
	client := &http.Client{Timeout: e.cfg.RequestTimeout()}
	resp, err := client.Do(req)
	if err != nil {
		return nil, 0, err
	}
	defer resp.Body.Close()
	raw, err := io.ReadAll(io.LimitReader(resp.Body, limit+1))
	if err != nil {
		return nil, resp.StatusCode, err
	}
	return raw, resp.StatusCode, nil
}

// fetchPullRequestDiff returns a pull request's unified
// diff and its head and base commit SHAs. The SHAs come
// from the JSON form of the same endpoint; the diff comes
// from the diff media type. An over-cap diff is a plain
// error: the run refuses, it never judges a cut change.
func (e *Engine) fetchPullRequestDiff(ctx context.Context, wbOwner, userID, owner, repo string, number int) (diffText string, headSHA, baseSHA string, err error) {
	auth := e.githubAPIAuth(ctx, wbOwner, userID, owner, repo)
	prPath := fmt.Sprintf("/repos/%s/%s/pulls/%d", owner, repo, number)
	raw, status, err := e.githubAPIGet(ctx, prPath, "application/vnd.github+json", auth, 1<<20)
	if err != nil {
		return "", "", "", fmt.Errorf("pull request %d: %w", number, err)
	}
	if status < 200 || status > 299 {
		return "", "", "", fmt.Errorf("pull request %d: status %d", number, status)
	}
	var pr struct {
		Head struct {
			SHA string `json:"sha"`
		} `json:"head"`
		Base struct {
			SHA string `json:"sha"`
		} `json:"base"`
	}
	if err := json.Unmarshal(raw, &pr); err != nil {
		return "", "", "", fmt.Errorf("pull request %d: %w", number, err)
	}
	diffRaw, status, err := e.githubAPIGet(ctx, prPath, "application/vnd.github.diff", auth, diffCapBytes)
	if err != nil {
		return "", "", "", fmt.Errorf("pull request %d diff: %w", number, err)
	}
	if status < 200 || status > 299 {
		return "", "", "", fmt.Errorf("pull request %d diff: status %d", number, status)
	}
	if len(diffRaw) > diffCapBytes {
		return "", "", "", fmt.Errorf("the diff for pull request %d is over the %d byte cap; review it as a full repo run or split the change", number, diffCapBytes)
	}
	return string(diffRaw), pr.Head.SHA, pr.Base.SHA, nil
}

// fetchCommitRangeDiff returns the unified diff between
// two refs and their resolved commit SHAs. Each ref is
// resolved to a commit first, so the compare runs between
// pinned commits and the record can name them exactly.
func (e *Engine) fetchCommitRangeDiff(ctx context.Context, wbOwner, userID, owner, repo, base, head string) (diffText string, headSHA, baseSHA string, err error) {
	auth := e.githubAPIAuth(ctx, wbOwner, userID, owner, repo)
	resolve := func(ref string) (string, error) {
		raw, status, err := e.githubAPIGet(ctx, "/repos/"+owner+"/"+repo+"/commits/"+url.PathEscape(ref), "application/vnd.github+json", auth, 1<<20)
		if err != nil {
			return "", fmt.Errorf("commit %s: %w", ref, err)
		}
		if status < 200 || status > 299 {
			return "", fmt.Errorf("commit %s: status %d", ref, status)
		}
		var c struct {
			SHA string `json:"sha"`
		}
		if err := json.Unmarshal(raw, &c); err != nil {
			return "", fmt.Errorf("commit %s: %w", ref, err)
		}
		if c.SHA == "" {
			return "", fmt.Errorf("commit %s: the API named no commit", ref)
		}
		return c.SHA, nil
	}
	baseSHA, err = resolve(base)
	if err != nil {
		return "", "", "", err
	}
	headSHA, err = resolve(head)
	if err != nil {
		return "", "", "", err
	}
	comparePath := "/repos/" + owner + "/" + repo + "/compare/" + url.PathEscape(baseSHA) + "..." + url.PathEscape(headSHA)
	diffRaw, status, err := e.githubAPIGet(ctx, comparePath, "application/vnd.github.diff", auth, diffCapBytes)
	if err != nil {
		return "", "", "", fmt.Errorf("compare %s...%s: %w", base, head, err)
	}
	if status < 200 || status > 299 {
		return "", "", "", fmt.Errorf("compare %s...%s: status %d", base, head, status)
	}
	if len(diffRaw) > diffCapBytes {
		return "", "", "", fmt.Errorf("the diff between %s and %s is over the %d byte cap; review it as a full repo run or split the change", base, head, diffCapBytes)
	}
	return string(diffRaw), headSHA, baseSHA, nil
}

// fetchRepoFileAtRef returns one file's raw body at a ref
// through the contents endpoint, under the bundle fetcher's
// per-file cap (RepoFileBodyCapBytes). An over-cap or
// unreadable file is an error the material builder turns
// into a named omission, never a silent gap.
func (e *Engine) fetchRepoFileAtRef(ctx context.Context, wbOwner, userID, owner, repo, path, ref string) (string, error) {
	auth := e.githubAPIAuth(ctx, wbOwner, userID, owner, repo)
	raw, status, err := e.githubAPIGet(ctx, repoContentsPath(owner, repo, path, ref), "application/vnd.github.raw+json", auth, RepoFileBodyCapBytes)
	if err != nil {
		return "", fmt.Errorf("file %s: %w", path, err)
	}
	if status < 200 || status > 299 {
		return "", fmt.Errorf("file %s: status %d", path, status)
	}
	if len(raw) > RepoFileBodyCapBytes {
		return "", fmt.Errorf("file %s is over the %d byte per-file cap", path, RepoFileBodyCapBytes)
	}
	if repoBodyLooksBinary(raw) {
		return "", fmt.Errorf("file %s is binary content", path)
	}
	return string(raw), nil
}

// shortSHA shortens a commit SHA for headings: the first
// 12 characters, or the whole value when it is shorter.
func ShortSHA(sha string) string {
	sha = strings.TrimSpace(sha)
	if len(sha) > 12 {
		return sha[:12]
	}
	return sha
}
