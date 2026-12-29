package parse

// Image extraction for .png, .jpg, .jpeg, .gif and .webp.
//
// The extractor first reads the text the file itself embeds (PNG
// text chunks, JPEG comment and EXIF description fields and XMP
// packets, GIF comment and plain text extensions, WebP EXIF and XMP
// chunks) and reports the pixel dimensions. It then attempts OCR
// over the pixels through the seam in ocr.go. When an engine is
// available and recognizes text, that text joins the result,
// Metadata.OCRPending (JSON field ocr_pending) flips to false, and
// the engine is named in the result. When no engine is available or
// OCR finds nothing, the result is metadata only with OCRPending
// still set, and nothing here pretends otherwise: that flag is the
// passport marker downstream code carries into Cortex tagging, and
// it clears only when real recognized text is in hand.

import (
	"bytes"
	"compress/zlib"
	"encoding/binary"
	"fmt"
	"image"
	_ "image/gif"
	_ "image/jpeg"
	_ "image/png"
	"io"
	"path"
	"strings"
	"unicode/utf8"
)

// textPair is one embedded key and value text entry from an image.
type textPair struct {
	key   string
	value string
}

// extractImage renders the text of an image: its embedded metadata
// as a short document, plus whatever the OCR seam (ocr.go) manages
// to recognize in the pixels. OCRPending stays set on the metadata
// unless recognized text actually joined the result.
func extractImage(filename string, data []byte, opts Options) (Result, error) {
	ext := strings.ToLower(path.Ext(filename))
	var (
		pairs []textPair
		meta  Metadata
		err   error
	)
	meta = Metadata{FormatVersion: FormatVersion, Format: ext, OCRPending: true}
	switch ext {
	case ".png":
		pairs, err = pngTextChunks(data)
		if err == nil {
			meta.Width, meta.Height = imageConfigDims(data)
		}
	case ".jpg", ".jpeg":
		pairs, err = jpegTextSegments(data)
		if err == nil {
			meta.Width, meta.Height = imageConfigDims(data)
		}
	case ".gif":
		pairs, err = gifTextExtensions(data)
		if err == nil {
			meta.Width, meta.Height = imageConfigDims(data)
		}
	case ".webp":
		pairs, err = webpTextChunks(data, &meta)
	}
	if err != nil {
		return Result{}, err
	}
	if len(pairs) > 0 {
		props := make(map[string]string, len(pairs))
		for _, p := range pairs {
			if _, dup := props[p.key]; !dup {
				props[p.key] = p.value
			}
			if strings.EqualFold(p.key, "title") {
				meta.Title = p.value
			}
			if strings.EqualFold(p.key, "author") || strings.EqualFold(p.key, "artist") {
				meta.Author = p.value
			}
		}
		meta.Properties = props
	}
	ocrText, ocrEngine := attemptOCR(filename, data, opts)
	if ocrText != "" {
		meta.OCRPending = false
		if meta.Properties == nil {
			meta.Properties = make(map[string]string, 1)
		}
		meta.Properties["ocr_engine"] = ocrEngine
	}
	text := renderImageText(filename, ext, meta, pairs, ocrText, ocrEngine)
	if err := opts.checkExtracted(text); err != nil {
		return Result{}, err
	}
	return Result{Text: text, Metadata: meta}, nil
}

func imageConfigDims(data []byte) (int, int) {
	cfg, _, err := image.DecodeConfig(bytes.NewReader(data))
	if err != nil {
		return 0, 0
	}
	return cfg.Width, cfg.Height
}

// renderImageText builds the honest text form of an image result: a
// label header, the dimensions when known, an OCR status line, the
// embedded metadata entries in the order they were found, and the
// recognized OCR text when there is any. With ocrText empty the
// output is byte for byte what it was before the OCR seam existed.
func renderImageText(filename, ext string, meta Metadata, pairs []textPair, ocrText, ocrEngine string) string {
	var b strings.Builder
	fmt.Fprintf(&b, "# Image: %s\n", filename)
	fmt.Fprintf(&b, "Format: %s\n", strings.TrimPrefix(ext, "."))
	if meta.Width > 0 && meta.Height > 0 {
		fmt.Fprintf(&b, "Dimensions: %d x %d\n", meta.Width, meta.Height)
	}
	if ocrText != "" {
		fmt.Fprintf(&b, "OCR: completed by %s; recognized text follows the metadata\n", ocrEngine)
	} else {
		b.WriteString("OCR: pending (the image pixels have not been OCRed; only embedded text metadata follows)\n")
	}
	if len(pairs) == 0 {
		b.WriteString("\nNo embedded text metadata found in this image.\n")
	} else {
		b.WriteString("\n## Embedded text metadata\n")
		for _, p := range pairs {
			fmt.Fprintf(&b, "- %s: %s\n", p.key, p.value)
		}
	}
	if ocrText != "" {
		b.WriteString("\n## OCR text\n")
		b.WriteString(ocrText)
		b.WriteString("\n")
	}
	return b.String()
}

