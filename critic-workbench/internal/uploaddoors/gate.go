package uploaddoors

// The MCP upload target (David's MCP front door, 2026-11-07):
// critic_run_panel accepts material already ingested through the
// workbench by upload id. Ingested material lives behind the
// staging lifecycle, not the run store, so this seam bridges the
// two: it submits the upload through the exact path the REST
// submit handler uses (panel-configured check first, then
// SubmitWithOptions, then the gate run), then reads the gate
// run's id back from the stamp the gate leaves on the upload
// record at creation, so the tool can return a run id the
// caller polls with the same status, findings, and verdict tools
// as any other run. Gated ingest stays law: the gate run is the
// only path by which the material is judged or promoted, exactly
// as an app submission.

import (
	"context"
	"errors"
	"fmt"
	"strings"
	"time"

	"criticworkbench/internal/staging"
	"criticworkbench/internal/store"
)

// startUploadGate submits one of the owner's staged uploads to
// the gate panel and returns the gate run it created.
func (s *Service) StartUploadGate(ctx context.Context, owner, uploadID string) (store.Run, error) {
	uploadID = strings.TrimSpace(uploadID)
	if uploadID == "" {
		return store.Run{}, errors.New("critic_run_panel: an upload target needs the upload id as its source")
	}
	if !s.host.PanelConfigured(s.host.Config()) {
		s.host.Log().Refuse("uploads", "gate_panel_offline", "MCP upload submit held: the panel is not configured on this server (no MiMo key), so nothing was judged and the upload stays staged",
			"owner", owner, "upload_id", uploadID)
		return store.Run{}, errors.New("panel offline: the critic panel is not configured on this server, so the upload was not judged and stays staged")
	}
	if _, err := s.host.Uploads().SubmitWithOptions(owner, uploadID, staging.SubmitOptions{}); err != nil {
		if errors.Is(err, staging.ErrNotFound) {
			return store.Run{}, fmt.Errorf("critic_run_panel: no upload %s for this owner, or it was already submitted", uploadID)
		}
		if errors.Is(err, staging.ErrInvalidState) {
			return store.Run{}, fmt.Errorf("critic_run_panel: upload %s cannot be submitted from its current state", uploadID)
		}
		s.host.Log().Refuse("uploads", "gate_submit_failed", "MCP upload submit failed", "owner", owner, "upload_id", uploadID, "error", err.Error())
		return store.Run{}, errors.New("critic_run_panel: the upload could not be submitted")
	}
	go s.host.RunGate(context.Background(), owner, uploadID)

	// The gate stamps the created run's id on the upload record
	// at creation (API contracts lane item 34, Critic 5,
	// 2026-12-07). Read the stamp back: runGate's first step
	// (reading the staged package) can take a moment, so poll
	// the upload record briefly for it, then load the run by
	// id. The old title match is gone: two uploads sharing a
	// title could return each other's gate run, and a retitled
	// upload's run was never found at all.
	deadline := time.Now().Add(15 * time.Second)
	for {
		if up, uerr := s.host.Uploads().Get(owner, uploadID); uerr == nil && up.GateRunID != "" {
			if run, rerr := s.host.Runs().GetRun(owner, up.GateRunID); rerr == nil {
				return run, nil
			}
		}
		if time.Now().After(deadline) {
			s.host.Log().Refuse("uploads", "gate_run_unresolved", "MCP upload submitted but its gate run id was not stamped in time", "owner", owner, "upload_id", uploadID)
			return store.Run{}, errors.New("critic_run_panel: the upload was submitted and its gate is running, but the run record did not appear in time; find it with critic_list_runs")
		}
		select {
		case <-ctx.Done():
			return store.Run{}, ctx.Err()
		case <-time.After(250 * time.Millisecond):
		}
	}
}
