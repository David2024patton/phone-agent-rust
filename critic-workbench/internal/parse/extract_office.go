package parse

// Office Open XML extractors for .docx, .xlsx and .pptx. All three
// formats are zip archives of XML parts, so they are read with the
// standard library only: archive/zip for the container and
// encoding/xml for the parts. Zip entry counts and uncompressed sizes
// are capped through Options so a hostile archive cannot expand
// without bound.

import (
	"archive/zip"
	"bytes"
	"encoding/xml"
	"errors"
	"fmt"
	"io"
	"sort"
	"strconv"
	"strings"
)

// openOffice unzips data under the configured archive caps and
// returns the entries by name plus the entry names in archive order.
func openOffice(filename string, data []byte, opts Options) (map[string][]byte, []string, error) {
	zr, err := zip.NewReader(bytes.NewReader(data), int64(len(data)))
	if err != nil {
		return nil, nil, fmt.Errorf("%w: %s is not a readable zip archive: %v", ErrCorrupt, filename, err)
	}
	if len(zr.File) > opts.maxArchiveFiles() {
		return nil, nil, fmt.Errorf("%w: %s has %d zip entries, cap is %d", ErrOversize, filename, len(zr.File), opts.maxArchiveFiles())
	}
	files := make(map[string][]byte, len(zr.File))
	order := make([]string, 0, len(zr.File))
	var total int64
	for _, f := range zr.File {
		if f.FileInfo().IsDir() {
			continue
		}
		rc, err := f.Open()
		if err != nil {
			return nil, nil, fmt.Errorf("%w: %s entry %s cannot be opened: %v", ErrCorrupt, filename, f.Name, err)
		}
		raw, err := io.ReadAll(io.LimitReader(rc, opts.maxArchiveFileBytes()+1))
		rc.Close()
		if err != nil {
			return nil, nil, fmt.Errorf("%w: %s entry %s cannot be read: %v", ErrCorrupt, filename, f.Name, err)
		}
		if int64(len(raw)) > opts.maxArchiveFileBytes() {
			return nil, nil, fmt.Errorf("%w: %s entry %s is %d bytes uncompressed, cap is %d", ErrOversize, filename, f.Name, len(raw), opts.maxArchiveFileBytes())
		}
		total += int64(len(raw))
		if total > opts.maxArchiveTotalBytes() {
			return nil, nil, fmt.Errorf("%w: %s uncompressed total passes %d bytes, cap is %d", ErrOversize, filename, total, opts.maxArchiveTotalBytes())
		}
		files[f.Name] = raw
		order = append(order, f.Name)
	}
	return files, order, nil
}

// xmlTextEvents walks one XML part and calls fn for every start
// element (with its attributes), end element, and run of character
// data. Namespace prefixes are already resolved by the decoder into
// local names, so fn switches on local names alone.
type xmlEventFunc func(kind string, name string, attrs []xml.Attr, text string)

func walkXML(data []byte, fn xmlEventFunc) error {
	dec := xml.NewDecoder(bytes.NewReader(data))
	for {
		tok, err := dec.Token()
		if errors.Is(err, io.EOF) {
			return nil
		}
		if err != nil {
			return err
		}
		switch t := tok.(type) {
		case xml.StartElement:
			fn("start", t.Name.Local, t.Attr, "")
		case xml.EndElement:
			fn("end", t.Name.Local, nil, "")
		case xml.CharData:
			fn("text", "", nil, string(t))
		}
	}
}

func attrValue(attrs []xml.Attr, local string) string {
	for _, a := range attrs {
		if a.Name.Local == local {
			return a.Value
		}
	}
	return ""
}

// coreProps reads docProps/core.xml when present and folds its title
// and creator into the result metadata and properties.
func applyCoreProps(files map[string][]byte, meta *Metadata) {
	raw, ok := files["docProps/core.xml"]
	if !ok {
		return
	}
	props := map[string]string{}
	var current string
	_ = walkXML(raw, func(kind, name string, attrs []xml.Attr, text string) {
		switch kind {
		case "start":
			current = name
		case "text":
			if current != "" {
				props[current] += text
			}
		case "end":
			if name == current {
				current = ""
			}
		}
	})
	if meta.Properties == nil && len(props) > 0 {
		meta.Properties = map[string]string{}
	}
	for k, v := range props {
		if v = strings.TrimSpace(v); v != "" {
			meta.Properties["core."+k] = v
		}
	}
	if t := props["title"]; strings.TrimSpace(t) != "" {
		meta.Title = strings.TrimSpace(t)
	}
	if a := props["creator"]; strings.TrimSpace(a) != "" {
		meta.Author = strings.TrimSpace(a)
	}
}

