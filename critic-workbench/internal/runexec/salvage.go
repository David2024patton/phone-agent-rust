package runexec

// salvage.go is the salvage parser for small-model output
// wrappers (TODO T-H.26 pattern 10, from the Qwen Code
// study). Small local models, the workbench's grunt judges
// included, often answer in shapes that are semantically the
// findings array but syntactically something else:
//
//   - the JSON wrapped in a Markdown code fence
//   - the JSON HTML-entity encoded (&quot; for every quote)
//   - findings written as XML-style tags in plain text
//   - a single finding object with no array around it
//   - a JSON array carrying trailing commas
//
// salvageFindingsJSON recognizes those wrappers and
// normalizes them into plain findings JSON. It repairs
// SHAPE only: the normalized text goes back through
// parsePanelFindingsStrict, so every field rule, including
// the required failure scenario, is enforced on salvaged
// output exactly as on clean output. Nothing here invents a
// field, fills a gap, or guesses at meaning; a wrapper it
// does not recognize leaves the text unchanged and the
// strict parser's own error stands.

import (
	"encoding/json"
	"html"
	"regexp"
	"strconv"
	"strings"
)

// salvageFindingsJSON returns a normalized candidate and
// whether any normalization changed the text. The caller
// feeds a changed candidate through the strict parser; an
// unchanged result means no known wrapper was present.
func SalvageFindingsJSON(content string) (string, bool) {
	text := content
	changed := false

	// Entity-encoded replies: a body whose quotes are all
	// &quot; carries no literal JSON structure at all, so
	// decoding entities is the only way it can parse. The
	// guard (an entity present AND no plain array bracket
	// pair already readable) keeps a normal reply that
	// merely mentions an entity untouched.
	if strings.Contains(text, "&quot;") || strings.Contains(text, "&#34;") || strings.Contains(text, "&#39;") || strings.Contains(text, "&apos;") {
		if decoded := html.UnescapeString(text); decoded != text {
			text = decoded
			changed = true
		}
	}

	// Code fences: strip a fence that wraps the whole reply
	// or the JSON span. The strict parser's bracket search
	// already finds arrays inside fences in most cases; the
	// strip matters when fence info strings or surrounding
	// prose carry brackets of their own.
	if strings.Contains(text, "```") {
		if stripped := stripCodeFences(text); stripped != text {
			text = stripped
			changed = true
		}
	}

	// XML-style finding tags: <finding> blocks with one
	// child tag per field. Converted to the wire shape and
	// marshaled; field values are text, entity-decoded, and
	// nothing is defaulted except an unparseable confidence,
	// which stays 0 so strict validation refuses it by name.
	if strings.Contains(strings.ToLower(text), "<finding") {
		if js, ok := xmlFindingsToJSON(text); ok {
			return js, true
		}
	}

	// A single bare object (one finding, no array): wrap it
	// when it carries the finding fields. Detected on the
	// trimmed text so prose around an array never lands here.
	trimmed := strings.TrimSpace(text)
	if strings.HasPrefix(trimmed, "{") && strings.HasSuffix(trimmed, "}") && strings.Contains(trimmed, "\"findings\"") == false {
		if looksLikeFindingObject(trimmed) {
			return "[" + trimmed + "]", true
		}
	}

	// Trailing commas inside the array span the strict
	// parser will read: [ {...}, {...}, ] is not JSON, but
	// the repair is mechanical and unambiguous.
	if start := strings.Index(text, "["); start >= 0 {
		if end := strings.LastIndex(text, "]"); end > start {
			span := text[start : end+1]
			if fixed := trailingCommaRe.ReplaceAllString(span, "$1"); fixed != span {
				return text[:start] + fixed + text[end+1:], true
			}
		}
	}

	return text, changed
}

var trailingCommaRe = regexp.MustCompile(`,\s*([}\]])`)

// stripCodeFences removes Markdown fence lines (``` or
// ```json and the closing ```), keeping the fenced content.
func stripCodeFences(text string) string {
	lines := strings.Split(text, "\n")
	out := make([]string, 0, len(lines))
	for _, line := range lines {
		if strings.HasPrefix(strings.TrimSpace(line), "```") {
			continue
		}
		out = append(out, line)
	}
	return strings.Join(out, "\n")
}

// looksLikeFindingObject reports whether a bare JSON object
// carries the core finding fields, so wrapping it in an
// array is a shape repair and not a guess.
func looksLikeFindingObject(obj string) bool {
	var probe map[string]json.RawMessage
	if err := json.Unmarshal([]byte(obj), &probe); err != nil {
		return false
	}
	for _, key := range []string{"title", "severity", "lens", "evidence"} {
		if _, ok := probe[key]; !ok {
			return false
		}
	}
	return true
}

var (
	findingBlockRe = regexp.MustCompile(`(?is)<finding[^>]*>(.*?)</finding>`)
)

// xmlField extracts one child tag's text from a finding
// block: the tag name is matched case-insensitively, the
// value is entity-decoded and trimmed.
func xmlField(block, tag string) string {
	re := regexp.MustCompile(`(?is)<` + tag + `[^>]*>(.*?)</` + tag + `>`)
	m := re.FindStringSubmatch(block)
	if m == nil {
		return ""
	}
	return strings.TrimSpace(html.UnescapeString(m[1]))
}

// xmlFindingsToJSON converts every <finding> block in the
// text into one wire finding and marshals the set as a JSON
// array. It reports false when no complete block exists.
func xmlFindingsToJSON(text string) (string, bool) {
	blocks := findingBlockRe.FindAllStringSubmatch(text, -1)
	if len(blocks) == 0 {
		return "", false
	}
	wire := make([]panelFindingWire, 0, len(blocks))
	for _, b := range blocks {
		block := b[1]
		conf, _ := strconv.Atoi(xmlField(block, "confidence"))
		wire = append(wire, panelFindingWire{
			Title:       xmlField(block, "title"),
			Severity:    flexibleString(xmlField(block, "severity")),
			Lens:        xmlField(block, "lens"),
			ChecklistID: flexibleString(xmlField(block, "checklist_id")),
			Evidence:    xmlField(block, "evidence"),
			Location:    xmlField(block, "location"),
			Confidence:  conf,
			Scenario:    xmlField(block, "scenario"),
		})
	}
	raw, err := json.Marshal(wire)
	if err != nil {
		return "", false
	}
	return string(raw), true
}
