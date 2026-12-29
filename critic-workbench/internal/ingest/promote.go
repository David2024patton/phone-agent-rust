package ingest

import (
	"context"
	"encoding/json"
	"fmt"
	"strings"
	"time"

	"criticworkbench/internal/tagging"
)

// TableCortexChunk is the workbench SurrealDB table promoted chunks
// land in. The ccw_ prefix matches the workbench's other tables
// (ccw_user, ccw_run, and friends).
//
// This table exists because of a real gap, stated plainly: when the
// gate was built, the live Cortex service exposed a search API only
// (GET /api/search), and the cortexclient Ingest seam's chunk shape
// (title, text, source) could not carry S11 tags or passports even
// if it wrote. So promotion landed HERE, in the workbench's own
// store, in the exact chunk plus passport shape /api/search
// returns. Cortex has since grown the promote door
// (POST /api/promote at cortex.alphaflux.net) and
// cortexclient.Promote speaks it, proven live 2026-10-30 (T-D.9).
// The gate still promotes through this table until T-D.10 swaps in
// a Cortex-backed Promoter; the gate itself does not change.
const TableCortexChunk = "ccw_cortex_chunk"

// TableCortexChunkPart holds the text fragments of a promoted
// chunk whose whole stored record would exceed the /key body
// limit (Lane 11 item 4, TODO T-B.25). The split is the one
// T-B.23 built for staged uploads and the run store uses for
// run records: fragments first, the header record last, so a
// header never names parts that are not there yet.
const TableCortexChunkPart = "ccw_cortex_chunk_part"

// MaxPromotedRecordBodyBytes is SurrealDB 2.7.0's measured
// /key request body limit, the same value
// persist.MaxRecordBodyBytes names for the run and upload
// stores: a Put whose JSON body exceeds it fails with
// HTTP 413. It is a named constant of this module, not a
// magic number at the call site.
const MaxPromotedRecordBodyBytes = 16384

// chunkTextPartBytes is the starting size for one fragment
// of a split chunk's text, mirroring the persist fragment
// size. It is a starting size only, NOT the guarantee: the
// write path marshals with encoding/json's default HTML
// escaping, under which <, >, &, and most control characters
// inflate sixfold, so a 4096 byte fragment of such text
// marshals past the body limit on its own. The guarantee is
// the marshal check in fitTextFragments: every part record
// is marshaled and measured against
// MaxPromotedRecordBodyBytes before it is written, and any
// fragment whose record does not fit is sub-split until its
// pieces do.
const chunkTextPartBytes = 4096

// CortexChunk is one promoted chunk as stored in TableCortexChunk.
// The JSON field names mirror the live Cortex chunk shape that
// /api/search returns (id, owner, text, heading, passport with
// corpus, path, url), extended with the fields promotion must not
// lose: the S11 tags, the upload it came through, and when it was
// promoted.
//
// ChunkID repeats ID under a name the database does not own.
// Measured against SurrealDB 2.7.0 (corpus gate proof follow-up,
// 2026-10-30): the stored record's "id" is the server's record id
// in table-prefixed form (ccw_cortex_chunk:`chunk-...`), and the
// body's own id value does not survive the round trip, so any
// future reader decoding ID from a stored record would get the
// prefixed form, the same identity-keying flaw the workbench
// persistence DTOs fixed for users, keys, and runs. chunk_id is
// the stable clean identity of the promoted chunk.
type CortexChunk struct {
	FormatVersion int          `json:"format_version"`
	ID            string       `json:"id"`
	ChunkID       string       `json:"chunk_id"`
	UploadID      string       `json:"upload_id"`
	Owner         string       `json:"owner"`
	Title         string       `json:"title"`
	Heading       string       `json:"heading"`
	Text          string       `json:"text"`
	Source        string       `json:"source"`
	Passport      Passport     `json:"passport"`
	Tags          tagging.Tags `json:"tags"`
	PromotedAt    time.Time    `json:"promoted_at"`
	// TextParts counts the TableCortexChunkPart records
	// holding this chunk's text when the whole record would
	// have exceeded MaxPromotedRecordBodyBytes; zero (the
	// field absent) means Text is inline in this record, the
	// only shape written before the split existed. A split
	// record carries Text empty, and ReadChunkText
	// reassembles the text from the parts. TextBytes is the
	// split text's full byte length, the integrity check
	// reassembly verifies.
	TextParts int `json:"text_parts,omitempty"`
	TextBytes int `json:"text_bytes,omitempty"`
}

