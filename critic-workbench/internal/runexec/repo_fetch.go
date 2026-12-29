package runexec

import (
	"bytes"
	"context"
	"encoding/json"
	"fmt"
	"io"
	"net/http"
	"net/url"
	"strings"
	"time"

	"criticworkbench/internal/ghapp"
	"criticworkbench/internal/inventory"
	"criticworkbench/internal/store"
)

// Repo material v2 (2026-11-03, David's CorridorKey test): in v1 a
// repo run fetched the github.com web page as raw HTML, so the
// panel judged GitHub's own page chrome (head meta tags, tracking
// payloads, skeleton placeholders) and quoted markup as evidence,
// while the repository's actual content arrived buried and cut.
// A GitHub repo source now builds its material from the GitHub
// API: the repo metadata, the file tree, the README in raw
// markdown, and the LICENSE. Any failure falls back to the plain
// page fetch, and the bundle header says which path produced it,
// so the material never pretends to be what it is not.
//
// Repo material v3 (2026-11-08): v2 still handed the panel only
// file NAMES, so on a repo run the critics judged the repo's
// shape and its own description of itself, and invented the
// code they could not see (the recurring "mechanism absent"
// findings against repos whose source was never loaded). The
// bundle now also carries the bodies of source-bearing files,
// in tree order, each headed by its path, under the caps below.

// RepoAPIBase is a var so tests can point the fetcher at a local
// server.
var RepoAPIBase = "https://api.github.com"

// Caps on fetched file bodies, so the bundle stays bounded for
// the panel's section chunker: one file over the per-file cap
// is skipped whole, and once the total body budget is spent
// the remaining files are omitted and named in a truncation
// note in the bundle, never dropped silently.
const (
	RepoFileBodyCapBytes   = 256 << 10
	repoBundleBodyCapBytes = 8 << 20
)

// repoSourceExts are the file extensions whose bodies carry
// reviewable source or configuration. Anything else (images,
// archives, compiled output) never leaves GitHub.
var repoSourceExts = map[string]bool{
	".go": true, ".dart": true, ".ts": true, ".tsx": true,
	".js": true, ".jsx": true, ".py": true, ".rs": true,
	".sql": true, ".html": true, ".css": true, ".md": true,
	".json": true, ".yaml": true, ".yml": true, ".toml": true,
}

// repoVendoredSegments are the directory names whose contents
// never belong in a review bundle, wherever they sit in the
// tree: vendored dependencies, installed packages, build
// output, and the repository's own VCS internals. Their files
// wear source extensions (a vendored .go file, a built .js
// file), so the extension test alone would fetch them and
// spend the body budget on code the repo's owners did not
// write for this project.
var repoVendoredSegments = map[string]bool{
	"vendor": true, "node_modules": true, "build": true, "dist": true, ".git": true,
}

// repoFileBodyEligible reports whether a tree path's body
// belongs in the bundle: a source or config extension, or a
// Dockerfile or Makefile by name. The root README is excluded:
// it already ships in its own bundle section. So is anything
// under a vendored or generated directory (see
// repoVendoredSegments), the package manager's lockfile
// (package-lock.json is eligible by extension but is generated
// bulk, not reviewable source), and minified bundles
// (*.min.js, *.min.css), which are build output wearing a
// source extension.
func repoFileBodyEligible(path string) bool {
	for _, seg := range strings.Split(path, "/") {
		if repoVendoredSegments[seg] {
			return false
		}
	}
	base := path
	if i := strings.LastIndex(path, "/"); i >= 0 {
		base = path[i+1:]
	}
	if base == "package-lock.json" {
		return false
	}
	if lower := strings.ToLower(base); strings.HasSuffix(lower, ".min.js") || strings.HasSuffix(lower, ".min.css") {
		return false
	}
	if base == "Dockerfile" || base == "Makefile" {
		return true
	}
	if !strings.Contains(path, "/") && (strings.EqualFold(base, "README") || strings.EqualFold(base, "README.md")) {
		return false
	}
	ext := ""
	if i := strings.LastIndex(base, "."); i > 0 {
		ext = strings.ToLower(base[i:])
	}
	return repoSourceExts[ext]
}

