package parse

// Pure Go PDF text extraction, standard library only.
//
// What this extractor reads, honestly stated: classic cross reference
// table PDFs, and modern files built on cross reference streams and
// object streams (those go through the object resolver at the bottom
// of this file), whose page content streams are uncompressed,
// FlateDecode, ASCII85Decode, or ASCII85 plus FlateDecode, carrying
// text as literal or hex strings under the Tj, TJ, apostrophe and
// quote operators with WinAnsi or UTF-16BE string decoding. That
// covers the common generated PDF shapes, including ReportLab output
// like the iTaK Eco Archive corpus, which was the proving file for
// this code, and the xref stream plus object stream output of most
// current PDF tools.
//
// What it refuses through ErrNeedsExtractor instead of guessing:
// encrypted PDFs, streams behind any other filter (a cross reference
// stream or object stream behind an unsupported filter refuses the
// same way a content stream does), and files where no readable text
// layer exists at all (for example image only scans, which need OCR,
// not extraction). Page order follows stream order in the file for
// classic files, which matches page order in generated PDFs, and page
// tree order for resolved files; the extractor does not claim layout
// reconstruction.

import (
	"bytes"
	"compress/zlib"
	"encoding/ascii85"
	"encoding/hex"
	"errors"
	"fmt"
	"io"
	"regexp"
	"sort"
	"strconv"
	"strings"
	"unicode/utf16"
)

var (
	pdfPageMarker  = regexp.MustCompile(`/Type\s*/Page[^s]`)
	pdfFilterDecl  = regexp.MustCompile(`/Filter\s*(\[[^\]]*\]|/[A-Za-z0-9]+)`)
	pdfNamedFilter = regexp.MustCompile(`/[A-Za-z0-9]+`)
	pdfInfoField   = regexp.MustCompile(`/(Title|Author|Creator|Producer|Subject|Keywords)\s*(\((?:\\.|[^\\()])*\)|<([0-9A-Fa-f\s]+)>)`)
)

// extractPDF reads the text layer of a PDF from its content streams.
func extractPDF(filename string, data []byte, opts Options) (Result, error) {
	if !bytes.HasPrefix(data, []byte("%PDF-")) {
		return Result{}, &NeedsExtractorError{Format: ".pdf", Filename: filename,
			Reason: "file does not start with a PDF header"}
	}
	if bytes.Contains(data, []byte("/Encrypt")) {
		return Result{}, &NeedsExtractorError{Format: ".pdf", Filename: filename,
			Reason: "file is encrypted"}
	}
	if pdfNeedsResolver(data) {
		return extractPDFResolved(filename, data, opts)
	}
	pageCount := len(pdfPageMarker.FindAllIndex(data, -1))

	streams, err := pdfContentStreams(filename, data, opts)
	if err != nil {
		return Result{}, err
	}
	var b strings.Builder
	for _, content := range streams {
		pageText := pdfStreamText(content)
		if strings.TrimSpace(pageText) == "" {
			continue
		}
		if b.Len() > 0 {
			b.WriteString("\n")
		}
		b.WriteString(strings.TrimSpace(pageText))
		b.WriteString("\n")
		if b.Len() > opts.maxExtractedBytes() {
			return Result{}, fmt.Errorf("%w: extracted text is over %d bytes, cap is %d bytes", ErrOversize, b.Len(), opts.maxExtractedBytes())
		}
	}
	text := b.String()
	if strings.TrimSpace(text) == "" {
		return Result{}, &NeedsExtractorError{Format: ".pdf", Filename: filename,
			Reason: "no readable text layer found; the file may be an image only scan that needs OCR or use encodings this extractor does not read"}
	}
	meta := Metadata{FormatVersion: FormatVersion, Format: ".pdf", PageCount: pageCount}
	if pageCount > opts.maxPDFPages() {
		meta.Properties = map[string]string{
			"page_count_capped": fmt.Sprintf("file declares %d pages, cap is %d; text was read from the streams that fit the caps", pageCount, opts.maxPDFPages()),
		}
	}
	applyPDFInfo(data, &meta)
	return Result{Text: text, Metadata: meta}, nil
}

// pdfContentStreams decodes every stream in file order that decodes
// under a supported filter chain and looks like a content stream.
// Streams that fail to decode are skipped, except when every stream
// fails for the same unsupported filter, which is reported as a
// NeedsExtractor refusal instead of a silent empty result.
func pdfContentStreams(filename string, data []byte, opts Options) ([][]byte, error) {
	var out [][]byte
	unsupported := ""
	searchFrom := 0
	pagesSeen := 0
	for {
		i := bytes.Index(data[searchFrom:], []byte("stream"))
		if i < 0 {
			break
		}
		start := searchFrom + i
		// Do not match the stream half of endstream.
		if start >= 3 && string(data[start-3:start]) == "end" {
			searchFrom = start + len("stream")
			continue
		}
		// The dictionary for this stream is the text since the
		// previous endstream (bounded lookback keeps this cheap).
		dictStart := start - 4096
		if dictStart < 0 {
			dictStart = 0
		}
		if prev := bytes.LastIndex(data[:start], []byte("endstream")); prev >= 0 && prev > dictStart {
			dictStart = prev + len("endstream")
		}
		dict := data[dictStart:start]

		contentStart := start + len("stream")
		if contentStart < len(data) && data[contentStart] == '\r' {
			contentStart++
		}
		if contentStart < len(data) && data[contentStart] == '\n' {
			contentStart++
		}
		end := bytes.Index(data[contentStart:], []byte("endstream"))
		if end < 0 {
			break
		}
		raw := data[contentStart : contentStart+end]
		raw = bytes.TrimRight(raw, "\r\n")
		searchFrom = contentStart + end + len("endstream")

		filters := pdfStreamFilters(dict)
		decoded, badFilter, err := pdfDecodeStream(raw, filters, opts)
		if err != nil {
			if badFilter != "" && unsupported == "" {
				unsupported = badFilter
			}
			continue
		}
		if !bytes.Contains(decoded, []byte("BT")) {
			continue
		}
		pagesSeen++
		if pagesSeen > opts.maxPDFPages() {
			continue
		}
		out = append(out, decoded)
	}
	if len(out) == 0 && unsupported != "" {
		return nil, &NeedsExtractorError{Format: ".pdf", Filename: filename,
			Reason: fmt.Sprintf("content streams use the %s filter, which this extractor does not read", unsupported)}
	}
	return out, nil
}

