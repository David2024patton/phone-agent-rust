package runexec

// diff_material.go assembles a diff run's panel material
// (TODO T-H.22 wave 3): the change itself first, then the
// full contents of the changed files at the head commit,
// then relation-widened context (the files the change
// touches through the repo survey's relation map), then
// the owner's standing notes for the repo. The panel
// judges the change with its surroundings in front of it,
// the way a reviewer opens a pull request, instead of
// judging diff hunks in a vacuum.
//
// SURVEY CONTRACT: the survey reaches this code through
// the app's surveyForRun read-through cache (survey.go,
// TODO T-H.22), which returns a *relmap.Survey carrying the
// commit's inventory and its relation map's resolved
// edges. lookupDiffSurvey adapts that shape to the small
// local diffSurveyData the material builder consumes. The
// surveySource interface below remains as a test seam: an
// app with surveys set reads through it instead, so unit
// tests can hand the builder a canned survey without the
// cache or a clone.

import (
	"context"
	"fmt"
	"sort"
	"strings"

	"criticworkbench/internal/depth"
	"criticworkbench/internal/diffparse"
	"criticworkbench/internal/inventory"
	"criticworkbench/internal/learnings"
	"criticworkbench/internal/learnoutdoors"
	"criticworkbench/internal/relmap"
	"criticworkbench/internal/store"
)

// Caps on the widened material: the diff itself is already
// capped at fetch time; these keep the context sections
// from swamping the change they exist to explain.
const (
	diffChangedFilesCap = 20
	diffNeighboursCap   = 10
)

// diffSurveyEdge is one resolved relation between two
// repo files: From relates to To (From imports To, in the
// survey contract's import edges). It mirrors
// relmap.ResolvedEdge's From and To fields.
type diffSurveyEdge struct {
	From string
	To   string
}

// diffSurveyData is the slice of a repo survey the diff
// material needs: the head commit's file inventory and
// the resolved relation edges.
type diffSurveyData struct {
	Inventory *store.RouteInventory
	Edges     []diffSurveyEdge
}

// surveySource is the local seam to the survey cache. One
// method: the survey for one repo at one commit, when one
// exists. found is false when no survey is available (the
// lane not landed, or no survey built for that commit),
// which is a normal state the material names, not an
// error.
type surveySource interface {
	DiffSurvey(ctx context.Context, owner, repoKey, commitSHA string) (*diffSurveyData, bool, error)
}

// lookupDiffSurvey resolves the survey for one repo at
// one commit: through the test seam when one is set, else
// through surveyForRun with the survey lane's own builder
// as the build function (a cache hit never builds). A
// failure is logged and reads as no survey: the diff
// review proceeds on the diff and the changed files,
// never blocked by its context engine.
func (e *Engine) lookupDiffSurvey(ctx context.Context, owner, repoKey, commitSHA, repoSource, userID, runDepth string) (*diffSurveyData, bool) {
	if e.surveys != nil {
		survey, found, err := e.surveys.DiffSurvey(ctx, owner, repoKey, commitSHA)
		if err != nil {
			e.log.Warn("runs", "diff_survey_failed", "the repo survey could not be read; the diff material carries no relation-widened context", "owner", owner, "repo", repoKey, "error", err.Error())
			return nil, false
		}
		if !found || survey == nil {
			return nil, false
		}
		return survey, true
	}
	sv, _, err := e.h().SurveyForRun(ctx, owner, repoKey, commitSHA, depth.Of(runDepth).CanWriteSurveyCache(), func() (*relmap.Survey, error) {
		return e.h().BuildSurvey(owner, userID, repoSource, commitSHA)
	})
	if err != nil {
		e.log.Warn("runs", "diff_survey_failed", "the repo survey could not be read; the diff material carries no relation-widened context", "owner", owner, "repo", repoKey, "error", err.Error())
		return nil, false
	}
	if sv == nil {
		return nil, false
	}
	out := &diffSurveyData{Inventory: sv.Inventory}
	if sv.Relations != nil {
		for _, e := range sv.Relations.Resolved {
			out.Edges = append(out.Edges, diffSurveyEdge{From: e.From, To: e.To})
		}
	}
	return out, true
}

// diffNeighbour is one relation-widened context file: the
// file that imports the change, or that the change imports.
type diffNeighbour struct {
	Path string
	// ImportsChange is true when this file imports a
	// changed file; false when a changed file imports it.
	ImportsChange bool
	Body          string
	HasBody       bool
}

