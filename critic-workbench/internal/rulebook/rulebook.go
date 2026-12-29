// Package rulebook carries the Critic rulebook inside the
// workbench: the manifest, the five checklists, the reference
// files, the calibration set, and the Critic SOUL routing rules,
// extracted whole from the Critic repo and embedded in the binary
// as data (PLAN S13, TODO T-E.1).
//
// The bundle is versioned by the manifest registryHash. Every
// report the panel produces can stamp that hash and name the exact
// rulebook it was judged against. Bundle updates arrive as new
// full-text copies of the Critic repo and replace the bundle whole
// through scripts/extract-rulebook.py; nothing in the bundle is
// hand edited.
//
// Loading is strict and loud. A bundle whose stamp, manifest, or
// checklists do not validate is refused whole, with the refusal on
// the diag channel and a typed error to the caller: a panel that
// judges against a half-loaded rulebook would be worse than one
// that refuses to run.
package rulebook

import (
	"embed"
	"encoding/json"
	"errors"
	"fmt"
	"io/fs"
	"sort"
	"strings"

	"criticworkbench/internal/diag"
)

//go:embed bundle
var bundleFS embed.FS

// LensOrder is the stable spine order of the five Critic lenses.
// Reports and prompt sections walk the lenses in this order, never
// in map or filesystem order.
var LensOrder = []string{"claims", "code", "compliance", "growth", "ux"}

// ErrInvalidBundle marks every bundle validation refusal, so
// callers can tell a bad rulebook apart from an I/O failure with
// errors.Is.
var ErrInvalidBundle = errors.New("rulebook: invalid bundle")

// Stamp is the provenance record generated at extraction time
// (scripts/extract-rulebook.py) and stored as bundle/bundle.json.
// RegistryHash is the version identity of the rulebook; SourceHead
// is the Critic repo commit the bundle was extracted from.
type Stamp struct {
	FormatVersion int    `json:"format_version"`
	SourceRepo    string `json:"source_repo"`
	SourceHead    string `json:"source_head"`
	RegistryHash  string `json:"registry_hash"`
	ExtractedFrom string `json:"extracted_from"`
	FileCount     int    `json:"file_count"`
}

// Stack is one manifest stack entry: a language or framework the
// Critic knows how to gate, with the markers that detect it.
type Stack struct {
	Name         string          `json:"stack"`
	LanguageFile string          `json:"languageFile"`
	Detect       json.RawMessage `json:"detect"`
}

// Tool is one manifest tool entry. Probe and Install keep their
// raw JSON: their shapes vary by tool and the panel only needs the
// names and counts today.
type Tool struct {
	Name    string          `json:"name"`
	Probe   json.RawMessage `json:"probe"`
	Install json.RawMessage `json:"install"`
}

// Gate is one manifest gate entry: a named check bound to a stack.
type Gate struct {
	ID                string         `json:"id"`
	Stack             string         `json:"stack"`
	Argv              []string       `json:"argv"`
	Shell             bool           `json:"shell"`
	Required          bool           `json:"required"`
	Modes             []string       `json:"modes"`
	ExitMap           map[string]int `json:"exitMap"`
	EvidenceArtifacts []string       `json:"evidenceArtifacts"`
	TimeoutSec        int            `json:"timeoutSec"`
}

// manifest is the parsed critic.manifest.json. Only the fields the
// workbench reasons about are modeled; the bundle keeps the file
// verbatim for anything later lanes need.
type manifest struct {
	SchemaVersion int     `json:"schemaVersion"`
	Name          string  `json:"name"`
	RegistryHash  string  `json:"registryHash"`
	Stacks        []Stack `json:"stacks"`
	Tools         []Tool  `json:"tools"`
	Gates         []Gate  `json:"gates"`
}

// ManifestSummary is the report-facing digest of the manifest:
// the counts a verdict cites, plus the names behind them.
type ManifestSummary struct {
	Name          string
	SchemaVersion int
	RegistryHash  string
	Stacks        int
	Tools         int
	Gates         int
	StackNames    []string
	ToolNames     []string
	GateIDs       []string
}