// repoBodyLooksBinary applies the usual NUL-byte heuristic to
// the first bytes of a fetched body: an eligible extension on
// binary content does not make the content reviewable text.
func repoBodyLooksBinary(raw []byte) bool {
	n := len(raw)
	if n > 8000 {
		n = 8000
	}
	return bytes.IndexByte(raw[:n], 0) >= 0
}

// repoContentsPath builds the API path for one file's raw
// contents at a ref, escaping each path segment.
func repoContentsPath(owner, repo, path, ref string) string {
	segs := strings.Split(path, "/")
	for i, s := range segs {
		segs[i] = url.PathEscape(s)
	}
	p := "/repos/" + owner + "/" + repo + "/contents/" + strings.Join(segs, "/")
	if ref != "" {
		p += "?ref=" + url.QueryEscape(ref)
	}
	return p
}

// parseGitHubRepo extracts owner and repo from a github.com repo
// root address. Deeper paths (a file, an issue) are not a repo
// root and return ok=false, leaving the plain fetch in charge.
func parseGitHubRepo(rawURL string) (string, string, bool) {
	owner, repo, _, ok := ParseGitHubRepoRef(rawURL)
	return owner, repo, ok
}

// parseGitHubRepoRef is parseGitHubRepo plus the optional ref a
// repo source carries as an @ref suffix on the repo segment (the
// MCP critic tools append it; see withRef). GitHub repo names
// never contain "@", so the first "@" in the segment is the
// split. A ref containing a slash makes the path three segments
// and stops being a repo root; that shape is a known v1 limit.
func ParseGitHubRepoRef(rawURL string) (string, string, string, bool) {
	u, err := url.Parse(strings.TrimSpace(rawURL))
	if err != nil || !isGitHubHost(u.Hostname()) || u.Hostname() != "github.com" {
		return "", "", "", false
	}
	parts := strings.Split(strings.Trim(u.Path, "/"), "/")
	if len(parts) != 2 || parts[0] == "" || parts[1] == "" {
		return "", "", "", false
	}
	repo, ref := parts[1], ""
	if i := strings.Index(repo, "@"); i >= 0 {
		repo, ref = repo[:i], repo[i+1:]
	}
	repo = strings.TrimSuffix(repo, ".git")
	if repo == "" {
		return "", "", "", false
	}
	return parts[0], repo, ref, true
}

