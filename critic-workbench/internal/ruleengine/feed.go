package ruleengine

import (
	"encoding/json"
	"fmt"
	"os"
	"path/filepath"
	"sort"
	"strings"
	"time"

	"criticworkbench/internal/diag"
)

// Threat-feed rule sync (TODO T-I.16, spec sections 5.3
// and 6.1): the workbench-side half of the threat database
// cache. The nightly job (deploy/tools/sync-vuln-db.sh)
// fills /var/cache/critic-vuln-db; this sync reads that
// cache and turns its malicious-package entries into
// engine rules in the rule store, as pure JSON data. No
// feed content is ever executed, and feed rules never
// overwrite seed or learned rules (see store_feed.go).
//
// What converts, and what honestly does not:
//
//   - OSV and GHSA malicious-package entries convert to
//     supply_chain rules, one per (ecosystem, package).
//     An entry counts as malicious when its id or one of
//     its aliases starts with "MAL-", or its summary
//     starts with "Malicious code in ": the OpenSSF
//     malicious-packages set and GitHub's malware
//     advisories, dual-published under MAL- and GHSA ids.
//   - CISA KEV entries never become rules. The catalog
//     carries vendor, product, and CVE, but no package
//     name or version coordinates, so no honest blocklist
//     or version_range encoding exists for it. KEV's
//     actionable path is the runner's escalation off this
//     same cache file (T-I.18). The sync still reads and
//     validates the file on every pass and reports its
//     entry count, so a missing or torn KEV cache is
//     visible here too.
//
// Encoding: the engine's blocklist check matches exact
// name+version pairs across npm, Cargo, Go, and Python
// manifests and Docker images; its version_range check
// matches the npm, Cargo, and Go manifests only. So a
// package whose bad versions the feed enumerates becomes
// a blocklist rule; a package with range data (including
// the common all-versions case, a range introduced at
// "0" with no fix) becomes a version_range rule, with any
// enumerated versions folded in as exact entries. A PyPI
// package with range data but no enumerated versions
// cannot be encoded honestly (version_range reads no
// Python manifests, blocklist needs exact versions): it
// is skipped and counted, never approximated.

// FeedOrigin is the origin value every feed-synced record
// carries, in the record and inside the rule JSON.
const FeedOrigin = "feed"

// FeedSyncReport is one sync pass's honest account: what
// each feed contributed, what the store did with it, and
// why anything was skipped. The admin doors serve the
// last report verbatim.
type FeedSyncReport struct {
	StartedAt  time.Time      `json:"started_at"`
	FinishedAt time.Time      `json:"finished_at"`
	CacheDir   string         `json:"cache_dir"`
	KEV        FeedKEVReport  `json:"kev"`
	OSV        FeedTreeReport `json:"osv"`
	GHSA       FeedTreeReport `json:"ghsa"`

	Inserted     int `json:"inserted"`
	Updated      int `json:"updated"`
	Unchanged    int `json:"unchanged"`
	Reactivated  int `json:"reactivated"`
	KeptDisabled int `json:"kept_disabled"`
	Retired      int `json:"retired"`
	Collisions   int `json:"collisions"`

	PackagesEncoded            int `json:"packages_encoded"`
	PackagesSkippedUnencodable int `json:"packages_skipped_unencodable"`
	PackagesPartiallyEncoded   int `json:"packages_partially_encoded"`
	RulesFromFeeds             int `json:"rules_from_feeds"`
}

// FeedKEVReport is the KEV half of a sync report. KEV
// never produces rules (see the file comment); the report
// carries the entry count, or the reason the file could
// not be read.
type FeedKEVReport struct {
	Present bool   `json:"present"`
	Entries int    `json:"entries"`
	Error   string `json:"error,omitempty"`
	Note    string `json:"note"`
}

// FeedTreeReport is one OSV-format tree's half of a sync
// report (the osv/ archive or the ghsa/ archive).
type FeedTreeReport struct {
	Present          bool   `json:"present"`
	FilesRead        int    `json:"files_read"`
	MalformedFiles   int    `json:"malformed_files"`
	MaliciousEntries int    `json:"malicious_entries"`
	WithdrawnSkipped int    `json:"withdrawn_skipped"`
	EcosystemSkipped int    `json:"ecosystem_skipped"`
	Error            string `json:"error,omitempty"`
}