// CortexChunkPart is one fragment of a split promoted
// chunk's text in TableCortexChunkPart, keyed by
// ChunkPartID. Fragments are rune-safe slices of the text
// (never cut inside a multi-byte rune), so concatenation in
// Seq order restores the text exactly.
type CortexChunkPart struct {
	FormatVersion int    `json:"format_version"`
	ChunkID       string `json:"chunk_id"`
	Seq           int    `json:"seq"`
	Data          string `json:"data"`
}

// ChunkPartID is the record key of one text fragment of the
// named chunk.
func ChunkPartID(chunkID string, seq int) string {
	return fmt.Sprintf("%s-%06d", chunkID, seq)
}

// ToCortexChunk converts a gated chunk into its stored record. The
// Source field is derived the same way cortexclient derives a
// search result's source: corpus, then path after a colon.
func ToCortexChunk(ch Chunk, promotedAt time.Time) CortexChunk {
	source := ch.Passport.Corpus
	if ch.Passport.Path != "" {
		if source != "" {
			source += ":"
		}
		source += ch.Passport.Path
	}
	return CortexChunk{
		FormatVersion: FormatVersion,
		ID:            ch.ID,
		ChunkID:       ch.ID,
		UploadID:      ch.UploadID,
		Owner:         ch.Owner,
		Title:         ch.Title,
		Heading:       ch.Heading,
		Text:          ch.Text,
		Source:        source,
		Passport:      ch.Passport,
		Tags:          ch.Tags,
		PromotedAt:    promotedAt.UTC(),
	}
}

// RecordPutter is the one SurrealDB operation promotion needs. The
// workbench's surrealdb.Client satisfies it as is (its Put method
// has exactly this signature), and tests substitute a recording
// fake.
type RecordPutter interface {
	Put(ctx context.Context, table, id string, record any) error
}

// SurrealPromoter is the shipped Promoter: one record per chunk in
// TableCortexChunk, keyed by the chunk ID. Put is create or replace,
// so re-promoting the same upload after a re-run converges instead
// of duplicating. A chunk with no ID is refused outright: a promoted
// chunk without identity could never be found, fixed, or removed.
type SurrealPromoter struct {
	putter RecordPutter
	now    func() time.Time
}

// NewSurrealPromoter builds a SurrealPromoter over a RecordPutter.
func NewSurrealPromoter(putter RecordPutter) (*SurrealPromoter, error) {
	if putter == nil {
		return nil, fmt.Errorf("%w: surreal promoter needs a record putter", ErrNotConfigured)
	}
	return &SurrealPromoter{putter: putter, now: time.Now}, nil
}

// Promote writes every chunk, in order. On a write error it stops
// and names the chunk; records already written stay written, and
// because writes are keyed by chunk ID a retry after the fix
// converges to exactly the staged set.
func (p *SurrealPromoter) Promote(ctx context.Context, owner string, chunks []Chunk) error {
	if strings.TrimSpace(owner) == "" {
		return fmt.Errorf("ingest: promote refused: owner is empty")
	}
	seen := make(map[string]bool, len(chunks))
	for _, ch := range chunks {
		if strings.TrimSpace(ch.ID) == "" {
			return fmt.Errorf("ingest: promote refused: chunk in upload %s has no id", ch.UploadID)
		}
		if seen[ch.ID] {
			return fmt.Errorf("ingest: promote refused: duplicate chunk id %s", ch.ID)
		}
		seen[ch.ID] = true
		if ch.Owner != "" && ch.Owner != owner {
			return fmt.Errorf("ingest: promote refused: chunk %s is owned by %q, not %q", ch.ID, ch.Owner, owner)
		}
		rec := ToCortexChunk(ch, p.now())
		if err := p.writeChunk(ctx, rec); err != nil {
			return err
		}
	}
	return nil
}