// cleanText trims binary noise out of a candidate metadata value and
// reports whether anything printable remains.
func cleanText(raw []byte) (string, bool) {
	s := strings.TrimSpace(string(raw))
	if s == "" || !utf8.ValidString(s) {
		return "", false
	}
	for _, r := range s {
		if r == 0 {
			return "", false
		}
	}
	return s, true
}

// --- PNG ---

var pngSignature = []byte{0x89, 'P', 'N', 'G', '\r', '\n', 0x1A, '\n'}

// pngTextChunks reads tEXt, zTXt and iTXt chunks in file order.
func pngTextChunks(data []byte) ([]textPair, error) {
	if !bytes.HasPrefix(data, pngSignature) {
		return nil, fmt.Errorf("%w: file does not start with the PNG signature", ErrCorrupt)
	}
	var pairs []textPair
	pos := len(pngSignature)
	for pos+12 <= len(data) {
		length := int(binary.BigEndian.Uint32(data[pos : pos+4]))
		chunkType := string(data[pos+4 : pos+8])
		if length < 0 || pos+12+length > len(data) {
			return nil, fmt.Errorf("%w: PNG chunk %s overruns the file", ErrCorrupt, chunkType)
		}
		chunk := data[pos+8 : pos+8+length]
		switch chunkType {
		case "tEXt":
			if i := bytes.IndexByte(chunk, 0); i > 0 {
				if v, ok := cleanText(chunk[i+1:]); ok {
					pairs = append(pairs, textPair{string(chunk[:i]), v})
				}
			}
		case "zTXt":
			if i := bytes.IndexByte(chunk, 0); i > 0 && i+2 <= len(chunk) {
				zr, err := zlib.NewReader(bytes.NewReader(chunk[i+2:]))
				if err == nil {
					raw, rerr := io.ReadAll(io.LimitReader(zr, 1<<20))
					zr.Close()
					if rerr == nil {
						if v, ok := cleanText(raw); ok {
							pairs = append(pairs, textPair{string(chunk[:i]), v})
						}
					}
				}
			}
		case "iTXt":
			if pair, ok := parseITXt(chunk); ok {
				pairs = append(pairs, pair)
			}
		case "IEND":
			return pairs, nil
		}
		pos += 12 + length
	}
	return pairs, nil
}

// parseITXt reads one iTXt chunk: keyword, compression flag and
// method, language tag, translated keyword, then the UTF-8 text,
// which may itself be zlib compressed.
func parseITXt(chunk []byte) (textPair, bool) {
	i := bytes.IndexByte(chunk, 0)
	if i <= 0 || i+2 > len(chunk) {
		return textPair{}, false
	}
	key := string(chunk[:i])
	compressed := chunk[i+1] == 1
	rest := chunk[i+3:]
	j := bytes.IndexByte(rest, 0)
	if j < 0 {
		return textPair{}, false
	}
	rest = rest[j+1:]
	k := bytes.IndexByte(rest, 0)
	if k < 0 {
		return textPair{}, false
	}
	raw := rest[k+1:]
	if compressed {
		zr, err := zlib.NewReader(bytes.NewReader(raw))
		if err != nil {
			return textPair{}, false
		}
		inflated, err := io.ReadAll(io.LimitReader(zr, 1<<20))
		zr.Close()
		if err != nil {
			return textPair{}, false
		}
		raw = inflated
	}
	v, ok := cleanText(raw)
	if !ok {
		return textPair{}, false
	}
	return textPair{key, v}, true
}

// --- JPEG ---

var xmpHeader = []byte("http://ns.adobe.com/xap/1.0/\x00")

