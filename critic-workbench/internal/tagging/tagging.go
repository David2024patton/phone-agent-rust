// Package tagging stamps every chunk of knowledge the workbench sends
// to Cortex with provenance tags: who it came from, what kind of source
// it is, what day it was ingested (from the server clock, never guessed
// by an AI), and how much it can be trusted.
//
// Module: tagging
package tagging

import (
	"errors"
	"fmt"
	"time"
)

// FormatVersion is the version of the Tags wire format.
const FormatVersion = 1

// DateLayout is the calendar day format used for IngestDate and
// SourceDate: YYYY-MM-DD.
const DateLayout = "2006-01-02"

// Trust is how much a chunk can be trusted.
type Trust string

const (
	// TrustProvenWorking means the content was tested and the proof
	// (a run, a test, a bench note) is named in Tags.ProofRef. It can
	// only be set through AttachProof, never at creation time.
	TrustProvenWorking Trust = "proven_working"
	// TrustVerifiedSource means a human or a checked primary source
	// stands behind the content, but it carries no working proof run.
	TrustVerifiedSource Trust = "verified_source"
	// TrustUnverified is the default: the content exists, nobody has
	// vouched for it yet.
	TrustUnverified Trust = "unverified"
	// TrustAIGenerated means the content came out of a model and has
	// not been verified. It is never silently promoted.
	TrustAIGenerated Trust = "ai_generated_unverified"
)

// Owner names. Knowledge is scoped to exactly one owner.
const (
	OwnerDavid  = "david"
	OwnerChris  = "chris"
	OwnerShared = "shared"
)

// Source kinds. These describe what the chunk came from.
const (
	SourceKindRepo   = "repo"
	SourceKindURL    = "url"
	SourceKindUpload = "upload"
	SourceKindScript = "script"
	SourceKindDoc    = "doc"
	SourceKindImage  = "image"
	SourceKindData   = "data"
)

func validOwner(owner string) bool {
	switch owner {
	case OwnerDavid, OwnerChris, OwnerShared:
		return true
	}
	return false
}

func validSourceKind(kind string) bool {
	switch kind {
	case SourceKindRepo, SourceKindURL, SourceKindUpload, SourceKindScript,
		SourceKindDoc, SourceKindImage, SourceKindData:
		return true
	}
	return false
}

func validTrust(t Trust) bool {
	switch t {
	case TrustProvenWorking, TrustVerifiedSource, TrustUnverified, TrustAIGenerated:
		return true
	}
	return false
}

// Tags is the provenance stamp carried by one chunk into Cortex.
//
// IngestedAt is the exact instant of ingest, in UTC. IngestDate is the
// calendar day of ingest in the tagger's location (David's day,
// America/New_York), which near midnight differs from the UTC day.
// SourceDate is the calendar day of the source material itself when it
// is known; SourceDateKnown false means the source carries no date we
// trust, and no date is invented to fill the gap.
type Tags struct {
	FormatVersion   int       `json:"format_version"`
	Owner           string    `json:"owner"`
	SourceKind      string    `json:"source_kind"`
	IngestedAt      time.Time `json:"ingested_at"`
	IngestDate      string    `json:"ingest_date"`
	SourceDate      string    `json:"source_date"`
	SourceDateKnown bool      `json:"source_date_known"`
	Trust           Trust     `json:"trust"`
	ProofRef        string    `json:"proof_ref,omitempty"`
}

// Tagger creates Tags. Now and Loc are injectable so tests can pin the
// clock and the calendar.
type Tagger struct {
	Now func() time.Time
	Loc *time.Location
}

// NewTagger returns a Tagger reading the real server clock, with the
// ingest calendar set to America/New_York. If that zone cannot be
// loaded it falls back to UTC rather than failing.
func NewTagger() *Tagger {
	loc, err := time.LoadLocation("America/New_York")
	if err != nil {
		loc = time.UTC
	}
	return &Tagger{Now: time.Now, Loc: loc}
}

func (g *Tagger) now() time.Time {
	if g != nil && g.Now != nil {
		return g.Now()
	}
	return time.Now()
}

func (g *Tagger) loc() *time.Location {
	if g != nil && g.Loc != nil {
		return g.Loc
	}
	return time.UTC
}

