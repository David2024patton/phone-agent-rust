// Package parse converts uploaded files into clean markdown text.
//
// Text native formats are handled here with the standard library only:
// .txt and .md pass through, .csv becomes a markdown table, .json is
// pretty printed, and .html is stripped to text. Phase 2 formats are
// handled by real extractors in this package, also standard library
// only: .docx, .xlsx and .pptx are read as zip plus XML, .pdf text is
// read by a pure Go extractor for uncompressed, FlateDecode and
// ASCII85 plus FlateDecode content streams, and images (.png, .jpg,
// .jpeg, .gif, .webp) yield their embedded text metadata plus OCR
// text when an OCR engine is available (see ocr.go); the OCR pending
// marker stays set on the result metadata whenever OCR did not run
// or found nothing. A PDF whose text
// layer this extractor cannot read (encrypted files,
// unsupported filters, image only scans) is refused through the
// ErrNeedsExtractor sentinel and the typed NeedsExtractorError, never
// with invented text. Parse never panics and never returns a silent
// empty success.
//
// Module: parse
package parse

import (
	"bytes"
	"encoding/csv"
	"encoding/json"
	"errors"
	"fmt"
	"html"
	"io"
	"log/slog"
	"path"
	"strings"

	"criticworkbench/internal/diag"
)

// FormatVersion is the version of the Result and Metadata wire format.
const FormatVersion = 1

// Module name used on every diagnostic event this package emits.
const module = "parse"

// DefaultMaxBytes is used when a caller passes a non-positive cap.
const DefaultMaxBytes = 32 << 20 // 32 MiB

// DefaultMaxExtractedBytes caps the size of extracted text, used when
// Options.MaxExtractedBytes is non-positive.
const DefaultMaxExtractedBytes = 64 << 20 // 64 MiB

// DefaultMaxArchiveFiles caps how many entries an Office zip may
// carry, used when Options.MaxArchiveFiles is non-positive.
const DefaultMaxArchiveFiles = 1024

// DefaultMaxArchiveFileBytes caps one uncompressed Office zip entry,
// used when Options.MaxArchiveFileBytes is non-positive.
const DefaultMaxArchiveFileBytes = 32 << 20 // 32 MiB

// DefaultMaxArchiveTotalBytes caps the total uncompressed size of an
// Office zip, used when Options.MaxArchiveTotalBytes is non-positive.
const DefaultMaxArchiveTotalBytes = 256 << 20 // 256 MiB

// DefaultMaxPDFPages caps how many PDF pages are read, used when
// Options.MaxPDFPages is non-positive.
const DefaultMaxPDFPages = 25000

// Options carries the caller supplied limits and the diagnostic
// logger for one parse. Every limit is configuration: a non-positive
// value selects the documented default for that limit, so no cap in
// this package is a compiled constant a caller cannot move.
//
// Logger may be nil, in which case refusals are returned but not
// emitted to the diagnostic channel. diag.Logger methods are not
// nil-safe, so every emit in this package is guarded.
type Options struct {
	MaxBytes             int
	MaxExtractedBytes    int
	MaxArchiveFiles      int
	MaxArchiveFileBytes  int64
	MaxArchiveTotalBytes int64
	MaxPDFPages          int
	Logger               *diag.Logger
}

func (o Options) maxBytes() int {
	if o.MaxBytes > 0 {
		return o.MaxBytes
	}
	return DefaultMaxBytes
}

func (o Options) maxExtractedBytes() int {
	if o.MaxExtractedBytes > 0 {
		return o.MaxExtractedBytes
	}
	return DefaultMaxExtractedBytes
}

func (o Options) maxArchiveFiles() int {
	if o.MaxArchiveFiles > 0 {
		return o.MaxArchiveFiles
	}
	return DefaultMaxArchiveFiles
}

func (o Options) maxArchiveFileBytes() int64 {
	if o.MaxArchiveFileBytes > 0 {
		return o.MaxArchiveFileBytes
	}
	return DefaultMaxArchiveFileBytes
}

func (o Options) maxArchiveTotalBytes() int64 {
	if o.MaxArchiveTotalBytes > 0 {
		return o.MaxArchiveTotalBytes
	}
	return DefaultMaxArchiveTotalBytes
}

func (o Options) maxPDFPages() int {
	if o.MaxPDFPages > 0 {
		return o.MaxPDFPages
	}
	return DefaultMaxPDFPages
}

