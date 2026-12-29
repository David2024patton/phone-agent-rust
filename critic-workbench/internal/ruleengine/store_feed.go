package ruleengine

import (
	"encoding/json"
	"time"
)

// Feed rule store operations (TODO T-I.16): the threat-feed
// sync owns the records whose origin is "feed". Seed and
// learned records are never touched by these operations: a
// feed id that collides with one is reported as a collision
// and left exactly as it was.
//
// Status ownership is split three ways, and the split is
// the point:
//   - The feed decides content: while a package is listed,
//     its record's rule JSON follows the feed.
//   - The sync decides retirement: a package that leaves
//     the feeds retires its rule (disabled, with a retired
//     stamp inside the rule's verification block), and a
//     package that returns reactivates it.
//   - An admin's hand decides the rest: a feed rule an
//     admin disabled (no retired stamp) stays disabled
//     through syncs; the sync refreshes its content only,
//     so re-enabling it later uses current feed data. A
//     quarantined feed rule keeps its status too.

// FeedApplyOutcome says what ApplyFeedRule did with one
// feed record, so the sync report can count honestly.
type FeedApplyOutcome string

const (
	FeedInserted     FeedApplyOutcome = "inserted"
	FeedUpdated      FeedApplyOutcome = "updated"
	FeedUnchanged    FeedApplyOutcome = "unchanged"
	FeedReactivated  FeedApplyOutcome = "reactivated"
	FeedKeptDisabled FeedApplyOutcome = "kept_disabled"
	FeedCollision    FeedApplyOutcome = "collision"
)

// feedRetiredStamp reads the retired marker the sync
// stamps into a feed rule's verification block on
// retirement. A rule JSON that does not parse reads as
// not retired: ActiveRules already refuses those loudly.
func feedRetiredStamp(ruleJSON json.RawMessage) bool {
	var probe struct {
		Verification struct {
			Retired bool `json:"retired"`
		} `json:"verification"`
	}
	if err := json.Unmarshal(ruleJSON, &probe); err != nil {
		return false
	}
	return probe.Verification.Retired
}

// stampFeedRetired returns the rule JSON with the retired
// marker set inside its verification block. The rest of
// the document rides through a generic map, so fields the
// host does not interpret survive untouched.
func stampFeedRetired(ruleJSON json.RawMessage) json.RawMessage {
	var doc map[string]json.RawMessage
	if err := json.Unmarshal(ruleJSON, &doc); err != nil {
		return ruleJSON
	}
	var ver map[string]json.RawMessage
	if raw, ok := doc["verification"]; ok {
		_ = json.Unmarshal(raw, &ver)
	}
	if ver == nil {
		ver = map[string]json.RawMessage{}
	}
	ver["retired"] = json.RawMessage("true")
	rawVer, err := json.Marshal(ver)
	if err != nil {
		return ruleJSON
	}
	doc["verification"] = rawVer
	out, err := json.Marshal(doc)
	if err != nil {
		return ruleJSON
	}
	return out
}

// ApplyFeedRule inserts or refreshes one feed record from
// the sync. The incoming record carries the canonical rule
// JSON the feed data builds (never a retired stamp) and
// status "active"; the store merges it with what it holds
// per the ownership split above. Counters and the creation
// stamp always survive from the stored record: a content
// refresh is not a new rule.
func (s *Store) ApplyFeedRule(rec Record, at time.Time) FeedApplyOutcome {
	if rec.ID == "" {
		return FeedCollision
	}
	s.mu.Lock()
	existing, exists := s.records[rec.ID]
	if exists && existing.Origin != "feed" {
		s.mu.Unlock()
		return FeedCollision
	}
	if !exists {
		rec.CreatedAt = at
		rec.UpdatedAt = at
		s.records[rec.ID] = rec
		s.mu.Unlock()
		s.persist(rec)
		return FeedInserted
	}
	merged := rec
	merged.HitsTotal = existing.HitsTotal
	merged.DisputesTotal = existing.DisputesTotal
	merged.CreatedAt = existing.CreatedAt
	merged.LastHitAt = existing.LastHitAt
	merged.VerifiedRunID = existing.VerifiedRunID
	contentChanged := string(existing.RuleJSON) != string(rec.RuleJSON)
	outcome := FeedUnchanged
	switch {
	case existing.Status == "disabled" && feedRetiredStamp(existing.RuleJSON):
		// The sync retired this rule and the package is
		// back in the feeds: reactivate with fresh content.
		merged.Status = "active"
		outcome = FeedReactivated
	case existing.Status == "disabled":
		// An admin disabled it by hand. Their call stands;
		// only the content follows the feed.
		merged.Status = "disabled"
		outcome = FeedKeptDisabled
	default:
		merged.Status = existing.Status
		if contentChanged {
			outcome = FeedUpdated
		}
	}
	if outcome == FeedUnchanged || (outcome == FeedKeptDisabled && !contentChanged) {
		s.mu.Unlock()
		return outcome
	}
	merged.UpdatedAt = at
	s.records[rec.ID] = merged
	s.mu.Unlock()
	s.persist(merged)
	return outcome
}

// RetireFeedRule retires one feed rule whose package left
// the feeds: status disabled plus the retired stamp in the
// rule's verification block, persisted through OnPut. The
// record stays in the store: retirement is history, not
// deletion. A rule already disabled is left exactly as it
// is (an admin's disable carries no stamp, and stamping it
// here would let a later feed return undo the admin). It
// reports whether the record changed.
func (s *Store) RetireFeedRule(id string, at time.Time) bool {
	s.mu.Lock()
	rec, ok := s.records[id]
	if !ok || rec.Origin != "feed" || rec.Status == "disabled" {
		s.mu.Unlock()
		return false
	}
	rec.Status = "disabled"
	rec.RuleJSON = stampFeedRetired(rec.RuleJSON)
	rec.UpdatedAt = at
	s.records[id] = rec
	s.mu.Unlock()
	s.persist(rec)
	s.log.Verdict("ruleengine", "engine_feed_rule_retired",
		"feed rule retired: its package left the threat feeds",
		"rule_id", id)
	return true
}
