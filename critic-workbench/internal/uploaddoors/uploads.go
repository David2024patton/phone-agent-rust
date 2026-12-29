package uploaddoors

// Cortex Upload API (PLAN S12, TODO T-8.1, T-8.5 backend half).
//
// Uploads land in the staging service, never in Cortex. Every route
// is authenticated with the same proofs as the rest of the API and
// every read and write is scoped to the caller's owner tag, so one
// owner never sees another owner's staged material.

import (
	"bytes"
	"context"
	"encoding/json"
	"errors"
	"io"
	"net/http"
	"strings"

	"criticworkbench/internal/acctdoors"
	"criticworkbench/internal/pagination"
	"criticworkbench/internal/staging"
	"criticworkbench/internal/webapi"
)

// uploadView is the wire shape of one staged upload for the Cortex
// Upload tab. The keys are the contract the Flutter app parses, no
// others are emitted per item: id, filename, status, errors,
// finding_counts, ingest_date_et, trust.
//
// Filename is the upload's first file name (the tab shows one row
// per upload). Errors carries one string per file that failed to
// parse, prefixed with its file name, and is an empty array when
// nothing failed. FindingCounts is an object so per-severity counts
// can join "total" later without a shape change. IngestDateET is
// the server stamped America/New_York ingest date.
type uploadView struct {
	ID            string         `json:"id"`
	Filename      string         `json:"filename"`
	Status        string         `json:"status"`
	Errors        []string       `json:"errors"`
	FindingCounts map[string]int `json:"finding_counts"`
	IngestDateET  string         `json:"ingest_date_et"`
	Trust         string         `json:"trust"`
}

func uploadViewOf(up staging.Upload) uploadView {
	v := uploadView{
		ID:            up.ID,
		Status:        string(up.Status),
		Errors:        []string{},
		FindingCounts: map[string]int{"total": up.FindingCount},
		IngestDateET:  up.IngestDate,
		Trust:         string(up.Trust),
	}
	if len(up.Files) > 0 {
		v.Filename = up.Files[0].Filename
	}
	for _, f := range up.Files {
		if f.Error != "" {
			v.Errors = append(v.Errors, f.Filename+": "+f.Error)
		}
	}
	return v
}

func uploadViewsOf(ups []staging.Upload) []uploadView {
	out := make([]uploadView, 0, len(ups))
	for _, up := range ups {
		out = append(out, uploadViewOf(up))
	}
	return out
}