// diffNeighboursFor computes the widened context set from
// the survey edges: for every changed file, the files that
// import it and the files it imports, in changed-file
// order, deduplicated, with changed files themselves
// excluded (their contents already ride in section 2).
func diffNeighboursFor(changed []diffparse.FileDiff, edges []diffSurveyEdge) []diffNeighbour {
	changedSet := make(map[string]bool, len(changed))
	for _, f := range changed {
		changedSet[f.DisplayPath()] = true
	}
	seen := make(map[string]bool)
	var out []diffNeighbour
	add := func(path string, importsChange bool) {
		if path == "" || changedSet[path] || seen[path] {
			return
		}
		seen[path] = true
		out = append(out, diffNeighbour{Path: path, ImportsChange: importsChange})
	}
	for _, f := range changed {
		p := f.DisplayPath()
		for _, e := range edges {
			if e.To == p {
				add(e.From, true)
			}
			if e.From == p {
				add(e.To, false)
			}
		}
	}
	return out
}

// diffMaterialInput is everything buildDiffMaterial needs,
// gathered by fetchDiffRunMaterial and directly buildable
// in tests.
type diffMaterialInput struct {
	PRNumber     int
	BaseRef      string
	HeadRef      string
	BaseSHA      string
	HeadSHA      string
	DiffText     string
	Files        []diffparse.FileDiff
	Contents     map[string]string
	Missing      []string
	Neighbours   []diffNeighbour
	HasSurvey    bool
	LearningRecs []learnings.Record
}

// buildDiffMaterial renders the four material sections for
// a diff run in order: the change, the changed files, the
// widened context, the owner's standing notes.
func buildDiffMaterial(in diffMaterialInput) string {
	var b strings.Builder
	// Section 1: the change itself, verbatim.
	if in.PRNumber > 0 {
		fmt.Fprintf(&b, "===== THE CHANGE (pull request %d, head %s) =====\n", in.PRNumber, ShortSHA(in.HeadSHA))
	} else {
		fmt.Fprintf(&b, "===== THE CHANGE (%s..%s, head %s) =====\n", in.BaseRef, in.HeadRef, ShortSHA(in.HeadSHA))
	}
	b.WriteString(in.DiffText)
	if !strings.HasSuffix(in.DiffText, "\n") {
		b.WriteString("\n")
	}

	// Section 2: full contents of the changed files at the
	// head commit, capped. A deleted file has no head
	// contents and is named as deleted, not omitted.
	b.WriteString("\n===== CHANGED FILES (full contents at the head commit) =====\n")
	included := 0
	var pastCap, deleted []string
	for i, f := range in.Files {
		p := f.DisplayPath()
		if f.NewPath == "" {
			deleted = append(deleted, p)
			continue
		}
		body, ok := in.Contents[p]
		if !ok {
			continue
		}
		if i >= diffChangedFilesCap || included >= diffChangedFilesCap {
			pastCap = append(pastCap, p)
			continue
		}
		fmt.Fprintf(&b, "--- %s ---\n%s\n", p, body)
		if !strings.HasSuffix(body, "\n") {
			b.WriteString("\n")
		}
		included++
	}
	if len(pastCap) > 0 {
		fmt.Fprintf(&b, "Files past the %d file cap, whose diff hunks only are in front of you: %s\n", diffChangedFilesCap, strings.Join(pastCap, ", "))
	}
	if len(in.Missing) > 0 {
		missing := append([]string(nil), in.Missing...)
		sort.Strings(missing)
		fmt.Fprintf(&b, "Files whose contents could not be included (unreadable, binary, or over the per-file size cap): %s\n", strings.Join(missing, ", "))
	}
	if len(deleted) > 0 {
		fmt.Fprintf(&b, "Files deleted by this change (no contents at the head commit): %s\n", strings.Join(deleted, ", "))
	}

	// Section 3: relation-widened context from the survey.
	b.WriteString("\n===== CONTEXT AROUND THE CHANGE (relation-widened) =====\n")
	if !in.HasSurvey {
		b.WriteString("No repo survey is available for this commit, so no relation-widened context is included.\n")
	} else {
		shown := 0
		var named []string
		for _, n := range in.Neighbours {
			label := "imported by the change"
			if n.ImportsChange {
				label = "imports the change"
			}
			if !n.HasBody || shown >= diffNeighboursCap {
				named = append(named, fmt.Sprintf("%s (%s)", n.Path, label))
				continue
			}
			fmt.Fprintf(&b, "context: %s (%s)\n%s\n", n.Path, label, n.Body)
			if !strings.HasSuffix(n.Body, "\n") {
				b.WriteString("\n")
			}
			shown++
		}
		if len(named) > 0 {
			fmt.Fprintf(&b, "Further context files named without contents (past the %d file context cap, or unreadable): %s\n", diffNeighboursCap, strings.Join(named, ", "))
		}
		if len(in.Neighbours) == 0 {
			b.WriteString("The survey records no relations touching the changed files.\n")
		}
	}

	// Section 4: the owner's standing notes for this repo.
	b.WriteString(learnoutdoors.RenderLearningsSection(in.LearningRecs))
	return b.String()
}

