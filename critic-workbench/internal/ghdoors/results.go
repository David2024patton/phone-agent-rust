package ghdoors

// Results filing (TODO T-H.14, David's order 2026-11-07): when
// a run finishes, its full report is filed into a results
// repo on the run owner's own GitHub account, through a
// SECOND GitHub App (the write app), separate from the
// read-only app that fetches code repos.
//
// The wall, enforced here and pinned by tests:
//   - A write token is minted only from the results app
//     credentials (s.host.ResultsGHApp()) and only for an installation
//     recorded as a RESULTS installation for the run's owner.
//   - Before any GitHub call, the filer asserts the target is
//     exactly that record's verified repo. The record's repo
//     is the only repo string the filer ever uses; nothing in
//     the run, the request, or the material can name a target.
//   - The read app's minter is never referenced here, and the
//     results minter is never referenced by the fetch side.
//
// Filing is one Git Data API commit per run: report.md and
// findings.md under <target-slug>/<date>-<run-id>/, plus the
// INDEX.md line at the repo root, newest first. The run
// record carries the filed repo, folder, and commit; the
// commit stamp doubles as the filed flag, so refiling a run
// is a no-op. A filing failure is a diag line with the run
// id; it never fails or blocks the run, and the results
// email (sent after filing) falls back to the workbench link.

import (
	"context"
	"encoding/json"
	"errors"
	"fmt"
	"net/http"
	"regexp"
	"sort"
	"strings"
	"time"

	"criticworkbench/internal/export"
	"criticworkbench/internal/ghapp"
	"criticworkbench/internal/ghinstall"
	"criticworkbench/internal/ghwrite"
	"criticworkbench/internal/store"
	"criticworkbench/internal/webapi"
)

// ResultsAPIBase is a var so tests can point filing at a
// local GitHub stub, mirroring repoAPIBase on the fetch side.
var ResultsAPIBase = "https://api.github.com"

// --- Connect flow -------------------------------------------------

