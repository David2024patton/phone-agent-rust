package persist

// The shared fake record store for the workbench's tests:
// an in-memory RecordStore that serializes every record with
// encoding/json on Put and hands back raw JSON on reads,
// exactly like surrealdb.Client does, and models the real
// server's measured behaviors (the 16,384 byte body cap with
// its 413, the injected table-prefixed record id, and the
// 8 MiB response cap). It lives in the package (not a _test
// file) because the workbench's own tests in cmd/workbench
// build on it too.

import (
	"context"
	"encoding/json"
	"errors"
	"strings"
	"sync"
)

// fakeRecordStore stands in for the SurrealDB client behind the
// persistence adapter. Unlike the in-memory fakePersister in
// internal/auth, it serializes every record with encoding/json on
// Put and hands back raw JSON on GetAll, exactly like
// surrealdb.Client does. That is the whole point: the audit found
// the key hash dying precisely at that serialization boundary,
// and a fake that skips marshaling cannot see it.
//
// The fake also models the three measured behaviors of the real
// SurrealDB 2.7.0 that hid the 2026-10-30 persistence defects
// (corpus gate proof, sections 6 and 7):
//
//   - Put refuses request bodies over 16,384 bytes with the real
//     server's 413 error text. The old fake accepted any size, so
//     corpus-scale upload snapshots "persisted" in tests while the
//     real server refused them.
//   - Every record handed back carries SurrealDB's injected record
//     id, rendered last under the key "id" in table-prefixed form,
//     exactly as the server renders it. The old fake returned
//     records verbatim, so the injected id never overwrote the
//     app's ID field in tests the way it did in production.
//   - GetAll refuses when the table's records total over the real
//     client's 8 MiB response cap, so a load path that needs a
//     whole-table response for a huge table fails here too.
type FakeRecordStore struct {
	mu       sync.Mutex
	tables   map[string]map[string]json.RawMessage
	puts     map[string]int
	failLoad bool
}

func NewFakeRecordStore() *FakeRecordStore {
	return &FakeRecordStore{tables: map[string]map[string]json.RawMessage{}}
}

// FakeMaxResponseBytes mirrors maxResponseBytes in
// internal/surrealdb: a single response read is capped at 8 MiB.
const FakeMaxResponseBytes = 8 << 20

// injectSurrealID renders raw the way SurrealDB 2.7.0 returns it:
// the record's own fields in order, then the server-owned record id
// last, as "id":"<table>:<backtick><record id><backtick>".
func injectSurrealID(table, id string, raw json.RawMessage) json.RawMessage {
	trimmed := strings.TrimSpace(string(raw))
	if !strings.HasSuffix(trimmed, "}") {
		return raw
	}
	injected := `,"id":"` + table + ":`" + id + `"` + `}`
	return json.RawMessage(trimmed[:len(trimmed)-1] + injected)
}

func (f *FakeRecordStore) Put(_ context.Context, table, id string, record any) error {
	raw, err := json.Marshal(record)
	if err != nil {
		return err
	}
	if len(raw) > MaxRecordBodyBytes {
		return errors.New("surrealdb: HTTP 413: length limit exceeded")
	}
	f.mu.Lock()
	defer f.mu.Unlock()
	tbl := f.tables[table]
	if tbl == nil {
		tbl = map[string]json.RawMessage{}
		f.tables[table] = tbl
	}
	tbl[id] = raw
	if f.puts == nil {
		f.puts = map[string]int{}
	}
	f.puts[table]++
	return nil
}

func (f *FakeRecordStore) Get(_ context.Context, table, id string) (json.RawMessage, bool, error) {
	if f.failLoad {
		return nil, false, errors.New("fake database is down")
	}
	f.mu.Lock()
	defer f.mu.Unlock()
	raw, ok := f.tables[table][id]
	if !ok {
		return nil, false, nil
	}
	return injectSurrealID(table, id, raw), true, nil
}

func (f *FakeRecordStore) GetAll(_ context.Context, table string) ([]json.RawMessage, error) {
	if f.failLoad {
		return nil, errors.New("fake database is down")
	}
	f.mu.Lock()
	defer f.mu.Unlock()
	out := []json.RawMessage{}
	total := 0
	for id, raw := range f.tables[table] {
		rendered := injectSurrealID(table, id, raw)
		total += len(rendered)
		out = append(out, rendered)
	}
	if total > FakeMaxResponseBytes {
		return nil, errors.New("surrealdb: HTTP 200: undecodable envelope (fake models the 8 MiB response cap)")
	}
	return out, nil
}

// GetAllPaged on the fake is GetAll: no server page cap here.
func (f *FakeRecordStore) GetAllPaged(ctx context.Context, table string) ([]json.RawMessage, error) {
	return f.GetAll(ctx, table)
}

func (f *FakeRecordStore) Delete(_ context.Context, table, id string) error {
	f.mu.Lock()
	defer f.mu.Unlock()
	delete(f.tables[table], id)
	return nil
}

func (f *FakeRecordStore) putCount(table string) int {
	f.mu.Lock()
	defer f.mu.Unlock()
	return f.puts[table]
}

func (f *FakeRecordStore) count(table string) int {
	f.mu.Lock()
	defer f.mu.Unlock()
	return len(f.tables[table])
}

func (f *FakeRecordStore) raw(table, id string) (json.RawMessage, bool) {
	f.mu.Lock()
	defer f.mu.Unlock()
	raw, ok := f.tables[table][id]
	return raw, ok
}

// PutRaw stores a raw record body verbatim, for tests that
// need a stored shape Put would never produce (a corrupt or
// legacy record, for instance).
func (f *FakeRecordStore) PutRaw(table, id string, raw json.RawMessage) {
	f.mu.Lock()
	defer f.mu.Unlock()
	t, ok := f.tables[table]
	if !ok {
		t = map[string]json.RawMessage{}
		f.tables[table] = t
	}
	t[id] = raw
}

// Raw returns one stored record body verbatim.
func (f *FakeRecordStore) Raw(table, id string) (json.RawMessage, bool) {
	return f.raw(table, id)
}

// Count returns how many records a table holds.
func (f *FakeRecordStore) Count(table string) int {
	return f.count(table)
}

// PutCount returns how many Puts a table has taken.
func (f *FakeRecordStore) PutCount(table string) int {
	return f.putCount(table)
}

// SetFailLoad arms or clears the fake's load failure: while
// armed, every read fails the way a dead store's would.
func (f *FakeRecordStore) SetFailLoad(fail bool) {
	f.mu.Lock()
	defer f.mu.Unlock()
	f.failLoad = fail
}