// jpegTextSegments walks the marker segments before the scan data:
// COM segments become Comment entries, APP1 XMP packets are kept
// whole, and APP1 EXIF blocks are read for their description fields.
func jpegTextSegments(data []byte) ([]textPair, error) {
	if len(data) < 2 || data[0] != 0xFF || data[1] != 0xD8 {
		return nil, fmt.Errorf("%w: file does not start with the JPEG SOI marker", ErrCorrupt)
	}
	var pairs []textPair
	pos := 2
	for pos+4 <= len(data) {
		if data[pos] != 0xFF {
			return nil, fmt.Errorf("%w: JPEG marker expected at offset %d", ErrCorrupt, pos)
		}
		marker := data[pos+1]
		if marker == 0xDA || marker == 0xD9 { // SOS or EOI: metadata is done
			break
		}
		if marker == 0x01 || (marker >= 0xD0 && marker <= 0xD8) { // standalone markers
			pos += 2
			continue
		}
		segLen := int(binary.BigEndian.Uint16(data[pos+2 : pos+4]))
		if segLen < 2 || pos+2+segLen > len(data) {
			return nil, fmt.Errorf("%w: JPEG segment at offset %d overruns the file", ErrCorrupt, pos)
		}
		seg := data[pos+4 : pos+2+segLen]
		switch {
		case marker == 0xFE: // COM
			if v, ok := cleanText(seg); ok {
				pairs = append(pairs, textPair{"Comment", v})
			}
		case marker == 0xE1 && bytes.HasPrefix(seg, xmpHeader):
			if v, ok := cleanText(seg[len(xmpHeader):]); ok {
				pairs = append(pairs, textPair{"XMP", v})
			}
		case marker == 0xE1 && bytes.HasPrefix(seg, []byte("Exif\x00\x00")):
			pairs = append(pairs, exifTextPairs(seg[6:])...)
		}
		pos += 2 + segLen
	}
	return pairs, nil
}

// exifTextPairs reads the ASCII fields of TIFF IFD0 that carry human
// text: ImageDescription, Make, Model, Artist, Copyright, DateTime,
// Software. Offsets are bounds checked at every step; a malformed
// EXIF block yields no pairs rather than a panic.
func exifTextPairs(tiff []byte) []textPair {
	if len(tiff) < 8 {
		return nil
	}
	var order binary.ByteOrder = binary.BigEndian
	if string(tiff[:2]) == "II" {
		order = binary.LittleEndian
	} else if string(tiff[:2]) != "MM" {
		return nil
	}
	if order.Uint16(tiff[2:4]) != 42 {
		return nil
	}
	ifdOff := int(order.Uint32(tiff[4:8]))
	if ifdOff+2 > len(tiff) {
		return nil
	}
	count := int(order.Uint16(tiff[ifdOff : ifdOff+2]))
	wanted := map[uint16]string{
		270: "ImageDescription", 271: "Make", 272: "Model",
		305: "Software", 306: "DateTime", 315: "Artist", 33432: "Copyright",
	}
	var pairs []textPair
	for i := 0; i < count; i++ {
		entry := ifdOff + 2 + i*12
		if entry+12 > len(tiff) {
			break
		}
		tag := order.Uint16(tiff[entry : entry+2])
		name, ok := wanted[tag]
		if !ok {
			continue
		}
		typ := order.Uint16(tiff[entry+2 : entry+4])
		if typ != 2 { // ASCII only
			continue
		}
		n := int(order.Uint32(tiff[entry+4 : entry+8]))
		if n <= 0 {
			continue
		}
		var raw []byte
		if n <= 4 {
			raw = tiff[entry+8 : entry+8+n]
		} else {
			off := int(order.Uint32(tiff[entry+8 : entry+12]))
			if off < 0 || off+n > len(tiff) {
				continue
			}
			raw = tiff[off : off+n]
		}
		raw = bytes.TrimRight(raw, "\x00")
		if v, ok := cleanText(raw); ok {
			pairs = append(pairs, textPair{name, v})
		}
	}
	return pairs
}

// --- GIF ---

