package persist

// Pending review persistence (TODO T-H.22 wave 5a): the
// prpending registry's records live in ccw_prpending through
// the same Persister the other tables use, mirroring the
// ghinstall wiring in persist.go. The stored shape is an
// explicit DTO with the shadow id field, for the reason
// persist.go documents: SurrealDB injects its own record id
// under "id", and the DTO's tagged ID always wins on read.

import (
	"context"
	"time"

	"criticworkbench/internal/config"
	"criticworkbench/internal/diag"
	"criticworkbench/internal/prpending"
	"criticworkbench/internal/surrealdb"
)

const TablePRPending = "ccw_prpending"

// prpendingRecord is the stored shape of a prpending.Record.
type prpendingRecord struct {
	SurrealID       string    `json:"id,omitempty"`
	Version         int       `json:"Version"`
	ID              string    `json:"ID"`
	Owner           string    `json:"Owner"`
	InstallationID  int64     `json:"InstallationID"`
	RepoKey         string    `json:"RepoKey"`
	Number          int       `json:"Number"`
	HeadSHA         string    `json:"HeadSHA"`
	BaseSHA         string    `json:"BaseSHA"`
	Action          string    `json:"Action"`
	ReceivedAt      time.Time `json:"ReceivedAt"`
	PostedReviewID  int64     `json:"PostedReviewID"`
	PostedCommentID int64     `json:"PostedCommentID"`
	ReviewRunID     string    `json:"ReviewRunID"`
	LastRunID       string    `json:"LastRunID"`
	UpdatedAt       time.Time `json:"UpdatedAt"`
}

func prpendingToRecord(r prpending.Record) prpendingRecord {
	return prpendingRecord{
		Version: r.Version, ID: r.ID, Owner: r.Owner, InstallationID: r.InstallationID,
		RepoKey: r.RepoKey, Number: r.Number, HeadSHA: r.HeadSHA, BaseSHA: r.BaseSHA,
		Action: r.Action, ReceivedAt: r.ReceivedAt,
		PostedReviewID: r.PostedReviewID, PostedCommentID: r.PostedCommentID,
		ReviewRunID: r.ReviewRunID, LastRunID: r.LastRunID,
		UpdatedAt: r.UpdatedAt,
	}
}

func (r prpendingRecord) toPending() prpending.Record {
	return prpending.Record{
		Version: r.Version, ID: r.ID, Owner: r.Owner, InstallationID: r.InstallationID,
		RepoKey: r.RepoKey, Number: r.Number, HeadSHA: r.HeadSHA, BaseSHA: r.BaseSHA,
		Action: r.Action, ReceivedAt: r.ReceivedAt,
		PostedReviewID: r.PostedReviewID, PostedCommentID: r.PostedCommentID,
		ReviewRunID: r.ReviewRunID, LastRunID: r.LastRunID,
		UpdatedAt: r.UpdatedAt,
	}
}

func (p *Persister) SavePRPending(rec prpending.Record) error {
	return p.client.Put(context.Background(), TablePRPending, rec.ID, prpendingToRecord(rec))
}

func (p *Persister) LoadPRPendings() ([]prpending.Record, error) {
	raws, err := p.client.GetAll(context.Background(), TablePRPending)
	if err != nil {
		return nil, err
	}
	dtos, err := Decode[prpendingRecord](raws)
	if err != nil {
		return nil, err
	}
	out := make([]prpending.Record, 0, len(dtos))
	for _, d := range dtos {
		out = append(out, d.toPending())
	}
	return out, nil
}

// AttachPRPendingPersistence wires the pending review
// registry to the workbench database when it is configured,
// mirroring AttachGHInstallPersistence: unconfigured means
// in-memory with one plain log line; configured but broken
// is an error log and the registry lives in memory for this
// process, never silently.
func AttachPRPendingPersistence(cfg config.Config, log *diag.Logger, reg *prpending.Store) {
	if cfg.SurrealURL == "" || cfg.SurrealUser == "" {
		log.Warn("workbench", "prpending_persistence_off", "no workbench database configured; pending review records live in memory only")
		return
	}
	client, err := surrealdb.New(cfg.SurrealURL, cfg.SurrealNS, cfg.SurrealDB, cfg.SurrealUser, cfg.SurrealPass, log)
	if err != nil {
		log.Error("workbench", "prpending_persistence_unavailable", "workbench database configured but the client could not be built; pending review records live in memory only", "error", err.Error())
		return
	}
	if err := reg.SetPersister(&Persister{client: client}, log); err != nil {
		log.Error("workbench", "prpending_persistence_unavailable", "pending review record hydration failed; the registry lives in memory only for this process", "error", err.Error())
		return
	}
	log.Verdict("workbench", "prpending_persistence_on", "pending review records are stored in the workbench database", "db", cfg.SurrealDB)
}