func pdfStreamFilters(dict []byte) []string {
	m := pdfFilterDecl.FindSubmatch(dict)
	if m == nil {
		return nil
	}
	names := pdfNamedFilter.FindAll(m[1], -1)
	filters := make([]string, 0, len(names))
	for _, n := range names {
		filters = append(filters, string(n[1:]))
	}
	return filters
}

// pdfDecodeStream applies the filter chain in order. badFilter names
// the filter that made decoding impossible, when that is the cause.
func pdfDecodeStream(raw []byte, filters []string, opts Options) ([]byte, string, error) {
	content := raw
	for _, filter := range filters {
		switch filter {
		case "FlateDecode", "Fl":
			decoded, err := inflateLimited(content, opts.maxExtractedBytes())
			if err != nil {
				return nil, "", err
			}
			content = decoded
		case "ASCII85Decode", "A85":
			decoded, err := ascii85DecodePDF(content)
			if err != nil {
				return nil, "", err
			}
			content = decoded
		default:
			return nil, filter, fmt.Errorf("unsupported filter %s", filter)
		}
	}
	if len(filters) == 0 && len(content) > opts.maxExtractedBytes() {
		return nil, "", fmt.Errorf("%w: uncompressed stream is %d bytes, cap is %d bytes", ErrOversize, len(content), opts.maxExtractedBytes())
	}
	return content, "", nil
}

func inflateLimited(raw []byte, limit int) ([]byte, error) {
	zr, err := zlib.NewReader(bytes.NewReader(raw))
	if err != nil {
		return nil, err
	}
	defer zr.Close()
	decoded, err := io.ReadAll(io.LimitReader(zr, int64(limit)+1))
	if err != nil {
		return nil, err
	}
	if len(decoded) > limit {
		return nil, fmt.Errorf("%w: inflated stream is over %d bytes, cap is %d bytes", ErrOversize, len(decoded), limit)
	}
	return decoded, nil
}

// ascii85DecodePDF decodes the PDF form of ASCII85: data runs to the
// two byte terminator "~>". A missing terminator is tolerated by
// decoding what is present.
func ascii85DecodePDF(raw []byte) ([]byte, error) {
	trimmed := bytes.TrimSpace(raw)
	if i := bytes.Index(trimmed, []byte("~>")); i >= 0 {
		trimmed = trimmed[:i]
	}
	out := make([]byte, ascii85.MaxEncodedLen(len(trimmed)))
	n, _, err := ascii85.Decode(out, trimmed, true)
	if err != nil {
		return nil, err
	}
	return out[:n], nil
}

// pdfStreamText pulls text out of one decoded content stream. It
// tracks the string operand stack loosely: literal and hex strings
// are decoded as they are found, and the text showing and text
// positioning operators decide where spaces and line breaks go. Only
// material inside BT and ET blocks is collected.
func pdfStreamText(content []byte) string {
	var b strings.Builder
	var last strings.Builder // operand text waiting on its operator
	inText := false
	i := 0
	flushOperand := func() string {
		s := last.String()
		last.Reset()
		return s
	}
	lineBreak := func() {
		if b.Len() > 0 && !strings.HasSuffix(b.String(), "\n") {
			b.WriteString("\n")
		}
	}
	for i < len(content) {
		c := content[i]
		switch {
		case c == '(' && inText:
			s, n := pdfLiteralString(content[i:])
			if n == 0 {
				i++
				continue
			}
			last.WriteString(s)
			i += n
		case c == '<' && inText && i+1 < len(content) && content[i+1] != '<':
			j := bytes.IndexByte(content[i:], '>')
			if j < 0 {
				i = len(content)
				continue
			}
			if s, err := pdfHexString(content[i+1 : i+j]); err == nil {
				last.WriteString(s)
			}
			i += j + 1
		case isPDFOperatorByte(c):
			j := i
			for j < len(content) && isPDFOperatorByte(content[j]) {
				j++
			}
			op := string(content[i:j])
			i = j
			switch op {
			case "BT":
				inText = true
			case "ET":
				flushOperand()
				lineBreak()
				inText = false
			case "Tj", "TJ", "'", "\"":
				if inText {
					b.WriteString(flushOperand())
					if op == "'" || op == "\"" {
						lineBreak()
					}
				} else {
					flushOperand()
				}
			case "Td", "TD", "Tm", "T*":
				flushOperand()
				if inText {
					lineBreak()
				}
			default:
				// Numbers, array brackets and other operators: any
				// string collected outside a text showing operator is
				// discarded, except inside TJ arrays where the array
				// itself ends at the TJ operator handled above.
				if op != "" && last.Len() > 0 && !inText {
					flushOperand()
				}
			}
		default:
			i++
		}
	}
	return tidyPDFLines(b.String())
}

// TJ arrays carry their strings inside brackets followed by the TJ
// operator. The scanner above collects those strings into the operand
// buffer in order, and TJ flushes them, so array kerning numbers are
// simply skipped over as non string tokens.

func isPDFOperatorByte(c byte) bool {
	return (c >= 'A' && c <= 'Z') || (c >= 'a' && c <= 'z') || c == '\'' || c == '"' || c == '*'
}

// pdfLiteralString decodes a literal string starting at the opening
// paren in src, honouring backslash escapes, octal escapes, line
// continuations, and balanced nested parens. It returns the decoded
// text and the number of input bytes consumed, or zero when the
// string is unterminated.
func pdfLiteralString(src []byte) (string, int) {
	if len(src) == 0 || src[0] != '(' {
		return "", 0
	}
	var raw []byte
	depth := 0
	i := 0
	for i < len(src) {
		c := src[i]
		switch c {
		case '\\':
			if i+1 >= len(src) {
				return "", 0
			}
			n := src[i+1]
			switch {
			case n == 'n':
				raw = append(raw, '\n')
				i += 2
			case n == 'r':
				raw = append(raw, '\r')
				i += 2
			case n == 't':
				raw = append(raw, '\t')
				i += 2
			case n == 'b':
				raw = append(raw, '\b')
				i += 2
			case n == 'f':
				raw = append(raw, '\f')
				i += 2
			case n == '(', n == ')', n == '\\':
				raw = append(raw, n)
				i += 2
			case n >= '0' && n <= '7':
				j := i + 1
				val := 0
				for j < len(src) && j < i+4 && src[j] >= '0' && src[j] <= '7' {
					val = val*8 + int(src[j]-'0')
					j++
				}
				raw = append(raw, byte(val))
				i = j
			case n == '\n':
				i += 2
			case n == '\r':
				i += 2
				if i < len(src) && src[i] == '\n' {
					i++
				}
			default:
				raw = append(raw, n)
				i += 2
			}
		case '(':
			depth++
			if depth > 1 {
				raw = append(raw, c)
			}
			i++
		case ')':
			depth--
			if depth == 0 {
				return pdfDecodeStringBytes(raw), i + 1
			}
			raw = append(raw, c)
			i++
		default:
			raw = append(raw, c)
			i++
		}
	}
	return "", 0
}