// kevFeedFile is the KEV catalog's file name inside the
// cache, the same file the runner's escalation reads.
const kevFeedFile = "known_exploited_vulnerabilities.json"

// feedEcosystems is the sync's scope, from the TODO's own
// wording (malicious npm/PyPI/crates), mapped to the id
// slug each ecosystem carries in a feed rule id.
var feedEcosystems = map[string]string{
	"npm":       "NPM",
	"PyPI":      "PYPI",
	"crates.io": "CRATES",
}

// osvEntry is the slice of an OSV record the sync reads.
type osvEntry struct {
	ID        string   `json:"id"`
	Summary   string   `json:"summary"`
	Aliases   []string `json:"aliases"`
	Published string   `json:"published"`
	Withdrawn string   `json:"withdrawn"`
	Affected  []struct {
		Package struct {
			Ecosystem string `json:"ecosystem"`
			Name      string `json:"name"`
		} `json:"package"`
		Versions []string `json:"versions"`
		Ranges   []struct {
			Type   string `json:"type"`
			Events []struct {
				Introduced   string `json:"introduced"`
				Fixed        string `json:"fixed"`
				LastAffected string `json:"last_affected"`
			} `json:"events"`
		} `json:"ranges"`
	} `json:"affected"`
}

// isMaliciousOSV applies the sync's explicit selection:
// a MAL- id on the entry or any alias, or GitHub's
// "Malicious code in ..." summary convention.
func isMaliciousOSV(e osvEntry) bool {
	if strings.HasPrefix(e.ID, "MAL-") {
		return true
	}
	for _, alias := range e.Aliases {
		if strings.HasPrefix(alias, "MAL-") {
			return true
		}
	}
	return strings.HasPrefix(e.Summary, "Malicious code in ")
}

// feedRange is one affected range from a feed entry,
// normalized to the bounds the engine's version_range
// check understands. AllVersions is the introduced-at-0,
// never-fixed case.
type feedRange struct {
	Above      string
	Below      string
	BelowIncl  string
	AllVersion bool
}

// feedPackage aggregates every malicious entry naming one
// (ecosystem, package) pair across both trees.
type feedPackage struct {
	Ecosystem string
	Name      string
	Versions  map[string]bool
	Ranges    []feedRange
	EntryIDs  map[string]string // entry id -> published
	Aliases   map[string]bool
	Feeds     map[string]bool
}

// feedSlug turns a package name into the id-safe slug a
// feed rule id carries: uppercase, runs of anything that
// is not a letter or digit collapsed to one dash.
func feedSlug(name string) string {
	var b strings.Builder
	lastDash := true // trims a leading dash too
	for _, r := range strings.ToUpper(name) {
		if (r >= 'A' && r <= 'Z') || (r >= '0' && r <= '9') {
			b.WriteRune(r)
			lastDash = false
		} else if !lastDash {
			b.WriteByte('-')
			lastDash = true
		}
	}
	return strings.TrimSuffix(b.String(), "-")
}

// ruleID is the package's feed rule id, or "" when the
// name slugs to nothing.
func (p *feedPackage) ruleID() string {
	slug := feedSlug(p.Name)
	if slug == "" {
		return ""
	}
	return "FEED-" + feedEcosystems[p.Ecosystem] + "-" + slug
}

