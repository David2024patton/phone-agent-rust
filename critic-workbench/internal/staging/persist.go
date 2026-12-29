package staging

import (
	"fmt"

	"criticworkbench/internal/diag"
)

// UploadBundle is one staged upload together with its chunks. It is
// the unit a Persister loads and saves, so a restart restores an
// upload whole or not at all.
type UploadBundle struct {
	Upload Upload
	Chunks []Chunk
}

// Persister is the durability seam for the staging service.
// SaveUploadData receives a complete snapshot of one upload (the
// upload plus copies of its chunks) on every mutation of that
// upload, so the persisted state is always current. LoadUploads
// returns every persisted bundle for hydration at startup.
//
// The seam is defined here so a SurrealDB adapter can be written
// against it without touching this package. Until an adapter is
// wired in cmd/workbench, the service runs memory only (the
// in-memory default) and staged uploads do not survive a restart;
// that gap is known and reported, not hidden.
type Persister interface {
	SaveUploadData(upload Upload, chunks []Chunk) error
	LoadUploads() ([]UploadBundle, error)
}

// SetPersister attaches a Persister and a diagnostic logger to the
// service, then hydrates every persisted bundle into the in-memory
// maps. Restored uploads keep their owner scoping: hydration writes
// the same maps the owner checked reads consult.
//
// A nil Persister is refused. If LoadUploads fails, the error is
// returned and the service is left exactly as it was: no persister
// is attached and no partial hydration is applied.
func (s *Service) SetPersister(p Persister, log *diag.Logger) error {
	if p == nil {
		return fmt.Errorf("%w: persister is required", ErrInvalidInput)
	}
	bundles, err := p.LoadUploads()
	if err != nil {
		return fmt.Errorf("staging: load persisted uploads: %w", err)
	}
	s.mu.Lock()
	defer s.mu.Unlock()
	s.persister = p
	s.plog = log
	for _, bundle := range bundles {
		up := bundle.Upload
		if up.ID == "" {
			continue
		}
		if _, exists := s.uploads[up.ID]; exists {
			continue
		}
		s.uploads[up.ID] = up
		chunks := make([]Chunk, len(bundle.Chunks))
		copy(chunks, bundle.Chunks)
		s.chunks[up.ID] = chunks
	}
	return nil
}

// persistUpload snapshots one upload and hands the snapshot to the
// Persister. The snapshot is taken under the lock and the save
// happens after the lock is released, so a slow Persister never
// blocks other staging operations. It is a no-op when no Persister
// is attached.
//
// Persistence is best effort by design, matching the run store: a
// save error is logged as a refusal and never fails the caller's
// operation. The in-memory service stays authoritative for the life
// of the process.
func (s *Service) persistUpload(uploadID string) {
	if s == nil {
		return
	}
	s.mu.RLock()
	p := s.persister
	if p == nil {
		s.mu.RUnlock()
		return
	}
	up, ok := s.uploads[uploadID]
	if !ok {
		s.mu.RUnlock()
		return
	}
	chunks := make([]Chunk, len(s.chunks[uploadID]))
	copy(chunks, s.chunks[uploadID])
	plog := s.plog
	s.mu.RUnlock()

	if err := p.SaveUploadData(up, chunks); err != nil {
		if plog != nil {
			plog.Refuse("staging", "persist_failed", "upload snapshot was not persisted; in-memory state is unaffected",
				"upload_id", uploadID, "error", err.Error())
		}
		s.log.Refuse("staging", "persist_failed", "upload snapshot was not persisted; in-memory state is unaffected",
			"upload_id", uploadID, "error", err.Error())
	}
}