// gifTextExtensions walks the GIF block stream for comment and plain
// text extensions, skipping image data sub blocks on the way.
func gifTextExtensions(data []byte) ([]textPair, error) {
	if len(data) < 13 || !(bytes.HasPrefix(data, []byte("GIF87a")) || bytes.HasPrefix(data, []byte("GIF89a"))) {
		return nil, fmt.Errorf("%w: file does not start with a GIF header", ErrCorrupt)
	}
	pos := 13               // header (6) plus logical screen descriptor (7)
	if data[10]&0x80 != 0 { // global color table present
		pos += 3 * (1 << ((data[10] & 0x07) + 1))
	}
	var pairs []textPair
	readSubBlocks := func(from int) ([]byte, int) {
		var out []byte
		p := from
		for p < len(data) {
			n := int(data[p])
			p++
			if n == 0 {
				break
			}
			if p+n > len(data) {
				return out, len(data)
			}
			out = append(out, data[p:p+n]...)
			p += n
		}
		return out, p
	}
	for pos < len(data) {
		switch data[pos] {
		case 0x3B: // trailer
			return pairs, nil
		case 0x21: // extension block
			if pos+1 >= len(data) {
				return pairs, nil
			}
			label := data[pos+1]
			switch label {
			case 0xFE: // comment extension
				raw, next := readSubBlocks(pos + 2)
				if v, ok := cleanText(raw); ok {
					pairs = append(pairs, textPair{"Comment", v})
				}
				pos = next
			case 0x01: // plain text extension
				// 12 byte header block, then text sub blocks.
				if pos+3 > len(data) {
					return pairs, nil
				}
				headerLen := int(data[pos+2])
				raw, next := readSubBlocks(pos + 3 + headerLen)
				if v, ok := cleanText(raw); ok {
					pairs = append(pairs, textPair{"PlainText", v})
				}
				pos = next
			default: // graphic control, application, unknown: sub blocks
				_, next := readSubBlocks(pos + 2)
				if label == 0xFF && pos+3 <= len(data) {
					// Application extension has a fixed size
					// identifier block before its sub blocks.
					_, next = readSubBlocks(pos + 3 + int(data[pos+2]))
				}
				pos = next
			}
		case 0x2C: // image descriptor
			if pos+10 > len(data) {
				return pairs, nil
			}
			packed := data[pos+9]
			p := pos + 10
			if packed&0x80 != 0 {
				p += 3 * (1 << ((packed & 0x07) + 1))
			}
			p++ // LZW minimum code size byte
			_, next := readSubBlocks(p)
			pos = next
		default:
			return nil, fmt.Errorf("%w: unknown GIF block 0x%02x at offset %d", ErrCorrupt, data[pos], pos)
		}
	}
	return pairs, nil
}

// --- WebP ---

// webpTextChunks walks the RIFF chunk list: EXIF chunks go through
// the TIFF reader, XMP chunks are kept whole, and the canvas size is
// read from the VP8X chunk (or the VP8L header) into meta.
func webpTextChunks(data []byte, meta *Metadata) ([]textPair, error) {
	if len(data) < 20 || string(data[:4]) != "RIFF" || string(data[8:12]) != "WEBP" {
		return nil, fmt.Errorf("%w: file does not start with a RIFF WEBP header", ErrCorrupt)
	}
	var pairs []textPair
	pos := 12
	for pos+8 <= len(data) {
		id := string(data[pos : pos+4])
		size := int(binary.LittleEndian.Uint32(data[pos+4 : pos+8]))
		if size < 0 || pos+8+size > len(data) {
			return nil, fmt.Errorf("%w: WebP chunk %s overruns the file", ErrCorrupt, id)
		}
		chunk := data[pos+8 : pos+8+size]
		switch id {
		case "VP8X":
			if len(chunk) >= 10 {
				meta.Width = (int(chunk[4]) | int(chunk[5])<<8 | int(chunk[6])<<16) + 1
				meta.Height = (int(chunk[7]) | int(chunk[8])<<8 | int(chunk[9])<<16) + 1
			}
		case "VP8L":
			if len(chunk) >= 5 {
				bits := uint32(chunk[1]) | uint32(chunk[2])<<8 | uint32(chunk[3])<<16 | uint32(chunk[4])<<24
				meta.Width = int(bits&0x3FFF) + 1
				meta.Height = int((bits>>14)&0x3FFF) + 1
			}
		case "EXIF":
			pairs = append(pairs, exifTextPairs(chunk)...)
		case "XMP ":
			if v, ok := cleanText(chunk); ok {
				pairs = append(pairs, textPair{"XMP", v})
			}
		}
		pos += 8 + size
		if size%2 == 1 {
			pos++ // chunks are padded to even sizes
		}
	}
	return pairs, nil
}