// handleBindResultsInstallation connects the caller's one
// results repo: the server verifies the installation with
// GitHub AS THE RESULTS APP (an installation of the read app
// simply does not exist under this app's identity, which is
// the wrong-app refusal), verifies the claimed repo is inside
// the installation, and only then records the bind.
func (s *Service) HandleBindResultsInstallation(w http.ResponseWriter, r *http.Request) {
	user, err := s.host.AuthenticateUser(r)
	if err != nil {
		webapi.WriteAPIError(w, http.StatusUnauthorized, "", "unauthorized")
		return
	}
	if s.host.ResultsGHApp() == nil {
		webapi.WriteAPIError(w, http.StatusServiceUnavailable, "", "the results GitHub App is not configured on this server yet")
		return
	}
	var body struct {
		InstallationID int64  `json:"installation_id"`
		Repo           string `json:"repo"`
	}
	if err := json.NewDecoder(http.MaxBytesReader(w, r.Body, 1<<20)).Decode(&body); err != nil || body.InstallationID <= 0 {
		webapi.WriteAPIError(w, http.StatusBadRequest, "", "send the installation_id GitHub gave when you installed the results app, and the repo you installed it on")
		return
	}
	repo := strings.TrimSpace(body.Repo)
	parts := strings.Split(repo, "/")
	if len(parts) != 2 || parts[0] == "" || parts[1] == "" || strings.ContainsAny(repo, " \t@:?#") {
		webapi.WriteAPIError(w, http.StatusBadRequest, "", "repo must be the full name of your results repo, like your-name/critic-results")
		return
	}
	info, err := s.host.ResultsGHApp().Installation(r.Context(), body.InstallationID)
	if err != nil {
		if errors.Is(err, ghapp.ErrNotFound) {
			s.host.Log().Refuse("ghapp", "results_bind_unknown_installation", "results bind refused: GitHub has no such installation for the results app", "owner", string(user.Owner), "installation", body.InstallationID)
			webapi.WriteAPIError(w, http.StatusNotFound, "", "GitHub has no installation with that id for the results app. Install the AlphaFlux Critic Results app on your results repo first, then connect it here.")
			return
		}
		s.host.Log().Refuse("ghapp", "results_bind_lookup_failed", "results bind failed: the installation could not be verified with GitHub", "owner", string(user.Owner), "installation", body.InstallationID, "error", err.Error())
		webapi.WriteAPIError(w, http.StatusBadGateway, "", "GitHub could not be reached to verify that installation; try again in a moment")
		return
	}
	repos, err := s.host.ResultsGHApp().Repositories(r.Context(), body.InstallationID)
	if err != nil {
		s.host.Log().Refuse("ghapp", "results_bind_repos_failed", "results bind failed: the installation's repos could not be listed", "owner", string(user.Owner), "installation", body.InstallationID, "error", err.Error())
		webapi.WriteAPIError(w, http.StatusBadGateway, "", "GitHub could not be reached to verify that installation; try again in a moment")
		return
	}
	canonical := ""
	for _, full := range repos {
		if strings.EqualFold(full, repo) {
			canonical = full
			break
		}
	}
	if canonical == "" {
		s.host.Log().Refuse("ghapp", "results_bind_repo_mismatch", "results bind refused: the installation cannot see the claimed repo", "owner", string(user.Owner), "installation", body.InstallationID, "repo", repo)
		webapi.WriteAPIError(w, http.StatusBadRequest, "", "That installation cannot see "+repo+". Install the results app on exactly that repo, then connect it here.")
		return
	}
	status := ghinstall.StatusActive
	if info.Suspended {
		status = ghinstall.StatusSuspended
	}
	rec, err := s.host.GHInstall().Bind(ghinstall.Record{
		Owner: string(user.Owner), InstallationID: info.ID,
		GitHubLogin: info.AccountLogin, TargetType: info.TargetType, Status: status,
		Kind: ghinstall.KindResults, Repo: canonical,
	})
	if err != nil {
		s.host.Log().Refuse("ghapp", "results_bind_conflict", "results bind refused by the installation registry", "owner", string(user.Owner), "installation", info.ID, "error", err.Error())
		webapi.WriteAPIError(w, http.StatusConflict, "", err.Error())
		return
	}
	s.host.Log().Info("ghapp", "results_installation_bound", "results repo connected to a workbench account", "owner", string(user.Owner), "installation", info.ID, "repo", canonical)
	webapi.WriteJSON(w, http.StatusCreated, ghinstallView(rec))
}

// handleGetResultsInstallation reports the caller's connected
// results repo, or none.
func (s *Service) HandleGetResultsInstallation(w http.ResponseWriter, r *http.Request) {
	user, err := s.host.AuthenticateUser(r)
	if err != nil {
		webapi.WriteAPIError(w, http.StatusUnauthorized, "", "unauthorized")
		return
	}
	rec, ok := s.host.GHInstall().ResultsForOwner(string(user.Owner))
	if !ok {
		webapi.WriteJSON(w, http.StatusOK, map[string]any{"installation": nil})
		return
	}
	webapi.WriteJSON(w, http.StatusOK, map[string]any{"installation": ghinstallView(rec)})
}

// handleDeleteResultsInstallation disconnects the caller's
// results repo. Already-filed results stay in the repo; only
// future filing stops.
func (s *Service) HandleDeleteResultsInstallation(w http.ResponseWriter, r *http.Request) {
	user, err := s.host.AuthenticateUser(r)
	if err != nil {
		webapi.WriteAPIError(w, http.StatusUnauthorized, "", "unauthorized")
		return
	}
	rec, ok := s.host.GHInstall().ResultsForOwner(string(user.Owner))
	if !ok {
		webapi.WriteAPIError(w, http.StatusNotFound, "", "no results repo is connected")
		return
	}
	if !s.host.GHInstall().Remove(string(user.Owner), rec.InstallationID) {
		webapi.WriteAPIError(w, http.StatusNotFound, "", "no results repo is connected")
		return
	}
	s.host.Log().Info("ghapp", "results_installation_removed", "results repo disconnected from a workbench account", "owner", string(user.Owner), "installation", rec.InstallationID, "repo", rec.Repo)
	webapi.WriteJSON(w, http.StatusOK, map[string]any{"removed": true})
}