func pdfHexString(src []byte) (string, error) {
	clean := make([]byte, 0, len(src))
	for _, c := range src {
		if c != ' ' && c != '\n' && c != '\r' && c != '\t' {
			clean = append(clean, c)
		}
	}
	if len(clean)%2 == 1 {
		clean = append(clean, '0')
	}
	raw, err := hex.DecodeString(string(clean))
	if err != nil {
		return "", err
	}
	return pdfDecodeStringBytes(raw), nil
}

// winAnsiHigh maps the printable Windows-1252 range 0x80 to 0x9F,
// which differs from Latin-1 there. Slots that are undefined in
// Windows-1252 map to the Latin-1 control of the same value.
var winAnsiHigh = map[byte]rune{
	0x80: '€', 0x82: '‚', 0x83: 'ƒ', 0x84: '„',
	0x85: '…', 0x86: '†', 0x87: '‡', 0x88: 'ˆ',
	0x89: '‰', 0x8A: 'Š', 0x8B: '‹', 0x8C: 'Œ',
	0x8E: 'Ž', 0x91: '‘', 0x92: '’', 0x93: '“',
	0x94: '”', 0x95: '•', 0x96: '\u2013', 0x97: '\u2014',
	0x98: '˜', 0x99: '™', 0x9A: 'š', 0x9B: '›',
	0x9C: 'œ', 0x9E: 'ž', 0x9F: 'Ÿ',
}

// pdfDecodeStringBytes renders raw PDF string bytes as text: UTF-16BE
// or UTF-16LE when a byte order mark is present, otherwise WinAnsi.
func pdfDecodeStringBytes(raw []byte) string {
	if len(raw) >= 2 && raw[0] == 0xFE && raw[1] == 0xFF {
		return utf16Decode(raw[2:], false)
	}
	if len(raw) >= 2 && raw[0] == 0xFF && raw[1] == 0xFE {
		return utf16Decode(raw[2:], true)
	}
	var b strings.Builder
	for _, c := range raw {
		if r, ok := winAnsiHigh[c]; ok {
			b.WriteRune(r)
		} else {
			b.WriteRune(rune(c))
		}
	}
	return b.String()
}

func utf16Decode(raw []byte, littleEndian bool) string {
	if len(raw)%2 == 1 {
		raw = raw[:len(raw)-1]
	}
	u16 := make([]uint16, 0, len(raw)/2)
	for i := 0; i+1 < len(raw); i += 2 {
		if littleEndian {
			u16 = append(u16, uint16(raw[i])|uint16(raw[i+1])<<8)
		} else {
			u16 = append(u16, uint16(raw[i])<<8|uint16(raw[i+1]))
		}
	}
	return string(utf16.Decode(u16))
}