// writeChunk stores one promoted chunk record. A record
// whose JSON fits the body limit is written exactly as
// before, one Put. A larger record is written split (Lane 11
// item 4, TODO T-B.25): the decision is made on the marshaled
// record, so envelope growth (a long title, a deep passport)
// counts toward the limit exactly as the server measures it.
// The text is cut into rune-safe fragments stored in
// TableCortexChunkPart first, each one marshal-verified
// against the limit by fitTextFragments, and the header
// record (Text empty, TextParts naming the count, TextBytes
// the full length) is written last, so a header never names
// parts that are not there yet. A chunk whose metadata alone
// outgrows the limit is refused before anything is written:
// splitting cannot save a header that cannot land.
func (p *SurrealPromoter) writeChunk(ctx context.Context, rec CortexChunk) error {
	body, err := json.Marshal(rec)
	if err != nil {
		return fmt.Errorf("ingest: encode promoted chunk %s: %w", rec.ChunkID, err)
	}
	if len(body) <= MaxPromotedRecordBodyBytes {
		if err := p.putter.Put(ctx, TableCortexChunk, rec.ChunkID, rec); err != nil {
			return fmt.Errorf("ingest: write promoted chunk %s: %w", rec.ChunkID, err)
		}
		return nil
	}
	frags, err := fitTextFragments(rec.ChunkID, rec.Text)
	if err != nil {
		return err
	}
	header := rec
	header.Text = ""
	header.TextParts = len(frags)
	header.TextBytes = len(rec.Text)
	hbody, err := json.Marshal(header)
	if err != nil {
		return fmt.Errorf("ingest: encode promoted chunk %s header: %w", rec.ChunkID, err)
	}
	if len(hbody) > MaxPromotedRecordBodyBytes {
		return fmt.Errorf("ingest: promote refused: chunk %s metadata alone is %d bytes, over the %d byte body limit",
			rec.ChunkID, len(hbody), MaxPromotedRecordBodyBytes)
	}
	for seq, frag := range frags {
		part := CortexChunkPart{FormatVersion: FormatVersion, ChunkID: rec.ChunkID, Seq: seq, Data: frag}
		if err := p.putter.Put(ctx, TableCortexChunkPart, ChunkPartID(rec.ChunkID, seq), part); err != nil {
			return fmt.Errorf("ingest: write promoted chunk %s text part %d: %w", rec.ChunkID, seq, err)
		}
	}
	if err := p.putter.Put(ctx, TableCortexChunk, rec.ChunkID, header); err != nil {
		return fmt.Errorf("ingest: write promoted chunk %s: %w", rec.ChunkID, err)
	}
	return nil
}

// splitTextFragments cuts text into fragments of at most
// maxBytes bytes each, never inside a multi-byte rune. It
// mirrors persist.splitTextFragments exactly, so every split
// store in the workbench cuts text the same way.
func splitTextFragments(text string, maxBytes int) []string {
	if text == "" {
		return []string{""}
	}
	var frags []string
	start, size := 0, 0
	for i, r := range text {
		w := len(string(r))
		if size > 0 && size+w > maxBytes {
			frags = append(frags, text[start:i])
			start, size = i, 0
		}
		size += w
	}
	return append(frags, text[start:])
}

