package packbuild

// The pack bundle doors: an admin-only POST that starts a
// bundle build and a GET that reads a bundle manifest back.
// Both sit behind the same RequireAdmin gate as every
// /api/admin door, and every refusal rides the writeAPIError
// contract. The build runs synchronously in the POST: a
// build is a batch of tool runs under the configured tool
// timeout, and the manifest plus the diag events are its
// record.
//
// Checkout seam: the POST accepts a checkout path under the
// workbench's own fetch area, which today is the OS temp
// directory the runner clones into (internal/runner work
// roots are TempDir directories). When Lane D binds builds
// to real run sources it passes paths from that same area;
// widening the allowed roots is a deliberate, reviewed
// change to checkoutPathAllowed, not a request parameter.

import (
	"encoding/json"
	"errors"
	"net/http"
	"os"
	"path/filepath"
	"strings"
	"time"

	"criticworkbench/internal/auth"
	"criticworkbench/internal/config"
	"criticworkbench/internal/diag"
	"criticworkbench/internal/metrics"
	"criticworkbench/internal/webapi"
)

// Host is the narrow slice of the workbench the pack doors
// need: the admin gate, the activity log, the diagnostic
// logger, the server config, and the metrics exporter.
type Host interface {
	RequireAdmin(w http.ResponseWriter, r *http.Request) (auth.User, bool)
	LogActivity(userID, kind, detail string)
	Log() *diag.Logger
	Config() config.Config
	Metrics() *metrics.Exporter
}

// Service is the pack doors module: it owns the Builder the
// doors drive (Lane D reaches the same builder through
// Builder()).
type Service struct {
	host    Host
	builder *Builder
}

// New builds the pack doors over the host: the builder runs
// the real exec runner and the filesystem bundle store at
// the configured root.
func New(host Host) *Service {
	cfg := host.Config()
	return &Service{
		host:    host,
		builder: NewBuilder(cfg, host.Log(), ExecRunner{}, NewFileStore(cfg.PackBundleDir)),
	}
}

// NewWithBuilder builds the doors over a caller-built
// Builder (tests drive the doors over fake tool seams).
func NewWithBuilder(host Host, builder *Builder) *Service {
	return &Service{host: host, builder: builder}
}

// Builder returns the bundle builder the doors drive.
func (s *Service) Builder() *Builder { return s.builder }

// createBundleRequest is the POST body.
type createBundleRequest struct {
	CheckoutDir string   `json:"checkout_dir"`
	Mode        Mode     `json:"mode"`
	KernelName  string   `json:"kernel_name"`
	BaseRef     string   `json:"base_ref"`
	Paths       []string `json:"paths"`
	SliceBudget int      `json:"slice_budget"`
}

// HandleCreateBundle serves POST /api/admin/pack-bundles.
func (s *Service) HandleCreateBundle(w http.ResponseWriter, r *http.Request) {
	user, ok := s.host.RequireAdmin(w, r)
	if !ok {
		return
	}
	var body createBundleRequest
	if err := json.NewDecoder(http.MaxBytesReader(w, r.Body, 1<<20)).Decode(&body); err != nil {
		webapi.WriteAPIError(w, http.StatusBadRequest, "pack_bad_request", "request body is not valid JSON")
		return
	}
	if !checkoutPathAllowed(body.CheckoutDir) {
		webapi.WriteAPIError(w, http.StatusBadRequest, "pack_bad_request", "checkout_dir must be an absolute path under the workbench fetch area")
		return
	}
	start := time.Now()
	m, err := s.builder.Build(r.Context(), Request{
		CheckoutDir: body.CheckoutDir,
		Mode:        body.Mode,
		KernelName:  body.KernelName,
		BaseRef:     body.BaseRef,
		Paths:       body.Paths,
		SliceBudget: body.SliceBudget,
	})
	outcome := "success"
	if err != nil {
		status, code := packErrorShape(err)
		outcome = code
		s.observe(body.Mode, outcome, start)
		webapi.WriteAPIError(w, status, code, packErrorMessage(err))
		return
	}
	s.observe(body.Mode, outcome, start)
	s.host.LogActivity(user.ID, "pack_bundle_create", m.ID+" mode "+string(m.Mode)+" stamp "+m.SourceStamp)
	webapi.WriteJSON(w, http.StatusCreated, m)
}

// HandleGetBundle serves GET /api/admin/pack-bundles/{id}.
func (s *Service) HandleGetBundle(w http.ResponseWriter, r *http.Request) {
	if _, ok := s.host.RequireAdmin(w, r); !ok {
		return
	}
	id := r.PathValue("id")
	m, err := s.builder.Store().Get(id)
	if err != nil {
		if errors.Is(err, ErrBundleNotFound) {
			webapi.WriteAPIError(w, http.StatusNotFound, "pack_bundle_not_found", "no pack bundle with that id")
			return
		}
		webapi.WriteAPIError(w, http.StatusInternalServerError, "pack_bundle_read_failed", "the bundle manifest could not be read")
		return
	}
	webapi.WriteJSON(w, http.StatusOK, m)
}

// observe records one build on the metrics histogram when
// the exporter is live; a nil exporter records nothing.
func (s *Service) observe(mode Mode, outcome string, start time.Time) {
	if mx := s.host.Metrics(); mx != nil {
		mx.ObservePackBuild(string(mode), outcome, time.Since(start))
	}
}

// packErrorShape maps a build failure onto the API error
// contract's status and code.
func packErrorShape(err error) (int, string) {
	switch {
	case errors.Is(err, ErrUnconfigured):
		return http.StatusServiceUnavailable, "pack_tools_unconfigured"
	case errors.Is(err, ErrBadRequest):
		return http.StatusBadRequest, "pack_bad_request"
	case errors.Is(err, ErrVerifyFailed):
		return http.StatusUnprocessableEntity, "pack_verify_failed"
	case errors.Is(err, ErrToolFailed):
		return http.StatusBadGateway, "pack_tool_failed"
	default:
		return http.StatusInternalServerError, "pack_build_failed"
	}
}

// packErrorMessage renders a build failure for the error
// contract: the sentinel's prefix is trimmed so the message
// reads as the reason, not the plumbing.
func packErrorMessage(err error) string {
	msg := err.Error()
	for _, prefix := range []string{"packbuild: invalid build request: ", "packbuild: pack verification failed: ", "packbuild: tool run failed: ", "packbuild: audit pack tools are not configured: "} {
		msg = strings.TrimPrefix(msg, prefix)
	}
	return msg
}

// checkoutPathAllowed reports whether a checkout path sits
// under the workbench's fetch area (the OS temp directory
// the runner clones into). The temp root itself is not a
// checkout. Containment is judged twice: lexically, on the
// spelled path, and on the symlink-resolved path, because a
// symlink planted inside the fetch area pointing outside it
// passes a lexical check while the builder would write into
// the link's target (.gitignore, AUDIT_RUBRIC.md,
// repomix.config.json, .audit-packs/).
func checkoutPathAllowed(path string) bool {
	if path == "" || !filepath.IsAbs(path) {
		return false
	}
	clean := filepath.Clean(path)
	root := filepath.Clean(os.TempDir())
	if clean == root {
		return false
	}
	rel, err := filepath.Rel(root, clean)
	if err != nil {
		return false
	}
	if rel == ".." || strings.HasPrefix(rel, ".."+string(filepath.Separator)) {
		return false
	}
	if !pathInsideRoot(root, clean) {
		return false
	}
	// The temp root itself is not a checkout under its
	// resolved spelling either (a path that is a symlink TO
	// the root resolves to the root).
	return resolveDeepest(clean) != resolveDeepest(root)
}