// refuse emits one refusal through the diagnostic seam, guarded for a
// nil Logger, exactly as the surrealdb client guards its emits.
func (o Options) refuse(event, message string, args ...any) {
	if o.Logger == nil {
		return
	}
	o.Logger.Refuse(module, event, message, args...)
}

// info emits one informational event through the diagnostic seam,
// guarded for a nil Logger.
func (o Options) info(event, message string, args ...any) {
	if o.Logger == nil {
		return
	}
	o.Logger.Info(module, event, message, args...)
}

// Metadata describes what an extractor found in one file. It is the
// metadata half of Result; Parse callers who only need text can ignore
// it and call Parse as before.
//
// OCRPending is the image passport marker: it starts true for every
// image result and flips to false only when OCR actually ran and
// produced text (see ocr.go). It therefore stays true when no OCR
// engine is available, when OCR fails or finds nothing, and it is
// independent of any embedded text metadata the image carried. Its
// JSON name is ocr_pending. No other format sets it.
type Metadata struct {
	FormatVersion int               `json:"format_version"`
	Format        string            `json:"format"`
	PageCount     int               `json:"page_count,omitempty"`
	SheetNames    []string          `json:"sheet_names,omitempty"`
	SlideCount    int               `json:"slide_count,omitempty"`
	Width         int               `json:"width,omitempty"`
	Height        int               `json:"height,omitempty"`
	Title         string            `json:"title,omitempty"`
	Author        string            `json:"author,omitempty"`
	Properties    map[string]string `json:"properties,omitempty"`
	OCRPending    bool              `json:"ocr_pending"`
}

// Result is the full outcome of one successful parse: the extracted
// text plus the metadata the extractor recorded on the way.
type Result struct {
	Text     string   `json:"text"`
	Metadata Metadata `json:"metadata"`
}

// ErrNeedsExtractor is the sentinel for formats that need the Phase 2
// extractor seam. Match it with errors.Is and read the concrete
// format from the NeedsExtractorError value with errors.As.
var ErrNeedsExtractor = errors.New("parse: format needs extractor")

// ErrOversize is returned when data exceeds the maxBytes cap.
var ErrOversize = errors.New("parse: input exceeds size cap")

// ErrEmpty is returned when data is empty, so callers never mistake
// an empty upload for a successful empty parse.
var ErrEmpty = errors.New("parse: empty input")

// ErrUnsupported is returned for extensions this package does not
// handle and that are not extractor formats either.
var ErrUnsupported = errors.New("parse: unsupported format")

// ErrCorrupt is returned when a file claims an extractor format but
// its bytes do not parse as that format: a docx that is not a zip, a
// png without the png signature, and so on.
var ErrCorrupt = errors.New("parse: file is corrupt or unreadable")

// NeedsExtractorError is the typed error for files whose format this
// package knows but whose content it cannot honestly extract, today
// only PDFs past the pure Go extractor: encrypted files, files built
// on object streams, unsupported stream filters, and image only scans
// with no text layer. Format is the normalised extension including
// the dot, for example ".pdf". Filename is the name the caller passed
// to Parse. Reason says in plain words why extraction was refused.
type NeedsExtractorError struct {
	Format   string
	Filename string
	Reason   string
}

func (e *NeedsExtractorError) Error() string {
	if e.Reason != "" {
		return fmt.Sprintf("parse: %s (%s) text layer cannot be read by this extractor: %s", e.Format, e.Filename, e.Reason)
	}
	return fmt.Sprintf("parse: %s (%s) needs an extractor this package does not have", e.Format, e.Filename)
}

// Is lets errors.Is(err, ErrNeedsExtractor) match this typed error.
func (e *NeedsExtractorError) Is(target error) bool {
	return target == ErrNeedsExtractor
}

// Parse converts data from filename into markdown text. It is the
// original text only entry point and keeps its signature: callers who
// need the extractor metadata (page counts, image dimensions, the
// OCR pending marker) call ParseWithOptions instead.
//
// maxBytes is a size cap: when positive it replaces the default, and
// larger input is refused with an error wrapping ErrOversize.
// Behaviour by extension (case insensitive):
//
//	.txt, .md   passthrough, byte for byte
//	.csv        markdown table
//	.json       pretty printed JSON
//	.html, .htm tags stripped to text
//	.pdf        text extracted by the pure Go PDF extractor;
//	            unreadable text layers wrap ErrNeedsExtractor
//	.docx, .xlsx, .pptx
//	            text extracted from the zip plus XML parts
//	.png, .jpg, .jpeg, .gif, .webp
//	            embedded text metadata rendered as text, plus OCR
//	            text when an engine is available; Metadata.OCRPending
//	            stays set on the result unless OCR produced text
//	anything else, or no extension
//	            error wrapping ErrUnsupported
func Parse(filename string, data []byte, maxBytes int) (string, error) {
	res, err := ParseWithOptions(filename, data, Options{MaxBytes: maxBytes})
	if err != nil {
		return "", err
	}
	return res.Text, nil
}

