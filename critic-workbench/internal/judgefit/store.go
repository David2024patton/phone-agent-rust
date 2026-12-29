package judgefit

import (
	"context"
	"encoding/json"
	"fmt"
	"sort"
	"time"

	"criticworkbench/internal/diag"
	"criticworkbench/internal/persist"
)

// TableJudgeFit is the shelf's table in the persistence
// seam: one record per judge identity.
const TableJudgeFit = "ccw_judge_fit"

// FitRecord is one shelf record as stored: the judge's
// identity, the spec it was fitted with (kept so a drift
// check re-probes the same judge the same way), the
// current manifest's headline numbers kept separate and
// verbatim, the raw current and prior manifests, and the
// drift state. The shape follows the persistence seam's
// DTO discipline (internal/persist): explicit tags, and a
// SurrealID shadow field that soaks up the record id the
// database injects on read while the tagged ID field
// always wins.
type FitRecord struct {
	SurrealID string `json:"id,omitempty"`
	ID        string `json:"ID"`
	Kind      string `json:"Kind"`
	BaseURL   string `json:"BaseURL"`
	Model     string `json:"Model"`
	// Judge is the model name the script itself reported,
	// which is the served model when the spec named none.
	Judge  string `json:"Judge"`
	Server string `json:"Server"`

	// The spec the current manifest was fitted with.
	// Records stored before the instructions_file removal
	// may still carry that key in their stored JSON; it
	// decodes as an unknown field and is ignored, so a
	// legacy record's drift check never replays the path
	// it names.
	SpecInstructionsTokens  int  `json:"SpecInstructionsTokens"`
	SpecOutputReserveTokens int  `json:"SpecOutputReserveTokens"`
	SpecSpeedProbe          bool `json:"SpecSpeedProbe"`

	// The current manifest's numbers, separate and
	// verbatim. ContextSource is the provenance label the
	// script stamps: MEASURED, LOOKED_UP, or ESTIMATED.
	ContextSource    string `json:"ContextSource"`
	ModelMaxContext  *int64 `json:"ModelMaxContext,omitempty"`
	ServedContext    *int64 `json:"ServedContext,omitempty"`
	EffectiveContext *int64 `json:"EffectiveContext,omitempty"`
	SliceBudget      *int64 `json:"SliceBudget,omitempty"`
	BindingLimit     string `json:"BindingLimit"`
	// Verdict is the script's too-small sentence, present
	// only on a fit that measured the judge and found its
	// slice budget under the floor (the exit 1 shape). The
	// record is shelved like any fit, numbers and all, so
	// the shelf shows the judge was measured and refused,
	// never silently missing.
	Verdict              string `json:"Verdict,omitempty"`
	InstructionsTokens   int64  `json:"InstructionsTokens"`
	OutputReserveTokens  int64  `json:"OutputReserveTokens"`
	GPUPoolVRAMBytes     *int64 `json:"GPUPoolVRAMBytes,omitempty"`
	GPUPoolFreeVRAMBytes *int64 `json:"GPUPoolFreeVRAMBytes,omitempty"`

	// CurrentJSON is the raw manifest, stored whole for
	// provenance. PreviousJSON is the manifest this one
	// replaced, kept for drift comparison and history.
	CurrentJSON      string    `json:"CurrentJSON"`
	FittedAt         time.Time `json:"FittedAt"`
	PreviousJSON     string    `json:"PreviousJSON,omitempty"`
	PreviousFittedAt time.Time `json:"PreviousFittedAt,omitempty"`

	// The latest drift check's verdict against the stored
	// manifest: a state, the DRIFT lines when it drifted,
	// and when it was checked.
	DriftState     string    `json:"DriftState"`
	DriftLines     []string  `json:"DriftLines,omitempty"`
	DriftCheckedAt time.Time `json:"DriftCheckedAt,omitempty"`

	UpdatedBy string `json:"UpdatedBy"`
}

// spec rebuilds the Spec this record was fitted with, so a
// drift check re-runs the script against the same judge
// with the same budget inputs.
func (r FitRecord) spec() Spec {
	return Spec{
		Kind:                r.Kind,
		BaseURL:             r.BaseURL,
		Model:               r.Model,
		InstructionsTokens:  r.SpecInstructionsTokens,
		OutputReserveTokens: r.SpecOutputReserveTokens,
		SpeedProbe:          r.SpecSpeedProbe,
	}
}

// ShelfStore is the shelf's storage over the persistence
// seam. A nil records field is the unconfigured state,
// mirroring the judge route store: reads report it, writes
// refuse.
type ShelfStore struct {
	records persist.RecordStore
	log     *diag.Logger
}

// NewShelfStore builds a shelf store over a record store.
func NewShelfStore(records persist.RecordStore, log *diag.Logger) *ShelfStore {
	if log == nil {
		log = diag.Discard("judgefit")
	}
	return &ShelfStore{records: records, log: log.WithModule("judgefit")}
}

// Configured reports whether a record store is attached.
func (s *ShelfStore) Configured() bool {
	return s != nil && s.records != nil
}

// Save writes one shelf record, replacing any record under
// the same identity.
func (s *ShelfStore) Save(ctx context.Context, rec FitRecord) error {
	if !s.Configured() {
		return ErrStoreUnconfigured
	}
	if err := s.records.Put(ctx, TableJudgeFit, rec.ID, rec); err != nil {
		return fmt.Errorf("judgefit: storing the fit for %s: %w", rec.ID, err)
	}
	return nil
}

// Load reads one shelf record by identity. The second
// result is false when no record carries that id.
func (s *ShelfStore) Load(ctx context.Context, id string) (FitRecord, bool, error) {
	if !s.Configured() {
		return FitRecord{}, false, ErrStoreUnconfigured
	}
	raw, found, err := s.records.Get(ctx, TableJudgeFit, id)
	if err != nil {
		return FitRecord{}, false, fmt.Errorf("judgefit: reading the fit for %s: %w", id, err)
	}
	if !found {
		return FitRecord{}, false, nil
	}
	rec, err := decodeRecord(raw)
	if err != nil {
		return FitRecord{}, false, err
	}
	return rec, true, nil
}

// List reads the whole shelf, ordered by identity so the
// doors and Lane D see a stable order.
func (s *ShelfStore) List(ctx context.Context) ([]FitRecord, error) {
	if !s.Configured() {
		return nil, ErrStoreUnconfigured
	}
	raws, err := s.records.GetAll(ctx, TableJudgeFit)
	if err != nil {
		return nil, fmt.Errorf("judgefit: listing the judge shelf: %w", err)
	}
	out := make([]FitRecord, 0, len(raws))
	for _, raw := range raws {
		rec, err := decodeRecord(raw)
		if err != nil {
			return nil, err
		}
		out = append(out, rec)
	}
	sort.Slice(out, func(i, j int) bool { return out[i].ID < out[j].ID })
	return out, nil
}

// decodeRecord unmarshals one stored record. A record that
// does not decode is a loud error, never a silent skip: a
// shelf that hides a corrupt fit would send Lane D to a
// judge nobody verified.
func decodeRecord(raw json.RawMessage) (FitRecord, error) {
	var rec FitRecord
	if err := json.Unmarshal(raw, &rec); err != nil {
		return FitRecord{}, fmt.Errorf("judgefit: a stored judge fit does not decode: %w", err)
	}
	return rec, nil
}