// fetchRepoBundle builds the review material for a GitHub repo
// from the API. ref names the branch, tag, or commit to judge;
// empty means the repo's default branch. scope is a validated
// folder prefix (see validateSourcePath): when it is set, the
// bundle covers only the tree under that prefix, so a large
// repo can be judged as several per-folder runs under the
// per-run token cap. The root README and LICENSE sections are
// unscoped material and ship only on an unscoped run; a README
// inside the scope arrives through the file contents like any
// other file there.
//
// Auth precedence (GitHub App add-on, 2026-11-07, TODO T-H.12):
// the calling tenant's GitHub App installation token first (see
// appAuthForRepo for the tenant wall), then the per-user GitHub
// token when one is stored, then anonymous. When the app is
// configured and the repo cannot be read through any of them, its
// metadata 404 becomes the typed not-installed refusal: terminal,
// naming the fix, never a fallback scrape of the repo page (a
// private repo's 404 page is not material).
func (e *Engine) fetchRepoBundle(ctx context.Context, wbOwner, owner, repo, ref, userID, scope string) (string, *store.RouteInventory, error) {
	ctx, cancel := context.WithTimeout(ctx, e.cfg.RequestTimeout())
	defer cancel()
	client := &http.Client{Timeout: e.cfg.RequestTimeout()}
	auth := e.AppAuthForRepo(ctx, wbOwner, owner, repo)
	if auth == "" && userID != "" {
		auth = e.h().GitHubAuthHeader(ctx, userID)
	}
	get := func(path, accept string) ([]byte, int, error) {
		req, err := http.NewRequestWithContext(ctx, http.MethodGet, RepoAPIBase+path, nil)
		if err != nil {
			return nil, 0, err
		}
		req.Header.Set("User-Agent", "cortex-critic-workbench/1")
		req.Header.Set("Accept", accept)
		if auth != "" {
			req.Header.Set("Authorization", auth)
		}
		resp, err := client.Do(req)
		if err != nil {
			return nil, 0, err
		}
		defer resp.Body.Close()
		raw, err := io.ReadAll(io.LimitReader(resp.Body, 4<<20))
		if err != nil {
			return nil, resp.StatusCode, err
		}
		return raw, resp.StatusCode, nil
	}

	metaRaw, status, err := get("/repos/"+owner+"/"+repo, "application/vnd.github+json")
	if err != nil {
		return "", nil, fmt.Errorf("repo metadata: %w", err)
	}
	if status < 200 || status > 299 {
		if status == http.StatusNotFound && e.h().GHApp() != nil {
			// With the app configured, an unreadable repo is a
			// private repo the calling account cannot reach
			// through it (or one that does not exist): the clean
			// refusal names the fix either way, and no fallback
			// scrape of the 404 page may stand in for material.
			return "", nil, &ghapp.NotInstalledError{Owner: owner, Repo: repo}
		}
		return "", nil, fmt.Errorf("repo metadata: status %d", status)
	}
	var meta struct {
		FullName      string `json:"full_name"`
		Description   string `json:"description"`
		DefaultBranch string `json:"default_branch"`
		License       *struct {
			SPDXID string `json:"spdx_id"`
		} `json:"license"`
	}
	if err := json.Unmarshal(metaRaw, &meta); err != nil {
		return "", nil, fmt.Errorf("repo metadata: %w", err)
	}
	if meta.DefaultBranch == "" {
		meta.DefaultBranch = "main"
	}
	branch := ref
	if branch == "" {
		branch = meta.DefaultBranch
	}

	var b strings.Builder
	fmt.Fprintf(&b, "# Repository bundle: %s/%s\n", owner, repo)
	b.WriteString("Fetched from the GitHub API. The files below are the repository's own content.\n\n")
	if scope != "" {
		fmt.Fprintf(&b, "Scope: only files under %s/ are included in this bundle.\n", scope)
	}
	if meta.Description != "" {
		fmt.Fprintf(&b, "Description: %s\n", meta.Description)
	}
	fmt.Fprintf(&b, "Default branch: %s\n", meta.DefaultBranch)
	if ref != "" {
		fmt.Fprintf(&b, "Judged ref: %s\n", ref)
	}
	if meta.License != nil && meta.License.SPDXID != "" {
		fmt.Fprintf(&b, "License (repository metadata): %s\n", meta.License.SPDXID)
	}
	b.WriteString("\n")

	// File tree: the names show the panel the repo's real shape
	// (tests, CI, scripts); the source-bearing bodies follow in
	// their own section below the LICENSE.
	var bodyCandidates []string
	var inv *store.RouteInventory
	if treeRaw, tstatus, terr := get("/repos/"+owner+"/"+repo+"/git/trees/"+branch+"?recursive=1", "application/vnd.github+json"); terr == nil && tstatus >= 200 && tstatus <= 299 {
		var tree struct {
			Tree []struct {
				Path string `json:"path"`
				Type string `json:"type"`
			} `json:"tree"`
			Truncated bool `json:"truncated"`
		}
		if json.Unmarshal(treeRaw, &tree) == nil && len(tree.Tree) > 0 {
			// Inventory pass (T-H.21 item 4): census every blob
			// in the tree for the language/kind router. This is
			// a separate loop from the display listing below so
			// the display cap's break can never stop collection
			// and bias the census. Scope filtering decides
			// inclusion only; the full repo-relative paths go
			// to Build, because detection reads segments
			// anywhere in the path. The fetch-side vendored set
			// is applied here as well as inside Build, because
			// Build does not know about build/dist.
			var inventoryPaths []string
			for _, e := range tree.Tree {
				if e.Type != "blob" {
					continue
				}
				if scope != "" && !strings.HasPrefix(e.Path, scope+"/") {
					continue
				}
				vendored := false
				for _, seg := range strings.Split(e.Path, "/") {
					if repoVendoredSegments[seg] {
						vendored = true
						break
					}
				}
				if vendored {
					continue
				}
				inventoryPaths = append(inventoryPaths, e.Path)
			}
			inv = inventory.Build(inventoryPaths)
			b.WriteString("## Repository files\n")
			n := 0
			for _, e := range tree.Tree {
				if e.Type != "blob" {
					continue
				}
				// A scoped bundle lists only the scoped tree:
				// the prefix must end on a segment boundary,
				// so a scope of "web" never pulls "web-old/".
				// The listing cap counts entries inside the
				// scope, not the whole repo.
				if scope != "" && !strings.HasPrefix(e.Path, scope+"/") {
					continue
				}
				if n >= 500 {
					b.WriteString("- (file list truncated at 500 entries)\n")
					break
				}
				fmt.Fprintf(&b, "- %s\n", e.Path)
				if repoFileBodyEligible(e.Path) {
					bodyCandidates = append(bodyCandidates, e.Path)
				}
				n++
			}
			b.WriteString("\n")
		}
	}

	// The root README and LICENSE sections are unscoped
	// material: a scoped bundle covers only its own tree, and
	// a README inside the scope arrives through the file
	// contents below like any other file there.
	if scope == "" {
		// README in raw markdown: the repo's primary document, and
		// the surface most claims live on. An explicit ref reads the
		// README at that ref; without one the API serves the default
		// branch, exactly as before.
		readmePath := "/repos/" + owner + "/" + repo + "/readme"
		if ref != "" {
			readmePath += "?ref=" + url.QueryEscape(ref)
		}
		readmeRaw, rstatus, rerr := get(readmePath, "application/vnd.github.raw+json")
		if rerr != nil {
			return "", nil, fmt.Errorf("repo readme: %w", rerr)
		}
		if rstatus < 200 || rstatus > 299 {
			return "", nil, fmt.Errorf("repo readme: status %d", rstatus)
		}
		b.WriteString("## README.md\n")
		b.Write(readmeRaw)
		b.WriteString("\n\n")

		// LICENSE text when the repo carries one at its root: license
		// claims cannot be verified against a file that was not loaded.
		licPath := "/repos/" + owner + "/" + repo + "/contents/LICENSE"
		if ref != "" {
			licPath += "?ref=" + url.QueryEscape(ref)
		}
		if licRaw, lstatus, lerr := get(licPath, "application/vnd.github.raw+json"); lerr == nil && lstatus >= 200 && lstatus <= 299 {
			text := string(licRaw)
			if len(text) > 6000 {
				text = text[:6000] + "\n(license text truncated at 6000 characters)\n"
			}
			b.WriteString("## LICENSE\n")
			b.WriteString(text)
			b.WriteString("\n")
		}
	}

	// File bodies, in tree order, each headed by its path so an
	// evidence quote can name the file it came from. A body that
	// fails to load never fails the bundle; oversize and binary
	// files are skipped and said so; files the total budget
	// cannot fit are omitted and named in the truncation note.
	bodyFiles, bodyBytes := 0, 0
	if len(bodyCandidates) > 0 {
		var fb strings.Builder
		var capOmitted, skipped []string
		for _, p := range bodyCandidates {
			raw, st, ferr := get(repoContentsPath(owner, repo, p, branch), "application/vnd.github.raw+json")
			if ferr != nil || st < 200 || st > 299 {
				continue
			}
			switch {
			case len(raw) > RepoFileBodyCapBytes:
				skipped = append(skipped, p+" (over the per-file size cap)")
				continue
			case repoBodyLooksBinary(raw):
				skipped = append(skipped, p+" (binary content)")
				continue
			case bodyBytes+len(raw) > repoBundleBodyCapBytes:
				capOmitted = append(capOmitted, p)
				continue
			}
			fmt.Fprintf(&fb, "### %s\n", p)
			fb.Write(raw)
			if len(raw) == 0 || raw[len(raw)-1] != '\n' {
				fb.WriteString("\n")
			}
			fb.WriteString("\n")
			bodyBytes += len(raw)
			bodyFiles++
		}
		if bodyFiles > 0 || len(capOmitted) > 0 || len(skipped) > 0 {
			b.WriteString("## File contents\n")
			b.WriteString(fb.String())
			if len(capOmitted) > 0 {
				fmt.Fprintf(&b, "(File contents truncated: the total body budget of %d bytes was reached; %d file(s) omitted: %s.)\n", repoBundleBodyCapBytes, len(capOmitted), strings.Join(capOmitted, ", "))
			}
			if len(skipped) > 0 {
				fmt.Fprintf(&b, "(Files skipped: %s.)\n", strings.Join(skipped, ", "))
			}
			b.WriteString("\n")
		}
	}

	e.log.Info("runs", "repo_bundle_built", "repo material built from the GitHub API",
		"owner", owner+"/"+repo, "scope", scope, "bytes", b.Len(), "body_files", bodyFiles, "body_bytes", bodyBytes, "at", time.Now().UTC().Format(time.RFC3339))
	return b.String(), inv, nil
}