// --- Filing -------------------------------------------------------

// fileRunResults files one finished run's report into its
// owner's results repo. Every failure is logged with the run
// id and swallowed: this function cannot fail the run it
// files, and an owner with no results repo connected is a
// quiet skip, not an error.
func (s *Service) FileRunResults(owner, runID string) {
	if s == nil {
		return
	}
	run, err := s.host.Runs().GetRun(owner, runID)
	if err != nil {
		s.host.Log().Refuse("results", "result_file_run_missing", "results filing skipped: the run could not be read back", "owner", owner, "run_id", runID, "error", err.Error())
		return
	}
	if run.ResultsCommit != "" {
		s.host.Log().Info("results", "result_file_skipped", "run already filed", "owner", owner, "run_id", runID, "commit", run.ResultsCommit)
		return
	}
	if s.host.ResultsGHApp() == nil || s.host.GHInstall() == nil {
		s.host.Log().Info("results", "result_file_skipped", "results filing is not configured on this server", "owner", owner, "run_id", runID)
		return
	}
	rec, ok := s.host.GHInstall().ResultsForOwner(owner)
	if !ok {
		s.host.Log().Info("results", "result_file_skipped", "no results repo connected for this account", "owner", owner, "run_id", runID)
		return
	}
	if rec.Status != ghinstall.StatusActive {
		s.host.Log().Refuse("results", "result_file_inactive", "results filing skipped: the results installation is not active", "owner", owner, "run_id", runID, "status", rec.Status)
		return
	}
	// The assertion the whole wall hangs on: the target is
	// the bound record's repo, only ever that string.
	repo := rec.Repo
	if repo == "" {
		s.host.Log().Refuse("results", "result_file_no_repo", "results filing skipped: the results record names no repo", "owner", owner, "run_id", runID)
		return
	}
	ctx, cancel := context.WithTimeout(context.Background(), 90*time.Second)
	defer cancel()
	token, err := s.host.ResultsGHApp().TokenForInstallation(ctx, rec.InstallationID)
	if err != nil {
		s.host.Log().Refuse("results", "result_file_token_failed", "results filing failed: no write token could be minted", "owner", owner, "run_id", runID, "repo", repo, "error", err.Error())
		return
	}
	client := &ghwrite.Client{Base: ResultsAPIBase, Token: token}
	if err := s.FileRunReport(ctx, client, repo, run); err != nil {
		s.host.Log().Refuse("results", "result_file_failed", "results filing failed; the run itself is unaffected", "owner", owner, "run_id", runID, "repo", repo, "error", err.Error())
		return
	}
}