// --- DOCX ---

// docxText extracts text from word/document.xml: character data
// inside w:t runs, one line per w:p paragraph, tabs and breaks kept.
// Header and footer parts are appended under their own headings.
func extractDOCX(filename string, data []byte, opts Options) (Result, error) {
	files, _, err := openOffice(filename, data, opts)
	if err != nil {
		return Result{}, err
	}
	doc, ok := files["word/document.xml"]
	if !ok {
		return Result{}, fmt.Errorf("%w: %s has no word/document.xml part", ErrCorrupt, filename)
	}
	var b strings.Builder
	if err := docxPartText(doc, &b); err != nil {
		return Result{}, fmt.Errorf("%w: %s word/document.xml is not readable XML: %v", ErrCorrupt, filename, err)
	}
	var aux []string
	for name := range files {
		if strings.HasPrefix(name, "word/header") || strings.HasPrefix(name, "word/footer") {
			if strings.HasSuffix(name, ".xml") {
				aux = append(aux, name)
			}
		}
	}
	sort.Strings(aux)
	for _, name := range aux {
		var part strings.Builder
		if err := docxPartText(files[name], &part); err != nil {
			continue
		}
		if strings.TrimSpace(part.String()) == "" {
			continue
		}
		fmt.Fprintf(&b, "\n## %s\n%s", name, part.String())
	}
	text := strings.TrimSpace(b.String())
	if text == "" {
		return Result{}, fmt.Errorf("%w: %s document carries no text", ErrCorrupt, filename)
	}
	text += "\n"
	if err := opts.checkExtracted(text); err != nil {
		return Result{}, err
	}
	meta := Metadata{FormatVersion: FormatVersion, Format: ".docx"}
	applyCoreProps(files, &meta)
	return Result{Text: text, Metadata: meta}, nil
}

func docxPartText(data []byte, b *strings.Builder) error {
	inText := false
	inInstr := false
	return walkXML(data, func(kind, name string, attrs []xml.Attr, text string) {
		switch kind {
		case "start":
			switch name {
			case "t":
				inText = true
			case "instrText":
				inInstr = true
			case "tab":
				b.WriteString("\t")
			case "br", "cr":
				b.WriteString("\n")
			}
		case "text":
			if inText && !inInstr {
				b.WriteString(text)
			}
		case "end":
			switch name {
			case "t":
				inText = false
			case "instrText":
				inInstr = false
			case "p":
				b.WriteString("\n")
			}
		}
	})
}

// --- XLSX ---

// xlsxText extracts cell text sheet by sheet. Shared strings are
// resolved, inline strings are read in place, and each row becomes
// one line of pipe separated cell values under a sheet heading.
func extractXLSX(filename string, data []byte, opts Options) (Result, error) {
	files, _, err := openOffice(filename, data, opts)
	if err != nil {
		return Result{}, err
	}
	shared, err := xlsxSharedStrings(files)
	if err != nil {
		return Result{}, fmt.Errorf("%w: %s shared strings are not readable XML: %v", ErrCorrupt, filename, err)
	}
	sheets, err := xlsxSheetList(files)
	if err != nil {
		return Result{}, err
	}
	if len(sheets) == 0 {
		return Result{}, fmt.Errorf("%w: %s workbook names no worksheets", ErrCorrupt, filename)
	}
	var b strings.Builder
	names := make([]string, 0, len(sheets))
	for _, sh := range sheets {
		names = append(names, sh.name)
		fmt.Fprintf(&b, "## Sheet: %s\n", sh.name)
		raw, ok := files[sh.part]
		if !ok {
			continue
		}
		if err := xlsxSheetText(raw, shared, &b); err != nil {
			return Result{}, fmt.Errorf("%w: %s sheet %s is not readable XML: %v", ErrCorrupt, filename, sh.name, err)
		}
		b.WriteString("\n")
	}
	text := strings.TrimSpace(b.String())
	if text == "" {
		return Result{}, fmt.Errorf("%w: %s workbook carries no text", ErrCorrupt, filename)
	}
	text += "\n"
	if err := opts.checkExtracted(text); err != nil {
		return Result{}, err
	}
	meta := Metadata{FormatVersion: FormatVersion, Format: ".xlsx", SheetNames: names}
	applyCoreProps(files, &meta)
	return Result{Text: text, Metadata: meta}, nil
}

