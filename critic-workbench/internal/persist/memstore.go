package persist

// The in-memory record store: the fallback backend the
// profile service and the survey store ride when no
// workbench database is configured, and the shape the
// workbench's tests build on.

import (
	"context"
	"encoding/json"
	"sort"
	"sync"
)

// MemRecordStore is an in-memory RecordStore: records are held as
// their marshaled JSON, exactly like the real client returns, so
// the DTO round trip is exercised even with no database. Safe for
// concurrent use.
type MemRecordStore struct {
	mu     sync.Mutex
	tables map[string]map[string]json.RawMessage
}

func NewMemRecordStore() *MemRecordStore {
	return &MemRecordStore{tables: map[string]map[string]json.RawMessage{}}
}

func (m *MemRecordStore) Put(_ context.Context, table, id string, record any) error {
	raw, err := json.Marshal(record)
	if err != nil {
		return err
	}
	m.mu.Lock()
	defer m.mu.Unlock()
	t, ok := m.tables[table]
	if !ok {
		t = map[string]json.RawMessage{}
		m.tables[table] = t
	}
	t[id] = raw
	return nil
}

func (m *MemRecordStore) Get(_ context.Context, table, id string) (json.RawMessage, bool, error) {
	m.mu.Lock()
	defer m.mu.Unlock()
	raw, ok := m.tables[table][id]
	return raw, ok, nil
}

func (m *MemRecordStore) GetAll(_ context.Context, table string) ([]json.RawMessage, error) {
	m.mu.Lock()
	defer m.mu.Unlock()
	ids := make([]string, 0, len(m.tables[table]))
	for id := range m.tables[table] {
		ids = append(ids, id)
	}
	sort.Strings(ids)
	out := make([]json.RawMessage, 0, len(ids))
	for _, id := range ids {
		out = append(out, m.tables[table][id])
	}
	return out, nil
}

// GetAllPaged on the in-memory store is GetAll: the fake has
// no server page cap to page past.
func (m *MemRecordStore) GetAllPaged(ctx context.Context, table string) ([]json.RawMessage, error) {
	return m.GetAll(ctx, table)
}

func (m *MemRecordStore) Delete(_ context.Context, table, id string) error {
	m.mu.Lock()
	defer m.mu.Unlock()
	delete(m.tables[table], id)
	return nil
}

// PutRaw stores a raw record body verbatim, for tests that
// need a stored shape Put would never produce.
func (m *MemRecordStore) PutRaw(table, id string, raw json.RawMessage) {
	m.mu.Lock()
	defer m.mu.Unlock()
	t, ok := m.tables[table]
	if !ok {
		t = map[string]json.RawMessage{}
		m.tables[table] = t
	}
	t[id] = raw
}