// handleCreateUpload accepts a multipart form of files and stages
// them under the caller's owner. File parts may use the field name
// "files" or "file". Optional form values: "title" names the
// upload, and "ai_generated" (1, true, yes) declares the source is
// AI written text so chunks are stamped ai_generated_unverified.
//
// A file that fails to parse does not fail the request: it stays on
// the staged item with its error attached. Only a request with no
// files at all, or a body over the configured upload cap, is
// refused outright.
func (s *Service) HandleCreateUpload(w http.ResponseWriter, r *http.Request) {
	user, err := s.host.AuthenticateUser(r)
	if err != nil {
		webapi.WriteAPIError(w, http.StatusUnauthorized, "", "unauthorized")
		return
	}
	// The cap is the configured upload limit plus slack for the
	// multipart framing itself.
	r.Body = http.MaxBytesReader(w, r.Body, s.host.Config().MaxUploadBytes+(1<<20))
	if err := r.ParseMultipartForm(8 << 20); err != nil {
		var maxErr *http.MaxBytesError
		if errors.As(err, &maxErr) {
			s.host.Log().Refuse("api", "upload_too_large", "upload refused: over the size cap",
				"owner", string(user.Owner), "cap", s.host.Config().MaxUploadBytes)
			webapi.WriteAPIError(w, http.StatusRequestEntityTooLarge, "", "upload too large")
			return
		}
		webapi.WriteAPIError(w, http.StatusBadRequest, "", "bad multipart form")
		return
	}

	var files []staging.IncomingFile
	form := r.MultipartForm
	if form != nil {
		for _, field := range []string{"files", "file"} {
			for _, fh := range form.File[field] {
				f, err := fh.Open()
				if err != nil {
					webapi.WriteAPIError(w, http.StatusBadRequest, "", "cannot read uploaded file")
					return
				}
				data, err := io.ReadAll(f)
				f.Close()
				if err != nil {
					webapi.WriteAPIError(w, http.StatusBadRequest, "", "cannot read uploaded file")
					return
				}
				files = append(files, staging.IncomingFile{Name: fh.Filename, Data: data})
			}
		}
	}
	if len(files) == 0 {
		webapi.WriteAPIError(w, http.StatusBadRequest, "", "no files in upload")
		return
	}

	// Website plan limit (websites.go): an upload may declare the
	// website it belongs to with a "source_url" (or "url") form
	// value. A new domain for a capped account already at its
	// limit is refused before anything is staged, and nothing is
	// logged. Uploads without a source URL carry no website and
	// are never refused by the cap.
	sourceURL := formValue(r, "source_url")
	if sourceURL == "" {
		sourceURL = formValue(r, "url")
	}
	if _, refused := s.host.CheckWebsiteLimit(user, sourceURL); refused {
		s.host.Log().Refuse("api", "website_limit_reached", "upload refused: account is at its website limit",
			"user_id", user.ID, "limit", s.host.UserWebsiteLimit(user))
		webapi.WriteAPIError(w, http.StatusForbidden, "", acctdoors.WebsiteLimitMessage)
		return
	}

	opts := staging.StageOptions{
		Title:       formValue(r, "title"),
		AIGenerated: truthy(formValue(r, "ai_generated")),
	}
	up, err := s.host.Uploads().Stage(string(user.Owner), files, opts)
	if err != nil {
		s.host.Log().Refuse("api", "upload_stage_failed", "upload could not be staged",
			"owner", string(user.Owner), "error", err.Error())
		webapi.WriteAPIError(w, http.StatusBadRequest, "", "upload could not be staged")
		return
	}
	s.host.Log().Verdict("api", "upload_staged", "upload staged for the gate",
		"owner", string(user.Owner), "upload_id", up.ID, "files", len(up.Files), "chunks", up.ChunkCount)
	s.host.LogActivity(user.ID, acctdoors.ActivityUploadCreated, up.ID)
	s.host.TrackWebsiteUse(user, sourceURL, true)
	webapi.WriteJSON(w, http.StatusCreated, uploadViewOf(up))
}

// handleListUploads returns the caller's staged uploads only,
// paged by the shared list contract (item 41).
func (s *Service) HandleListUploads(w http.ResponseWriter, r *http.Request) {
	user, err := s.host.AuthenticateUser(r)
	if err != nil {
		webapi.WriteAPIError(w, http.StatusUnauthorized, "", "unauthorized")
		return
	}
	page, ok := s.host.ParseListPage(w, r)
	if !ok {
		return
	}
	ups := s.host.Uploads().List(string(user.Owner))
	ups, next, err := pagination.ApplyListPage(ups, func(up staging.Upload) string { return up.ID }, page)
	if err != nil {
		s.host.Log().Refuse("api", "list_bad_cursor", "upload list refused: cursor names no upload of the caller", "owner", string(user.Owner))
		webapi.WriteAPIError(w, http.StatusBadRequest, "", "cursor does not name one of your uploads")
		return
	}
	webapi.WriteJSON(w, http.StatusOK, map[string]any{"uploads": uploadViewsOf(ups), "next_cursor": next})
}

// handleGetUpload returns one of the caller's staged uploads. An
// upload owned by someone else is a 404, same as a missing one.
func (s *Service) HandleGetUpload(w http.ResponseWriter, r *http.Request) {
	user, err := s.host.AuthenticateUser(r)
	if err != nil {
		webapi.WriteAPIError(w, http.StatusUnauthorized, "", "unauthorized")
		return
	}
	up, err := s.host.Uploads().Get(string(user.Owner), r.PathValue("id"))
	if err != nil {
		webapi.WriteAPIError(w, http.StatusNotFound, "", "upload not found")
		return
	}
	webapi.WriteJSON(w, http.StatusOK, uploadViewOf(up))
}

