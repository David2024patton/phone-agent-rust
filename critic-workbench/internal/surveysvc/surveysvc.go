package surveysvc

// surveysvc is the repo survey module (modularity lane,
// Lane 8, Critic 8): the read-through survey cache, the
// repo survey builder, and the baseline stamping, split
// out of the flat workbench package behind the Host
// interface below. The survey store persists through the
// one persist.RecordStore seam (persistence consolidation,
// Lane 8 record 66): AttachSurveyStore wires the boot
// record store once, the same shape as the other modules'
// boot attaches.

import (
	"context"

	"criticworkbench/internal/config"
	"criticworkbench/internal/diag"
	"criticworkbench/internal/export"
	"criticworkbench/internal/relmap"
	"criticworkbench/internal/store"
)

// Host is the narrow slice of the workbench the survey
// module needs: the diagnostic logger, the config, the run
// store, and the fetch and stage seams that stay with the
// run core.
type Host interface {
	Log() *diag.Logger
	Config() config.Config
	Runs() *store.Memory
	AppAuthForRepo(ctx context.Context, wbOwner, owner, repo string) string
	MarkStage(owner, runID, id, status, detail string)
	ParseGitHubRepoRef(rawURL string) (string, string, string, bool)
	RepoKeyForSource(source string) string
	GitHubTokenFor(ctx context.Context, userID string) (string, bool)
	GitHubAuthHeader(ctx context.Context, userID string) string
	RepoAPIBase() string
	RenderRelationSection(sv *relmap.Survey) string
	ShortSHA(sha string) string
	ReportForRun(run store.Run) export.Report
}

// Service is the repo survey module. cache is an explicitly
// wired survey store (tests); nil resolves through the
// boot record store or the in-memory fallback in Backend.
type Service struct {
	host  Host
	cache *SurveyStore
}

// New builds the module over its host and an optional
// pre-wired survey store.
func New(host Host, cache *SurveyStore) *Service {
	return &Service{host: host, cache: cache}
}