// ParseWithOptions converts data from filename into a Result holding
// the extracted text and its Metadata. Every refusal path emits one
// diagnostic refusal through opts.Logger when one is set, and every
// error wraps one of this package's sentinels: ErrOversize, ErrEmpty,
// ErrUnsupported, ErrCorrupt, or ErrNeedsExtractor for a PDF text
// layer the extractor cannot read.
func ParseWithOptions(filename string, data []byte, opts Options) (Result, error) {
	res, err := parseInternal(filename, data, opts)
	if err != nil {
		opts.refuse(refusalEvent(err), "parse refused",
			slog.String("file", filename), slog.String("error", err.Error()))
		return Result{}, err
	}
	opts.info("parse_ok", "parse succeeded",
		slog.String("file", filename), slog.String("format", res.Metadata.Format),
		slog.Int("chars", len(res.Text)))
	return res, nil
}

// refusalEvent names the diagnostic event for a parse refusal from
// the sentinel the error wraps.
func refusalEvent(err error) string {
	switch {
	case errors.Is(err, ErrOversize):
		return "oversize"
	case errors.Is(err, ErrEmpty):
		return "empty"
	case errors.Is(err, ErrNeedsExtractor):
		return "needs_extractor"
	case errors.Is(err, ErrCorrupt):
		return "corrupt"
	case errors.Is(err, ErrUnsupported):
		return "unsupported"
	default:
		return "parse_failed"
	}
}

// checkExtracted refuses extracted text past the configured cap.
func (o Options) checkExtracted(text string) error {
	if len(text) > o.maxExtractedBytes() {
		return fmt.Errorf("%w: extracted text is %d bytes, cap is %d bytes", ErrOversize, len(text), o.maxExtractedBytes())
	}
	return nil
}

func parseInternal(filename string, data []byte, opts Options) (Result, error) {
	maxBytes := opts.maxBytes()
	if len(data) > maxBytes {
		return Result{}, fmt.Errorf("%w: input is %d bytes, cap is %d bytes", ErrOversize, len(data), maxBytes)
	}
	if len(data) == 0 {
		return Result{}, ErrEmpty
	}
	ext := strings.ToLower(path.Ext(filename))
	base := Metadata{FormatVersion: FormatVersion, Format: ext}
	textResult := func(text string) Result {
		return Result{Text: text, Metadata: base}
	}
	switch {
	case ext == ".txt" || ext == ".md":
		if strings.TrimSpace(string(data)) == "" {
			return Result{}, ErrEmpty
		}
		return textResult(string(data)), nil
	case ext == ".csv":
		text, err := parseCSV(data)
		if err != nil {
			return Result{}, err
		}
		return textResult(text), nil
	case ext == ".json":
		text, err := parseJSON(data)
		if err != nil {
			return Result{}, err
		}
		return textResult(text), nil
	case ext == ".html" || ext == ".htm":
		text, err := parseHTML(data)
		if err != nil {
			return Result{}, err
		}
		return textResult(text), nil
	case ext == ".pdf":
		return extractPDF(filename, data, opts)
	case ext == ".docx":
		return extractDOCX(filename, data, opts)
	case ext == ".xlsx":
		return extractXLSX(filename, data, opts)
	case ext == ".pptx":
		return extractPPTX(filename, data, opts)
	case ext == ".png" || ext == ".jpg" || ext == ".jpeg" || ext == ".gif" || ext == ".webp":
		return extractImage(filename, data, opts)
	default:
		name := ext
		if name == "" {
			name = "(no extension)"
		}
		return Result{}, fmt.Errorf("%w: %s in file %s", ErrUnsupported, name, filename)
	}
}