// fitTextFragments cuts text into the fragments writeChunk
// stores as part records, each one PROVEN to fit the body
// limit as a marshaled record. Fragments start at
// chunkTextPartBytes; a fragment whose part record still
// marshals over MaxPromotedRecordBodyBytes (text dense in
// characters JSON escaping inflates sixfold, like < or
// control characters) is sub-split and each piece
// re-checked, so no part Put can meet the server's 413.
// This mirrors the marshal-check discipline of persist's
// part packing, applied per part record.
func fitTextFragments(chunkID, text string) ([]string, error) {
	var out []string
	for _, frag := range splitTextFragments(text, chunkTextPartBytes) {
		if err := fitFragment(chunkID, frag, &out); err != nil {
			return nil, err
		}
	}
	return out, nil
}

// fitFragment appends frag to out if its part record
// marshals within the body limit, and sub-splits it (each
// piece re-checked) when it does not. The sequence number a
// piece will carry is len(*out) at the moment it is
// checked, exactly the Seq writeChunk assigns in order, so
// the measured envelope is the stored one.
func fitFragment(chunkID, frag string, out *[]string) error {
	part := CortexChunkPart{FormatVersion: FormatVersion, ChunkID: chunkID, Seq: len(*out), Data: frag}
	body, err := json.Marshal(part)
	if err != nil {
		return fmt.Errorf("ingest: encode text part of chunk %s: %w", chunkID, err)
	}
	if len(body) <= MaxPromotedRecordBodyBytes {
		*out = append(*out, frag)
		return nil
	}
	halves := splitTextFragments(frag, len(frag)/2)
	if len(halves) < 2 {
		// A single rune cannot be cut further; its record
		// is the envelope plus at most six escaped bytes,
		// so reaching here means the chunk id itself is
		// pathologically long. Refuse rather than loop.
		return fmt.Errorf("ingest: promote refused: one rune of chunk %s text marshals to %d bytes, over the %d byte body limit",
			chunkID, len(body), MaxPromotedRecordBodyBytes)
	}
	for _, h := range halves {
		if err := fitFragment(chunkID, h, out); err != nil {
			return err
		}
	}
	return nil
}

// RecordGetter is the read half of the record seam, for
// reassembling split chunk text. The workbench's
// surrealdb.Client satisfies it as is (its Get returns the
// raw record JSON and a found flag).
type RecordGetter interface {
	Get(ctx context.Context, table, id string) (json.RawMessage, bool, error)
}

// ReadChunkText returns the full text of one promoted chunk
// record: the inline Text for an unsplit record, or the
// concatenation of its part records for a split one. A
// missing part or a length mismatch is an error, never a
// silently truncated text: a promoted chunk that cannot be
// read back whole is a defect to name, not paper over.
func ReadChunkText(ctx context.Context, getter RecordGetter, rec CortexChunk) (string, error) {
	if rec.TextParts == 0 {
		return rec.Text, nil
	}
	if getter == nil {
		return "", fmt.Errorf("ingest: chunk %s is split into %d parts but no record getter was given", rec.ChunkID, rec.TextParts)
	}
	var b strings.Builder
	for seq := 0; seq < rec.TextParts; seq++ {
		raw, found, err := getter.Get(ctx, TableCortexChunkPart, ChunkPartID(rec.ChunkID, seq))
		if err != nil {
			return "", fmt.Errorf("ingest: read text part %d of chunk %s: %w", seq, rec.ChunkID, err)
		}
		if !found {
			return "", fmt.Errorf("ingest: text part %d of chunk %s is missing from %s", seq, rec.ChunkID, TableCortexChunkPart)
		}
		var part CortexChunkPart
		if err := json.Unmarshal(raw, &part); err != nil {
			return "", fmt.Errorf("ingest: decode text part %d of chunk %s: %w", seq, rec.ChunkID, err)
		}
		b.WriteString(part.Data)
	}
	text := b.String()
	if rec.TextBytes > 0 && len(text) != rec.TextBytes {
		return "", fmt.Errorf("ingest: chunk %s text reassembled to %d bytes, header says %d", rec.ChunkID, len(text), rec.TextBytes)
	}
	return text, nil
}

// Compile time proof that SurrealPromoter satisfies Promoter.
var _ Promoter = (*SurrealPromoter)(nil)
