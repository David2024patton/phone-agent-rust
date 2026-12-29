package packbuild

// Bundle storage: a BundleStore seam in the consumer module,
// the staging module's discipline (a narrow interface the
// builder depends on, implementations beside it). A bundle
// is a manifest plus a flat set of files; slice XML runs to
// megabytes, so the production implementation is a
// filesystem store (one directory per bundle under the
// configured root, the manifest as manifest.json inside it)
// and tests use the in-memory store. Nothing is stored until
// the whole build has passed verify: Put is the build's last
// step, so a failed build never leaves a partial bundle
// behind as good.

import (
	"encoding/json"
	"errors"
	"fmt"
	"os"
	"path/filepath"
	"sort"
	"strings"
	"sync"
)

// ManifestFileName is the manifest's own file name inside a
// bundle directory.
const ManifestFileName = "manifest.json"

// BundleStore stores and reads pack bundles by id.
type BundleStore interface {
	// Put stores one finished bundle: its manifest and its
	// files, keyed by the manifest's id.
	Put(m Manifest, files map[string][]byte) error
	// Get reads one bundle's manifest by id.
	Get(id string) (Manifest, error)
	// ReadFile reads one stored file out of a bundle.
	ReadFile(id, name string) ([]byte, error)
	// List returns every stored manifest, newest first.
	List() ([]Manifest, error)
}

// ErrBundleNotFound reports a bundle id the store does not
// hold.
var ErrBundleNotFound = errors.New("packbuild: bundle not found")

// validBundleID refuses ids that could walk the filesystem
// store: bundle ids are minted by internal/idgen and carry
// no separators or dots beyond the prefix shape.
func validBundleID(id string) bool {
	if id == "" || strings.Contains(id, "/") || strings.Contains(id, "\\") || strings.Contains(id, "..") {
		return false
	}
	return true
}

// validBundleFileName refuses stored file names that could
// walk out of the bundle directory: bundle files are flat.
func validBundleFileName(name string) bool {
	if name == "" || name == ManifestFileName {
		return false
	}
	if strings.Contains(name, "/") || strings.Contains(name, "\\") || strings.Contains(name, "..") {
		return false
	}
	return true
}

// FileStore is the filesystem BundleStore: one directory per
// bundle under Root, written to a staging name and renamed
// into place so a crashed Put never leaves a half bundle
// readable under its final id.
type FileStore struct {
	Root string
}

// NewFileStore builds the filesystem store at root.
func NewFileStore(root string) *FileStore { return &FileStore{Root: root} }

// Put stores the bundle under Root/<id>.
func (s *FileStore) Put(m Manifest, files map[string][]byte) error {
	if !validBundleID(m.ID) {
		return fmt.Errorf("packbuild: invalid bundle id %q", m.ID)
	}
	if err := os.MkdirAll(s.Root, 0o755); err != nil {
		return fmt.Errorf("packbuild: creating bundle root: %w", err)
	}
	staging, err := os.MkdirTemp(s.Root, ".staging-")
	if err != nil {
		return fmt.Errorf("packbuild: creating bundle staging dir: %w", err)
	}
	defer os.RemoveAll(staging)
	names := make([]string, 0, len(files))
	for name := range files {
		names = append(names, name)
	}
	sort.Strings(names)
	for _, name := range names {
		if !validBundleFileName(name) {
			return fmt.Errorf("packbuild: invalid bundle file name %q", name)
		}
		if err := os.WriteFile(filepath.Join(staging, name), files[name], 0o644); err != nil {
			return fmt.Errorf("packbuild: writing bundle file %s: %w", name, err)
		}
	}
	m.Files = names
	raw, err := json.MarshalIndent(m, "", "  ")
	if err != nil {
		return fmt.Errorf("packbuild: encoding manifest: %w", err)
	}
	if err := os.WriteFile(filepath.Join(staging, ManifestFileName), raw, 0o644); err != nil {
		return fmt.Errorf("packbuild: writing manifest: %w", err)
	}
	final := filepath.Join(s.Root, m.ID)
	if _, err := os.Stat(final); err == nil {
		return fmt.Errorf("packbuild: bundle %s already exists", m.ID)
	}
	if err := os.Rename(staging, final); err != nil {
		return fmt.Errorf("packbuild: storing bundle: %w", err)
	}
	return nil
}

