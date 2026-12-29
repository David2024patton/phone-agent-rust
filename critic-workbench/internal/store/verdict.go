package store

// verdict.go is the run record's stored verdict (data
// integrity lane item 6, Critic 3, 2026-12-06). The verdict
// itself is computed by the export package (export.VerdictFor
// over the shared report builder), because the store must
// not import export; the completion path computes it and
// stores the word and its basis sentence here, and every
// verdict surface prefers the stored pair over re-deriving.

// SetRunVerdict stores the run's completion verdict: the
// word and its basis sentence, written together by the
// completion path at the moment the run lands done. It is a
// plain stamp, not a derivation: the caller computed the
// pair through the completeness-gated verdict path, and the
// store keeps exactly what it was given. Unlike the fallback
// stamps the write is not first-write-only: a finish-panel
// resume that completes the run again re-stores the verdict
// its own completion computed.
func (m *Memory) SetRunVerdict(owner, id, verdict, basis string) (Run, error) {
	if owner == "" {
		return Run{}, ErrInvalidOwner
	}
	m.mu.Lock()
	run, ok := m.runs[id]
	if !ok || run.Owner != owner {
		m.mu.Unlock()
		return Run{}, ErrNotFound
	}
	run.Verdict = verdict
	run.VerdictBasis = basis
	m.runs[id] = run
	m.mu.Unlock()
	m.persistRun(id)
	return run, nil
}
