// Package laneroute implements risk-lane routing and the v1 shadow
// authority boundary for TODO T-H.41 ("Risk Lanes for the Critic").
//
// Routing decides how hard the workbench judges (light, standard_verify,
// strict); authority decides what a verdict is allowed to do. In v1,
// every run has Shadow=true and approves nothing.
package laneroute

import (
	"strings"

	"criticworkbench/internal/diag"
	"criticworkbench/internal/riskscore"
)

// FormatVersion is stamped on every Decision.
const FormatVersion = 1

// Lane names the judging effort selected at intake.
type Lane string

const (
	LaneLight          Lane = "light"
	LaneStandardVerify Lane = "standard_verify"
	LaneStrict         Lane = "strict"
)

// Policy configures lane overrides and the shadow cohort allowlist.
type Policy struct {
	NeverLightSurfaces []string
	CohortRepos        []string
	CohortAuthors      []string
	VetoDelayHours     int
	ShadowOnly         bool
}

// DefaultPolicy returns the conservative v1 policy: sensitive surfaces
// never take the light lane, cohort allowlists are empty, and shadow
// mode is enforced.
func DefaultPolicy() Policy {
	return Policy{
		NeverLightSurfaces: []string{"secrets", "auth", "billing", "migrations"},
		VetoDelayHours:     24,
		ShadowOnly:         true,
	}
}

// Decision is the auditable output of Route.
type Decision struct {
	Score             int            `json:"Score"`
	Band              riskscore.Band `json:"Band"`
	Lane              Lane           `json:"Lane"`
	EffectiveMode     string         `json:"EffectiveMode"`
	AdversarialVerify bool           `json:"AdversarialVerify"`
	Overridden        bool           `json:"Overridden"`
	OverrideReason    string         `json:"OverrideReason,omitempty"`
	CohortMatched     bool           `json:"CohortMatched"`
	Shadow            bool           `json:"Shadow"`
	Rule              string         `json:"Rule"`
	FormatVersion     int            `json:"FormatVersion"`
}

// Route maps a deterministic riskscore.Result to a judging lane and
// evaluates the shadow authority boundary.
func Route(res riskscore.Result, source, author, requestedMode string, pol Policy, log *diag.Logger) Decision {
	if log == nil {
		log = diag.Discard("laneroute")
	}

	reqMode := strings.ToLower(strings.TrimSpace(requestedMode))
	if reqMode != "single" {
		reqMode = "panel"
	}

	var lane Lane
	var effMode string
	var advVerify bool
	rule := "band_mapping"

	switch res.Band {
	case riskscore.BandLow:
		lane = LaneLight
		effMode = "single"
		advVerify = false
	case riskscore.BandMedium:
		lane = LaneStandardVerify
		effMode = reqMode
		advVerify = true
	default:
		lane = LaneStrict
		effMode = "panel"
		advVerify = false
	}

	overridden := false
	overrideReason := ""
	if lane == LaneLight {
		if hit := matchNeverLight(res.Surfaces, pol.NeverLightSurfaces); hit != "" {
			lane = LaneStandardVerify
			effMode = "panel"
			advVerify = true
			overridden = true
			overrideReason = "never_light_surface:" + hit
			rule = "never_light_override"
		}
	}

	cohortMatched := matchesCohort(source, author, pol.CohortRepos, pol.CohortAuthors)
	// Version 1 enforces shadow mode unconditionally: lanes route effort
	// only and approve nothing.
	shadow := true

	dec := Decision{
		Score:             res.Score,
		Band:              res.Band,
		Lane:              lane,
		EffectiveMode:     effMode,
		AdversarialVerify: advVerify,
		Overridden:        overridden,
		OverrideReason:    overrideReason,
		CohortMatched:     cohortMatched,
		Shadow:            shadow,
		Rule:              rule,
		FormatVersion:     FormatVersion,
	}

	log.Info("laneroute", "lane_routed", "routed material to judging lane",
		"score", dec.Score, "band", string(dec.Band),
		"lane", string(dec.Lane), "effective_mode", dec.EffectiveMode,
		"adversarial_verify", dec.AdversarialVerify,
		"overridden", dec.Overridden, "override_reason", dec.OverrideReason,
		"cohort_matched", dec.CohortMatched, "shadow", dec.Shadow, "rule", dec.Rule)

	return dec
}

func matchNeverLight(surfaces, neverLight []string) string {
	blocked := make(map[string]bool, len(neverLight))
	for _, s := range neverLight {
		k := strings.ToLower(strings.TrimSpace(s))
		if k != "" {
			blocked[k] = true
		}
	}
	for _, s := range surfaces {
		if blocked[strings.ToLower(strings.TrimSpace(s))] {
			return s
		}
	}
	return ""
}

func matchesCohort(source, author string, repos, authors []string) bool {
	normRepo := normalizeRepoKey(source)
	for _, r := range repos {
		pat := normalizeRepoKey(r)
		if pat == "" {
			continue
		}
		if strings.HasSuffix(pat, "/*") {
			prefix := strings.TrimSuffix(pat, "*")
			if strings.HasPrefix(normRepo, prefix) {
				return true
			}
		} else if normRepo == pat {
			return true
		}
	}
	normAuthor := strings.ToLower(strings.TrimSpace(author))
	for _, a := range authors {
		if normAuthor != "" && normAuthor == strings.ToLower(strings.TrimSpace(a)) {
			return true
		}
	}
	return false
}

func normalizeRepoKey(raw string) string {
	s := strings.ToLower(strings.TrimSpace(raw))
	s = strings.TrimPrefix(s, "https://github.com/")
	s = strings.TrimPrefix(s, "http://github.com/")
	s = strings.TrimSuffix(s, ".git")
	return strings.Trim(s, "/")
}