// absorb folds one malicious entry's affected block for
// this package into the aggregate.
func (p *feedPackage) absorb(feed string, e osvEntry) {
	p.Feeds[feed] = true
	p.EntryIDs[e.ID] = e.Published
	for _, alias := range e.Aliases {
		p.Aliases[alias] = true
	}
	for _, aff := range e.Affected {
		if aff.Package.Ecosystem != p.Ecosystem || aff.Package.Name != p.Name {
			continue
		}
		for _, v := range aff.Versions {
			if v != "" {
				p.Versions[v] = true
			}
		}
		for _, r := range aff.Ranges {
			fr := feedRange{}
			for _, ev := range r.Events {
				switch {
				case ev.Introduced == "0":
					fr.AllVersion = true
				case ev.Introduced != "":
					fr.Above = ev.Introduced
				case ev.Fixed != "":
					fr.Below = ev.Fixed
				case ev.LastAffected != "":
					fr.BelowIncl = ev.LastAffected
				}
			}
			// A range whose only event is the fix bound
			// still bounds from the beginning; a range
			// with no events at all says nothing.
			if fr.AllVersion && (fr.Below != "" || fr.BelowIncl != "") {
				fr.AllVersion = false
				fr.Above = ""
			}
			if fr.AllVersion || fr.Above != "" || fr.Below != "" || fr.BelowIncl != "" {
				p.Ranges = append(p.Ranges, fr)
			}
		}
	}
}

// specRange is one entry of a version_range spec.
type specRange struct {
	Name      string `json:"name"`
	Below     string `json:"below,omitempty"`
	AtOrBelow string `json:"at_or_below,omitempty"`
	AtOrAbove string `json:"at_or_above,omitempty"`
	Exact     string `json:"exact,omitempty"`
}

// blockedPkg is one entry of a blocklist spec.
type blockedPkg struct {
	Name    string `json:"name"`
	Version string `json:"version"`
}

// feedEntryRef is one provenance line in a feed rule's
// verification block: the feed entry and its published
// date, both from the feed itself.
type feedEntryRef struct {
	ID        string `json:"id"`
	Published string `json:"published,omitempty"`
}

// feedVerification is the provenance block a feed rule
// carries inside its own JSON. It holds only feed data,
// never sync-clock timestamps, so an unchanged feed
// rebuilds the identical rule JSON and the sync is a
// true no-op.
type feedVerification struct {
	Feed    string         `json:"feed"`
	Entries []feedEntryRef `json:"entries"`
	Aliases []string       `json:"aliases,omitempty"`
	Basis   string         `json:"basis"`
}

// feedRuleDoc is a feed rule's full JSON document, in the
// seed pack's field order.
type feedRuleDoc struct {
	SchemaVersion string           `json:"schema_version"`
	ID            string           `json:"id"`
	Title         string           `json:"title"`
	Lens          string           `json:"lens"`
	Severity      string           `json:"severity"`
	ChecklistID   string           `json:"checklist_id"`
	Primitive     string           `json:"primitive"`
	Origin        string           `json:"origin"`
	Status        string           `json:"status"`
	Limits        RuleLimits       `json:"limits"`
	Spec          json.RawMessage  `json:"spec"`
	Verification  feedVerification `json:"verification"`
}

const feedRuleBasis = "Synced from the threat-feed cache by the T-I.16 feed sync. Selection: an OSV or GHSA entry whose id or alias starts with MAL-, or whose summary starts with 'Malicious code in '. Encoding: enumerated versions as a blocklist; range data as version_range bounds."

