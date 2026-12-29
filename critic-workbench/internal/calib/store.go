package calib

import (
	"context"
	"encoding/json"
	"fmt"
	"sort"
	"time"

	"criticworkbench/internal/diag"
	"criticworkbench/internal/persist"
)

// TableCalibration is the gate's table in the persistence
// seam: one current record per judge identity.
const TableCalibration = "ccw_pack_calibration"

// CalibRecord is one calibration verdict as stored: the
// judge it belongs to (its shelf identity is the record
// key), the server coordinates the calibration ran
// against, the verdict with its factor or skip reason, the
// counts the verdict rests on, the bundle that supplied
// the sample as provenance, the script's raw output, and
// the prior verdict this one replaced. The shape follows
// the persistence seam's DTO discipline (internal/persist):
// explicit tags, and a SurrealID shadow field that soaks
// up the record id the database injects on read while the
// tagged ID field always wins.
type CalibRecord struct {
	SurrealID string `json:"id,omitempty"`
	// ID is the judge identity (judgefit.Identity of the
	// shelved fit), the record key.
	ID      string `json:"ID"`
	Judge   string `json:"Judge"`
	Kind    string `json:"Kind"`
	BaseURL string `json:"BaseURL"`
	Model   string `json:"Model"`

	// Verdict is CALIBRATED, MISCALIBRATED, or SKIPPED.
	// Factor is the correction factor a MISCALIBRATED
	// verdict printed (1 for CALIBRATED, unused for
	// SKIPPED). SkipReason is a SKIPPED verdict's reason,
	// stored verbatim.
	Verdict           string  `json:"Verdict"`
	Factor            float64 `json:"Factor"`
	SkipReason        string  `json:"SkipReason,omitempty"`
	LocalTokens       int64   `json:"LocalTokens"`
	ServerTokens      int64   `json:"ServerTokens"`
	DifferencePercent float64 `json:"DifferencePercent"`

	// The bundle that supplied the sampled pack, kept as
	// provenance: which bundle, which pack file in it,
	// the source stamp it was built from, and the
	// counting label its verify record carried at
	// calibration time.
	BundleID       string `json:"BundleID"`
	PackFile       string `json:"PackFile"`
	SourceStamp    string `json:"SourceStamp"`
	CountingBefore string `json:"CountingBefore"`

	// RawOutput is the script's stdout, stored whole for
	// provenance.
	RawOutput    string    `json:"RawOutput"`
	CalibratedAt time.Time `json:"CalibratedAt"`

	// The verdict this one replaced, kept the shelf's way:
	// its headline fields and its raw output, so the
	// record shows the judge's calibration history one
	// step back without a second table.
	PreviousVerdict      string    `json:"PreviousVerdict,omitempty"`
	PreviousFactor       float64   `json:"PreviousFactor,omitempty"`
	PreviousSkipReason   string    `json:"PreviousSkipReason,omitempty"`
	PreviousBundleID     string    `json:"PreviousBundleID,omitempty"`
	PreviousCalibratedAt time.Time `json:"PreviousCalibratedAt,omitempty"`
	PreviousRawOutput    string    `json:"PreviousRawOutput,omitempty"`

	UpdatedBy string `json:"UpdatedBy"`
}

// CalibStore is the gate's storage over the persistence
// seam. A nil records field is the unconfigured state,
// mirroring the judge shelf store: reads report it, writes
// refuse.
type CalibStore struct {
	records persist.RecordStore
	log     *diag.Logger
}

// NewCalibStore builds a calibration store over a record
// store.
func NewCalibStore(records persist.RecordStore, log *diag.Logger) *CalibStore {
	if log == nil {
		log = diag.Discard("calib")
	}
	return &CalibStore{records: records, log: log.WithModule("calib")}
}

// Configured reports whether a record store is attached.
func (s *CalibStore) Configured() bool {
	return s != nil && s.records != nil
}

// Save writes one calibration record, replacing any record
// under the same judge identity.
func (s *CalibStore) Save(ctx context.Context, rec CalibRecord) error {
	if !s.Configured() {
		return ErrStoreUnconfigured
	}
	if err := s.records.Put(ctx, TableCalibration, rec.ID, rec); err != nil {
		return fmt.Errorf("calib: storing the calibration for %s: %w", rec.ID, err)
	}
	return nil
}

// Load reads one calibration record by judge identity. The
// second result is false when no record carries that id.
func (s *CalibStore) Load(ctx context.Context, id string) (CalibRecord, bool, error) {
	if !s.Configured() {
		return CalibRecord{}, false, ErrStoreUnconfigured
	}
	raw, found, err := s.records.Get(ctx, TableCalibration, id)
	if err != nil {
		return CalibRecord{}, false, fmt.Errorf("calib: reading the calibration for %s: %w", id, err)
	}
	if !found {
		return CalibRecord{}, false, nil
	}
	rec, err := decodeRecord(raw)
	if err != nil {
		return CalibRecord{}, false, err
	}
	return rec, true, nil
}

// List reads every recorded verdict, ordered by judge
// identity so the doors and Lane D see a stable order.
func (s *CalibStore) List(ctx context.Context) ([]CalibRecord, error) {
	if !s.Configured() {
		return nil, ErrStoreUnconfigured
	}
	raws, err := s.records.GetAll(ctx, TableCalibration)
	if err != nil {
		return nil, fmt.Errorf("calib: listing the calibration verdicts: %w", err)
	}
	out := make([]CalibRecord, 0, len(raws))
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
// gate that hides a corrupt verdict would let Lane D
// dispatch under counting nobody proved.
func decodeRecord(raw json.RawMessage) (CalibRecord, error) {
	var rec CalibRecord
	if err := json.Unmarshal(raw, &rec); err != nil {
		return CalibRecord{}, fmt.Errorf("calib: a stored calibration verdict does not decode: %w", err)
	}
	return rec, nil
}