func tidyPDFLines(s string) string {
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

// applyPDFInfo folds the document information dictionary fields into
// the metadata when the trailer carries literal or hex strings.
func applyPDFInfo(data []byte, meta *Metadata) {
	matches := pdfInfoField.FindAllSubmatch(data, -1)
	if len(matches) == 0 {
		return
	}
	props := map[string]string{}
	for _, m := range matches {
		key := string(m[1])
		var value string
		if len(m[2]) > 0 && m[2][0] == '(' {
			value, _ = pdfLiteralString(m[2])
		} else if len(m[3]) > 0 {
			value, _ = pdfHexString(m[3])
		}
		value = strings.TrimSpace(value)
		if value == "" {
			continue
		}
		if _, dup := props[key]; dup {
			continue
		}
		props[key] = value
	}
	if len(props) == 0 {
		return
	}
	meta.Properties = props
	meta.Title = props["Title"]
	meta.Author = props["Author"]
}

// ---- Cross reference streams and object streams ----
//
// The raw stream scan above cannot read the modern PDF shapes: files
// whose cross reference table is itself a stream, and files that pack
// indirect objects into object streams, keep their page dictionaries
// and metadata where a byte scan cannot address them. The resolver
// below reads those files properly. It parses the cross reference
// chain (the newest section first, following /Prev back through older
// revisions, with a hybrid file's /XRefStm stream merged at the same
// revision level as its classic table), builds an object directory,
// and resolves objects by number, decoding object streams on demand.
// Page order comes from walking the document page tree, falling back
// to object number order when the tree cannot be walked.
//
// Subset implemented, stated plainly: xref stream dictionaries with
// /W field arrays and /Index subsections (defaulting to [0 /Size]),
// entry type 0 (free), type 1 (uncompressed, located by byte offset)
// and type 2 (compressed, located by object stream number and index);
// object streams with /N and /First header pairs; classic tables and
// hybrid /XRefStm sections so incremental updates and mixed files
// resolve through one directory. Still refused: encrypted files
// (caught before this path), any stream behind an unsupported filter,
// and /Prev chains inside a hybrid file's /XRefStm stream (the classic
// table's own /Prev chain carries the revision history there).
// DecodeParms predictors are not applied, matching the raw scan.

// maxXrefSections bounds how many cross reference sections one file
// may chain through /Prev before the chain is called corrupt.
const maxXrefSections = 32

// maxXrefEntries is a defensive bound on the total cross reference
// entries one file may declare. A hostile or broken xref stream can
// claim billions of entries in a handful of bytes; the real caps
// (pages, extracted bytes) still apply on top of this.
const maxXrefEntries = 1 << 22

// pdfName is a PDF name object, without the leading slash.
type pdfName string

// pdfRef is an indirect reference: object number and generation.
type pdfRef struct {
	num int
	gen int
}

// pdfObject is one resolved indirect object. dict is set when the
// object body is a dictionary. stream holds the raw, still filtered
// stream bytes when the object carries a stream; objects recovered
// from an object stream never carry one (streams cannot be embedded).
type pdfObject struct {
	num       int
	gen       int
	value     any
	dict      map[string]any
	stream    []byte
	hasStream bool
}

// pdfXrefEntry is one cross reference entry. For type 1, field2 is
// the byte offset of the object and field3 its generation. For
// type 2, field2 is the object stream number and field3 the index
// of the object inside that stream. Type 0 is a free entry.
type pdfXrefEntry struct {
	typ    int
	field2 int64
	field3 int64
}

// pdfSyntaxError marks a structural failure while resolving: the file
// claims to be a PDF but its cross references or objects do not parse.
// extractPDFResolved converts it to ErrCorrupt at the boundary.
type pdfSyntaxError struct{ msg string }

func (e *pdfSyntaxError) Error() string { return e.msg }

func pdfSyntax(format string, args ...any) error {
	return &pdfSyntaxError{msg: fmt.Sprintf(format, args...)}
}

// pdfNeedsResolver reports whether a file uses cross reference
// streams or object streams and so must go through the resolver
// instead of the raw stream scan.
func pdfNeedsResolver(data []byte) bool {
	if bytes.Contains(data, []byte("/ObjStm")) || bytes.Contains(data, []byte("/XRefStm")) {
		return true
	}
	off, ok := pdfStartXref(data)
	if !ok {
		return false
	}
	// A classic file's startxref lands exactly on the xref keyword.
	// Anything else there is an indirect object: a cross reference
	// stream (or a broken file, which the resolver will refuse).
	return !bytes.HasPrefix(data[off:], []byte("xref"))
}

// pdfStartXref returns the byte offset named by the file's startxref
// marker, which always sits at the end of the file.
func pdfStartXref(data []byte) (int, bool) {
	i := bytes.LastIndex(data, []byte("startxref"))
	if i < 0 {
		return 0, false
	}
	p := &pdfParser{data: data, pos: i + len("startxref")}
	n, err := p.parseInt()
	if err != nil || n < 0 || n >= int64(len(data)) {
		return 0, false
	}
	return int(n), true
}

// extractPDFResolved is the resolver path entry point. Its errors are
// the package's usual sentinels: NeedsExtractorError for unsupported
// filters and missing text layers, ErrOversize for cap breaches, and
// ErrCorrupt for structural failures.
func extractPDFResolved(filename string, data []byte, opts Options) (Result, error) {
	idx, err := pdfBuildIndex(filename, data, opts)
	if err != nil {
		return Result{}, pdfResolveErr(err)
	}
	r := &pdfResolver{filename: filename, data: data, opts: opts, idx: idx,
		cache: map[int]*pdfObject{}, busy: map[int]bool{}}
	pages := r.pages()
	total := len(pages)

	var b strings.Builder
	unsupported := ""
	for i, page := range pages {
		if i >= opts.maxPDFPages() {
			break
		}
		streams, badFilter := r.pageContents(page)
		if badFilter != "" && unsupported == "" {
			unsupported = badFilter
		}
		var pageText strings.Builder
		for _, content := range streams {
			if t := pdfStreamText(content); strings.TrimSpace(t) != "" {
				if pageText.Len() > 0 {
					pageText.WriteString("\n")
				}
				pageText.WriteString(strings.TrimSpace(t))
			}
		}
		if pageText.Len() == 0 {
			continue
		}
		if b.Len() > 0 {
			b.WriteString("\n")
		}
		b.WriteString(pageText.String())
		b.WriteString("\n")
		if b.Len() > opts.maxExtractedBytes() {
			return Result{}, fmt.Errorf("%w: extracted text is over %d bytes, cap is %d bytes", ErrOversize, b.Len(), opts.maxExtractedBytes())
		}
	}
	text := b.String()
	if strings.TrimSpace(text) == "" {
		if unsupported != "" {
			return Result{}, &NeedsExtractorError{Format: ".pdf", Filename: filename,
				Reason: fmt.Sprintf("content streams use the %s filter, which this extractor does not read", unsupported)}
		}
		return Result{}, &NeedsExtractorError{Format: ".pdf", Filename: filename,
			Reason: "no readable text layer found; the file may be an image only scan that needs OCR or use encodings this extractor does not read"}
	}
	meta := Metadata{FormatVersion: FormatVersion, Format: ".pdf", PageCount: total}
	applyPDFInfo(data, &meta)
	r.applyInfoDict(&meta)
	if total > opts.maxPDFPages() {
		if meta.Properties == nil {
			meta.Properties = map[string]string{}
		}
		meta.Properties["page_count_capped"] = fmt.Sprintf("file declares %d pages, cap is %d; text was read from the pages that fit the caps", total, opts.maxPDFPages())
	}
	return Result{Text: text, Metadata: meta}, nil
}

// pdfResolveErr converts resolver errors to the package's sentinels:
// typed NeedsExtractor errors and oversize errors pass through, and
// every structural failure becomes ErrCorrupt.
func pdfResolveErr(err error) error {
	var nee *NeedsExtractorError
	if errors.As(err, &nee) {
		return err
	}
	if errors.Is(err, ErrOversize) {
		return err
	}
	return fmt.Errorf("%w: %v", ErrCorrupt, err)
}

// ---- PDF value parser ----
//
// pdfParser is a small recursive descent reader for PDF object
// syntax: dictionaries, arrays, names, literal and hex strings,
// numbers, booleans, null, and indirect references. It is used only
// on structural data (dictionaries, cross reference trailers, object
// stream headers and bodies), never on content stream bytes. String
// values come back decoded to text through pdfLiteralString and
// pdfHexString, which is what metadata fields want; nothing in the
// resolver needs the raw string bytes.

type pdfParser struct {
	data []byte
	pos  int
}

func isPDFSpace(c byte) bool {
	return c == 0 || c == '\t' || c == '\n' || c == '\f' || c == '\r' || c == ' '
}

func isPDFDelimiter(c byte) bool {
	switch c {
	case '(', ')', '<', '>', '[', ']', '{', '}', '/', '%':
		return true
	}
	return isPDFSpace(c)
}

// skipSpace advances past whitespace and percent comments. It is only
// called between tokens, where a percent always starts a comment.
func (p *pdfParser) skipSpace() {
	for p.pos < len(p.data) {
		c := p.data[p.pos]
		if isPDFSpace(c) {
			p.pos++
			continue
		}
		if c == '%' {
			for p.pos < len(p.data) && p.data[p.pos] != '\n' && p.data[p.pos] != '\r' {
				p.pos++
			}
			continue
		}
		break
	}
}

// readToken consumes and returns the next run of non delimiter bytes.
func (p *pdfParser) readToken() string {
	p.skipSpace()
	start := p.pos
	for p.pos < len(p.data) && !isPDFDelimiter(p.data[p.pos]) {
		p.pos++
	}
	return string(p.data[start:p.pos])
}

func (p *pdfParser) parseInt() (int64, error) {
	tok := p.readToken()
	if tok == "" {
		return 0, pdfSyntax("expected an integer at byte %d", p.pos)
	}
	n, err := strconv.ParseInt(tok, 10, 64)
	if err != nil {
		return 0, pdfSyntax("expected an integer at byte %d, found %q", p.pos, tok)
	}
	return n, nil
}

func (p *pdfParser) parseValue() (any, error) {
	p.skipSpace()
	if p.pos >= len(p.data) {
		return nil, pdfSyntax("unexpected end of input")
	}
	c := p.data[p.pos]
	switch {
	case c == '<' && p.pos+1 < len(p.data) && p.data[p.pos+1] == '<':
		return p.parseDict()
	case c == '<':
		end := bytes.IndexByte(p.data[p.pos:], '>')
		if end < 0 {
			return nil, pdfSyntax("unterminated hex string")
		}
		s, err := pdfHexString(p.data[p.pos+1 : p.pos+end])
		if err != nil {
			return nil, pdfSyntax("bad hex string: %v", err)
		}
		p.pos += end + 1
		return s, nil
	case c == '[':
		return p.parseArray()
	case c == '/':
		return p.parseName()
	case c == '(':
		s, n := pdfLiteralString(p.data[p.pos:])
		if n == 0 {
			return nil, pdfSyntax("unterminated literal string")
		}
		p.pos += n
		return s, nil
	default:
		return p.parseAtom()
	}
}

func (p *pdfParser) parseDict() (map[string]any, error) {
	p.pos += 2 // consume <<
	dict := map[string]any{}
	for {
		p.skipSpace()
		if p.pos >= len(p.data) {
			return nil, pdfSyntax("unterminated dictionary")
		}
		if p.pos+1 < len(p.data) && p.data[p.pos] == '>' && p.data[p.pos+1] == '>' {
			p.pos += 2
			return dict, nil
		}
		if p.data[p.pos] != '/' {
			return nil, pdfSyntax("dictionary key at byte %d is not a name", p.pos)
		}
		name, err := p.parseName()
		if err != nil {
			return nil, err
		}
		val, err := p.parseValue()
		if err != nil {
			return nil, err
		}
		dict[string(name)] = val
	}
}

func (p *pdfParser) parseArray() ([]any, error) {
	p.pos++ // consume [
	var out []any
	for {
		p.skipSpace()
		if p.pos >= len(p.data) {
			return nil, pdfSyntax("unterminated array")
		}
		if p.data[p.pos] == ']' {
			p.pos++
			return out, nil
		}
		v, err := p.parseValue()
		if err != nil {
			return nil, err
		}
		out = append(out, v)
	}
}

func (p *pdfParser) parseName() (pdfName, error) {
	p.pos++ // consume /
	start := p.pos
	for p.pos < len(p.data) && !isPDFDelimiter(p.data[p.pos]) {
		p.pos++
	}
	raw := p.data[start:p.pos]
	if bytes.IndexByte(raw, '#') < 0 {
		return pdfName(raw), nil
	}
	// Names may carry #xx hex escapes for delimiter characters.
	out := make([]byte, 0, len(raw))
	for i := 0; i < len(raw); i++ {
		if raw[i] == '#' && i+2 < len(raw) {
			if b, err := strconv.ParseUint(string(raw[i+1:i+3]), 16, 8); err == nil {
				out = append(out, byte(b))
				i += 2
				continue
			}
		}
		out = append(out, raw[i])
	}
	return pdfName(out), nil
}

// parseAtom reads one bare token: a boolean, null, a number, or an
// indirect reference of the form "num gen R".
func (p *pdfParser) parseAtom() (any, error) {
	tok := p.readToken()
	switch tok {
	case "true":
		return true, nil
	case "false":
		return false, nil
	case "null":
		return nil, nil
	case "":
		return nil, pdfSyntax("expected a value at byte %d", p.pos)
	}
	if n, err := strconv.ParseInt(tok, 10, 64); err == nil {
		// Look ahead for "gen R"; rewind when the pattern is absent.
		save := p.pos
		if genTok := p.readToken(); genTok != "" {
			if gen, err := strconv.ParseInt(genTok, 10, 64); err == nil {
				p.skipSpace()
				if p.pos < len(p.data) && p.data[p.pos] == 'R' &&
					(p.pos+1 >= len(p.data) || isPDFDelimiter(p.data[p.pos+1])) {
					p.pos++
					return pdfRef{num: int(n), gen: int(gen)}, nil
				}
			}
		}
		p.pos = save
		return n, nil
	}
	if f, err := strconv.ParseFloat(tok, 64); err == nil {
		return f, nil
	}
	return nil, pdfSyntax("unexpected token %q", tok)
}

// pdfParseObjectAt parses the indirect object that starts at offset:
// its header numbers, its value, and its stream when one follows.
// Stream bytes are located through the dictionary /Length when that
// is a direct integer whose end lands on endstream; otherwise the
// next endstream marker ends the stream, the same fallback the raw
// scan uses.
func pdfParseObjectAt(data []byte, offset int) (*pdfObject, error) {
	if offset < 0 || offset >= len(data) {
		return nil, pdfSyntax("object offset %d is outside the file", offset)
	}
	p := &pdfParser{data: data, pos: offset}
	num, err := p.parseInt()
	if err != nil {
		return nil, err
	}
	gen, err := p.parseInt()
	if err != nil {
		return nil, err
	}
	if tok := p.readToken(); tok != "obj" {
		return nil, pdfSyntax("expected obj at byte %d, found %q", p.pos, tok)
	}
	val, err := p.parseValue()
	if err != nil {
		return nil, err
	}
	obj := &pdfObject{num: int(num), gen: int(gen), value: val}
	if d, ok := val.(map[string]any); ok {
		obj.dict = d
	}
	p.skipSpace()
	if p.pos+len("stream") > len(data) || !bytes.HasPrefix(data[p.pos:], []byte("stream")) {
		return obj, nil
	}
	after := p.pos + len("stream")
	if after >= len(data) || (data[after] != '\r' && data[after] != '\n') {
		// The word after the value merely starts with "stream"; it
		// is not the stream keyword, which is always followed by an
		// end of line marker.
		return obj, nil
	}
	p.pos = after
	if data[p.pos] == '\r' {
		p.pos++
		if p.pos < len(data) && data[p.pos] == '\n' {
			p.pos++
		}
	} else {
		p.pos++
	}
	start := p.pos
	end := -1
	if ln, ok := pdfDictInt(obj.dict, "Length"); ok && ln >= 0 && start+int(ln) <= len(data) {
		cand := start + int(ln)
		rest := bytes.TrimLeft(data[cand:], "\r\n")
		if cand == len(data) || bytes.HasPrefix(rest, []byte("endstream")) {
			end = cand
		}
	}
	if end < 0 {
		i := bytes.Index(data[start:], []byte("endstream"))
		if i < 0 {
			return nil, pdfSyntax("stream in object %d has no endstream", obj.num)
		}
		end = start + i
		// The end of line marker before endstream is a delimiter,
		// not stream data, when the length is unknown.
		raw := data[start:end]
		if bytes.HasSuffix(raw, []byte("\r\n")) {
			end -= 2
		} else if len(raw) > 0 && (raw[len(raw)-1] == '\n' || raw[len(raw)-1] == '\r') {
			end--
		}
	}
	obj.stream = data[start:end]
	obj.hasStream = true
	return obj, nil
}

// ---- Dictionary helpers ----

func pdfDictInt(dict map[string]any, key string) (int64, bool) {
	if dict == nil {
		return 0, false
	}
	switch v := dict[key].(type) {
	case int64:
		return v, true
	case float64:
		return int64(v), true
	}
	return 0, false
}

func pdfDictInts(dict map[string]any, key string) ([]int64, bool) {
	if dict == nil {
		return nil, false
	}
	arr, ok := dict[key].([]any)
	if !ok {
		return nil, false
	}
	out := make([]int64, 0, len(arr))
	for _, el := range arr {
		switch v := el.(type) {
		case int64:
			out = append(out, v)
		case float64:
			out = append(out, int64(v))
		default:
			return nil, false
		}
	}
	return out, true
}

func pdfDictNameIs(dict map[string]any, key, want string) bool {
	if dict == nil {
		return false
	}
	name, ok := dict[key].(pdfName)
	return ok && string(name) == want
}

// pdfFiltersFromDict reads the /Filter entry of a parsed dictionary
// as the filter name list pdfDecodeStream consumes.
func pdfFiltersFromDict(dict map[string]any) []string {
	if dict == nil {
		return nil
	}
	switch f := dict["Filter"].(type) {
	case pdfName:
		return []string{string(f)}
	case []any:
		var out []string
		for _, el := range f {
			if name, ok := el.(pdfName); ok {
				out = append(out, string(name))
			}
		}
		return out
	}
	return nil
}

// ---- Cross reference index ----

// pdfDocIndex is the merged object directory for one file, plus the
// trailer's Root and Info references. Entries from newer revisions
// win: sections merge without overriding what is already present.
type pdfDocIndex struct {
	entries map[int]pdfXrefEntry
	root    pdfRef
	hasRoot bool
	info    pdfRef
	hasInfo bool
}

// noteDict records the first Root and Info references seen, so the
// newest revision's trailer wins over older ones.
func (idx *pdfDocIndex) noteDict(dict map[string]any) {
	if dict == nil {
		return
	}
	if !idx.hasRoot {
		if ref, ok := dict["Root"].(pdfRef); ok {
			idx.root, idx.hasRoot = ref, true
		}
	}
	if !idx.hasInfo {
		if ref, ok := dict["Info"].(pdfRef); ok {
			idx.info, idx.hasInfo = ref, true
		}
	}
}

func pdfBuildIndex(filename string, data []byte, opts Options) (*pdfDocIndex, error) {
	idx := &pdfDocIndex{entries: map[int]pdfXrefEntry{}}
	off, ok := pdfStartXref(data)
	if !ok {
		return nil, pdfSyntax("no startxref marker found")
	}
	visited := map[int]bool{}
	for off >= 0 {
		if visited[off] {
			return nil, pdfSyntax("cross reference chain loops at offset %d", off)
		}
		visited[off] = true
		if len(visited) > maxXrefSections {
			return nil, pdfSyntax("cross reference chain has more than %d sections", maxXrefSections)
		}
		prev, err := idx.parseSection(filename, data, off, opts, 0)
		if err != nil {
			return nil, err
		}
		off = prev
	}
	return idx, nil
}

// parseSection parses one cross reference section at off, classic
// table or stream, merging its entries into idx. It returns the
// section's /Prev offset, or -1 when the chain ends.
func (idx *pdfDocIndex) parseSection(filename string, data []byte, off int, opts Options, depth int) (int, error) {
	if depth > 4 {
		return -1, pdfSyntax("cross reference sections nest too deeply")
	}
	if off < 0 || off >= len(data) {
		return -1, pdfSyntax("cross reference offset %d is outside the file", off)
	}
	rest := data[off:]
	if bytes.HasPrefix(rest, []byte("xref")) && (len(rest) == 4 || isPDFDelimiter(rest[4])) {
		return idx.parseClassicSection(filename, data, off, opts, depth)
	}
	return idx.parseStreamSection(filename, data, off, opts)
}

func (idx *pdfDocIndex) parseClassicSection(filename string, data []byte, off int, opts Options, depth int) (int, error) {
	p := &pdfParser{data: data, pos: off}
	if tok := p.readToken(); tok != "xref" {
		return -1, pdfSyntax("expected xref at byte %d, found %q", off, tok)
	}
	local := map[int]pdfXrefEntry{}
	total := 0
	for {
		tok := p.readToken()
		if tok == "trailer" {
			break
		}
		start, err := strconv.ParseInt(tok, 10, 64)
		if err != nil {
			return -1, pdfSyntax("bad cross reference subsection header %q", tok)
		}
		count, err := p.parseInt()
		if err != nil {
			return -1, err
		}
		if count < 0 {
			return -1, pdfSyntax("cross reference subsection count is negative")
		}
		total += int(count)
		if total > maxXrefEntries {
			return -1, pdfSyntax("cross reference declares more than %d entries", maxXrefEntries)
		}
		for i := int64(0); i < count; i++ {
			offTok, genTok, kindTok := p.readToken(), p.readToken(), p.readToken()
			eo, err1 := strconv.ParseInt(offTok, 10, 64)
			eg, err2 := strconv.ParseInt(genTok, 10, 64)
			if err1 != nil || err2 != nil || (kindTok != "n" && kindTok != "f") {
				return -1, pdfSyntax("bad cross reference entry %q %q %q", offTok, genTok, kindTok)
			}
			num := int(start + i)
			if _, dup := local[num]; dup {
				continue
			}
			if kindTok == "n" {
				local[num] = pdfXrefEntry{typ: 1, field2: eo, field3: eg}
			} else {
				local[num] = pdfXrefEntry{typ: 0}
			}
		}
	}
	dictVal, err := p.parseValue()
	if err != nil {
		return -1, err
	}
	dict, _ := dictVal.(map[string]any)
	idx.noteDict(dict)
	// Hybrid files split one revision across two sections: this
	// table lists the uncompressed objects, and the cross reference
	// stream named by /XRefStm lists the compressed ones. Parse the
	// stream BEFORE merging this table's entries, so its entries win
	// for any object this table only marks free. The stream's own
	// /Prev is not followed; the classic chain carries the history.
	if xrefStm, ok := pdfDictInt(dict, "XRefStm"); ok {
		if _, err := idx.parseSection(filename, data, int(xrefStm), opts, depth+1); err != nil {
			return -1, err
		}
	}
	for num, e := range local {
		if _, exists := idx.entries[num]; !exists {
			idx.entries[num] = e
		}
	}
	prev, _ := pdfDictInt(dict, "Prev")
	if prev <= 0 {
		return -1, nil
	}
	return int(prev), nil
}

func (idx *pdfDocIndex) parseStreamSection(filename string, data []byte, off int, opts Options) (int, error) {
	obj, err := pdfParseObjectAt(data, off)
	if err != nil {
		return -1, err
	}
	if !pdfDictNameIs(obj.dict, "Type", "XRef") {
		return -1, pdfSyntax("object at byte %d is not a cross reference stream", off)
	}
	if !obj.hasStream {
		return -1, pdfSyntax("cross reference stream at byte %d has no stream", off)
	}
	raw, badFilter, err := pdfDecodeStream(obj.stream, pdfFiltersFromDict(obj.dict), opts)
	if err != nil {
		if badFilter != "" {
			return -1, &NeedsExtractorError{Format: ".pdf", Filename: filename,
				Reason: fmt.Sprintf("cross reference streams use the %s filter, which this extractor does not read", badFilter)}
		}
		return -1, pdfSyntax("cross reference stream at byte %d does not decode: %v", off, err)
	}
	w, ok := pdfDictInts(obj.dict, "W")
	if !ok || len(w) != 3 {
		return -1, pdfSyntax("cross reference stream has no valid /W array")
	}
	for _, width := range w {
		if width < 0 || width > 8 {
			return -1, pdfSyntax("cross reference stream field width %d is out of range", width)
		}
	}
	indexPairs, ok := pdfDictInts(obj.dict, "Index")
	if !ok {
		size, okSize := pdfDictInt(obj.dict, "Size")
		if !okSize || size < 0 {
			return -1, pdfSyntax("cross reference stream has neither /Index nor /Size")
		}
		indexPairs = []int64{0, size}
	}
	if len(indexPairs)%2 != 0 {
		return -1, pdfSyntax("cross reference stream /Index is not in pairs")
	}
	idx.noteDict(obj.dict)
	pos := 0
	var total int64
	readField := func(width, def int64) (int64, error) {
		if width == 0 {
			return def, nil
		}
		if pos+int(width) > len(raw) {
			return 0, pdfSyntax("cross reference stream data ends before its /Index is satisfied")
		}
		var v int64
		for k := int64(0); k < width; k++ {
			v = v<<8 | int64(raw[pos+int(k)])
		}
		pos += int(width)
		return v, nil
	}
	for s := 0; s+1 < len(indexPairs); s += 2 {
		first, count := indexPairs[s], indexPairs[s+1]
		if first < 0 || count < 0 {
			return -1, pdfSyntax("cross reference stream /Index holds a negative value")
		}
		total += count
		if total > maxXrefEntries {
			return -1, pdfSyntax("cross reference stream declares more than %d entries", maxXrefEntries)
		}
		for i := int64(0); i < count; i++ {
			typ, err := readField(w[0], 1)
			if err != nil {
				return -1, err
			}
			f2, err := readField(w[1], 0)
			if err != nil {
				return -1, err
			}
			f3, err := readField(w[2], 0)
			if err != nil {
				return -1, err
			}
			num := int(first + i)
			if _, exists := idx.entries[num]; !exists {
				idx.entries[num] = pdfXrefEntry{typ: int(typ), field2: f2, field3: f3}
			}
		}
	}
	prev, _ := pdfDictInt(obj.dict, "Prev")
	if prev <= 0 {
		return -1, nil
	}
	return int(prev), nil
}

// ---- Object resolver ----

// pdfResolver resolves object numbers through a pdfDocIndex, caching
// what it parses and refusing resolution cycles through object
// streams.
type pdfResolver struct {
	filename string
	data     []byte
	opts     Options
	idx      *pdfDocIndex
	cache    map[int]*pdfObject
	busy     map[int]bool
}

func (r *pdfResolver) resolve(num int) (*pdfObject, error) {
	if obj, ok := r.cache[num]; ok {
		return obj, nil
	}
	if r.busy[num] {
		return nil, pdfSyntax("object %d resolves through itself", num)
	}
	e, ok := r.idx.entries[num]
	if !ok {
		return nil, pdfSyntax("object %d is not in the cross reference", num)
	}
	r.busy[num] = true
	defer delete(r.busy, num)
	var obj *pdfObject
	switch e.typ {
	case 1:
		parsed, err := pdfParseObjectAt(r.data, int(e.field2))
		if err != nil {
			return nil, err
		}
		// The cross reference is authoritative for the number; a
		// header that disagrees is a producer quirk, not a refusal.
		parsed.num = num
		obj = parsed
	case 2:
		embedded, err := r.resolveCompressed(num, e)
		if err != nil {
			return nil, err
		}
		obj = embedded
	default:
		return nil, pdfSyntax("object %d is a free cross reference entry", num)
	}
	r.cache[num] = obj
	return obj, nil
}

// resolveCompressed recovers one object from an object stream: it
// decodes the stream, reads the header pair at the entry's index, and
// parses the object body out of the stream's data area.
func (r *pdfResolver) resolveCompressed(num int, e pdfXrefEntry) (*pdfObject, error) {
	stm, err := r.resolve(int(e.field2))
	if err != nil {
		return nil, err
	}
	if !pdfDictNameIs(stm.dict, "Type", "ObjStm") {
		return nil, pdfSyntax("object %d is not an object stream", e.field2)
	}
	if !stm.hasStream {
		return nil, pdfSyntax("object stream %d has no stream", e.field2)
	}
	content, badFilter, err := pdfDecodeStream(stm.stream, pdfFiltersFromDict(stm.dict), r.opts)
	if err != nil {
		if badFilter != "" {
			return nil, &NeedsExtractorError{Format: ".pdf", Filename: r.filename,
				Reason: fmt.Sprintf("object streams use the %s filter, which this extractor does not read", badFilter)}
		}
		return nil, pdfSyntax("object stream %d does not decode: %v", e.field2, err)
	}
	n, okN := pdfDictInt(stm.dict, "N")
	first, okF := pdfDictInt(stm.dict, "First")
	if !okN || !okF || n <= 0 || first < 0 || first > int64(len(content)) {
		return nil, pdfSyntax("object stream %d has a bad /N or /First", e.field2)
	}
	pairs, err := pdfObjStmPairs(content[:first])
	if err != nil {
		return nil, err
	}
	if int64(len(pairs)) < n {
		return nil, pdfSyntax("object stream %d header lists %d objects but /N says %d", e.field2, len(pairs), n)
	}
	index := e.field3
	if index < 0 || index >= n {
		return nil, pdfSyntax("object %d sits at index %d, outside object stream %d", num, index, e.field2)
	}
	embeddedNum, relOff := pairs[index][0], pairs[index][1]
	if int(embeddedNum) != num {
		return nil, pdfSyntax("object stream %d entry %d holds object %d, not %d", e.field2, index, embeddedNum, num)
	}
	start := int(first) + int(relOff)
	end := len(content)
	if int(index)+1 < len(pairs) {
		end = int(first) + int(pairs[index+1][1])
	}
	if start < int(first) || end < start || end > len(content) {
		return nil, pdfSyntax("object %d has bad offsets inside object stream %d", num, e.field2)
	}
	p := &pdfParser{data: content[start:end]}
	val, err := p.parseValue()
	if err != nil {
		return nil, err
	}
	obj := &pdfObject{num: num, value: val}
	if d, ok := val.(map[string]any); ok {
		obj.dict = d
	}
	return obj, nil
}

// pdfObjStmPairs parses an object stream header: /N pairs of object
// number and byte offset, whitespace separated, offsets relative to
// the first byte after the header.
func pdfObjStmPairs(header []byte) ([][2]int64, error) {
	fields := strings.Fields(string(header))
	if len(fields)%2 != 0 {
		return nil, pdfSyntax("object stream header has an odd number of fields")
	}
	pairs := make([][2]int64, 0, len(fields)/2)
	for i := 0; i+1 < len(fields); i += 2 {
		num, err1 := strconv.ParseInt(fields[i], 10, 64)
		off, err2 := strconv.ParseInt(fields[i+1], 10, 64)
		if err1 != nil || err2 != nil || off < 0 {
			return nil, pdfSyntax("object stream header holds a bad pair %q %q", fields[i], fields[i+1])
		}
		pairs = append(pairs, [2]int64{num, off})
	}
	return pairs, nil
}

// pages returns the document's page dictionaries in page tree order.
// When the tree cannot be walked (no Root, a broken Pages reference,
// an empty walk), it falls back to every /Type /Page object in object
// number order.
func (r *pdfResolver) pages() []*pdfObject {
	if r.idx.hasRoot {
		if catalog, err := r.resolve(r.idx.root.num); err == nil && catalog.dict != nil {
			if ref, ok := catalog.dict["Pages"].(pdfRef); ok {
				var out []*pdfObject
				r.walkPages(ref.num, &out, map[int]bool{}, 0)
				if len(out) > 0 {
					return out
				}
			}
		}
	}
	nums := make([]int, 0, len(r.idx.entries))
	for num := range r.idx.entries {
		nums = append(nums, num)
	}
	sort.Ints(nums)
	var out []*pdfObject
	for _, num := range nums {
		obj, err := r.resolve(num)
		if err != nil || obj.dict == nil {
			continue
		}
		if pdfDictNameIs(obj.dict, "Type", "Page") {
			out = append(out, obj)
		}
	}
	return out
}

func (r *pdfResolver) walkPages(num int, out *[]*pdfObject, visited map[int]bool, depth int) {
	if depth > 100 || visited[num] {
		return
	}
	visited[num] = true
	obj, err := r.resolve(num)
	if err != nil || obj.dict == nil {
		return
	}
	if pdfDictNameIs(obj.dict, "Type", "Page") {
		*out = append(*out, obj)
		return
	}
	kids, _ := obj.dict["Kids"].([]any)
	for _, kid := range kids {
		if ref, ok := kid.(pdfRef); ok {
			r.walkPages(ref.num, out, visited, depth+1)
		}
	}
}

// pageContents decodes a page's content streams in order. Streams
// that fail to decode are skipped, mirroring the raw scan; the name
// of an unsupported filter is reported so the caller can refuse
// honestly when nothing at all could be read.
func (r *pdfResolver) pageContents(page *pdfObject) ([][]byte, string) {
	var refs []int
	switch c := page.dict["Contents"].(type) {
	case pdfRef:
		refs = append(refs, c.num)
	case []any:
		for _, el := range c {
			if ref, ok := el.(pdfRef); ok {
				refs = append(refs, ref.num)
			}
		}
	}
	var out [][]byte
	unsupported := ""
	for _, num := range refs {
		obj, err := r.resolve(num)
		if err != nil || !obj.hasStream {
			continue
		}
		decoded, badFilter, err := pdfDecodeStream(obj.stream, pdfFiltersFromDict(obj.dict), r.opts)
		if err != nil {
			if badFilter != "" && unsupported == "" {
				unsupported = badFilter
			}
			continue
		}
		out = append(out, decoded)
	}
	return out, unsupported
}

// applyInfoDict folds the trailer Info dictionary's fields into the
// metadata, resolving it through the cross reference so an info
// dictionary packed inside an object stream still lands. It runs
// after the raw scan's applyPDFInfo, so the resolved values win.
func (r *pdfResolver) applyInfoDict(meta *Metadata) {
	if !r.idx.hasInfo {
		return
	}
	infoObj, err := r.resolve(r.idx.info.num)
	if err != nil || infoObj.dict == nil {
		return
	}
	props := map[string]string{}
	for _, key := range []string{"Title", "Author", "Creator", "Producer", "Subject", "Keywords"} {
		if s, ok := infoObj.dict[key].(string); ok && strings.TrimSpace(s) != "" {
			props[key] = strings.TrimSpace(s)
		}
	}
	if len(props) == 0 {
		return
	}
	if meta.Properties == nil {
		meta.Properties = map[string]string{}
	}
	for k, v := range props {
		meta.Properties[k] = v
	}
	if v := props["Title"]; v != "" {
		meta.Title = v
	}
	if v := props["Author"]; v != "" {
		meta.Author = v
	}
}