// xlsxSharedStrings returns the shared string table in index order.
// Each si entry is the concatenation of every t run inside it, which
// covers rich text runs as well as plain strings.
func xlsxSharedStrings(files map[string][]byte) ([]string, error) {
	raw, ok := files["xl/sharedStrings.xml"]
	if !ok {
		return nil, nil
	}
	var table []string
	var cur strings.Builder
	inSI := false
	inT := false
	err := walkXML(raw, func(kind, name string, attrs []xml.Attr, text string) {
		switch kind {
		case "start":
			switch name {
			case "si":
				inSI = true
				cur.Reset()
			case "t":
				if inSI {
					inT = true
				}
			}
		case "text":
			if inSI && inT {
				cur.WriteString(text)
			}
		case "end":
			switch name {
			case "si":
				inSI = false
				table = append(table, cur.String())
			case "t":
				inT = false
			}
		}
	})
	return table, err
}

type xlsxSheet struct {
	name string
	part string
}

// xlsxSheetList resolves workbook sheet names to their XML parts
// through the workbook relationships. When the workbook parts are
// missing it falls back to every worksheet part in name order.
func xlsxSheetList(files map[string][]byte) ([]xlsxSheet, error) {
	rels := map[string]string{}
	if raw, ok := files["xl/_rels/workbook.xml.rels"]; ok {
		err := walkXML(raw, func(kind, name string, attrs []xml.Attr, text string) {
			if kind == "start" && name == "Relationship" {
				id := attrValue(attrs, "Id")
				target := attrValue(attrs, "Target")
				if id != "" && target != "" {
					rels[id] = target
				}
			}
		})
		if err != nil {
			return nil, fmt.Errorf("%w: workbook rels are not readable XML: %v", ErrCorrupt, err)
		}
	}
	if raw, ok := files["xl/workbook.xml"]; ok {
		var sheets []xlsxSheet
		err := walkXML(raw, func(kind, name string, attrs []xml.Attr, text string) {
			if kind == "start" && name == "sheet" {
				sheetName := attrValue(attrs, "name")
				rid := attrValue(attrs, "id")
				part := ""
				if target, ok := rels[rid]; ok {
					part = xlsxPartPath(target)
				}
				if part == "" {
					part = "xl/worksheets/sheet" + attrValue(attrs, "sheetId") + ".xml"
				}
				sheets = append(sheets, xlsxSheet{name: sheetName, part: part})
			}
		})
		if err != nil {
			return nil, fmt.Errorf("%w: workbook is not readable XML: %v", ErrCorrupt, err)
		}
		if len(sheets) > 0 {
			return sheets, nil
		}
	}
	var parts []string
	for name := range files {
		if strings.HasPrefix(name, "xl/worksheets/") && strings.HasSuffix(name, ".xml") {
			parts = append(parts, name)
		}
	}
	sort.Strings(parts)
	sheets := make([]xlsxSheet, 0, len(parts))
	for _, p := range parts {
		sheets = append(sheets, xlsxSheet{name: p, part: p})
	}
	return sheets, nil
}

func xlsxPartPath(target string) string {
	t := strings.TrimPrefix(target, "/")
	if strings.HasPrefix(t, "xl/") {
		return t
	}
	return "xl/" + t
}