// fileRunReport performs the one-commit filing and stamps
// the run record. Split from fileRunResults so tests can
// drive it with a stub-backed client.
func (s *Service) FileRunReport(ctx context.Context, client *ghwrite.Client, repo string, run store.Run) error {
	rep := s.AssembleReport(run)
	reportMD, err := export.Export(rep, "md")
	if err != nil {
		return fmt.Errorf("rendering the report: %w", err)
	}
	findingsMD := renderFindingsMD(rep)
	slug := resultsTargetSlug(run)
	folder := slug + "/" + run.CreatedAt.UTC().Format("2006-01-02") + "-" + run.ID
	indexLine := ResultsIndexLine(run, rep, folder)

	branch, err := client.DefaultBranch(ctx, repo)
	if err != nil {
		return err
	}
	headSHA, empty, err := client.RefHead(ctx, repo, branch)
	if err != nil {
		return err
	}
	indexText, found, err := client.FileText(ctx, repo, "INDEX.md")
	if err != nil {
		return err
	}
	if found && strings.Contains(indexText, "("+folder+"/)") {
		// A previous attempt committed this run and died
		// before stamping the record. Converge: stamp with
		// the current head and add nothing.
		if _, err := s.host.Runs().MarkRunFiled(run.Owner, run.ID, repo, folder, headSHA); err != nil {
			return fmt.Errorf("stamping the run as filed: %w", err)
		}
		s.host.Log().Info("results", "result_file_skipped", "run already present in the results index", "owner", run.Owner, "run_id", run.ID, "repo", repo, "path", folder)
		return nil
	}
	newIndex := resultsIndexWith(indexText, found, indexLine)

	blobs := make(map[string]string, 3)
	for path, content := range map[string]string{
		"INDEX.md":              newIndex,
		folder + "/report.md":   string(reportMD),
		folder + "/findings.md": findingsMD,
	} {
		sha, err := client.CreateBlob(ctx, repo, content)
		if err != nil {
			return err
		}
		blobs[path] = sha
	}
	paths := make([]string, 0, len(blobs))
	for p := range blobs {
		paths = append(paths, p)
	}
	sort.Strings(paths)
	entries := make([]ghwrite.TreeEntry, 0, len(paths))
	for _, p := range paths {
		entries = append(entries, ghwrite.TreeEntry{Path: p, Mode: "100644", Type: "blob", SHA: blobs[p]})
	}
	baseTree := ""
	var parents []string
	if !empty {
		baseTree, err = client.CommitTree(ctx, repo, headSHA)
		if err != nil {
			return err
		}
		parents = []string{headSHA}
	}
	treeSHA, err := client.CreateTree(ctx, repo, baseTree, entries)
	if err != nil {
		return err
	}
	word, _ := export.VerdictFor(rep)
	message := "Critic results: " + run.Title
	if word != "" {
		message += " (" + string(word) + ")"
	}
	commitSHA, err := client.CreateCommit(ctx, repo, message, treeSHA, parents)
	if err != nil {
		return err
	}
	if empty {
		err = client.CreateRef(ctx, repo, branch, commitSHA)
	} else {
		err = client.UpdateRef(ctx, repo, branch, commitSHA)
	}
	if err != nil {
		return err
	}
	if _, err := s.host.Runs().MarkRunFiled(run.Owner, run.ID, repo, folder, commitSHA); err != nil {
		return fmt.Errorf("stamping the run as filed: %w", err)
	}
	s.host.Log().Verdict("results", "result_filed", "run report filed into the owner's results repo", "owner", run.Owner, "run_id", run.ID, "repo", repo, "path", folder, "commit", commitSHA, "verdict", string(word))
	return nil
}

// assembleReport builds the export report for a run from its
// stored record and findings, the same Assemble path the
// run page and the report export use. It is a thin name over
// the one shared builder (report_meta.go, Critic 1 fix,
// 2026-12-04): every surface builds through reportForRun so
// the Meta can never drift between surfaces again.
func (s *Service) AssembleReport(run store.Run) export.Report {
	if s == nil {
		return export.Report{}
	}
	return s.host.ReportForRun(run)
}

// resultsTargetSlug names the per-target folder: the repo as
// owner-name, the site by host, a text run by its title.
func resultsTargetSlug(run store.Run) string {
	raw := ""
	switch run.SourceType {
	case "repo":
		raw = strings.TrimPrefix(run.Source, "https://github.com/")
		if i := strings.Index(raw, "@"); i >= 0 {
			raw = raw[:i]
		}
	case "url":
		raw = strings.TrimPrefix(strings.TrimPrefix(run.Source, "https://"), "http://")
		if i := strings.Index(raw, "/"); i >= 0 {
			raw = raw[:i]
		}
	default:
		raw = run.Title
	}
	return targetSlugify(raw)
}

