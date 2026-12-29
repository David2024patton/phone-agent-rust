package cortexdoors

// cortexdoors is the Cortex doors module (modularity lane,
// Lane 8, Critic 8): the Cortex search door and the Cortex
// graph door, split out of the flat workbench package behind
// the Host interface below.

import (
	"context"
	"errors"
	"net/http"

	"criticworkbench/internal/acctdoors"
	"criticworkbench/internal/auth"
	"criticworkbench/internal/cortexclient"
	"criticworkbench/internal/diag"
	"criticworkbench/internal/persist"
)

// Host is the narrow slice of the workbench the Cortex doors
// need: request authentication, the diagnostic logger, the
// Cortex client, the people directory (the account module's
// build), and the directory database client the promoted
// chunk skeleton reads through.
type Host interface {
	AuthenticateUser(r *http.Request) (auth.User, error)
	Log() *diag.Logger
	Cortex() *cortexclient.Client
	BuildPeople(caller auth.User) ([]acctdoors.PersonEntry, error)
	DirectoryClient() (persist.RecordStore, error)
	ErrPeopleNoStore() error
}

// Service is the Cortex doors module.
type Service struct {
	host Host
}

// New builds the Cortex doors over their host.
func New(host Host) *Service {
	return &Service{host: host}
}

// SearchRaw runs one Cortex search for an owner and returns
// the decoded result (the graph door and the search door
// share it).
func (s *Service) SearchRaw(ctx context.Context, owner, query string) (SearchResult, error) {
	return s.SearchCortexRaw(ctx, owner, query)
}

var _ = errors.Is
