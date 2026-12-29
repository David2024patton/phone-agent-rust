// Package flatten splits raw text from a file or URL source into
// versioned blocks at heading and file seams.
//
// Each block carries a Passport naming exactly where it came from, so
// later stages never have to guess provenance. Binary and vendor paths
// are refused here through IgnorePath: they are not flattened as text.
// In particular .pdf is ignored by this package because it belongs to
// the parse package extractor seam, not to text flattening.
package flatten

import (
	"errors"
	"fmt"
	"path"
	"strings"
	"time"
)

// FormatVersion is the current version of the Block data format.
// It is stored on every block so future versions can read old data.
const FormatVersion = 1

// DefaultMaxBlockBytes is used when a caller passes a non-positive cap.
const DefaultMaxBlockBytes = 1 << 20 // 1 MiB

// Source kinds for a block.
const (
	KindFile = "file"
	KindURL  = "url"
)

// ErrOversize is returned when input or a single block exceeds the
// configured MaxBlockBytes cap. Match it with errors.Is.
var ErrOversize = errors.New("flatten: block exceeds size cap")

// Passport is the provenance record carried on every block.
type Passport struct {
	Source   string
	Path     string
	URL      string
	PulledAt time.Time
}

// Block is one flattened text block.
//
// FormatVersion is the data format version (see FormatVersion).
// Source is the human readable origin name passed to FlattenText.
// Path is the file path inside that source, when known.
// URL is the remote location, when the source kind is KindURL.
// Kind is KindFile or KindURL.
// Text is the block content, including its leading heading or seam
// line when one started the block.
type Block struct {
	FormatVersion int
	Source        string
	Path          string
	URL           string
	Kind          string
	Text          string
	Passport      Passport
}

// KindForName returns KindURL for http and https names, else KindFile.
func KindForName(name string) string {
	lower := strings.ToLower(strings.TrimSpace(name))
	if strings.HasPrefix(lower, "http://") || strings.HasPrefix(lower, "https://") {
		return KindURL
	}
	return KindFile
}

// binaryExtensions are extensions that are never flattened as text.
// The list includes document formats such as .pdf because those go to
// the parse package, not because they are unimportant.
var binaryExtensions = map[string]bool{
	".png": true, ".jpg": true, ".jpeg": true, ".gif": true,
	".webp": true, ".ico": true, ".bmp": true, ".tiff": true,
	".exe": true, ".dll": true, ".so": true, ".dylib": true,
	".bin": true, ".wasm": true, ".class": true, ".o": true, ".a": true,
	".zip": true, ".tar": true, ".gz": true, ".tgz": true,
	".bz2": true, ".xz": true, ".7z": true, ".rar": true,
	".pdf": true, ".docx": true, ".xlsx": true, ".pptx": true,
	".mp3": true, ".mp4": true, ".mov": true, ".avi": true, ".mkv": true,
	".woff": true, ".woff2": true, ".ttf": true, ".otf": true, ".eot": true,
}

// IgnorePath reports whether path must not be flattened as text.
//
// It returns true when any path component is node_modules or .git,
// and when the file extension is a known binary or non-text format
// (see binaryExtensions). Matching is case insensitive for extensions
// and uses slash separated paths on every platform.
func IgnorePath(p string) bool {
	if p == "" {
		return false
	}
	clean := path.Clean(strings.ReplaceAll(p, "\\", "/"))
	for _, part := range strings.Split(clean, "/") {
		if part == "node_modules" || part == ".git" {
			return true
		}
	}
	ext := strings.ToLower(path.Ext(clean))
	return binaryExtensions[ext]
}

// isHeading reports whether a line is a Markdown ATX heading.
func isHeading(line string) bool {
	if !strings.HasPrefix(line, "#") {
		return false
	}
	i := 0
	for i < len(line) && line[i] == '#' {
		i++
	}
	if i == 0 || i > 6 {
		return false
	}
	return i < len(line) && line[i] == ' '
}

// fileSeamPath extracts a path from a file seam line, if the line is
// one. Recognised seams look like:
//
//	===== FILE: path/to/file.go =====
//	--- FILE: path/to/file.go ---
//
// A bare line of equals signs with no FILE marker is not a seam.
func fileSeamPath(line string) (string, bool) {
	trimmed := strings.TrimSpace(line)
	const marker = "FILE:"
	idx := strings.Index(trimmed, marker)
	if idx < 0 {
		return "", false
	}
	if !strings.HasPrefix(trimmed, "=====") && !strings.HasPrefix(trimmed, "---") {
		return "", false
	}
	rest := strings.TrimSpace(trimmed[idx+len(marker):])
	rest = strings.Trim(rest, "=- ")
	if rest == "" {
		return "", false
	}
	return rest, true
}

// FlattenText splits text into blocks at heading and file seams.
//
// name is the source name: a file path or an http(s) URL. The kind,
// path and URL fields on every block are derived from it, except that
// a file seam inside the text overrides Path for the blocks it starts.
// maxBlockBytes is the size cap: when positive it replaces the
// default, and any input, or any single resulting block, larger than
// the cap is refused with an error wrapping ErrOversize. Empty text
// is refused rather than returned as a silent empty result.
func FlattenText(name, text string, maxBlockBytes int) ([]Block, error) {
	return flattenTextAt(name, text, maxBlockBytes, time.Now().UTC())
}

// flattenTextAt is FlattenText with an injectable clock for tests.
func flattenTextAt(name, text string, maxBlockBytes int, pulledAt time.Time) ([]Block, error) {
	if maxBlockBytes <= 0 {
		maxBlockBytes = DefaultMaxBlockBytes
	}
	if len(text) > maxBlockBytes {
		return nil, fmt.Errorf("%w: input is %d bytes, cap is %d bytes", ErrOversize, len(text), maxBlockBytes)
	}
	if strings.TrimSpace(text) == "" {
		return nil, errors.New("flatten: empty text")
	}
	kind := KindForName(name)
	passport := Passport{Source: name, PulledAt: pulledAt}
	blockPath := ""
	blockURL := ""
	if kind == KindURL {
		blockURL = name
		passport.URL = name
	} else {
		blockPath = name
		passport.Path = name
	}

	var blocks []Block
	var cur strings.Builder
	curPath := blockPath
	flush := func() error {
		if cur.Len() == 0 {
			return nil
		}
		body := cur.String()
		if len(body) > maxBlockBytes {
			return fmt.Errorf("%w: block is %d bytes, cap is %d bytes", ErrOversize, len(body), maxBlockBytes)
		}
		p := passport
		p.Path = curPath
		b := Block{
			FormatVersion: FormatVersion,
			Source:        name,
			Path:          curPath,
			URL:           blockURL,
			Kind:          kind,
			Text:          body,
			Passport:      p,
		}
		if kind == KindURL {
			b.Passport.URL = blockURL
		}
		blocks = append(blocks, b)
		cur.Reset()
		return nil
	}

	lines := strings.SplitAfter(text, "\n")
	for _, line := range lines {
		trimmed := strings.TrimRight(line, "\r\n")
		if seamPath, ok := fileSeamPath(trimmed); ok {
			if err := flush(); err != nil {
				return nil, err
			}
			curPath = seamPath
		} else if isHeading(trimmed) && cur.Len() > 0 {
			if err := flush(); err != nil {
				return nil, err
			}
		}
		cur.WriteString(line)
	}
	if err := flush(); err != nil {
		return nil, err
	}
	if len(blocks) == 0 {
		return nil, errors.New("flatten: no blocks produced")
	}
	return blocks, nil
}