// buildRecord converts one aggregated package into the
// store record the sync applies. It reports whether the
// encoding is partial (PyPI range data dropped) and
// whether the package is encodable at all.
func (p *feedPackage) buildRecord() (rec Record, partial bool, ok bool) {
	id := p.ruleID()
	if id == "" {
		return Record{}, false, false
	}
	versions := make([]string, 0, len(p.Versions))
	for v := range p.Versions {
		versions = append(versions, v)
	}
	sort.Strings(versions)

	hasRanges := len(p.Ranges) > 0
	var spec json.RawMessage
	var err error
	switch {
	case !hasRanges && len(versions) > 0:
		blocked := make([]blockedPkg, 0, len(versions))
		for _, v := range versions {
			blocked = append(blocked, blockedPkg{Name: p.Name, Version: v})
		}
		spec, err = json.Marshal(map[string]any{
			"check":   "blocklist",
			"blocked": blocked,
			"message": p.message("A dependency resolves to a version the open-source threat feeds flag as malicious code. Remove the pin and rotate any credential the install could have touched."),
		})
	case hasRanges && p.Ecosystem == "PyPI":
		// version_range reads no Python manifests, so
		// range data cannot be encoded for PyPI; the
		// enumerated versions still can.
		if len(versions) == 0 {
			return Record{}, false, false
		}
		blocked := make([]blockedPkg, 0, len(versions))
		for _, v := range versions {
			blocked = append(blocked, blockedPkg{Name: p.Name, Version: v})
		}
		spec, err = json.Marshal(map[string]any{
			"check":   "blocklist",
			"blocked": blocked,
			"message": p.message("A dependency resolves to a version the open-source threat feeds flag as malicious code. Remove the pin and rotate any credential the install could have touched."),
		})
		partial = true
	case hasRanges:
		ranges := p.specRanges(versions)
		spec, err = json.Marshal(map[string]any{
			"check":   "version_range",
			"ranges":  ranges,
			"message": p.message("A dependency resolves inside a version range the open-source threat feeds flag as malicious code. Remove the package and rotate any credential the install could have touched."),
		})
	default:
		return Record{}, false, false
	}
	if err != nil {
		return Record{}, false, false
	}

	feeds := make([]string, 0, len(p.Feeds))
	for f := range p.Feeds {
		feeds = append(feeds, f)
	}
	sort.Strings(feeds)
	entries := make([]feedEntryRef, 0, len(p.EntryIDs))
	for eid, published := range p.EntryIDs {
		entries = append(entries, feedEntryRef{ID: eid, Published: published})
	}
	sort.Slice(entries, func(i, j int) bool { return entries[i].ID < entries[j].ID })
	aliases := make([]string, 0, len(p.Aliases))
	for a := range p.Aliases {
		aliases = append(aliases, a)
	}
	sort.Strings(aliases)

	maxPerFile, maxTotal := 5, 20
	doc := feedRuleDoc{
		SchemaVersion: SchemaVersion,
		ID:            id,
		Title:         "Malicious package: " + p.Name + " (" + p.Ecosystem + ")",
		Lens:          "code",
		Severity:      "critical",
		Primitive:     "supply_chain",
		Origin:        FeedOrigin,
		Status:        "active",
		Limits:        RuleLimits{MaxMatchesPerFile: &maxPerFile, MaxTotalMatches: &maxTotal},
		Spec:          spec,
		Verification: feedVerification{
			Feed:    strings.Join(feeds, "+"),
			Entries: entries,
			Aliases: aliases,
			Basis:   feedRuleBasis,
		},
	}
	raw, err := json.Marshal(doc)
	if err != nil {
		return Record{}, false, false
	}
	return Record{
		ID:            id,
		OwnerID:       "global",
		SchemaVersion: SchemaVersion,
		RuleJSON:      raw,
		Origin:        FeedOrigin,
		Status:        "active",
		FormatVersion: 1,
	}, partial, true
}

// specRanges renders the package's range data as
// version_range entries, folding enumerated versions in
// as exact entries. An all-versions range subsumes every
// other bound and stands alone.
func (p *feedPackage) specRanges(versions []string) []specRange {
	for _, fr := range p.Ranges {
		if fr.AllVersion {
			return []specRange{{Name: p.Name, AtOrAbove: "0"}}
		}
	}
	seen := map[specRange]bool{}
	var out []specRange
	for _, fr := range p.Ranges {
		sr := specRange{Name: p.Name, Below: fr.Below, AtOrBelow: fr.BelowIncl, AtOrAbove: fr.Above}
		if !seen[sr] {
			seen[sr] = true
			out = append(out, sr)
		}
	}
	for _, v := range versions {
		out = append(out, specRange{Name: p.Name, Exact: v})
	}
	sort.Slice(out, func(i, j int) bool {
		a, b := out[i], out[j]
		if a.AtOrAbove != b.AtOrAbove {
			return a.AtOrAbove < b.AtOrAbove
		}
		if a.Below != b.Below {
			return a.Below < b.Below
		}
		if a.AtOrBelow != b.AtOrBelow {
			return a.AtOrBelow < b.AtOrBelow
		}
		return a.Exact < b.Exact
	})
	return out
}

