package torchd

import (
	"crypto/sha256"
	"encoding/hex"
	"encoding/json"
	"fmt"
	"strings"
	"time"

	"criticworkbench/internal/ruleengine"
)

// bundleSchema and bundleVersion name the one bundle
// document this adapter reads: the file the workbench's
// GET /api/admin/engine/bundle.json door serves (the rule
// bundle sync contract, spec 2.5). Anything else is refused
// at load, never half applied.
const (
	bundleSchema  = "ccw-engine-rules"
	bundleVersion = 1
)

// bundleFile mirrors the served bundle document. Rules stay
// raw: the store keeps each rule's stored JSON byte for
// byte, so fields the host does not interpret (the
// verification proof included) survive the trip untouched.
type bundleFile struct {
	Schema       string            `json:"schema"`
	Version      int               `json:"version"`
	GeneratedAt  string            `json:"generated_at"`
	BundleSHA256 string            `json:"bundle_sha256"`
	Rules        []json.RawMessage `json:"rules"`
}

// parseBundle verifies one bundle document and builds the
// store records it carries. Verification is the bundle's
// own contract: bundle_sha256 must equal the SHA-256 of the
// compact JSON encoding of the rules array, exactly as the
// serving door computed it. A document that fails any check
// is refused whole; there is no partial rule set.
func parseBundle(data []byte) ([]ruleengine.Record, string, error) {
	var doc bundleFile
	if err := json.Unmarshal(data, &doc); err != nil {
		return nil, "", fmt.Errorf("torchd: parse rule bundle: %w", err)
	}
	if doc.Schema != bundleSchema {
		return nil, "", fmt.Errorf("torchd: rule bundle schema %q, want %q", doc.Schema, bundleSchema)
	}
	if doc.Version != bundleVersion {
		return nil, "", fmt.Errorf("torchd: rule bundle version %d, want %d", doc.Version, bundleVersion)
	}
	rulesBytes, err := json.Marshal(doc.Rules)
	if err != nil {
		return nil, "", fmt.Errorf("torchd: re-encode bundle rules: %w", err)
	}
	sum := sha256.Sum256(rulesBytes)
	digest := hex.EncodeToString(sum[:])
	if !strings.EqualFold(digest, strings.TrimSpace(doc.BundleSHA256)) {
		return nil, "", fmt.Errorf("torchd: rule bundle sha256 mismatch (declared %s, computed %s); refusing a bundle that does not verify", doc.BundleSHA256, digest)
	}
	// The records are built by the same code the workbench
	// uses for its seed pack, stamped with the bundle's own
	// generation time when it carries one.
	stamp := time.Now().UTC()
	if doc.GeneratedAt != "" {
		if parsed, err := time.Parse(time.RFC3339, doc.GeneratedAt); err == nil {
			stamp = parsed
		}
	}
	records, err := ruleengine.SeedRecords(rulesBytes, stamp)
	if err != nil {
		return nil, "", fmt.Errorf("torchd: build records from rule bundle: %w", err)
	}
	return records, digest, nil
}
