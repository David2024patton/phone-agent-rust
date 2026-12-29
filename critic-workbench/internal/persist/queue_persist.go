package persist

// Queue seen persistence (TODO T-H.23): the review queue's
// seen stamps live in ccw_queue_seen through the same
// Persister the other tables use, mirroring the pending
// registry wiring in prpending_persist.go. The stored shape
// is an explicit DTO with the shadow id field, for the
// reason persist.go documents: SurrealDB injects its own
// record id under "id", and the DTO's tagged ID always wins
// on read.

import (
	"context"
	"time"

	"criticworkbench/internal/config"
	"criticworkbench/internal/diag"
	"criticworkbench/internal/queue"
	"criticworkbench/internal/surrealdb"
)

const TableQueueSeen = "ccw_queue_seen"

// queueSeenRecord is the stored shape of a queue.SeenRecord.
type queueSeenRecord struct {
	SurrealID     string    `json:"id,omitempty"`
	ID            string    `json:"ID"`
	Owner         string    `json:"Owner"`
	RepoKey       string    `json:"RepoKey"`
	Number        int       `json:"Number"`
	RunID         string    `json:"RunID"`
	HeadSHA       string    `json:"HeadSHA"`
	SeenAt        time.Time `json:"SeenAt"`
	FormatVersion int       `json:"FormatVersion"`
}

func queueSeenToRecord(r queue.SeenRecord) queueSeenRecord {
	return queueSeenRecord{
		ID: r.ID, Owner: r.Owner, RepoKey: r.RepoKey, Number: r.Number,
		RunID: r.RunID, HeadSHA: r.HeadSHA, SeenAt: r.SeenAt,
		FormatVersion: r.FormatVersion,
	}
}

func (r queueSeenRecord) toSeen() queue.SeenRecord {
	return queue.SeenRecord{
		ID: r.ID, Owner: r.Owner, RepoKey: r.RepoKey, Number: r.Number,
		RunID: r.RunID, HeadSHA: r.HeadSHA, SeenAt: r.SeenAt,
		FormatVersion: r.FormatVersion,
	}
}

func (p *Persister) SaveQueueSeen(rec queue.SeenRecord) error {
	return p.client.Put(context.Background(), TableQueueSeen, rec.ID, queueSeenToRecord(rec))
}

func (p *Persister) LoadQueueSeen() ([]queue.SeenRecord, error) {
	raws, err := p.client.GetAll(context.Background(), TableQueueSeen)
	if err != nil {
		return nil, err
	}
	dtos, err := Decode[queueSeenRecord](raws)
	if err != nil {
		return nil, err
	}
	out := make([]queue.SeenRecord, 0, len(dtos))
	for _, d := range dtos {
		out = append(out, d.toSeen())
	}
	return out, nil
}

// AttachQueueSeenPersistence wires the seen registry to the
// workbench database when it is configured, mirroring
// AttachPRPendingPersistence: unconfigured means in-memory
// with one plain log line; configured but broken is an
// error log and the registry lives in memory for this
// process, never silently.
func AttachQueueSeenPersistence(cfg config.Config, log *diag.Logger, reg *queue.SeenStore) {
	if cfg.SurrealURL == "" || cfg.SurrealUser == "" {
		log.Warn("workbench", "queue_seen_persistence_off", "no workbench database configured; queue seen stamps live in memory only")
		return
	}
	client, err := surrealdb.New(cfg.SurrealURL, cfg.SurrealNS, cfg.SurrealDB, cfg.SurrealUser, cfg.SurrealPass, log)
	if err != nil {
		log.Error("workbench", "queue_seen_persistence_unavailable", "workbench database configured but the client could not be built; queue seen stamps live in memory only", "error", err.Error())
		return
	}
	if err := reg.SetPersister(&Persister{client: client}, log); err != nil {
		log.Error("workbench", "queue_seen_persistence_unavailable", "queue seen stamp hydration failed; the registry lives in memory only for this process", "error", err.Error())
		return
	}
	log.Verdict("workbench", "queue_seen_persistence_on", "queue seen stamps are stored in the workbench database", "db", cfg.SurrealDB)
}