var slugNonWord = regexp.MustCompile(`[^a-z0-9]+`)

// slugify turns a target name into a folder-safe slug.
func targetSlugify(s string) string {
	s = slugNonWord.ReplaceAllString(strings.ToLower(strings.TrimSpace(s)), "-")
	s = strings.Trim(s, "-")
	if len(s) > 60 {
		s = strings.Trim(s[:60], "-")
	}
	if s == "" {
		return "review"
	}
	return s
}

// resultsIndexLine renders one index entry in the standing
// format: date, what was reviewed, verdict, defect counts,
// and the link into the run's folder.
func ResultsIndexLine(run store.Run, rep export.Report, folder string) string {
	counts := map[string]int{}
	for _, g := range rep.Groups {
		counts[strings.ToLower(g.Severity)]++
	}
	word, _ := export.VerdictFor(rep)
	// The re-check label requires a complete panel, exactly
	// as the results email's twin branch gates it (gate fix
	// round 2, 2026-12-04): the unguarded shape replaced the
	// verdict word for ANY one-state run, so an incomplete
	// one-critic run filed under a label claiming a finished
	// re-check instead of the no-verdict word.
	if len(run.Critics) == 1 && run.PanelComplete() {
		word = "single critic re-check"
	}
	return fmt.Sprintf("- %s | %s | %s | %d problems (%d critical, %d high, %d medium, %d low) | [files](%s/)",
		run.CreatedAt.UTC().Format("2006-01-02"), run.Title, string(word),
		len(rep.Groups), counts["critical"], counts["high"], counts["medium"], counts["low"], folder)
}

// resultsIndexWith puts the newest line at the top of the
// list, under the title, preserving every earlier entry.
func resultsIndexWith(existing string, found bool, line string) string {
	if !found || strings.TrimSpace(existing) == "" {
		return "# Critic Workbench results\n\n" + line + "\n"
	}
	if strings.HasPrefix(existing, "#") {
		if head, rest, ok := strings.Cut(existing, "\n\n"); ok {
			return head + "\n\n" + line + "\n" + rest
		}
	}
	return line + "\n\n" + existing
}

// renderFindingsMD renders the merged findings of a report as
// a plain markdown list, most serious first, each with its
// rulebook item, evidence, and location.
func renderFindingsMD(rep export.Report) string {
	var b strings.Builder
	b.WriteString("# Findings\n\n")
	if len(rep.Groups) == 0 {
		b.WriteString("No findings survived the gates.\n")
		return b.String()
	}
	groups := append([]export.Group(nil), rep.Groups...)
	sort.SliceStable(groups, func(i, j int) bool {
		ri, rj := export.SeverityRank(groups[i].Severity), export.SeverityRank(groups[j].Severity)
		if ri != rj {
			return ri > rj
		}
		return groups[i].Critics > groups[j].Critics
	})
	for _, g := range groups {
		fmt.Fprintf(&b, "## [%s] %s\n\n", strings.ToUpper(g.Severity), g.Title)
		fmt.Fprintf(&b, "- Raised by %d of %d critics (%s)\n", g.Critics, rep.PanelSeats(), g.Band)
		if g.ChecklistID != "" {
			fmt.Fprintf(&b, "- Rulebook item: %s\n", g.ChecklistID)
		}
		if g.Category != "" {
			fmt.Fprintf(&b, "- Category: %s\n", g.Category)
		}
		if g.File != "" {
			loc := g.File
			if g.Line > 0 {
				loc = fmt.Sprintf("%s:%d", g.File, g.Line)
			}
			fmt.Fprintf(&b, "- Location: %s\n", loc)
		}
		if g.Evidence != "" {
			fmt.Fprintf(&b, "- Evidence: %s\n", g.Evidence)
		}
		b.WriteString("\n")
	}
	return b.String()
}