// message builds the rule's finding text, naming the
// feed entries behind it (the first few, with a count,
// so the text stays bounded however many entries name
// one package).
func (p *feedPackage) message(base string) string {
	ids := make([]string, 0, len(p.EntryIDs))
	for id := range p.EntryIDs {
		ids = append(ids, id)
	}
	sort.Strings(ids)
	shown := ids
	suffix := ""
	if len(ids) > 5 {
		shown = ids[:5]
		suffix = fmt.Sprintf(" and %d more", len(ids)-5)
	}
	return base + " Flagged by: " + strings.Join(shown, ", ") + suffix + "."
}

// SyncFeeds runs one feed sync pass over the cache at
// cacheDir against the rule store and reports exactly
// what it did. A feed that is missing or malformed syncs
// nothing from itself and says why in the report and the
// diag log; the other feeds still sync.
func SyncFeeds(st *Store, cacheDir string, log *diag.Logger, now time.Time) FeedSyncReport {
	if log == nil {
		log = diag.Discard("ruleengine")
	}
	rep := FeedSyncReport{StartedAt: now, CacheDir: cacheDir}

	rep.KEV = syncKEVReport(cacheDir, log)

	packages := map[string]*feedPackage{}
	rep.OSV = syncFeedTree(cacheDir, "osv", true, packages, log)
	rep.GHSA = syncFeedTree(cacheDir, "ghsa", false, packages, log)

	built := map[string]bool{}
	ids := make([]string, 0, len(packages))
	for _, pkg := range packages {
		ids = append(ids, pkg.ruleID())
	}
	sort.Strings(ids)
	byID := make(map[string]*feedPackage, len(packages))
	for _, pkg := range packages {
		byID[pkg.ruleID()] = pkg
	}
	for _, id := range ids {
		pkg := byID[id]
		rec, partial, ok := pkg.buildRecord()
		if !ok {
			rep.PackagesSkippedUnencodable++
			log.Warn("ruleengine", "engine_feed_package_unencodable",
				"malicious package could not be encoded as an engine rule and was skipped",
				"package", pkg.Name, "ecosystem", pkg.Ecosystem)
			continue
		}
		if partial {
			rep.PackagesPartiallyEncoded++
		}
		rep.PackagesEncoded++
		built[id] = true
		switch st.ApplyFeedRule(rec, now) {
		case FeedInserted:
			rep.Inserted++
		case FeedUpdated:
			rep.Updated++
		case FeedUnchanged:
			rep.Unchanged++
		case FeedReactivated:
			rep.Reactivated++
		case FeedKeptDisabled:
			rep.KeptDisabled++
		case FeedCollision:
			rep.Collisions++
			delete(built, id)
			log.Refuse("ruleengine", "engine_feed_rule_collision",
				"feed rule id is already held by a seed or learned rule; the feed entry was skipped",
				"rule_id", id, "package", pkg.Name, "ecosystem", pkg.Ecosystem)
		}
	}

	// Retirement: every stored feed rule the current
	// feeds no longer build is retired, never deleted.
	for _, rec := range st.List() {
		if rec.Origin != FeedOrigin || built[rec.ID] {
			continue
		}
		if st.RetireFeedRule(rec.ID, now) {
			rep.Retired++
		}
	}
	rep.RulesFromFeeds = len(built)
	rep.FinishedAt = time.Now().UTC()
	log.Verdict("ruleengine", "engine_feed_sync_done",
		"threat-feed sync pass complete",
		"cache_dir", cacheDir,
		"inserted", rep.Inserted, "updated", rep.Updated, "unchanged", rep.Unchanged,
		"reactivated", rep.Reactivated, "retired", rep.Retired, "collisions", rep.Collisions,
		"kev_entries", rep.KEV.Entries, "packages_encoded", rep.PackagesEncoded)
	return rep
}