// Item is one checklist entry: a single check the panel can cite
// by ID, with the criteria that decide it. Applicability and
// Taxonomy keep their raw JSON (their inner shapes are the Critic
// repo's own vocabulary); the fields the workbench reasons about
// are modeled directly. Lens is filled in by the loader from the
// checklist the item came from; it is not a field of the item JSON.
type Item struct {
	ID               string          `json:"id"`
	Title            string          `json:"title"`
	Level            int             `json:"level"`
	SeverityIfFailed string          `json:"severityIfFailed"`
	RubricRef        string          `json:"rubricRef"`
	Applicability    json.RawMessage `json:"applicability"`
	EvidenceTypes    []string        `json:"evidenceTypes"`
	PassCriteria     string          `json:"passCriteria"`
	FailCriteria     string          `json:"failCriteria"`
	HowToTest        string          `json:"howToTest"`
	Taxonomy         json.RawMessage `json:"taxonomy"`
	Status           string          `json:"status"`

	Lens string `json:"-"`
}

// checklist is the parsed shape of one lens checklist file.
type checklist struct {
	SchemaVersion int    `json:"schemaVersion"`
	Lens          string `json:"lens"`
	Version       string `json:"version"`
	Items         []Item `json:"items"`
}

// Rulebook is a validated, in-memory Critic bundle. It is safe for
// concurrent reads after Load returns.
type Rulebook struct {
	stamp       Stamp
	summary     ManifestSummary
	items       map[string][]Item
	byID        map[string]Item
	references  map[string]string
	calibration map[string]string
	soul        string
}

// Load reads the embedded bundle, validates it whole, and returns
// it ready for the panel. A nil logger discards diagnostics, the
// repo pattern for library-style packages. Any validation failure
// is a refusal: logged on the diag channel and returned as an
// error wrapping ErrInvalidBundle.
func Load(log *diag.Logger) (*Rulebook, error) {
	sub, err := fs.Sub(bundleFS, "bundle")
	if err != nil {
		return nil, fmt.Errorf("rulebook: open embedded bundle: %w", err)
	}
	return load(sub, log)
}

// load is the working half of Load, split out so tests can drive
// corrupted bundles through a substitute filesystem.
func load(fsys fs.FS, log *diag.Logger) (*Rulebook, error) {
	if log == nil {
		log = diag.Discard("rulebook")
	}
	rb, err := parse(fsys)
	if err != nil {
		log.Refuse("rulebook", "bundle_invalid",
			"critic rulebook bundle refused; the panel must not judge against it",
			"error", err.Error())
		return nil, err
	}
	total := 0
	for _, lens := range LensOrder {
		total += len(rb.items[lens])
	}
	log.Verdict("rulebook", "bundle_loaded",
		"critic rulebook bundle loaded and validated",
		"registry_hash", rb.stamp.RegistryHash,
		"source_head", rb.stamp.SourceHead,
		"items", total,
		"files", rb.stamp.FileCount)
	return rb, nil
}

// invalid builds one validation refusal error.
func invalid(format string, args ...any) error {
	return fmt.Errorf("%w: %s", ErrInvalidBundle, fmt.Sprintf(format, args...))
}