func parseCSV(data []byte) (string, error) {
	r := csv.NewReader(bytes.NewReader(data))
	r.TrimLeadingSpace = true
	records, err := r.ReadAll()
	if err != nil {
		return "", fmt.Errorf("parse: csv: %w", err)
	}
	if len(records) == 0 {
		return "", ErrEmpty
	}
	cols := 0
	for _, rec := range records {
		if len(rec) > cols {
			cols = len(rec)
		}
	}
	if cols == 0 {
		return "", ErrEmpty
	}
	cell := func(rec []string, i int) string {
		if i >= len(rec) {
			return ""
		}
		v := strings.ReplaceAll(rec[i], "|", "\\|")
		v = strings.ReplaceAll(v, "\r\n", " ")
		v = strings.ReplaceAll(v, "\n", " ")
		return strings.TrimSpace(v)
	}
	var b strings.Builder
	writeRow := func(rec []string) {
		b.WriteString("|")
		for i := 0; i < cols; i++ {
			b.WriteString(" ")
			b.WriteString(cell(rec, i))
			b.WriteString(" |")
		}
		b.WriteString("\n")
	}
	writeRow(records[0])
	b.WriteString("|")
	for i := 0; i < cols; i++ {
		b.WriteString(" --- |")
	}
	b.WriteString("\n")
	for _, rec := range records[1:] {
		writeRow(rec)
	}
	return b.String(), nil
}

func parseJSON(data []byte) (string, error) {
	var v any
	dec := json.NewDecoder(bytes.NewReader(data))
	if err := dec.Decode(&v); err != nil {
		return "", fmt.Errorf("parse: json: %w", err)
	}
	// Refuse trailing garbage after the first JSON value.
	if _, err := dec.Token(); err != io.EOF {
		if err == nil {
			return "", errors.New("parse: json: trailing data after first value")
		}
		return "", fmt.Errorf("parse: json: %w", err)
	}
	pretty, err := json.MarshalIndent(v, "", "  ")
	if err != nil {
		return "", fmt.Errorf("parse: json: %w", err)
	}
	return string(pretty) + "\n", nil
}

// blockTags close a block of text, so they become newlines when
// stripping, which keeps paragraphs and list items separated.
var blockTags = map[string]bool{
	"p": true, "div": true, "br": true, "li": true, "tr": true,
	"h1": true, "h2": true, "h3": true, "h4": true, "h5": true, "h6": true,
	"section": true, "article": true, "header": true, "footer": true,
	"table": true, "ul": true, "ol": true, "blockquote": true, "pre": true,
}

func parseHTML(data []byte) (string, error) {
	s := string(data)
	// Drop script and style bodies first so their text never leaks
	// into the output as if it were page content.
	s = dropElement(s, "script")
	s = dropElement(s, "style")

	var b strings.Builder
	for len(s) > 0 {
		lt := strings.IndexByte(s, '<')
		if lt < 0 {
			b.WriteString(html.UnescapeString(s))
			break
		}
		if lt > 0 {
			b.WriteString(html.UnescapeString(s[:lt]))
		}
		gt := strings.IndexByte(s[lt:], '>')
		if gt < 0 {
			// Unterminated tag at end of input: drop the rest.
			break
		}
		tagBody := strings.TrimSpace(s[lt+1 : lt+gt])
		s = s[lt+gt+1:]
		name, closing := tagName(tagBody)
		if blockTags[name] {
			b.WriteString("\n")
		}
		_ = closing
	}
	out := tidyLines(b.String())
	if out == "" {
		return "", ErrEmpty
	}
	return out + "\n", nil
}

// dropElement removes an element and its body, case insensitively.
// An unterminated opening tag drops the rest of the input, which is
// the safe answer for a broken document.
func dropElement(s, name string) string {
	lower := strings.ToLower(s)
	open := "<" + name
	closeTag := "</" + name + ">"
	var b strings.Builder
	for {
		i := strings.Index(lower, open)
		if i < 0 {
			b.WriteString(s)
			return b.String()
		}
		b.WriteString(s[:i])
		j := strings.Index(lower[i:], closeTag)
		if j < 0 {
			return b.String()
		}
		end := i + j + len(closeTag)
		s = s[end:]
		lower = lower[end:]
	}
}

func tagName(tagBody string) (name string, closing bool) {
	body := tagBody
	if strings.HasPrefix(body, "/") {
		closing = true
		body = strings.TrimSpace(body[1:])
	}
	if i := strings.IndexAny(body, " \t\r\n/"); i >= 0 {
		body = body[:i]
	}
	return strings.ToLower(body), closing
}

func tidyLines(s string) string {
	lines := strings.Split(s, "\n")
	kept := make([]string, 0, len(lines))
	for _, line := range lines {
		line = strings.Join(strings.Fields(line), " ")
		if line != "" {
			kept = append(kept, line)
		}
	}
	return strings.Join(kept, "\n")
}