// syncKEVReport reads and validates the cached KEV
// catalog for the report. KEV never becomes rules (see
// the file comment); a missing or malformed file is a
// named gap, not a sync failure.
func syncKEVReport(cacheDir string, log *diag.Logger) FeedKEVReport {
	rep := FeedKEVReport{Note: "KEV entries carry no package coordinates and never become engine rules; they drive the runner's CVE escalation off this same file (T-I.18)."}
	data, err := os.ReadFile(filepath.Join(cacheDir, kevFeedFile))
	if err != nil {
		rep.Error = "reading the cached KEV catalog failed: " + err.Error()
		log.Warn("ruleengine", "engine_feed_kev_unavailable",
			"the cached CISA KEV catalog could not be read during feed sync",
			"cache_dir", cacheDir, "error", err.Error())
		return rep
	}
	var doc struct {
		Vulnerabilities []struct {
			CVEID string `json:"cveID"`
		} `json:"vulnerabilities"`
	}
	if err := json.Unmarshal(data, &doc); err != nil {
		rep.Error = "the cached KEV catalog does not parse: " + err.Error()
		log.Warn("ruleengine", "engine_feed_kev_malformed",
			"the cached CISA KEV catalog does not parse during feed sync",
			"cache_dir", cacheDir, "error", err.Error())
		return rep
	}
	rep.Present = true
	rep.Entries = len(doc.Vulnerabilities)
	return rep
}

// syncFeedTree walks one OSV-format tree of the cache
// (osv or ghsa) and folds its malicious entries into the
// package aggregate. When nameFilter is set (the osv
// archive), only MAL- named files are opened: the archive
// holds every OSV record, and the malicious set is the
// MAL- named slice of it. The ghsa tree is walked whole
// and each entry is selected on its own content.
func syncFeedTree(cacheDir, tree string, nameFilter bool, packages map[string]*feedPackage, log *diag.Logger) FeedTreeReport {
	out := FeedTreeReport{}
	dir := filepath.Join(cacheDir, tree)
	info, err := os.Stat(dir)
	if err != nil || !info.IsDir() {
		out.Error = "feed tree " + tree + " is not present in the cache"
		log.Warn("ruleengine", "engine_feed_tree_missing",
			"a threat-feed tree is missing from the cache; that feed synced nothing",
			"tree", tree, "cache_dir", cacheDir)
		return out
	}
	out.Present = true
	walkErr := filepath.WalkDir(dir, func(path string, d os.DirEntry, err error) error {
		if err != nil {
			return nil // an unreadable entry skips itself, never the pass
		}
		if d.IsDir() || !strings.HasSuffix(d.Name(), ".json") {
			return nil
		}
		if nameFilter && !strings.HasPrefix(d.Name(), "MAL-") {
			return nil
		}
		data, err := os.ReadFile(path)
		if err != nil {
			out.MalformedFiles++
			return nil
		}
		var entry osvEntry
		if err := json.Unmarshal(data, &entry); err != nil {
			out.MalformedFiles++
			log.Warn("ruleengine", "engine_feed_entry_malformed",
				"a threat-feed entry does not parse and was skipped",
				"tree", tree, "file", d.Name(), "error", err.Error())
			return nil
		}
		out.FilesRead++
		if entry.Withdrawn != "" {
			out.WithdrawnSkipped++
			return nil
		}
		if !isMaliciousOSV(entry) {
			return nil
		}
		out.MaliciousEntries++
		for _, aff := range entry.Affected {
			eco := aff.Package.Ecosystem
			if _, ok := feedEcosystems[eco]; !ok {
				out.EcosystemSkipped++
				continue
			}
			key := eco + "\x00" + aff.Package.Name
			pkg, ok := packages[key]
			if !ok {
				pkg = &feedPackage{
					Ecosystem: eco, Name: aff.Package.Name,
					Versions: map[string]bool{}, EntryIDs: map[string]string{},
					Aliases: map[string]bool{}, Feeds: map[string]bool{},
				}
				packages[key] = pkg
			}
			pkg.absorb(tree, entry)
		}
		return nil
	})
	if walkErr != nil {
		out.Error = "walking the feed tree failed: " + walkErr.Error()
	}
	return out
}