// parse reads and validates every piece of the bundle. The checks,
// in order: the stamp is present and sane, the payload on disk is
// exactly the payload the stamp counts, the manifest parses and
// its registry hash matches the stamp, every lens checklist is
// present and declares its own lens, every item carries an ID, a
// title, and non-empty pass and fail criteria, item IDs are unique
// across the whole bundle, and the SOUL, at least one reference
// file, and at least one calibration file are present and
// readable.
func parse(fsys fs.FS) (*Rulebook, error) {
	stampRaw, err := fs.ReadFile(fsys, "bundle.json")
	if err != nil {
		return nil, invalid("read bundle.json: %v", err)
	}
	var stamp Stamp
	if err := json.Unmarshal(stampRaw, &stamp); err != nil {
		return nil, invalid("parse bundle.json: %v", err)
	}
	if stamp.FormatVersion != 1 {
		return nil, invalid("stamp format_version %d, want 1", stamp.FormatVersion)
	}
	for field, value := range map[string]string{
		"source_repo": stamp.SourceRepo, "source_head": stamp.SourceHead,
		"registry_hash": stamp.RegistryHash, "extracted_from": stamp.ExtractedFrom,
	} {
		if strings.TrimSpace(value) == "" {
			return nil, invalid("stamp field %s is empty", field)
		}
	}
	if stamp.FileCount <= 0 {
		return nil, invalid("stamp file_count %d, want a positive count", stamp.FileCount)
	}

	// The payload on disk must be exactly what the stamp counts:
	// every file under the bundle root except the stamp itself.
	payload := 0
	err = fs.WalkDir(fsys, ".", func(path string, d fs.DirEntry, err error) error {
		if err != nil {
			return err
		}
		if !d.IsDir() && path != "bundle.json" {
			payload++
		}
		return nil
	})
	if err != nil {
		return nil, invalid("walk bundle: %v", err)
	}
	if payload != stamp.FileCount {
		return nil, invalid("stamp file_count %d, but the bundle carries %d payload files",
			stamp.FileCount, payload)
	}

	manRaw, err := fs.ReadFile(fsys, "manifest.json")
	if err != nil {
		return nil, invalid("read manifest.json: %v", err)
	}
	var man manifest
	if err := json.Unmarshal(manRaw, &man); err != nil {
		return nil, invalid("parse manifest.json: %v", err)
	}
	if man.SchemaVersion != 1 {
		return nil, invalid("manifest schemaVersion %d, want 1", man.SchemaVersion)
	}
	if man.RegistryHash != stamp.RegistryHash {
		return nil, invalid("registry hash mismatch: stamp %s, manifest %s",
			stamp.RegistryHash, man.RegistryHash)
	}
	if len(man.Stacks) == 0 || len(man.Tools) == 0 || len(man.Gates) == 0 {
		return nil, invalid("manifest is hollow: %d stacks, %d tools, %d gates",
			len(man.Stacks), len(man.Tools), len(man.Gates))
	}

	rb := &Rulebook{
		stamp:       stamp,
		items:       make(map[string][]Item, len(LensOrder)),
		byID:        make(map[string]Item),
		references:  make(map[string]string),
		calibration: make(map[string]string),
	}
	for _, lens := range LensOrder {
		raw, err := fs.ReadFile(fsys, "checklists/"+lens+".json")
		if err != nil {
			return nil, invalid("read checklist for lens %s: %v", lens, err)
		}
		var cl checklist
		if err := json.Unmarshal(raw, &cl); err != nil {
			return nil, invalid("parse checklist for lens %s: %v", lens, err)
		}
		if cl.SchemaVersion != 1 {
			return nil, invalid("checklist %s schemaVersion %d, want 1", lens, cl.SchemaVersion)
		}
		if cl.Lens != lens {
			return nil, invalid("checklist file for lens %s declares lens %q", lens, cl.Lens)
		}
		if len(cl.Items) == 0 {
			return nil, invalid("checklist %s carries no items", lens)
		}
		for i := range cl.Items {
			it := cl.Items[i]
			it.Lens = lens
			if strings.TrimSpace(it.ID) == "" {
				return nil, invalid("checklist %s item %d has an empty id", lens, i)
			}
			if strings.TrimSpace(it.Title) == "" {
				return nil, invalid("item %s has an empty title", it.ID)
			}
			if strings.TrimSpace(it.PassCriteria) == "" || strings.TrimSpace(it.FailCriteria) == "" {
				return nil, invalid("item %s has empty pass or fail criteria", it.ID)
			}
			if _, dup := rb.byID[it.ID]; dup {
				return nil, invalid("duplicate item id %s (lens %s)", it.ID, lens)
			}
			rb.byID[it.ID] = it
			rb.items[lens] = append(rb.items[lens], it)
		}
	}

	soulRaw, err := fs.ReadFile(fsys, "soul.md")
	if err != nil {
		return nil, invalid("read soul.md: %v", err)
	}
	if strings.TrimSpace(string(soulRaw)) == "" {
		return nil, invalid("soul.md is empty")
	}
	rb.soul = string(soulRaw)

	err = fs.WalkDir(fsys, "references", func(path string, d fs.DirEntry, err error) error {
		if err != nil {
			return err
		}
		if d.IsDir() {
			return nil
		}
		raw, err := fs.ReadFile(fsys, path)
		if err != nil {
			return invalid("read reference %s: %v", path, err)
		}
		name := strings.TrimPrefix(path, "references/")
		rb.references[name] = string(raw)
		return nil
	})
	if err != nil {
		return nil, err
	}
	if len(rb.references) == 0 {
		return nil, invalid("bundle carries no reference files")
	}

	err = fs.WalkDir(fsys, "calibration", func(path string, d fs.DirEntry, err error) error {
		if err != nil {
			return err
		}
		if d.IsDir() {
			return nil
		}
		raw, err := fs.ReadFile(fsys, path)
		if err != nil {
			return invalid("read calibration file %s: %v", path, err)
		}
		name := strings.TrimPrefix(path, "calibration/")
		rb.calibration[name] = string(raw)
		return nil
	})
	if err != nil {
		return nil, err
	}
	if len(rb.calibration) == 0 {
		return nil, invalid("bundle carries no calibration files")
	}

	summary := ManifestSummary{
		Name:          man.Name,
		SchemaVersion: man.SchemaVersion,
		RegistryHash:  man.RegistryHash,
		Stacks:        len(man.Stacks),
		Tools:         len(man.Tools),
		Gates:         len(man.Gates),
	}
	for _, s := range man.Stacks {
		summary.StackNames = append(summary.StackNames, s.Name)
	}
	for _, t := range man.Tools {
		summary.ToolNames = append(summary.ToolNames, t.Name)
	}
	for _, g := range man.Gates {
		summary.GateIDs = append(summary.GateIDs, g.ID)
	}
	sort.Strings(summary.GateIDs)
	rb.summary = summary
	return rb, nil
}

