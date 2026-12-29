package runner

// CISA KEV escalation (TODO T-I.18): the nightly threat
// database cache (deploy/tools/sync-vuln-db.sh) carries
// CISA's Known Exploited Vulnerabilities catalog as
// plain JSON. A scanner finding whose rule is a CVE in
// that catalog is not a theoretical vulnerability: it is
// one being exploited in the wild today. Such a finding
// is escalated to critical and its message gains the
// badge "[CISA KEV: Actively Exploited]", so the panel
// and every export built on the pack carry the fact
// without any LLM having to know the catalog.
//
// Honesty rules:
//
//   - Escalation reads the cache only. A missing or
//     unreadable cache is not an error and not a finding:
//     the findings pass through unchanged, exactly as a
//     run on a machine with no cache synced yet should
//     behave.
//   - Matching is by the finding's Rule, which is where
//     the vulnerability parsers (trivy, osv-scanner) put
//     the CVE or advisory ID. A GHSA-only ID does not
//     match a CVE entry; no alias guessing.
//   - The severity written is "critical", the normalized
//     lowercase form every severity in ToolFinding uses
//     (normalizeSeverity); it is the CRITICAL of that
//     vocabulary.

import (
	"encoding/json"
	"os"
	"path/filepath"
	"strings"
)

// DefaultVulnDBDir is the threat database cache root:
// the compose stack mounts the critic-vuln-db volume
// there, read-only, and sync-vuln-db.sh fills it.
const DefaultVulnDBDir = "/var/cache/critic-vuln-db"

// KEVBadge is the exact badge text an escalated
// finding's message gains.
const KEVBadge = "[CISA KEV: Actively Exploited]"

// kevFileName is the CISA feed's own file name inside
// the cache.
const kevFileName = "known_exploited_vulnerabilities.json"

// vulnDBDir resolves the cache root for a run: the
// Options override wins, empty takes the default.
func vulnDBDir(opts Options) string {
	if opts.VulnDBDir != "" {
		return opts.VulnDBDir
	}
	return DefaultVulnDBDir
}

// kevCatalog is the slice of the CISA feed this package
// reads: the CVE IDs, nothing else.
type kevCatalog struct {
	Vulnerabilities []struct {
		CVEID string `json:"cveID"`
	} `json:"vulnerabilities"`
}

// loadKEVSet reads the cached KEV catalog under dir and
// returns its CVE IDs as a set. Any failure (no cache,
// unreadable file, malformed JSON) returns nil, which
// escalateKEVFindings treats as "escalate nothing".
func loadKEVSet(dir string) map[string]bool {
	data, err := os.ReadFile(filepath.Join(dir, kevFileName))
	if err != nil {
		return nil
	}
	var doc kevCatalog
	if err := json.Unmarshal(data, &doc); err != nil {
		return nil
	}
	set := make(map[string]bool, len(doc.Vulnerabilities))
	for _, v := range doc.Vulnerabilities {
		if v.CVEID != "" {
			set[v.CVEID] = true
		}
	}
	return set
}

// escalateKEVFindings applies the escalation in place:
// every finding whose Rule is in the KEV set becomes
// critical and gains the badge (once). Findings outside
// the set pass through untouched.
func escalateKEVFindings(findings []ToolFinding, kev map[string]bool) []ToolFinding {
	if len(kev) == 0 {
		return findings
	}
	for i := range findings {
		if !kev[findings[i].Rule] {
			continue
		}
		findings[i].Severity = "critical"
		if !strings.Contains(findings[i].Message, KEVBadge) {
			if findings[i].Message != "" {
				findings[i].Message += " "
			}
			findings[i].Message += KEVBadge
		}
	}
	return findings
}