func xlsxSheetText(data []byte, shared []string, b *strings.Builder) error {
	var cells []string
	var cell strings.Builder
	cellType := ""
	inCell := false
	inValue := false
	inInline := false
	inFormula := false
	flushRow := func() {
		for len(cells) > 0 && cells[len(cells)-1] == "" {
			cells = cells[:len(cells)-1]
		}
		if len(cells) > 0 {
			b.WriteString(strings.Join(cells, " | "))
			b.WriteString("\n")
		}
		cells = cells[:0]
	}
	err := walkXML(data, func(kind, name string, attrs []xml.Attr, text string) {
		switch kind {
		case "start":
			switch name {
			case "c":
				inCell = true
				cellType = attrValue(attrs, "t")
				cell.Reset()
			case "v":
				if inCell {
					inValue = true
				}
			case "is":
				if inCell {
					inInline = true
				}
			case "f":
				inFormula = true
			}
		case "text":
			if inCell && !inFormula && (inValue || inInline) {
				cell.WriteString(text)
			}
		case "end":
			switch name {
			case "v":
				inValue = false
			case "is":
				inInline = false
			case "f":
				inFormula = false
			case "c":
				v := cell.String()
				if cellType == "s" {
					if idx, err := strconv.Atoi(strings.TrimSpace(v)); err == nil && idx >= 0 && idx < len(shared) {
						v = shared[idx]
					}
				}
				cells = append(cells, v)
				inCell = false
			case "row":
				flushRow()
			}
		}
	})
	if err != nil {
		return err
	}
	flushRow()
	return nil
}

// --- PPTX ---

// pptxText extracts slide text in slide order: one heading per slide,
// one line per paragraph, text taken from a:t runs. Speaker notes are
// appended under their own headings when present.
func extractPPTX(filename string, data []byte, opts Options) (Result, error) {
	files, _, err := openOffice(filename, data, opts)
	if err != nil {
		return Result{}, err
	}
	slides := numberedParts(files, "ppt/slides/slide", ".xml")
	if len(slides) == 0 {
		return Result{}, fmt.Errorf("%w: %s has no slide parts", ErrCorrupt, filename)
	}
	var b strings.Builder
	for i, part := range slides {
		fmt.Fprintf(&b, "## Slide %d\n", i+1)
		if err := pptxPartText(files[part], &b); err != nil {
			return Result{}, fmt.Errorf("%w: %s slide %d is not readable XML: %v", ErrCorrupt, filename, i+1, err)
		}
		b.WriteString("\n")
	}
	notes := numberedParts(files, "ppt/notesSlides/notesSlide", ".xml")
	for i, part := range notes {
		var partBuf strings.Builder
		if err := pptxPartText(files[part], &partBuf); err != nil {
			continue
		}
		if strings.TrimSpace(partBuf.String()) == "" {
			continue
		}
		fmt.Fprintf(&b, "## Notes %d\n%s\n", i+1, partBuf.String())
	}
	text := strings.TrimSpace(b.String())
	if text == "" {
		return Result{}, fmt.Errorf("%w: %s presentation carries no text", ErrCorrupt, filename)
	}
	text += "\n"
	if err := opts.checkExtracted(text); err != nil {
		return Result{}, err
	}
	meta := Metadata{FormatVersion: FormatVersion, Format: ".pptx", SlideCount: len(slides)}
	applyCoreProps(files, &meta)
	return Result{Text: text, Metadata: meta}, nil
}

// numberedParts returns the part names matching prefix plus a number
// plus suffix, sorted by that number, so slide10 follows slide2.
func numberedParts(files map[string][]byte, prefix, suffix string) []string {
	type part struct {
		name string
		num  int
	}
	var parts []part
	for name := range files {
		if !strings.HasPrefix(name, prefix) || !strings.HasSuffix(name, suffix) {
			continue
		}
		mid := strings.TrimSuffix(strings.TrimPrefix(name, prefix), suffix)
		n, err := strconv.Atoi(mid)
		if err != nil {
			continue
		}
		parts = append(parts, part{name, n})
	}
	sort.Slice(parts, func(i, j int) bool { return parts[i].num < parts[j].num })
	out := make([]string, 0, len(parts))
	for _, p := range parts {
		out = append(out, p.name)
	}
	return out
}

func pptxPartText(data []byte, b *strings.Builder) error {
	inText := false
	var para strings.Builder
	flush := func() {
		if para.Len() > 0 {
			b.WriteString(para.String())
			b.WriteString("\n")
			para.Reset()
		}
	}
	err := walkXML(data, func(kind, name string, attrs []xml.Attr, text string) {
		switch kind {
		case "start":
			switch name {
			case "t":
				inText = true
			case "br":
				flush()
			}
		case "text":
			if inText {
				para.WriteString(text)
			}
		case "end":
			switch name {
			case "t":
				inText = false
			case "p":
				flush()
			}
		}
	})
	if err != nil {
		return err
	}
	flush()
	return nil
}