// Stamp returns the bundle provenance stamp. RegistryHash is the
// value reports cite as the rulebook version.
func (r *Rulebook) Stamp() Stamp { return r.stamp }

// Lenses returns the five lens names in their stable spine order.
func (r *Rulebook) Lenses() []string {
	out := make([]string, len(LensOrder))
	copy(out, LensOrder)
	return out
}

// Items returns the checklist items of one lens, in bundle order.
// An unknown lens returns nil. The slice is a copy; the items in
// it are values.
func (r *Rulebook) Items(lens string) []Item {
	src, ok := r.items[lens]
	if !ok {
		return nil
	}
	out := make([]Item, len(src))
	copy(out, src)
	return out
}

// ItemByID finds one checklist item by its Critic ID, across all
// lenses. The second return is false when the ID is not in the
// bundle.
func (r *Rulebook) ItemByID(id string) (Item, bool) {
	it, ok := r.byID[id]
	return it, ok
}

// ItemCount returns the total number of checklist items in the
// bundle, across all lenses.
func (r *Rulebook) ItemCount() int { return len(r.byID) }

// Manifest returns the manifest summary: stack, tool, and gate
// counts, plus the names and IDs behind them.
func (r *Rulebook) Manifest() ManifestSummary { return r.summary }

// References returns the bundle's reference files, keyed by path
// relative to the references root (for example
// "languages/go.yaml" or "rubric.json"). The map is a copy.
func (r *Rulebook) References() map[string]string {
	out := make(map[string]string, len(r.references))
	for k, v := range r.references {
		out[k] = v
	}
	return out
}

// Calibration returns the bundle's calibration files, keyed by
// path relative to the calibration root (for example "README.md"
// or "ground-truth.json"). The map is a copy.
func (r *Rulebook) Calibration() map[string]string {
	out := make(map[string]string, len(r.calibration))
	for k, v := range r.calibration {
		out[k] = v
	}
	return out
}

// Soul returns the Critic SOUL routing rules, verbatim. Prompt
// builders quote from it; nothing in the workbench rewrites it.
func (r *Rulebook) Soul() string { return r.soul }