// Get reads the manifest for id.
func (s *FileStore) Get(id string) (Manifest, error) {
	if !validBundleID(id) {
		return Manifest{}, ErrBundleNotFound
	}
	raw, err := os.ReadFile(filepath.Join(s.Root, id, ManifestFileName))
	if err != nil {
		if os.IsNotExist(err) {
			return Manifest{}, ErrBundleNotFound
		}
		return Manifest{}, fmt.Errorf("packbuild: reading manifest: %w", err)
	}
	var m Manifest
	if err := json.Unmarshal(raw, &m); err != nil {
		return Manifest{}, fmt.Errorf("packbuild: decoding manifest for %s: %w", id, err)
	}
	return m, nil
}

// ReadFile reads one file out of a stored bundle.
func (s *FileStore) ReadFile(id, name string) ([]byte, error) {
	if !validBundleID(id) || !validBundleFileName(name) {
		return nil, ErrBundleNotFound
	}
	raw, err := os.ReadFile(filepath.Join(s.Root, id, name))
	if err != nil {
		if os.IsNotExist(err) {
			return nil, ErrBundleNotFound
		}
		return nil, fmt.Errorf("packbuild: reading bundle file: %w", err)
	}
	return raw, nil
}

// List returns every stored manifest, newest first.
func (s *FileStore) List() ([]Manifest, error) {
	entries, err := os.ReadDir(s.Root)
	if err != nil {
		if os.IsNotExist(err) {
			return nil, nil
		}
		return nil, fmt.Errorf("packbuild: listing bundle root: %w", err)
	}
	var out []Manifest
	for _, e := range entries {
		if !e.IsDir() || strings.HasPrefix(e.Name(), ".") {
			continue
		}
		m, err := s.Get(e.Name())
		if err != nil {
			continue
		}
		out = append(out, m)
	}
	sortManifestsNewestFirst(out)
	return out, nil
}

// MemStore is the in-memory BundleStore for tests and for a
// server construction that wires no store: bundles live for
// the process lifetime only.
type MemStore struct {
	mu      sync.Mutex
	bundles map[string]memBundle
}

type memBundle struct {
	manifest Manifest
	files    map[string][]byte
}

// NewMemStore builds an empty in-memory store.
func NewMemStore() *MemStore {
	return &MemStore{bundles: map[string]memBundle{}}
}

// Put stores the bundle in memory.
func (s *MemStore) Put(m Manifest, files map[string][]byte) error {
	if !validBundleID(m.ID) {
		return fmt.Errorf("packbuild: invalid bundle id %q", m.ID)
	}
	names := make([]string, 0, len(files))
	copied := make(map[string][]byte, len(files))
	for name, raw := range files {
		if !validBundleFileName(name) {
			return fmt.Errorf("packbuild: invalid bundle file name %q", name)
		}
		names = append(names, name)
		copied[name] = append([]byte(nil), raw...)
	}
	sort.Strings(names)
	m.Files = names
	s.mu.Lock()
	defer s.mu.Unlock()
	if _, exists := s.bundles[m.ID]; exists {
		return fmt.Errorf("packbuild: bundle %s already exists", m.ID)
	}
	s.bundles[m.ID] = memBundle{manifest: m, files: copied}
	return nil
}

// Get reads the manifest for id.
func (s *MemStore) Get(id string) (Manifest, error) {
	s.mu.Lock()
	defer s.mu.Unlock()
	b, ok := s.bundles[id]
	if !ok {
		return Manifest{}, ErrBundleNotFound
	}
	return b.manifest, nil
}

// ReadFile reads one file out of a stored bundle.
func (s *MemStore) ReadFile(id, name string) ([]byte, error) {
	s.mu.Lock()
	defer s.mu.Unlock()
	b, ok := s.bundles[id]
	if !ok {
		return nil, ErrBundleNotFound
	}
	raw, ok := b.files[name]
	if !ok {
		return nil, ErrBundleNotFound
	}
	return append([]byte(nil), raw...), nil
}

// List returns every stored manifest, newest first.
func (s *MemStore) List() ([]Manifest, error) {
	s.mu.Lock()
	defer s.mu.Unlock()
	out := make([]Manifest, 0, len(s.bundles))
	for _, b := range s.bundles {
		out = append(out, b.manifest)
	}
	sortManifestsNewestFirst(out)
	return out, nil
}

// sortManifestsNewestFirst orders manifests by creation,
// newest first, id as the tiebreak.
func sortManifestsNewestFirst(ms []Manifest) {
	sort.Slice(ms, func(i, j int) bool {
		if ms[i].CreatedAt.Equal(ms[j].CreatedAt) {
			return ms[i].ID > ms[j].ID
		}
		return ms[i].CreatedAt.After(ms[j].CreatedAt)
	})
}