// fetchRunMaterial produces the material for a url or repo run:
// a GitHub repo address gets the API bundle, everything else the
// plain fetch. A bundle failure falls back to the plain fetch of
// the same address, logged, never silent. scope reaches only the
// repo bundle; every other source shape ignores it, exactly as
// it ignores a ref.
// appAuthForRepo resolves the server's GitHub App auth for one
// repo fetch, multi-tenant (David's design note, 2026-11-07):
// the repo's installation is looked up as the app, and a token is
// minted only when that installation is bound and active for the
// calling account (wbOwner). An installation bound to another
// tenant, a suspended or revoked one, and a repo with no
// installation at all all answer no auth here; the caller's other
// paths (per-user token, anonymous) still run, and the bundle's
// metadata step turns an unreachable private repo into the clean
// not-installed refusal. When no installation registry is wired
// (direct test constructions), any installation the app can see
// resolves: the pre-multi-tenant behavior.
func (e *Engine) AppAuthForRepo(ctx context.Context, wbOwner, owner, repo string) string {
	if e.h().GHApp() == nil {
		return ""
	}
	installationID, err := e.h().GHApp().InstallationID(ctx, owner, repo)
	if err != nil {
		if !ghapp.IsNotInstalled(err) {
			e.log.Warn("runs", "ghapp_lookup_failed", "GitHub App installation lookup failed; the other auth paths still apply", "repo", owner+"/"+repo, "error", err.Error())
		}
		return ""
	}
	if e.h().GHInstall() != nil && !e.h().GHInstall().HasActive(wbOwner, installationID) {
		e.log.Refuse("runs", "ghapp_installation_not_bound", "the repo's GitHub App installation is not connected and active for the calling account; no app token was minted", "repo", owner+"/"+repo, "owner", wbOwner, "installation", installationID)
		return ""
	}
	token, terr := e.h().GHApp().TokenForInstallation(ctx, installationID)
	if terr != nil {
		e.log.Warn("runs", "ghapp_token_failed", "GitHub App token mint failed; the other auth paths still apply", "repo", owner+"/"+repo, "error", terr.Error())
		return ""
	}
	return "Bearer " + token
}

func (e *Engine) fetchRunMaterial(wbOwner, sourceType, source, userID, scope string) (string, *store.RouteInventory, error) {
	if owner, repo, ref, ok := ParseGitHubRepoRef(source); ok {
		bundle, inv, err := e.fetchRepoBundle(context.Background(), wbOwner, owner, repo, ref, userID, scope)
		if err == nil {
			return bundle, inv, nil
		}
		if ghapp.IsNotInstalled(err) {
			// Terminal by design: the app is the private-repo
			// path, and a fallback page fetch would hand the
			// panel a 404 page as if it were the repo.
			return "", nil, err
		}
		e.log.Warn("runs", "repo_bundle_fallback", "repo bundle failed; falling back to the page fetch",
			"source", source, "error", err.Error())
	}
	text, err := e.fetchTextFor(source, userID)
	if err != nil {
		return "", nil, err
	}
	return text, nil, nil
}
