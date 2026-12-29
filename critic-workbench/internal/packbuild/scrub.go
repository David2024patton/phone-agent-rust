package packbuild

// The mandatory pre-pack secret scrub (the skill, section
// 3): after the mode context is appended and before Repomix
// runs, the combined instructions are scanned for credential
// shapes and every match is replaced with [REDACTED]. The
// scrub is a bundle fact: the manifest records whether it
// fired, how many replacements it made, and the NAMES of the
// patterns that hit. Matched text is never recorded, logged,
// or stored anywhere.

import (
	"regexp"
	"strings"
)

// scrubPattern is one credential shape: a name for the
// record, the matcher, and the replacement (which may
// reference capture groups to keep a key name while removing
// its value).
type scrubPattern struct {
	name string
	re   *regexp.Regexp
	repl string
}

// scrubPatterns are the skill's named shapes, ordered so
// whole blocks are consumed before their markers.
var scrubPatterns = []scrubPattern{
	{"private key block", regexp.MustCompile(`(?s)-----BEGIN [A-Z ]*PRIVATE KEY-----.*?-----END [A-Z ]*PRIVATE KEY-----`), "[REDACTED]"},
	{"private key marker", regexp.MustCompile(`-----BEGIN [A-Z ]*PRIVATE KEY-----`), "[REDACTED]"},
	{"github token (ghp_)", regexp.MustCompile(`ghp_[A-Za-z0-9]{10,}`), "[REDACTED]"},
	{"aws access key (AKIA)", regexp.MustCompile(`AKIA[0-9A-Z]{16}`), "[REDACTED]"},
	{"api key (sk-)", regexp.MustCompile(`sk-[A-Za-z0-9_-]{8,}`), "[REDACTED]"},
	{"bearer token", regexp.MustCompile(`(?i)Bearer\s+[A-Za-z0-9._~+/=-]{8,}`), "Bearer [REDACTED]"},
	{"credential assignment", regexp.MustCompile(`(?i)\b(PASSWORD|SECRET|TOKEN)\s*=\s*[^\s\[]\S*`), "${1}=[REDACTED]"},
}

// scrubText applies every pattern and returns the cleaned
// text with the scrub record. The record's pattern names are
// in pattern order, and a value that is already [REDACTED]
// never counts as a hit (the assignment matcher refuses a
// value starting with a bracket).
func scrubText(text string) (string, ScrubRecord) {
	rec := ScrubRecord{}
	out := text
	for _, p := range scrubPatterns {
		hits := len(p.re.FindAllStringIndex(out, -1))
		if hits == 0 {
			continue
		}
		rec.Fired = true
		rec.Replacements += hits
		rec.Patterns = append(rec.Patterns, p.name)
		out = p.re.ReplaceAllString(out, p.repl)
	}
	if !strings.HasSuffix(out, "\n") {
		out += "\n"
	}
	return out, rec
}

// detectSecrets counts credential-shaped matches in a text
// without changing it: the post-pack scan over finished pack
// outputs. The instructions embedded in a pack are already
// scrubbed, so any hit here rode in inside a packed source
// file, and the build refuses to store the bundle (the
// skill's post-pack integrity rule: zero leaked credentials).
func detectSecrets(text string) ScrubRecord {
	rec := ScrubRecord{}
	for _, p := range scrubPatterns {
		hits := len(p.re.FindAllStringIndex(text, -1))
		if hits == 0 {
			continue
		}
		rec.Fired = true
		rec.Replacements += hits
		rec.Patterns = append(rec.Patterns, p.name)
	}
	return rec
}
