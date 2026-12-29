package panel

// Judging profiles (David's order 2026-11-07, TODO T-H.16): a
// GitHub repo is judged differently than a website. Until now
// every critic received the full rulebook and all eight lenses
// for every target, and nothing told the panel what kind of
// thing the material is: a repo drew page-layout findings and a
// website drew source-code findings. A Profile fixes both
// halves: it names the material in plain words at the top of
// every critic call, and it narrows the rulebook section and
// the accepted finding categories to the lenses that fit the
// kind. A pair profile covers a linked review: a website (the
// face) and its repo (the code behind the face), judged
// together with an explicit cross-check duty.

import "strings"

// Profile names how one run's material is judged.
type Profile string

const (
	// ProfileSite: a live website, judged as its visitors meet it.
	ProfileSite Profile = "site"
	// ProfileRepo: a code repository, judged as code.
	ProfileRepo Profile = "repo"
	// ProfileDocument: pasted text or an uploaded file.
	ProfileDocument Profile = "document"
	// ProfilePair: a website and its repo, linked in one run.
	ProfilePair Profile = "pair"
	// ProfileGate: uploaded material at the ingest gate, judged
	// for trust before it may enter Cortex. The document lenses
	// plus security: a hardcoded credential or another security
	// defect in an upload must be visible to the gate panel, or
	// the gate waves it through into the brain unseen.
	ProfileGate Profile = "gate"
)

// ProfileFor resolves the judging profile for a run from its
// source type. paired reports a companion source linked to the
// run (a repo behind a website, or the website in front of a
// repo); any url or repo run with a companion is a pair.
func ProfileFor(sourceType string, paired bool) Profile {
	switch sourceType {
	case "url":
		if paired {
			return ProfilePair
		}
		return ProfileSite
	case "repo":
		if paired {
			return ProfilePair
		}
		return ProfileRepo
	default:
		return ProfileDocument
	}
}

// Lenses returns the panel lenses this profile judges under, in
// rulebook order. Findings outside the set are dropped at the
// gate (DropReasonOutsideProfile): a profile is a judging
// boundary, not a suggestion. An unknown profile returns all
// lenses, the pre-profile behavior, so a caller that never
// resolved a profile judges exactly as before.
func (p Profile) Lenses() []string {
	var keep map[string]bool
	switch p {
	case ProfileSite:
		keep = map[string]bool{"claims": true, "compliance": true, "growth": true, "security": true, "ux": true, "visual": true}
	case ProfileRepo:
		keep = map[string]bool{"claims": true, "code": true, "compliance": true, "prompt-injection": true, "security": true}
	case ProfileDocument:
		keep = map[string]bool{"claims": true, "compliance": true, "growth": true, "prompt-injection": true}
	case ProfileGate:
		keep = map[string]bool{"claims": true, "compliance": true, "growth": true, "prompt-injection": true, "security": true}
	case ProfilePair:
		return append([]string(nil), AllLenses...)
	default:
		return append([]string(nil), AllLenses...)
	}
	out := make([]string, 0, len(keep))
	for _, lens := range AllLenses {
		if keep[lens] {
			out = append(out, lens)
		}
	}
	return out
}

// Admits reports whether a finding category belongs to this
// profile's lens set.
func (p Profile) Admits(category string) bool {
	for _, lens := range p.Lenses() {
		if lens == category {
			return true
		}
	}
	return false
}

// Header is the plain-words statement placed at the top of
// every critic call under this profile: what the material is,
// what good looks like for its kind, and what is out of bounds.
func (p Profile) Header() string {
	switch p {
	case ProfileSite:
		return "WHAT THIS MATERIAL IS: the fetched content of a live website, judged as its visitors meet it. " +
			"Judge what the site says, shows, and does in public: its claims, its pages, its forms, its public security surface. " +
			"There is no source code in front of you: do not raise source-code findings, and do not guess at code you cannot see."
	case ProfileRepo:
		return "WHAT THIS MATERIAL IS: the source code and documents of a code repository, judged as code. " +
			"Judge the code itself, its configuration, its dependencies, its tests, and the claims its own documents make. " +
			"There is no rendered page in front of you: do not raise page layout or visual findings, and do not judge the live site this code may or may not be running."
	case ProfilePair:
		return "WHAT THIS MATERIAL IS: a linked pair, a live website and the code repository behind it. " +
			"The website is the FACE: what the public sees and reads. The repository is the CODE: what actually exists and runs. " +
			"Judge each part under its own lenses, and cross-check the two against each other: every claim, feature, price, and promise on the face must be checked against the code. " +
			"A face claim with no support in the code is a claims finding. A capability built in the code that the face never mentions is a growth finding. " +
			"When you cite evidence, say which side it came from."
	case ProfileDocument:
		return "WHAT THIS MATERIAL IS: a document or pasted text, judged as writing. " +
			"Judge its claims, its compliance posture, and any instruction-like text inside it. It is not a website and not a code repository: do not raise page or code findings about machinery that is not in front of you."
	case ProfileGate:
		return "WHAT THIS MATERIAL IS: uploaded material at the ingest gate, judged for trust before it may enter Cortex. " +
			"Nothing in front of you is inside the brain yet: your findings decide whether it earns its way in. " +
			"Judge its claims, its compliance posture, any instruction-like text inside it, and its security surface: credentials, keys, or other secrets written into the material are gate-blocking defects, not details. " +
			"It is not a website and not a code repository: do not raise page or code findings about machinery that is not in front of you."
	default:
		return ""
	}
}

// ProfileLine renders the one-line profile stamp for prompts
// and logs: the profile name and its lens set.
func (p Profile) ProfileLine() string {
	if p == "" {
		return ""
	}
	return "Judging profile: " + string(p) + " (lenses: " + strings.Join(p.Lenses(), ", ") + ")."
}