// fetchDiffRunMaterial gathers a diff run's material end
// to end: fetch the diff, parse the changed files, read
// their contents at the head commit, widen through the
// survey when one exists, and assemble the sections. It
// also stamps the resolved SHAs back onto the run record
// and returns the route inventory (the survey's census of
// the head commit when available, else a census of the
// changed files alone).
func (e *Engine) fetchDiffRunMaterial(ctx context.Context, wbOwner string, run store.Run, userID string) (string, *store.RouteInventory, string, error) {
	owner, repo, _, ok := ParseGitHubRepoRef(run.Source)
	if !ok {
		return "", nil, "", fmt.Errorf("a diff run needs a GitHub repo source; %q is not one", run.Source)
	}
	repoKey := owner + "/" + repo
	var diffText, headSHA, baseSHA string
	var err error
	if run.DiffPR > 0 {
		diffText, headSHA, baseSHA, err = e.fetchPullRequestDiff(ctx, wbOwner, userID, owner, repo, run.DiffPR)
	} else {
		diffText, headSHA, baseSHA, err = e.fetchCommitRangeDiff(ctx, wbOwner, userID, owner, repo, run.DiffBase, run.DiffHead)
	}
	if err != nil {
		return "", nil, "", err
	}
	if _, serr := e.runs.SetRunDiffRange(wbOwner, run.ID, baseSHA, headSHA); serr != nil {
		e.log.Refuse("runs", "diff_range_stamp_failed", "the diff run's resolved SHAs were not stored", "owner", wbOwner, "run_id", run.ID, "error", serr.Error())
	}

	files := diffparse.Parse(diffText)
	surveyKey := strings.ToLower(owner) + "/" + strings.ToLower(repo)
	survey, hasSurvey := e.lookupDiffSurvey(ctx, wbOwner, surveyKey, headSHA, run.Source, userID, run.Depth)

	contents := make(map[string]string)
	var missing []string
	fetched := 0
	for _, f := range files {
		p := f.DisplayPath()
		if f.NewPath == "" {
			continue
		}
		if fetched >= diffChangedFilesCap {
			continue
		}
		body, ferr := e.fetchRepoFileAtRef(ctx, wbOwner, userID, owner, repo, p, headSHA)
		if ferr != nil {
			missing = append(missing, p)
			continue
		}
		contents[p] = body
		fetched++
	}

	var neighbours []diffNeighbour
	if hasSurvey {
		neighbours = diffNeighboursFor(files, survey.Edges)
		for i := range neighbours {
			if i >= diffNeighboursCap {
				break
			}
			body, ferr := e.fetchRepoFileAtRef(ctx, wbOwner, userID, owner, repo, neighbours[i].Path, headSHA)
			if ferr != nil {
				continue
			}
			neighbours[i].Body = body
			neighbours[i].HasBody = true
		}
	}

	material := buildDiffMaterial(diffMaterialInput{
		PRNumber: run.DiffPR, BaseRef: run.DiffBase, HeadRef: run.DiffHead,
		BaseSHA: baseSHA, HeadSHA: headSHA, DiffText: diffText,
		Files: files, Contents: contents, Missing: missing,
		Neighbours: neighbours, HasSurvey: hasSurvey,
		LearningRecs: e.h().LearningsFor(wbOwner, repoKey),
	})

	var inv *store.RouteInventory
	if hasSurvey && survey.Inventory != nil {
		inv = survey.Inventory
	} else {
		paths := make([]string, 0, len(files))
		for _, f := range files {
			paths = append(paths, f.DisplayPath())
		}
		inv = inventory.Build(paths)
	}
	return material, inv, headSHA, nil
}
