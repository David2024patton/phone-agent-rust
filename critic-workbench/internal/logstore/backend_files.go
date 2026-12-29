package logstore

import (
	"context"
	"encoding/json"
	"fmt"
	"os"
	"path/filepath"
	"strings"
)

// fileBackend is the files plug behind the seam (Wave 2
// Lane J, 2026-12-09): one file per run under a directory,
// the file holding exactly the record bytes the SurrealDB
// backend stores (json.Marshal of the same Record, no
// database-injected id), so a record means the same thing
// on either backend. Writes land on a staging file in the
// same directory and are renamed into place, so a crashed
// write never leaves a half record readable under its
// final name (the packbuild FileStore discipline).
type fileBackend struct {
	dir string
}

// NewFileBackend builds the files backend at dir, creating
// the directory when it does not exist. A directory that
// cannot be created or is not a directory is an error the
// attach path names, never a silent degrade decided here.
func NewFileBackend(dir string) (Backend, error) {
	if strings.TrimSpace(dir) == "" {
		return nil, fmt.Errorf("logstore: the files run log backend needs a directory")
	}
	if err := os.MkdirAll(dir, 0o755); err != nil {
		return nil, fmt.Errorf("logstore: creating the run log directory: %w", err)
	}
	info, err := os.Stat(dir)
	if err != nil {
		return nil, fmt.Errorf("logstore: stating the run log directory: %w", err)
	}
	if !info.IsDir() {
		return nil, fmt.Errorf("logstore: the run log path %q is not a directory", dir)
	}
	return &fileBackend{dir: dir}, nil
}

// validRunID refuses ids that could walk the files
// backend: run ids are minted by the run store and carry
// no separators or dot segments (the packbuild bundle id
// predicate, restated for this module's own surface).
func validRunID(id string) bool {
	if id == "" || id == "." {
		return false
	}
	if strings.Contains(id, "/") || strings.Contains(id, "\\") || strings.Contains(id, "..") {
		return false
	}
	return true
}

func (b *fileBackend) path(runID string) string {
	return filepath.Join(b.dir, runID+".json")
}

func (b *fileBackend) PutRecord(_ context.Context, rec Record) error {
	if !validRunID(rec.RunID) {
		return fmt.Errorf("logstore: invalid run id %q for the files backend", rec.RunID)
	}
	raw, err := json.Marshal(rec)
	if err != nil {
		return fmt.Errorf("logstore: encoding the run log for %s: %w", rec.RunID, err)
	}
	if err := os.MkdirAll(b.dir, 0o755); err != nil {
		return fmt.Errorf("logstore: creating the run log directory: %w", err)
	}
	staging, err := os.CreateTemp(b.dir, ".staging-")
	if err != nil {
		return fmt.Errorf("logstore: creating a run log staging file: %w", err)
	}
	stagingName := staging.Name()
	defer os.Remove(stagingName)
	if _, err := staging.Write(raw); err != nil {
		staging.Close()
		return fmt.Errorf("logstore: writing the run log for %s: %w", rec.RunID, err)
	}
	if err := staging.Close(); err != nil {
		return fmt.Errorf("logstore: closing the run log for %s: %w", rec.RunID, err)
	}
	if err := os.Rename(stagingName, b.path(rec.RunID)); err != nil {
		return fmt.Errorf("logstore: storing the run log for %s: %w", rec.RunID, err)
	}
	return nil
}

func (b *fileBackend) GetRecord(_ context.Context, runID string) (Record, bool, error) {
	if !validRunID(runID) {
		return Record{}, false, nil
	}
	raw, err := os.ReadFile(b.path(runID))
	if err != nil {
		if os.IsNotExist(err) {
			return Record{}, false, nil
		}
		return Record{}, false, fmt.Errorf("logstore: reading the run log for %s: %w", runID, err)
	}
	var rec Record
	if err := json.Unmarshal(raw, &rec); err != nil {
		// One absent shape at the store surface: a record
		// that does not decode reads as no record, the
		// Backend contract.
		return Record{}, false, nil
	}
	return rec, true, nil
}