// submitProofsRequested reads the per-submit proofs opt-in
// (audit 2026-10-29, finding N1): a "proofs" query value
// (?proofs=true, same truthy spellings as the form values) or an
// optional JSON body of the shape {"proofs": true}. Absent means
// false: proof execution is off by default and submitting alone
// never executes staged code. A present but unreadable or
// malformed body is an error, so the request fails closed rather
// than guessing at the flag. The flag is request side only; the
// upload item wire shape does not change.
func submitProofsRequested(r *http.Request) (bool, error) {
	if vals, ok := r.URL.Query()["proofs"]; ok && len(vals) > 0 {
		return truthy(vals[0]), nil
	}
	if r.Body == nil {
		return false, nil
	}
	data, err := io.ReadAll(io.LimitReader(r.Body, 4096))
	if err != nil {
		return false, err
	}
	if len(bytes.TrimSpace(data)) == 0 {
		return false, nil
	}
	var body struct {
		Proofs *bool `json:"proofs"`
	}
	if err := json.Unmarshal(data, &body); err != nil {
		return false, err
	}
	return body.Proofs != nil && *body.Proofs, nil
}

// handleSubmitUpload marks one of the caller's uploads ready for
// the gate and launches the gate run (gate_runner.go), which moves
// the upload to promoted or blocked through staging.RecordVerdict.
//
// Honesty rule, same as the runs API: when the panel is not
// configured (no MiMo key on the server), a submit is refused
// BEFORE the upload leaves staged. Nothing was judged, so the
// upload is never parked in blocked; it stays staged, a
// gate_panel_offline refusal fires on the diag channel, and the
// response says the panel is offline in plain words.
//
// The proofs opt-in (finding N1) rides this request only: proofs
// is accepted as a query value or in an optional JSON body, and
// defaults to false. See submitProofsRequested.
func (s *Service) HandleSubmitUpload(w http.ResponseWriter, r *http.Request) {
	user, err := s.host.AuthenticateUser(r)
	if err != nil {
		webapi.WriteAPIError(w, http.StatusUnauthorized, "", "unauthorized")
		return
	}
	proofs, err := submitProofsRequested(r)
	if err != nil {
		s.host.Log().Refuse("uploads", "gate_submit_bad_body", "upload submit refused: proofs flag body could not be read, so nothing was submitted",
			"owner", string(user.Owner), "upload_id", r.PathValue("id"), "error", err.Error())
		webapi.WriteAPIError(w, http.StatusBadRequest, "", "bad submit body")
		return
	}
	if proofs {
		s.host.Log().Info("uploads", "gate_proofs_requested", "submitter opted in to execution proofs for this gate run; staged scripts will run env scrubbed",
			"owner", string(user.Owner), "upload_id", r.PathValue("id"))
	}
	if !s.host.PanelConfigured(s.host.Config()) {
		s.host.Log().Refuse("uploads", "gate_panel_offline", "upload submit held: the panel is not configured on this server (no MiMo key), so nothing was judged and the upload stays staged",
			"owner", string(user.Owner), "upload_id", r.PathValue("id"))
		webapi.WriteAPIError(w, http.StatusServiceUnavailable, "", "panel offline: the critic panel is not configured on this server, so the upload was not judged and stays staged")
		return
	}
	up, err := s.host.Uploads().SubmitWithOptions(string(user.Owner), r.PathValue("id"), staging.SubmitOptions{Proofs: proofs})
	if err != nil {
		if errors.Is(err, staging.ErrNotFound) {
			webapi.WriteAPIError(w, http.StatusNotFound, "", "upload not found")
			return
		}
		if errors.Is(err, staging.ErrInvalidState) {
			webapi.WriteAPIError(w, http.StatusConflict, "", "upload cannot be submitted from its current state")
			return
		}
		webapi.WriteAPIError(w, http.StatusBadRequest, "", "submit failed")
		return
	}
	go s.host.RunGate(context.Background(), string(user.Owner), up.ID)
	// 202, not 200 (API contracts lane item 43, Critic 5,
	// 2026-12-07): the submit only accepts the work; the gate
	// runs in the background, the same shape the finish door
	// already answers with.
	webapi.WriteJSON(w, http.StatusAccepted, uploadViewOf(up))
}

// formValue reads one value from a parsed multipart or URL encoded
// form, empty when absent.
func formValue(r *http.Request, name string) string {
	if r.MultipartForm != nil {
		if vals, ok := r.MultipartForm.Value[name]; ok && len(vals) > 0 {
			return vals[0]
		}
	}
	return r.FormValue(name)
}

// truthy reads the small set of spellings a form uses for yes.
func truthy(v string) bool {
	switch strings.ToLower(strings.TrimSpace(v)) {
	case "1", "true", "yes", "on":
		return true
	}
	return false
}