// Tag creates a Tags stamp for one chunk.
//
// The ingest day comes from the tagger's clock alone: IngestedAt is
// Now in UTC, IngestDate is the same instant rendered as a calendar
// day in the tagger's location. No caller supplied date can override
// either. A nil sourceDate means the source date is unknown, recorded
// honestly as SourceDateKnown false with an empty SourceDate.
//
// Passing TrustProvenWorking is refused: nothing is proven at birth.
// Proof is attached later, when a test or run actually passes, through
// AttachProof. The zero Trust becomes TrustUnverified.
func (g *Tagger) Tag(owner, sourceKind string, sourceDate *time.Time, trust Trust) (Tags, error) {
	if !validOwner(owner) {
		return Tags{}, fmt.Errorf("tagging: owner %q is not one of david, chris, shared", owner)
	}
	if !validSourceKind(sourceKind) {
		return Tags{}, fmt.Errorf("tagging: source kind %q is not one of repo, url, upload, script, doc, image, data", sourceKind)
	}
	if trust == TrustProvenWorking {
		return Tags{}, errors.New("tagging: proven_working cannot be set at tag time; attach the proof with AttachProof")
	}
	if trust == "" {
		trust = TrustUnverified
	}
	if !validTrust(trust) {
		return Tags{}, fmt.Errorf("tagging: trust %q is not a known trust level", trust)
	}

	now := g.now()
	t := Tags{
		FormatVersion: FormatVersion,
		Owner:         owner,
		SourceKind:    sourceKind,
		IngestedAt:    now.UTC(),
		IngestDate:    now.In(g.loc()).Format(DateLayout),
		Trust:         trust,
	}
	if sourceDate != nil {
		t.SourceDateKnown = true
		t.SourceDate = sourceDate.UTC().Format(DateLayout)
	}
	if err := t.Validate(); err != nil {
		return Tags{}, err
	}
	return t, nil
}

// AttachProof promotes the tags to TrustProvenWorking, naming the
// proof (a test run, a panel run id, a bench note). An empty proof
// reference is refused: proven without a named proof is exactly the
// slop this tag exists to stop.
func (t Tags) AttachProof(proofRef string) (Tags, error) {
	if proofRef == "" {
		return Tags{}, errors.New("tagging: proof reference is empty; proven_working requires a named proof")
	}
	t.Trust = TrustProvenWorking
	t.ProofRef = proofRef
	if err := t.Validate(); err != nil {
		return Tags{}, err
	}
	return t, nil
}

// MarkVerifiedSource promotes an unverified tag to verified_source.
// It touches nothing else: an ai_generated tag stays ai_generated, and
// a proven tag stays proven. Verification of a source is a weaker
// claim than a working proof and never stands in for one.
func (t Tags) MarkVerifiedSource() Tags {
	if t.Trust == TrustUnverified {
		t.Trust = TrustVerifiedSource
	}
	return t
}

// Validate checks the invariants every Tags value must hold, wherever
// it was built: a known owner and source kind, an ingest day that
// parses as a real YYYY-MM-DD date, a known trust level, and a named
// proof behind any proven_working claim.
func (t Tags) Validate() error {
	if t.FormatVersion != FormatVersion {
		return fmt.Errorf("tagging: format version = %d, want %d", t.FormatVersion, FormatVersion)
	}
	if !validOwner(t.Owner) {
		return fmt.Errorf("tagging: owner %q is not one of david, chris, shared", t.Owner)
	}
	if !validSourceKind(t.SourceKind) {
		return fmt.Errorf("tagging: source kind %q is not one of repo, url, upload, script, doc, image, data", t.SourceKind)
	}
	if _, err := time.Parse(DateLayout, t.IngestDate); err != nil {
		return fmt.Errorf("tagging: ingest date %q does not parse as YYYY-MM-DD: %w", t.IngestDate, err)
	}
	if t.SourceDateKnown {
		if _, err := time.Parse(DateLayout, t.SourceDate); err != nil {
			return fmt.Errorf("tagging: source date %q does not parse as YYYY-MM-DD: %w", t.SourceDate, err)
		}
	} else if t.SourceDate != "" {
		return fmt.Errorf("tagging: source date %q is set but SourceDateKnown is false", t.SourceDate)
	}
	if !validTrust(t.Trust) {
		return fmt.Errorf("tagging: trust %q is not a known trust level", t.Trust)
	}
	if t.Trust == TrustProvenWorking && t.ProofRef == "" {
		return errors.New("tagging: trust is proven_working but ProofRef is empty")
	}
	return nil
}
